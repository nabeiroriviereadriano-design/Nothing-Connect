use crate::events::{Event, EventSink};
use crate::session::{self, Session};
use crate::settings::Settings;
use crate::transfers::TransferCtl;
use crate::{CoreError, Result};
use nc_pairing::{PairingError, PairingWindow, QrPayload};
use nc_protocol::{DeviceInfo, Message, Platform, RemoteCommand};
use nc_security::{Identity, SecretStore};
use nc_storage::{DeviceRecord, NotificationRecord, Store, TransferRecord};
use nc_transport::handshake::{self, AcceptPolicy};
use nc_transport::TransportError;
use serde::Serialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Notify};
use uuid::Uuid;

/// Rôle de l'appareil dans le réseau : le PC écoute, le téléphone se connecte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Pc,
    Phone,
}

#[derive(Debug, Clone)]
pub struct NodeConfig {
    pub role: Role,
    /// Dossier des données (base SQLite).
    pub data_dir: PathBuf,
    /// Dossier de réception par défaut.
    pub download_dir: PathBuf,
    pub device: DeviceInfo,
    /// Port d'écoute (PC). Si occupé, un port libre est choisi et annoncé en mDNS.
    pub listen_port: u16,
    /// Annonce mDNS (PC).
    pub advertise: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeerLink {
    pub peer_id: String,
    pub addr: String,
    pub link: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingInfo {
    pub code: String,
    pub expires_in_s: u64,
    pub qr_uri: Option<String>,
    pub fingerprint: String,
}

pub(crate) struct Inner {
    pub cfg: NodeConfig,
    pub identity: Identity,
    pub store: Store,
    pub sink: Arc<dyn EventSink>,
    pub sessions: Mutex<HashMap<String, Arc<Session>>>,
    pub pairing: Mutex<Option<PairingWindow>>,
    pub pending_pairings: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    pub transfers: Mutex<HashMap<Uuid, Arc<TransferCtl>>>,
    pub settings: Mutex<Settings>,
    pub next_cmd: AtomicU64,
    pub listen_addr: Mutex<Option<SocketAddr>>,
    pub stopping: AtomicBool,
    pub wake_reconnect: Notify,
    /// Sondage du câble USB en cours (voir `Node::cable_hint`).
    pub cable_probe: AtomicBool,
    pub refused: Mutex<std::collections::HashSet<String>>,
    /// Un flux temps réel est actif (la plateforme le signale) : pas de bascule de liaison.
    pub streaming: AtomicBool,
}

impl Inner {
    pub fn emit(&self, e: Event) {
        self.sink.emit(e);
    }

    pub fn session(&self, peer_id: &str) -> Option<Arc<Session>> {
        self.sessions.lock().unwrap().get(peer_id).cloned()
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn download_dir(&self) -> PathBuf {
        self.settings()
            .download_dir
            .filter(|d| !d.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.cfg.download_dir.clone())
    }

    fn is_suspended(&self) -> bool {
        self.settings.lock().unwrap().suspended
    }
}

impl AcceptPolicy for Inner {
    fn is_trusted(&self, peer_key: &[u8; 32]) -> bool {
        matches!(self.store.device_by_key(peer_key), Ok(Some(_)))
    }

    fn pairing_attempt(&self) -> std::result::Result<String, PairingError> {
        let mut g = self.pairing.lock().unwrap();
        let w = g.as_mut().ok_or(PairingError::NotOpen)?;
        match w.begin_attempt() {
            Ok(c) => Ok(c),
            Err(e) => {
                *g = None;
                drop(g);
                self.emit(Event::PairingWindowClosed);
                Err(e)
            }
        }
    }
}

/// Instance NOTHING CONNECT.
pub struct Node {
    inner: Arc<Inner>,
    rt: Option<tokio::runtime::Runtime>,
}

impl Node {
    pub fn new(
        cfg: NodeConfig,
        secrets: &dyn SecretStore,
        sink: Arc<dyn EventSink>,
    ) -> Result<Self> {
        let identity = Identity::load_or_create(secrets)?;
        let store = Store::open(&cfg.data_dir.join("nothing-connect.db"))?;
        let settings = store
            .get_setting::<Settings>("settings")?
            .unwrap_or_default();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nc-core")
            .enable_all()
            .build()?;
        let inner = Arc::new(Inner {
            cfg,
            identity,
            store,
            sink,
            sessions: Mutex::new(HashMap::new()),
            pairing: Mutex::new(None),
            pending_pairings: Mutex::new(HashMap::new()),
            transfers: Mutex::new(HashMap::new()),
            settings: Mutex::new(settings),
            next_cmd: AtomicU64::new(1),
            listen_addr: Mutex::new(None),
            stopping: AtomicBool::new(false),
            wake_reconnect: Notify::new(),
            cable_probe: AtomicBool::new(false),
            refused: Mutex::new(Default::default()),
            streaming: AtomicBool::new(false),
        });
        Ok(Self {
            inner,
            rt: Some(rt),
        })
    }

    fn rt(&self) -> &tokio::runtime::Runtime {
        self.rt.as_ref().expect("runtime actif")
    }

    /// Démarre l'écoute (PC) ou la reconnexion automatique (téléphone).
    pub fn start(&self) -> Result<()> {
        let inner = self.inner.clone();
        // Nettoyage contrôlé des fichiers partiels abandonnés depuis plus de 7 jours.
        let dl = inner.download_dir();
        std::thread::spawn(move || {
            nc_transfer::purge_stale_partials(&dl, Duration::from_secs(7 * 86_400))
        });
        match inner.cfg.role {
            Role::Pc => {
                let port = self.rt().block_on(start_listener(inner.clone()))?;
                #[cfg(feature = "mdns")]
                if inner.cfg.advertise {
                    match nc_transport::discovery::Advertiser::start(
                        &inner.cfg.device.name,
                        port,
                        &inner.identity.fingerprint(),
                    ) {
                        Ok(a) => std::mem::forget(a), // vit aussi longtemps que le processus
                        Err(e) => tracing::warn!("annonce mDNS impossible : {e}"),
                    }
                }
                inner.emit(Event::Started {
                    fingerprint: inner.identity.fingerprint(),
                    port: Some(port),
                });
            }
            Role::Phone => {
                self.rt().spawn(reconnect_loop(inner.clone()));
                inner.emit(Event::Started {
                    fingerprint: inner.identity.fingerprint(),
                    port: None,
                });
            }
        }
        Ok(())
    }

    /// Arrêt propre : ferme les sessions (message `Bye`) et interrompt les transferts.
    pub fn stop(&mut self) {
        self.inner.stopping.store(true, Ordering::SeqCst);
        let sessions: Vec<_> = self
            .inner
            .sessions
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect();
        for s in sessions {
            s.send(&Message::Bye);
            s.close();
        }
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }

    // ------------------------------------------------------------------ identité

    pub fn fingerprint(&self) -> String {
        self.inner.identity.fingerprint()
    }

    pub fn listen_addr(&self) -> Option<SocketAddr> {
        *self.inner.listen_addr.lock().unwrap()
    }

    // ------------------------------------------------------------------ association

    /// PC : ouvre une fenêtre d'association (code 6 chiffres, 120 s, 3 essais).
    /// `lan_host` sert au QR code (adresse IP du PC sur le réseau local).
    /// `lan_hosts` : adresses IPv4 du PC à mettre dans le QR code (la première est l'adresse
    /// principale ; les autres servent quand le téléphone ne joint pas la première).
    pub fn open_pairing(&self, lan_hosts: &[String]) -> Result<PairingInfo> {
        if self.inner.cfg.role != Role::Pc {
            return Err(CoreError::WrongRole("PC"));
        }
        let w = PairingWindow::open();
        let port = self
            .listen_addr()
            .map(|a| a.port())
            .unwrap_or(self.inner.cfg.listen_port);
        let fp = self.fingerprint();
        let qr_uri = lan_hosts.first().map(|h| {
            QrPayload {
                host: h.clone(),
                port,
                code: w.code().into(),
                pc_fingerprint: fp.clone(),
                extra_hosts: lan_hosts[1..].to_vec(),
            }
            .to_uri()
        });
        let info = PairingInfo {
            code: w.code().into(),
            expires_in_s: w.remaining().as_secs(),
            qr_uri: qr_uri.clone(),
            fingerprint: fp,
        };
        *self.inner.pairing.lock().unwrap() = Some(w);
        self.inner.emit(Event::PairingWindow {
            code: info.code.clone(),
            expires_in_s: info.expires_in_s,
            qr_uri,
        });
        // Fermeture automatique à l'expiration.
        let inner = self.inner.clone();
        let code = info.code.clone();
        self.rt().spawn(async move {
            tokio::time::sleep(nc_pairing::WINDOW_TTL).await;
            let mut g = inner.pairing.lock().unwrap();
            if g.as_ref().map(|w| w.code() == code).unwrap_or(false) {
                *g = None;
                drop(g);
                inner.emit(Event::PairingWindowClosed);
            }
        });
        Ok(info)
    }

    pub fn close_pairing(&self) {
        if self.inner.pairing.lock().unwrap().take().is_some() {
            self.inner.emit(Event::PairingWindowClosed);
        }
    }

    /// PC : confirme ou refuse l'appareil qui a saisi le bon code.
    pub fn confirm_pairing(&self, peer_id: &str, accept: bool) -> Result<()> {
        let tx = self
            .inner
            .pending_pairings
            .lock()
            .unwrap()
            .remove(peer_id)
            .ok_or(CoreError::UnknownDevice)?;
        let _ = tx.send(accept);
        Ok(())
    }

    /// Téléphone : association avec le code (saisie manuelle ou QR).
    pub fn pair_with(&self, addr: &str, code: &str, pc_fingerprint: Option<&str>) -> Result<()> {
        self.pair_with_addrs(&[addr.to_string()], code, pc_fingerprint)
    }

    /// Téléphone : association en essayant toutes les adresses connues du PC en parallèle
    /// (plusieurs cartes réseau, partage de connexion, VPN), puis le câble USB (tunnel ADB)
    /// si aucune ne répond. Les échecs sont expliqués en clair à l'utilisateur.
    pub fn pair_with_addrs(
        &self,
        addrs: &[String],
        code: &str,
        pc_fingerprint: Option<&str>,
    ) -> Result<()> {
        if self.inner.cfg.role != Role::Phone {
            return Err(CoreError::WrongRole("téléphone"));
        }
        let mut list: Vec<SocketAddr> = Vec::new();
        for a in addrs {
            if let Ok(sa) = a.trim().parse::<SocketAddr>() {
                if !list.contains(&sa) {
                    list.push(sa);
                }
            }
        }
        if list.is_empty() && addrs.iter().any(|a| !a.trim().is_empty()) {
            return Err(CoreError::BadAddress);
        }
        let usb = SocketAddr::from(([127, 0, 0, 1], nc_transport::DEFAULT_PORT));
        list.retain(|a| *a != usb);
        let code = nc_pairing::normalize_code(code).map_err(|_| CoreError::BadAddress)?;
        let fp = pc_fingerprint.map(str::to_string);
        let inner = self.inner.clone();
        self.rt().spawn(async move {
            // Wi-Fi d'abord ; le câble USB ensuite (un câble branché sur un autre PC ne doit
            // pas passer avant le PC visé).
            let mut stream = first_reachable(&list).await;
            if stream.is_none() {
                stream = first_reachable(&[usb]).await;
            }
            let Some(stream) = stream else {
                inner.emit(Event::PairingFailed {
                    reason: UNREACHABLE.into(),
                });
                return;
            };
            match handshake::pairing_over(stream, &inner.identity, &code, fp.as_deref()).await {
                Ok(est) => session::run(inner, est, true).await,
                Err(e) => inner.emit(Event::PairingFailed {
                    reason: pairing_error_text(&e),
                }),
            }
        });
        Ok(())
    }

    /// Téléphone : association depuis le contenu d'un QR code.
    pub fn pair_with_qr(&self, uri: &str) -> Result<()> {
        let q = QrPayload::parse(uri).map_err(|_| CoreError::BadAddress)?;
        let addrs: Vec<String> = std::iter::once(&q.host)
            .chain(q.extra_hosts.iter())
            .map(|h| {
                if h.contains(':') {
                    format!("[{h}]:{}", q.port)
                } else {
                    format!("{h}:{}", q.port)
                }
            })
            .collect();
        self.pair_with_addrs(&addrs, &q.code, Some(&q.pc_fingerprint))
    }

    // ------------------------------------------------------------------ appareils

    pub fn devices(&self) -> Result<Vec<DeviceRecord>> {
        Ok(self.inner.store.devices()?)
    }

    /// Pairs connectés : (identifiant, adresse, type de liaison).
    pub fn connected_peers(&self) -> Vec<PeerLink> {
        self.inner
            .sessions
            .lock()
            .unwrap()
            .values()
            .map(|s| PeerLink {
                peer_id: s.peer_id.clone(),
                addr: s.addr.to_string(),
                link: crate::session::link_of(&s.addr),
            })
            .collect()
    }

    pub fn rename_device(&self, peer_id: &str, name: Option<&str>) -> Result<()> {
        Ok(self
            .inner
            .store
            .rename_device(peer_id, name.filter(|n| !n.trim().is_empty()))?)
    }

    /// Réception automatique des fichiers venant de cet appareil de confiance.
    pub fn set_auto_accept(&self, peer_id: &str, on: bool) -> Result<()> {
        Ok(self.inner.store.set_auto_accept(peer_id, on)?)
    }

    /// Révocation immédiate : prévient le pair, ferme la session et supprime la clé.
    pub fn remove_device(&self, peer_id: &str) -> Result<()> {
        if let Some(s) = self.inner.session(peer_id) {
            s.send(&Message::Unpaired);
            s.close();
        }
        crate::transfers::abort_peer(&self.inner, peer_id);
        if !self.inner.store.remove_device(peer_id)? {
            return Err(CoreError::UnknownDevice);
        }
        self.inner.emit(Event::DeviceRemoved {
            peer_id: peer_id.into(),
        });
        Ok(())
    }

    /// Téléphone : force une tentative de reconnexion immédiate (changement de réseau).
    pub fn network_changed(&self) {
        self.inner.refused.lock().unwrap().clear();
        self.inner.wake_reconnect.notify_one();
    }

    // ------------------------------------------------------------------ messages

    /// Envoie un message applicatif (état, notification, réponse de commande…).
    pub fn send(&self, peer_id: &str, msg: Message) -> Result<()> {
        let s = self.inner.session(peer_id).ok_or(CoreError::NotConnected)?;
        if s.send(&msg) {
            Ok(())
        } else {
            Err(CoreError::NotConnected)
        }
    }

    /// Envoie un `Ping` mesuré (voir `last_rtt`). `false` si le pair n'est pas connecté.
    pub fn ping(&self, peer_id: &str, nonce: u64) -> bool {
        self.inner.session(peer_id).is_some_and(|s| s.ping(nonce))
    }

    /// Dernier aller-retour réseau mesuré avec un pair connecté.
    pub fn last_rtt(&self, peer_id: &str) -> Option<std::time::Duration> {
        self.inner.session(peer_id).and_then(|s| s.rtt())
    }

    /// Variante JSON (liaisons Kotlin / TypeScript) : le message est validé avant envoi.
    pub fn send_json(&self, peer_id: &str, json: &str) -> Result<()> {
        self.send(peer_id, parse_message(json)?)
    }

    /// Envoie un message à tous les pairs connectés (ex. téléphone → PC).
    pub fn broadcast(&self, msg: Message) -> usize {
        let sessions: Vec<_> = self
            .inner
            .sessions
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect();
        sessions.iter().filter(|s| s.send(&msg)).count()
    }

    /// La plateforme signale qu'un flux (miroir, audio, écran) est actif ou non.
    /// Téléphone : un câble vient d'être branché. Le PC crée le tunnel USB quelques secondes
    /// plus tard (et seulement après l'autorisation du débogage USB) : on sonde chaque seconde
    /// pendant 45 s et on bascule dès qu'il répond.
    pub fn cable_hint(&self) {
        if self.inner.cfg.role != Role::Phone || self.inner.cable_probe.swap(true, Ordering::SeqCst)
        {
            return;
        }
        let inner = self.inner.clone();
        self.rt().spawn(async move {
            for _ in 0..45 {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if inner.stopping.load(Ordering::SeqCst) {
                    break;
                }
                let pcs: Vec<DeviceRecord> = inner
                    .store
                    .devices()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|d| d.platform == Platform::Windows)
                    .collect();
                let mut on_usb = 0;
                for pc in &pcs {
                    match inner.session(&pc.id) {
                        Some(s) if s.addr.ip().is_loopback() => on_usb += 1,
                        Some(_) => upgrade_to_usb(&inner, pc).await,
                        None => inner.wake_reconnect.notify_one(),
                    }
                }
                if on_usb > 0 {
                    break;
                }
            }
            inner.cable_probe.store(false, Ordering::SeqCst);
        });
    }

    pub fn set_streaming(&self, active: bool) {
        self.inner.streaming.store(active, Ordering::SeqCst);
    }

    /// Envoie une unité de flux temps réel ; `false` si abandonnée (réseau saturé ou pair absent).
    pub fn send_stream(
        &self,
        peer_id: &str,
        kind: nc_protocol::StreamKind,
        flags: u8,
        ts_us: u64,
        data: &[u8],
    ) -> bool {
        self.inner
            .session(peer_id)
            .map(|s| s.send_stream(kind, flags, ts_us, data))
            .unwrap_or(false)
    }

    pub fn command(&self, peer_id: &str, command: RemoteCommand) -> Result<u64> {
        let id = self.inner.next_cmd.fetch_add(1, Ordering::Relaxed);
        self.send(peer_id, Message::Command { id, command })?;
        Ok(id)
    }

    // ------------------------------------------------------------------ transferts

    /// Envoie des fichiers et/ou dossiers.
    pub fn send_paths(&self, peer_id: &str, paths: Vec<PathBuf>) -> Result<Uuid> {
        self.send_named(peer_id, paths.into_iter().map(|p| (p, None)).collect())
    }

    /// Envoie des entrées avec un nom d'affichage (Android : descripteurs ouverts).
    pub fn send_named(
        &self,
        peer_id: &str,
        inputs: Vec<(PathBuf, Option<String>)>,
    ) -> Result<Uuid> {
        crate::transfers::send_named(&self.inner, peer_id, inputs)
    }

    pub fn accept_transfer(&self, id: &Uuid, accept: bool) -> Result<()> {
        crate::transfers::answer_offer(&self.inner, id, accept)
    }

    pub fn pause_transfer(&self, id: &Uuid) -> Result<()> {
        crate::transfers::pause(&self.inner, id)
    }

    pub fn resume_transfer(&self, id: &Uuid) -> Result<()> {
        crate::transfers::resume(&self.inner, id)
    }

    pub fn cancel_transfer(&self, id: &Uuid) -> Result<()> {
        crate::transfers::cancel(&self.inner, id)
    }

    pub fn transfers(&self, limit: u32) -> Result<Vec<TransferRecord>> {
        Ok(self.inner.store.transfers(limit)?)
    }

    pub fn clear_transfer_history(&self) -> Result<usize> {
        Ok(self.inner.store.clear_transfer_history()?)
    }

    // ------------------------------------------------------------------ notifications

    pub fn notifications(&self, limit: u32) -> Result<Vec<NotificationRecord>> {
        Ok(self.inner.store.notifications(limit)?)
    }

    pub fn clear_notifications(&self) -> Result<usize> {
        Ok(self.inner.store.clear_notifications()?)
    }

    pub fn notification_apps(&self, peer_id: &str) -> Result<Vec<nc_protocol::AppEntry>> {
        Ok(self.inner.store.notification_apps(peer_id)?)
    }

    /// PC : active/désactive une application ; le filtre est appliqué **sur le téléphone**.
    pub fn set_notification_app(&self, peer_id: &str, package: &str, enabled: bool) -> Result<()> {
        self.inner
            .store
            .set_notification_app_enabled(peer_id, package, enabled)?;
        self.send(
            peer_id,
            Message::NotificationFilter {
                package: package.into(),
                enabled,
            },
        )
    }

    // ------------------------------------------------------------------ réglages

    pub fn settings(&self) -> Settings {
        self.inner.settings()
    }

    pub fn set_settings(&self, s: Settings) -> Result<()> {
        let was_suspended = self.inner.settings().suspended;
        self.inner.store.set_setting("settings", &s)?;
        let now_suspended = s.suspended;
        *self.inner.settings.lock().unwrap() = s;
        if now_suspended && !was_suspended {
            let sessions: Vec<_> = self
                .inner
                .sessions
                .lock()
                .unwrap()
                .values()
                .cloned()
                .collect();
            for s in sessions {
                s.send(&Message::Bye);
                s.close();
            }
        } else if !now_suspended && was_suspended {
            self.inner.wake_reconnect.notify_one();
        }
        Ok(())
    }

    /// Supprime toutes les données locales et l'identité (réinitialisation complète).
    pub fn wipe(&mut self, secrets: &dyn SecretStore) -> Result<()> {
        let peers: Vec<String> = self.devices()?.into_iter().map(|d| d.id).collect();
        for p in peers {
            let _ = self.remove_device(&p);
        }
        self.inner.store.wipe()?;
        Identity::destroy(secrets)?;
        Ok(())
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        if self.rt.is_some() {
            self.stop();
        }
    }
}

async fn start_listener(inner: Arc<Inner>) -> Result<u16> {
    let want = SocketAddr::from(([0, 0, 0, 0], inner.cfg.listen_port));
    let listener = match TcpListener::bind(want).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(
                "port {} indisponible ({e}), choix d'un port libre",
                inner.cfg.listen_port
            );
            TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0))).await?
        }
    };
    let addr = listener.local_addr()?;
    *inner.listen_addr.lock().unwrap() = Some(addr);
    tokio::spawn(async move {
        loop {
            let Ok((stream, from)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            };
            if inner.stopping.load(Ordering::SeqCst) {
                break;
            }
            if inner.is_suspended() {
                drop(stream); // connexions suspendues : fermeture sans réponse
                continue;
            }
            let inner = inner.clone();
            tokio::spawn(async move {
                match handshake::accept(stream, &inner.identity, &*inner).await {
                    Ok(est) => session::run(inner, est, false).await,
                    Err(TransportError::Protocol(
                        nc_protocol::ProtocolError::IncompatibleVersion { remote, .. },
                    )) => {
                        inner.emit(Event::IncompatibleVersion {
                            peer_id: None,
                            remote,
                            local: nc_protocol::PROTOCOL_VERSION,
                        });
                    }
                    Err(TransportError::PairingFailed) => inner.emit(Event::PairingFailed {
                        reason: "code incorrect".into(),
                    }),
                    Err(e) => tracing::debug!("connexion refusée depuis {from} : {e}"),
                }
            });
        }
    });
    Ok(addr.port())
}

