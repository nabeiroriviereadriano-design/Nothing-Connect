//! Session avec un pair : échange `Hello`, confirmation d'association, boucle de lecture,
//! tâche d'écriture prioritaire et maintien de connexion.

use crate::events::Event;
use crate::events::StreamPacket;
use crate::node::{Inner, Role};
use crate::transfers;
use nc_protocol::StreamFragment;
use nc_protocol::{
    check_version, encode_stream_header, stream_flags, Frame, Message, SessionMode, StreamKind,
    MAX_STREAM_FRAGMENT, PROTOCOL_VERSION, STREAM_HEADER,
};
use nc_transport::handshake::{Established, Reader, Writer};
use nc_transport::TransportError;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, Notify};

const PING_EVERY: Duration = Duration::from_secs(15);
const IDLE_TIMEOUT: Duration = Duration::from_secs(45);
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(90);
/// File de données : ~16 trames pleines (≈1 Mo) en vol → contre-pression vers le disque.
const DATA_QUEUE: usize = 16;
const CTRL_QUEUE: usize = 256;
/// File des flux temps réel. Pleine = réseau saturé → l'unité est abandonnée
/// (une image perdue vaut mieux qu'une latence qui s'accumule).
const STREAM_QUEUE: usize = 64;
/// Octets de flux en attente d'envoi au plus : ≈ 100 à 300 ms de vidéo selon le débit. Au-delà,
/// l'image est abandonnée (le récepteur demande une image clé) au lieu d'accumuler du retard.
const STREAM_BYTES: usize = 768 * 1024;
/// Après une coupure, délai pendant lequel une nouvelle connexion (bascule USB ↔ Wi-Fi) remplace
/// la session sans que les applications voient de déconnexion (écran étendu, miroir, son).
const HANDOVER_GRACE: Duration = Duration::from_secs(4);
/// Taille maximale d'une unité de flux réassemblée (image H.264 / JPEG).
const MAX_STREAM_UNIT: usize = 16 << 20;

pub(crate) struct Session {
    pub peer_id: String,
    pub addr: SocketAddr,
    ctrl: mpsc::Sender<Vec<u8>>,
    stream: mpsc::Sender<Vec<u8>>,
    data: mpsc::Sender<Vec<u8>>,
    closed: AtomicBool,
    close_notify: Notify,
    /// Octets de flux en file (voir `STREAM_BYTES`).
    stream_bytes: std::sync::atomic::AtomicUsize,
    /// Dernier `Ping` envoyé (numéro, instant) et dernier aller-retour mesuré (µs, 0 = aucun).
    ping_sent: std::sync::Mutex<Option<(u64, std::time::Instant)>>,
    rtt_us: std::sync::atomic::AtomicU64,
}

impl Session {
    /// Envoie un `Ping` et note l'instant : l'aller-retour est mesuré à la réception du `Pong`.
    pub fn ping(&self, nonce: u64) -> bool {
        *self.ping_sent.lock().unwrap() = Some((nonce, std::time::Instant::now()));
        self.send(&Message::Ping { nonce })
    }

    fn on_pong(&self, nonce: u64) {
        let sent = *self.ping_sent.lock().unwrap();
        if let Some((n, at)) = sent {
            if n == nonce {
                let us = at.elapsed().as_micros().clamp(1, u64::MAX as u128) as u64;
                self.rtt_us.store(us, Ordering::Relaxed);
            }
        }
    }

    /// Dernier aller-retour mesuré.
    pub fn rtt(&self) -> Option<Duration> {
        match self.rtt_us.load(Ordering::Relaxed) {
            0 => None,
            us => Some(Duration::from_micros(us)),
        }
    }
    /// Envoi prioritaire d'un message de contrôle. Renvoie `false` si la session est fermée.
    pub fn send(&self, m: &Message) -> bool {
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        match Frame::Control(m.clone()).encode() {
            Ok(b) => self.ctrl.try_send(b).is_ok(),
            Err(e) => {
                tracing::error!("message trop grand non envoyé : {e}");
                false
            }
        }
    }