/// Téléphone : maintient la connexion avec les PC associés (adresse connue puis mDNS).
async fn reconnect_loop(inner: Arc<Inner>) {
    let mut backoff = Duration::from_secs(2);
    loop {
        if inner.stopping.load(Ordering::SeqCst) {
            return;
        }
        let mut all_connected = true;
        if !inner.is_suspended() {
            let pcs: Vec<DeviceRecord> = inner
                .store
                .devices()
                .unwrap_or_default()
                .into_iter()
                .filter(|d| d.platform == Platform::Windows)
                .collect();
            for pc in pcs {
                if inner.session(&pc.id).is_some() {
                    upgrade_to_usb(&inner, &pc).await;
                    continue;
                }
                if inner.refused.lock().unwrap().contains(&pc.id) {
                    continue;
                }
                all_connected = false;
                if try_connect(&inner, &pc).await {
                    backoff = Duration::from_secs(2);
                }
            }
        }
        // Connecté : vérifie toutes les 5 s si le câble USB est devenu disponible.
        let wait = if all_connected {
            Duration::from_secs(5)
        } else {
            backoff
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = inner.wake_reconnect.notified() => backoff = Duration::from_secs(2),
        }
        if !all_connected {
            backoff = (backoff * 2).min(Duration::from_secs(60));
        }
    }
}

/// Adresse vue par le téléphone quand le PC a fait `adb reverse` (câble USB).
pub(crate) fn usb_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], nc_transport::DEFAULT_PORT))
}

async fn connect_to(
    inner: &Arc<Inner>,
    key: &[u8; 32],
    addr: SocketAddr,
) -> std::result::Result<(), TransportError> {
    let est = handshake::connect_paired(addr, &inner.identity, key).await?;
    tokio::spawn(session::run(inner.clone(), est, true));
    Ok(())
}

/// Essaie, dans l'ordre : USB (adb reverse), dernière adresse connue, puis découverte mDNS.
async fn try_connect(inner: &Arc<Inner>, pc: &DeviceRecord) -> bool {
    let Ok(key): std::result::Result<[u8; 32], _> = pc.public_key.as_slice().try_into() else {
        return false;
    };
    let mut tried: Vec<SocketAddr> = Vec::new();
    let mut candidates: Vec<SocketAddr> = vec![usb_addr()];
    if let Some(a) = pc.last_addr.as_deref().and_then(|a| a.parse().ok()) {
        candidates.push(a);
    }
    for round in 0..2 {
        if round == 1 {
            #[cfg(feature = "mdns")]
            {
                let fp = nc_security::fingerprint(&key);
                if let Ok(Ok(found)) = tokio::task::spawn_blocking(|| {
                    nc_transport::discovery::browse(Duration::from_millis(1500))
                })
                .await
                {
                    candidates = found
                        .into_iter()
                        .filter(|d| d.fingerprint == fp)
                        .flat_map(|d| d.addrs)
                        .filter(|a| !tried.contains(a))
                        .collect();
                }
            }
            #[cfg(not(feature = "mdns"))]
            {
                candidates.clear();
            }
        }
        for addr in std::mem::take(&mut candidates) {
            tried.push(addr);
            match connect_to(inner, &key, addr).await {
                Ok(()) => return true,
                // Par le câble, on peut tomber sur un autre PC : ce n'est pas une révocation.
                Err(TransportError::UnknownPeer) if addr == usb_addr() => {
                    tracing::debug!("le câble USB mène à un autre PC");
                }
                Err(TransportError::UnknownPeer) => {
                    // Le PC ne nous reconnaît plus (révocation) : ne pas insister.
                    inner.refused.lock().unwrap().insert(pc.id.clone());
                    inner.emit(Event::PeerRefused {
                        peer_id: pc.id.clone(),
                    });
                    return false;
                }
                Err(e) => tracing::debug!("connexion à {addr} impossible : {e}"),
            }
        }
    }
    false
}