    /// Envoie une unité de flux (découpée en fragments). Tout ou rien : si la file n'a pas
    /// la place pour l'unité entière, elle est abandonnée et `false` est renvoyé.
    pub fn send_stream(&self, kind: StreamKind, flags: u8, ts_us: u64, payload: &[u8]) -> bool {
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        let n = payload.len().div_ceil(MAX_STREAM_FRAGMENT).max(1);
        let total = payload.len() + n * STREAM_HEADER;
        let queued = self.stream_bytes.load(Ordering::Relaxed);
        // Une unité seule passe toujours (image clé volumineuse sur une file vide).
        if queued > 0 && queued + total > STREAM_BYTES {
            return false;
        }
        let Ok(permits) = self.stream.try_reserve_many(n) else {
            return false;
        };
        self.stream_bytes.fetch_add(total, Ordering::Relaxed);
        let base = flags & !(stream_flags::START | stream_flags::END);
        let mut chunks = payload.chunks(MAX_STREAM_FRAGMENT);
        for (i, permit) in permits.enumerate() {
            let part = chunks.next().unwrap_or(&[]);
            let mut f = base;
            if i == 0 {
                f |= stream_flags::START;
            }
            if i == n - 1 {
                f |= stream_flags::END;
            }
            let mut buf = Vec::with_capacity(STREAM_HEADER + part.len());
            encode_stream_header(&mut buf, kind, f, ts_us);
            buf.extend_from_slice(part);
            permit.send(buf);
        }
        true
    }

    /// File ordonnée (blocs de fichier et fin de fichier), depuis un thread bloquant.
    pub fn data_sender(&self) -> mpsc::Sender<Vec<u8>> {
        self.data.clone()
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.close_notify.notify_waiters();
        self.close_notify.notify_one();
    }
}

/// Type de liaison : une connexion via `adb reverse` arrive en boucle locale (câble USB).
pub(crate) fn link_of(addr: &SocketAddr) -> &'static str {
    if addr.ip().is_loopback() {
        "usb"
    } else {
        "lan"
    }
}

pub(crate) fn peer_id_of(key: &[u8; 32]) -> String {
    hex::encode(key)
}