/// Passe sur USB quand le câble devient disponible, seulement si aucune opération n'est en
/// cours (pas de bascule silencieuse pendant un transfert ou un flux).
async fn upgrade_to_usb(inner: &Arc<Inner>, pc: &DeviceRecord) {
    let Some(s) = inner.session(&pc.id) else {
        return;
    };
    // Pas pendant un transfert de fichiers (il reprendrait, mais inutilement) ; les flux temps
    // réel, eux, passent sans coupure visible sur la nouvelle liaison.
    if s.addr.ip().is_loopback() || crate::transfers::busy(inner, &pc.id) {
        return;
    }
    let Ok(key): std::result::Result<[u8; 32], _> = pc.public_key.as_slice().try_into() else {
        return;
    };
    // Sonde rapide : sans adb reverse, la connexion est refusée immédiatement.
    let probe = tokio::time::timeout(
        Duration::from_millis(500),
        tokio::net::TcpStream::connect(usb_addr()),
    );
    let usb_ready = matches!(probe.await, Ok(Ok(_)));
    if usb_ready && connect_to(inner, &key, usb_addr()).await.is_ok() {
        tracing::info!("liaison basculée sur USB");
    }
}

const UNREACHABLE: &str = "Le PC ne répond pas. Vérifiez que NOTHING CONNECT est ouvert sur le PC et que les deux appareils sont sur le même réseau. Sur un partage de connexion ou un Wi-Fi public, Windows bloque souvent les connexions : sur le PC, touchez « Autoriser dans le pare-feu » dans la fenêtre d'association. Autre solution : reliez le téléphone au PC par câble USB (débogage USB activé).";