/// Exécute une session jusqu'à sa fin. `initiator` : nous avons ouvert la connexion.
pub(crate) async fn run(inner: Arc<Inner>, est: Established, initiator: bool) {
    let Established {
        mode,
        peer_key,
        peer_addr,
        mut reader,
        mut writer,
    } = est;
    let peer_id = peer_id_of(&peer_key);

    // 1. Hello
    let hello = Message::Hello {
        protocol: PROTOCOL_VERSION,
        device: inner.cfg.device.clone(),
    };
    if writer.write_frame(&Frame::Control(hello)).await.is_err() || writer.flush().await.is_err() {
        return;
    }
    let remote = match tokio::time::timeout(HELLO_TIMEOUT, reader.read_frame()).await {
        Ok(Ok(Frame::Control(Message::Hello { protocol, device }))) => {
            if check_version(protocol).is_err() {
                inner.emit(Event::IncompatibleVersion {
                    peer_id: Some(peer_id),
                    remote: protocol,
                    local: PROTOCOL_VERSION,
                });
                return;
            }
            device
        }
        _ => {
            if mode == SessionMode::Pairing {
                inner.emit(Event::PairingFailed {
                    reason: "le pair n'a pas répondu".into(),
                });
            }
            return;
        }
    };

    // 2. Association : confirmation explicite côté PC, enregistrement des deux côtés.
    if mode == SessionMode::Pairing {
        let addr = initiator.then(|| peer_addr.to_string());
        if !pairing_confirmation(
            &inner,
            &peer_id,
            &peer_key,
            &remote,
            &mut reader,
            &mut writer,
            addr,
        )
        .await
        {
            return;
        }
    } else {
        // Appareil déjà associé : rafraîchit nom, modèle, version.
        if inner
            .store
            .upsert_device(
                &peer_key,
                &remote,
                // L'adresse du câble USB (boucle locale) n'est pas une adresse du PC.
                initiator
                    .then_some(peer_addr)
                    .filter(|a| *a != crate::node::usb_addr())
                    .map(|a| a.to_string())
                    .as_deref(),
            )
            .is_err()
        {
            return;
        }
    }

    // 3. Enregistrement de la session (remplace une éventuelle session précédente).
    let (ctrl_tx, ctrl_rx) = mpsc::channel(CTRL_QUEUE);
    let (data_tx, data_rx) = mpsc::channel(DATA_QUEUE);
    let (stream_tx, stream_rx) = mpsc::channel(STREAM_QUEUE);
    let session = Arc::new(Session {
        peer_id: peer_id.clone(),
        addr: peer_addr,
        ctrl: ctrl_tx,
        stream: stream_tx,
        data: data_tx,
        closed: AtomicBool::new(false),
        close_notify: Notify::new(),
        stream_bytes: std::sync::atomic::AtomicUsize::new(0),
        ping_sent: std::sync::Mutex::new(None),
        rtt_us: std::sync::atomic::AtomicU64::new(0),
    });
    if let Some(old) = inner
        .sessions
        .lock()
        .unwrap()
        .insert(peer_id.clone(), session.clone())
    {
        old.close();
    }
    inner.emit(Event::PeerConnected {
        peer_id: peer_id.clone(),
        addr: peer_addr.to_string(),
        link: link_of(&peer_addr),
    });

    let writer_task = tokio::spawn(write_loop(
        writer,
        ctrl_rx,
        stream_rx,
        data_rx,
        session.clone(),
    ));
    let ping_task = tokio::spawn(ping_loop(session.clone()));

    // Reprise automatique des transferts interrompus vers ce pair.
    transfers::on_connected(&inner, &peer_id);

    // 4. Boucle de lecture
    let reason = read_loop(&inner, &session, &mut reader).await;

    // 5. Fin de session
    session.close();
    ping_task.abort();
    let _ = writer_task.await;
    {
        let mut map = inner.sessions.lock().unwrap();
        if map
            .get(&peer_id)
            .map(|s| Arc::ptr_eq(s, &session))
            .unwrap_or(false)
        {
            map.remove(&peer_id);
        }
    }
    let _ = inner.store.touch_device(&peer_id, None);
    if inner.session(&peer_id).is_none() {
        // Coupure (câble débranché, Wi-Fi perdu) : le téléphone se reconnecte tout de suite par
        // l'autre liaison. Pendant un court délai, la nouvelle session remplace l'ancienne sans
        // déconnexion visible ; un départ volontaire n'attend pas.
        let deliberate = matches!(
            reason.as_str(),
            "fermée par le pair" | "association révoquée par le pair"
        ) || inner.stopping.load(Ordering::SeqCst)
            || inner.store.device(&peer_id).ok().flatten().is_none();
        if !deliberate {
            if inner.cfg.role == crate::node::Role::Phone {
                inner.wake_reconnect.notify_one();
            }
            let until = tokio::time::Instant::now() + HANDOVER_GRACE;
            while tokio::time::Instant::now() < until
                && inner.session(&peer_id).is_none()
                && !inner.stopping.load(Ordering::SeqCst)
            {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        if inner.session(&peer_id).is_none() {
            transfers::on_disconnected(&inner, &peer_id);
            inner.emit(Event::PeerDisconnected { peer_id, reason });
        }
    }
}

async fn pairing_confirmation(
    inner: &Arc<Inner>,
    peer_id: &str,
    peer_key: &[u8; 32],
    remote: &nc_protocol::DeviceInfo,
    reader: &mut Reader,
    writer: &mut Writer,
    peer_addr: Option<String>,
) -> bool {
    match inner.cfg.role {
        Role::Pc => {
            let (tx, rx) = oneshot::channel();
            inner
                .pending_pairings
                .lock()
                .unwrap()
                .insert(peer_id.to_string(), tx);
            inner.emit(Event::PairingRequest {
                peer_id: peer_id.to_string(),
                device: remote.clone(),
                fingerprint: nc_security::fingerprint(peer_key),
            });
            let accepted = matches!(
                tokio::time::timeout(CONFIRM_TIMEOUT, rx).await,
                Ok(Ok(true))
            );
            inner.pending_pairings.lock().unwrap().remove(peer_id);
            let reply = if accepted {
                Message::PairingAccepted
            } else {
                Message::PairingRejected
            };
            let sent = writer.write_frame(&Frame::Control(reply)).await.is_ok()
                && writer.flush().await.is_ok();
            if !accepted || !sent {
                inner.emit(Event::PairingFailed {
                    reason: "association refusée sur le PC".into(),
                });
                return false;
            }
            // Une fenêtre = un appareil.
            if inner.pairing.lock().unwrap().take().is_some() {
                inner.emit(Event::PairingWindowClosed);
            }
            store_paired(inner, peer_key, remote, None)
        }
        Role::Phone => {
            let res = tokio::time::timeout(
                CONFIRM_TIMEOUT + Duration::from_secs(5),
                reader.read_frame(),
            )
            .await;
            match res {
                Ok(Ok(Frame::Control(Message::PairingAccepted))) => {
                    store_paired(inner, peer_key, remote, peer_addr.as_deref())
                }
                _ => {
                    inner.emit(Event::PairingFailed {
                        reason: "association refusée ou délai dépassé sur le PC".into(),
                    });
                    false
                }
            }
        }
    }
}

fn store_paired(
    inner: &Arc<Inner>,
    key: &[u8; 32],
    remote: &nc_protocol::DeviceInfo,
    addr: Option<&str>,
) -> bool {
    match inner.store.upsert_device(key, remote, addr) {
        Ok(d) => {
            inner.refused.lock().unwrap().remove(&d.id);
            inner.emit(Event::Paired { device: d });
            true
        }
        Err(e) => {
            inner.emit(Event::Error {
                message: e.to_string(),
            });
            false
        }
    }
}

async fn write_loop(
    mut w: Writer,
    mut ctrl: mpsc::Receiver<Vec<u8>>,
    mut stream: mpsc::Receiver<Vec<u8>>,
    mut data: mpsc::Receiver<Vec<u8>>,
    s: Arc<Session>,
) {
    // Priorités : contrôle > flux temps réel > fichiers.
    let done = |b: &Vec<u8>, is_stream: bool| {
        if is_stream {
            s.stream_bytes.fetch_sub(b.len(), Ordering::Relaxed);
        }
    };
    loop {
        let first = tokio::select! {
            biased;
            _ = s.close_notify.notified() => break,
            m = ctrl.recv() => m.map(|b| (b, false)),
            m = stream.recv() => m.map(|b| (b, true)),
            m = data.recv() => m.map(|b| (b, false)),
        };
        let Some((first, is_stream)) = first else {
            break;
        };
        done(&first, is_stream);
        if w.write_raw(&first).await.is_err() {
            break;
        }
        // Regroupe ce qui est déjà en file avant de vider le tampon réseau (moins d'appels
        // système), en servant toujours le contrôle en premier.
        let mut ok = true;
        for _ in 0..32 {
            let next = ctrl
                .try_recv()
                .map(|b| (b, false))
                .or_else(|_| stream.try_recv().map(|b| (b, true)))
                .or_else(|_| data.try_recv().map(|b| (b, false)));
            match next {
                Ok((b, is_stream)) => {
                    done(&b, is_stream);
                    if w.write_raw(&b).await.is_err() {
                        ok = false;
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if !ok || w.flush().await.is_err() {
            break;
        }
    }
    // Vide les messages de contrôle restants (ex. `Bye`, `Unpaired`) avant fermeture.
    while let Ok(b) = ctrl.try_recv() {
        if w.write_raw(&b).await.is_err() {
            break;
        }
    }
    let _ = w.shutdown().await;
    s.close();
}

async fn ping_loop(s: Arc<Session>) {
    let mut n = 0u64;
    loop {
        tokio::time::sleep(PING_EVERY).await;
        n += 1;
        if !s.ping(n) {
            return;
        }
    }
}

/// Réassemblage des unités de flux fragmentées.
#[derive(Default)]
struct Assembler {
    parts: HashMap<StreamKind, (u64, u8, Vec<u8>)>,
}

impl Assembler {
    fn push(&mut self, f: StreamFragment) -> Option<StreamPacket> {
        let start = f.flags & stream_flags::START != 0;
        let end = f.flags & stream_flags::END != 0;
        let clean = f.flags & !(stream_flags::START | stream_flags::END);
        if start && end {
            self.parts.remove(&f.stream);
            return Some(StreamPacket {
                kind: f.stream,
                flags: clean,
                ts_us: f.ts_us,
                data: f.data,
            });
        }
        if start {
            self.parts.insert(f.stream, (f.ts_us, clean, f.data));
            return None;
        }
        let entry = self.parts.get_mut(&f.stream)?;
        if entry.0 != f.ts_us || entry.2.len() + f.data.len() > MAX_STREAM_UNIT {
            // Fragment orphelin ou unité trop grande : abandon de l'unité.
            self.parts.remove(&f.stream);
            return None;
        }
        entry.2.extend_from_slice(&f.data);
        if end {
            let (ts_us, flags, data) = self.parts.remove(&f.stream)?;
            return Some(StreamPacket {
                kind: f.stream,
                flags,
                ts_us,
                data,
            });
        }
        None
    }
}

async fn read_loop(inner: &Arc<Inner>, s: &Arc<Session>, r: &mut Reader) -> String {
    let mut asm = Assembler::default();
    loop {
        let frame = tokio::select! {
            f = tokio::time::timeout(IDLE_TIMEOUT, r.read_frame()) => f,
            _ = s.close_notify.notified() => return "fermée localement".into(),
        };
        let frame = match frame {
            Err(_) => return "aucune réponse (délai dépassé)".into(),
            Ok(Err(TransportError::Closed)) => return "connexion fermée".into(),
            // Message mal formé (version différente) : ignoré, la trame chiffrée était valide.
            Ok(Err(TransportError::Protocol(nc_protocol::ProtocolError::Json(e)))) => {
                tracing::warn!("message de contrôle illisible ignoré : {e}");
                continue;
            }
            Ok(Err(e)) => return e.to_string(),
            Ok(Ok(f)) => f,
        };
        match frame {
            Frame::Data(chunk) => transfers::on_chunk(inner, chunk).await,
            Frame::Stream(f) => {
                if let Some(p) = asm.push(f) {
                    inner.sink.stream(&s.peer_id, p);
                }
            }
            // Doit suivre les blocs dans la même file que l'écriture disque.
            Frame::Control(Message::TransferFileEnd {
                id,
                file_index,
                sha256,
            }) => transfers::on_file_end(inner, id, file_index, sha256).await,
            Frame::Control(m) => {
                if let Some(reason) = dispatch(inner, s, m) {
                    return reason;
                }
            }
        }
    }
}

/// Traite un message ; renvoie `Some(raison)` si la session doit se terminer.
fn dispatch(inner: &Arc<Inner>, s: &Arc<Session>, m: Message) -> Option<String> {
    let peer = s.peer_id.clone();
    match m {
        Message::Ping { nonce } => {
            s.send(&Message::Pong { nonce });
        }
        Message::Pong { nonce } => s.on_pong(nonce),
        Message::Hello { .. } | Message::PairingAccepted | Message::PairingRejected => {}
        Message::Bye => return Some("fermée par le pair".into()),
        Message::Unpaired => {
            transfers::abort_peer(inner, &peer);
            let _ = inner.store.remove_device(&peer);
            inner.emit(Event::DeviceRemoved { peer_id: peer });
            return Some("association révoquée par le pair".into());
        }
        Message::Status(status) => inner.emit(Event::Status {
            peer_id: peer,
            status,
        }),
        Message::CommandResult { id, ok, error } => inner.emit(Event::CommandResult {
            peer_id: peer,
            id,
            ok,
            error,
        }),
        Message::NotificationPosted(n) => {
            let st = inner.settings();
            if !st.notifications_enabled {
                return None;
            }
            let keep = st.store_notification_content && !(n.sensitive && st.hide_sensitive_content);
            let _ = inner.store.insert_notification(&peer, &n, keep);
            let _ = inner
                .store
                .prune_notifications(st.notification_history_limit);
            let mut n = n;
            if n.sensitive && st.hide_sensitive_content {
                n.title = Some("Contenu masqué".into());
                n.text = None;
            }
            inner.emit(Event::Notification {
                peer_id: peer,
                notification: n,
            });
        }
        Message::NotificationRemoved { key } => {
            let _ = inner.store.mark_notification_removed(&peer, &key);
            inner.emit(Event::NotificationRemoved { peer_id: peer, key });
        }
        Message::NotificationApps { apps } => {
            let _ = inner.store.set_notification_apps(&peer, &apps);
            inner.emit(Event::NotificationApps {
                peer_id: peer,
                apps,
            });
        }
        Message::MediaSessions { sessions } => inner.emit(Event::MediaSessions {
            peer_id: peer,
            sessions,
        }),
        Message::Share { kind, content } => {
            if content.len() <= 1 << 20 {
                inner.emit(Event::Share {
                    peer_id: peer,
                    kind,
                    content,
                });
            }
        }
        // Demandes destinées à la plateforme (le téléphone exécute ; Kotlin répond).
        m @ (Message::Command { .. }
        | Message::NotificationAction { .. }
        | Message::NotificationDismiss { .. }
        | Message::NotificationOpen { .. }
        | Message::NotificationFilter { .. }
        | Message::MediaCommand { .. }) => inner.emit(Event::Request {
            peer_id: peer,
            message: m,
        }),
        // Transferts
        Message::TransferOffer { id, files } => transfers::on_offer(inner, &peer, id, files),
        Message::TransferAccept { id, offsets } => transfers::on_accept(inner, &peer, id, offsets),
        Message::TransferReject { id, .. } => transfers::on_reject(inner, id),
        Message::TransferFileEnd { .. } => {}
        Message::Capabilities { capabilities } => {
            let caps: Vec<_> = capabilities
                .into_iter()
                .filter(|c| *c != nc_protocol::Capability::Unknown)
                .collect();
            if inner.store.set_capabilities(&peer, &caps).is_ok() {
                if let Ok(Some(device)) = inner.store.device(&peer) {
                    inner.emit(Event::DeviceUpdated { device });
                }
            }
        }
        Message::Clipboard { content } => {
            if content.len() <= 1 << 20 {
                inner.emit(Event::Clipboard {
                    peer_id: peer,
                    content,
                });
            }
        }
        // Message d'une version plus récente : ignoré.
        Message::Unknown => tracing::debug!("message inconnu ignoré"),
        // Flux temps réel et contrôle : traités par la plateforme.
        m @ (Message::StreamRequest { .. }
        | Message::StreamStart { .. }
        | Message::StreamStop { .. }
        | Message::StreamKeyframe { .. }
        | Message::Input(_)
        | Message::DisplayInput(_)
        | Message::DisplayPause { .. }
        | Message::DiagRequest { .. }
        | Message::PresentKey { .. }
        | Message::DisplayPowerSave { .. }
        | Message::DiagReport { .. }
        | Message::GalleryList { .. }
        | Message::GalleryPage { .. }
        | Message::GalleryGet { .. }
        | Message::GalleryData { .. }
        | Message::GalleryFetch { .. }
        | Message::GalleryStatus { .. }
        | Message::DisplayPointer { .. }) => inner.emit(Event::Request {
            peer_id: peer,
            message: m,
        }),
        Message::TransferFileVerified { id, file_index, ok } => {
            transfers::on_verified(inner, id, file_index, ok)
        }
        Message::TransferPause { id } => transfers::on_remote_pause(inner, id),
        Message::TransferResume { id, offsets } => {
            transfers::on_remote_resume(inner, &peer, id, offsets)
        }
        Message::TransferCancel { id } => transfers::on_remote_cancel(inner, id),
    }
    None
}