/// Explication en clair d'un échec d'association.
fn pairing_error_text(e: &nc_transport::TransportError) -> String {
    use nc_transport::TransportError as T;
    match e {
        T::Timeout => "Le PC n'a pas terminé l'association à temps. Vérifiez que la fenêtre « Associer un téléphone » est toujours ouverte sur le PC, puis réessayez.".into(),
        T::Pairing(_) => "Code invalide : saisissez les 6 chiffres affichés sur le PC.".into(),
        T::Noise(_) | T::PairingFailed | T::Closed => "Association refusée par le PC : code incorrect ou expiré (il change toutes les 2 minutes), ou demande refusée sur le PC. Ouvrez un nouveau code et réessayez.".into(),
        T::PeerMismatch => "Ce PC ne correspond pas au QR code scanné (empreinte différente).".into(),
        T::Io(_) => UNREACHABLE.into(),
        other => format!("Association impossible : {other}"),
    }
}

/// Première adresse qui accepte une connexion TCP (essais en parallèle, 4 s au plus).
async fn first_reachable(list: &[SocketAddr]) -> Option<tokio::net::TcpStream> {
    let mut set = tokio::task::JoinSet::new();
    for a in list.iter().copied() {
        set.spawn(async move {
            tokio::time::timeout(Duration::from_secs(4), tokio::net::TcpStream::connect(a))
                .await
                .ok()?
                .ok()
        });
    }
    while let Some(r) = set.join_next().await {
        if let Ok(Some(s)) = r {
            set.abort_all();
            return Some(s);
        }
    }
    None
}

/// Message de contrôle écrit par une plateforme (JSON) ; un type inconnu est refusé ici
/// (il n'est toléré qu'à la réception, venant d'une version plus récente).
pub fn parse_message(json: &str) -> Result<Message> {
    match serde_json::from_str(json)? {
        Message::Unknown => Err(CoreError::Json(
            <serde_json::Error as serde::de::Error>::custom("type de message inconnu"),
        )),
        m => Ok(m),
    }
}
