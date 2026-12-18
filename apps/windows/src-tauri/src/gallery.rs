//! Photos du téléphone sur le PC : page protégée par un mot de passe, avec bouton panique.
//!
//! - Le mot de passe n'est jamais stocké : seul son empreinte Argon2id l'est
//!   (`photos-lock.json` dans le dossier de données).
//! - Le téléphone ne montre sa galerie qu'à une clé qu'il a acceptée. Cette clé est chiffrée
//!   avec le mot de passe : sans lui, rien sur le disque du PC ne permet de voir les photos.
//!   Mot de passe oublié → tout est effacé, nouvelle clé, nouvel accord sur le téléphone.
//! - Après 5 essais faux, attente croissante (30 s, 1 min… 15 min), conservée au redémarrage.
//! - Verrouillage automatique après quelques minutes sans activité, et quand la fenêtre est
//!   fermée dans la zone de notification.
//! - Panique (bouton rouge ou Ctrl+Alt+H, même fenêtre au second plan) : verrouille, efface
//!   les images reçues de la mémoire, vide l'écran et cache la fenêtre.
//! - Aucune image n'est écrite sur le disque, sauf les originaux téléchargés à la demande.

use crate::i18n;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use nc_core::protocol::Message;
use nc_core::TransferFileView;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// Raccourci global du bouton panique.
pub const PANIC_SHORTCUT: &str = "Ctrl+Alt+H";
const FILE: &str = "photos-lock.json";
const MIN_LEN: usize = 4;
/// Essais faux tolérés avant d'imposer une attente.
const FREE_TRIES: u32 = 5;
/// Délais de verrouillage automatique proposés (minutes).
pub const AUTO_LOCK_CHOICES: [u32; 4] = [1, 5, 15, 30];
/// Taille maximale d'une image rassemblée (base64) : un aperçu plein écran fait ~0,5 Mo.
const MAX_IMAGE_B64: usize = 12 << 20;
/// Un téléchargement demandé est accepté sans question pendant ce délai.
const FETCH_WINDOW: Duration = Duration::from_secs(300);

#[derive(Serialize, Deserialize)]
struct Stored {
    /// Empreinte Argon2id (format PHC) du mot de passe.
    #[serde(default)]
    hash: Option<String>,
    /// Clé d'accès chiffrée : clé ⊕ Argon2id(mot de passe, `key_salt`), en hexadécimal.
    #[serde(default)]
    key_enc: Option<String>,
    #[serde(default)]
    key_salt: Option<String>,
    #[serde(default = "default_auto_lock")]
    auto_lock_min: u32,
    #[serde(default)]
    failures: u32,
    /// Fin de l'attente imposée (secondes depuis 1970).
    #[serde(default)]
    wait_until: u64,
}

fn default_auto_lock() -> u32 {
    5
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            hash: None,
            key_enc: None,
            key_salt: None,
            auto_lock_min: default_auto_lock(),
            failures: 0,
            wait_until: 0,
        }
    }
}

struct Fetch {
    peer: String,
    names: Vec<String>,
    at: Instant,
}

struct Gallery {
    path: Option<PathBuf>,
    stored: Stored,
    /// Clé d'accès en clair, présente seulement quand la page est déverrouillée.
    key: Option<[u8; 32]>,
    last: Instant,
    /// Morceaux d'images en cours de réception : (requête, média) → base64.
    parts: HashMap<(u32, String), String>,
    fetches: Vec<Fetch>,
    next_id: u32,
}

static G: LazyLock<Mutex<Gallery>> = LazyLock::new(|| {
    Mutex::new(Gallery {
        path: None,
        stored: Stored::default(),
        key: None,
        last: Instant::now(),
        parts: HashMap::new(),
        fetches: Vec::new(),
        next_id: 1,
    })
});

fn g() -> MutexGuard<'static, Gallery> {
    G.lock().unwrap_or_else(|p| p.into_inner())
}

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Gallery {
    fn unlocked(&self) -> bool {
        self.key.is_some()
    }

    /// Verrouille : oublie la clé et tout ce qui a été reçu.
    fn clear(&mut self) {
        if let Some(k) = self.key.as_mut() {
            k.fill(0);
        }
        self.key = None;
        self.parts.clear();
        self.fetches.clear();
    }

    /// Verrouillage automatique ; `true` si la page vient d'être verrouillée.
    fn expire(&mut self) -> bool {
        let limit = Duration::from_secs(u64::from(self.stored.auto_lock_min.max(1)) * 60);
        if self.unlocked() && self.last.elapsed() >= limit {
            self.clear();
            return true;
        }
        false
    }

    fn wait_s(&self) -> u64 {
        self.stored.wait_until.saturating_sub(now_s())
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let tmp = path.with_extension("tmp");
        let json = serde_json::to_vec_pretty(&self.stored).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json)
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| {
                i18n::tf(
                    "Enregistrement impossible : {erreur}",
                    &[("erreur", &e.to_string())],
                )
            })
    }
}

fn hash_password(pw: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

fn verify_password(hash: &str, pw: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

/// Masque de 32 octets tiré du mot de passe, pour chiffrer la clé d'accès.
fn mask(pw: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let mut out = [0u8; 32];
    Argon2::default()
        .hash_password_into(pw.as_bytes(), salt, &mut out)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn xor(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let mut o = [0u8; 32];
    for i in 0..32 {
        o[i] = a[i] ^ b[i];
    }
    o
}

/// Chiffre `key` avec le mot de passe (nouveau sel) dans `stored`.
fn seal(stored: &mut Stored, pw: &str, key: &[u8; 32]) -> Result<(), String> {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let m = mask(pw, &salt)?;
    stored.key_salt = Some(hex::encode(salt));
    stored.key_enc = Some(hex::encode(xor(key, &m)));
    Ok(())
}

fn open(stored: &Stored, pw: &str) -> Option<[u8; 32]> {
    let salt = hex::decode(stored.key_salt.as_ref()?).ok()?;
    let enc: [u8; 32] = hex::decode(stored.key_enc.as_ref()?)
        .ok()?
        .try_into()
        .ok()?;
    Some(xor(&enc, &mask(pw, &salt).ok()?))
}

/// Charge l'état enregistré (au démarrage).
pub fn init(data_dir: &Path) {
    let path = data_dir.join(FILE);
    let stored = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut g = g();
    g.path = Some(path);
    g.stored = stored;
}

#[derive(Serialize)]
pub struct LockState {
    has_password: bool,
    unlocked: bool,
    /// Secondes d'attente avant un nouvel essai (après trop d'erreurs).
    wait_s: u64,
    auto_lock_min: u32,
    auto_lock_choices: [u32; 4],
    panic_shortcut: &'static str,
}

pub fn state() -> LockState {
    let mut g = g();
    g.expire();
    LockState {
        has_password: g.stored.hash.is_some(),
        unlocked: g.unlocked(),
        wait_s: g.wait_s(),
        auto_lock_min: g.stored.auto_lock_min,
        auto_lock_choices: AUTO_LOCK_CHOICES,
        panic_shortcut: PANIC_SHORTCUT,
    }
}

/// Crée le mot de passe (première fois) ou le change (page déverrouillée, ancien mot de passe
/// exigé). La clé d'accès est conservée lors d'un changement : le téléphone n'a rien à refaire.
pub fn set_password(old: Option<&str>, new: &str) -> Result<(), String> {
    if new.chars().count() < MIN_LEN {
        return Err(i18n::t("Le mot de passe doit faire au moins 4 caractères."));
    }
    let mut g = g();
    let key = match g.stored.hash.clone() {
        Some(h) => {
            if !g.unlocked() {
                return Err(i18n::t("Déverrouillez d'abord la page Photos."));
            }
            if !verify_password(&h, old.unwrap_or_default()) {
                return Err(i18n::t("Mot de passe actuel incorrect."));
            }
            g.key
                .ok_or_else(|| i18n::t("Déverrouillez d'abord la page Photos."))?
        }
        None => {
            let mut k = [0u8; 32];
            OsRng.fill_bytes(&mut k);
            k
        }
    };
    let mut stored = Stored {
        hash: Some(hash_password(new)?),
        auto_lock_min: g.stored.auto_lock_min,
        ..Stored::default()
    };
    seal(&mut stored, new, &key)?;
    g.stored = stored;
    g.save()?;
    g.key = Some(key);
    g.last = Instant::now();
    Ok(())
}

pub fn unlock(pw: &str) -> Result<(), String> {
    let mut g = g();
    let Some(h) = g.stored.hash.clone() else {
        return Err(i18n::t("Créez d'abord un mot de passe."));
    };
    let wait = g.wait_s();
    if wait > 0 {
        return Err(i18n::tf(
            "Trop d'essais : réessayez dans {n} s.",
            &[("n", &wait.to_string())],
        ));
    }
    if verify_password(&h, pw) {
        let key = open(&g.stored, pw)
            .ok_or_else(|| i18n::t("Clé d'accès illisible : réinitialisez le mot de passe."))?;
        g.key = Some(key);
        g.last = Instant::now();
        if g.stored.failures > 0 || g.stored.wait_until > 0 {
            g.stored.failures = 0;
            g.stored.wait_until = 0;
            let _ = g.save();
        }
        return Ok(());
    }
    g.stored.failures += 1;
    if g.stored.failures >= FREE_TRIES {
        let k = (g.stored.failures - FREE_TRIES).min(5);
        g.stored.wait_until = now_s() + (30u64 << k).min(900);
    }
    let _ = g.save();
    Err(i18n::t("Mot de passe incorrect."))
}

pub fn lock() {
    g().clear();
}

pub fn set_auto_lock(minutes: u32) -> Result<(), String> {
    if !AUTO_LOCK_CHOICES.contains(&minutes) {
        return Err(i18n::t("Délai non proposé."));
    }
    let mut g = g();
    g.stored.auto_lock_min = minutes;
    g.save()
}

/// Mot de passe oublié : efface le mot de passe et la clé. Le téléphone ne reconnaîtra pas la
/// nouvelle clé et redemandera son accord.
pub fn reset() -> Result<(), String> {
    let mut g = g();
    g.clear();
    let auto = g.stored.auto_lock_min;
    g.stored = Stored {
        auto_lock_min: auto,
        ..Stored::default()
    };
    g.save()
}

/// Vérifie que la page est déverrouillée, compte l'activité et renvoie la clé à envoyer.
pub fn require() -> Result<(u32, String), String> {
    let mut g = g();
    g.expire();
    let key = g
        .key
        .map(hex::encode)
        .ok_or_else(|| i18n::t("La page Photos est verrouillée."))?;
    g.last = Instant::now();
    let id = g.next_id;
    g.next_id = g.next_id.wrapping_add(1).max(1);
    Ok((id, key))
}

/// Panique : verrouille, efface, vide l'écran et cache la fenêtre.
pub fn panic(app: &AppHandle) {
    lock();
    let _ = app.emit("nc-gallery-panic", ());
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Verrouille quand la fenêtre est fermée dans la zone de notification.
pub fn lock_on_hide(app: &AppHandle) {
    let was = g().unlocked();
    lock();
    if was {
        let _ = app.emit("nc-gallery-locked", ());
    }
}

/// Vérifie le verrouillage automatique toutes les 10 s.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        if g().expire() {
            let _ = app.emit("nc-gallery-locked", ());
        }
    });
}

/// Note les originaux demandés : leur envoi par le téléphone sera accepté sans question.
pub fn expect_fetch(peer: &str, names: Vec<String>) {
    let mut g = g();
    g.fetches.retain(|f| f.at.elapsed() < FETCH_WINDOW);
    g.fetches.push(Fetch {
        peer: peer.to_string(),
        names,
        at: Instant::now(),
    });
}

/// `true` si cette offre de fichiers correspond à des originaux demandés depuis la page Photos.
pub fn claim(peer: &str, files: &[TransferFileView]) -> bool {
    let mut g = g();
    if !g.unlocked() || files.is_empty() {
        return false;
    }
    let pos = g.fetches.iter().position(|f| {
        f.peer == peer
            && f.at.elapsed() < FETCH_WINDOW
            && files.iter().all(|x| {
                let name = x.rel_path.rsplit('/').next().unwrap_or(&x.rel_path);
                f.names.iter().any(|n| n == name)
            })
    });
    match pos {
        Some(i) => {
            g.fetches.remove(i);
            true
        }
        None => false,
    }
}

fn is_base64(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=')
}

/// Ajoute un morceau d'image ; renvoie l'image complète (base64, vide si introuvable) au dernier.
fn assemble(id: u32, mid: &str, seq: u32, last: bool, data: &str) -> Option<Option<String>> {
    let mut g = g();
    if !g.unlocked() || !is_base64(data) {
        return None;
    }
    let key = (id, mid.to_string());
    let buf = g.parts.entry(key.clone()).or_default();
    if seq == 0 {
        buf.clear();
    }
    if buf.len() + data.len() > MAX_IMAGE_B64 {
        g.parts.remove(&key);
        return None;
    }
    buf.push_str(data);
    if !last {
        return None;
    }
    let b = g.parts.remove(&key).unwrap_or_default();
    Some((!b.is_empty()).then_some(b))
}

#[derive(Serialize, Clone)]
struct ImageEvent<'a> {
    id: u32,
    mid: &'a str,
    /// `data:image/jpeg;base64,…`, ou absent si le téléphone ne l'a pas trouvée.
    url: Option<String>,
}

/// Messages de galerie venant du téléphone ; `true` s'ils ont été traités ici.
pub fn on_message(app: &AppHandle, peer: &str, msg: &Message) -> bool {
    match msg {
        Message::GalleryPage {
            id,
            offset,
            total,
            items,
            albums,
        } => {
            if g().unlocked() {
                let _ = app.emit(
                    "nc-gallery-page",
                    serde_json::json!({
                        "peer_id": peer, "id": id, "offset": offset, "total": total,
                        "items": items, "albums": albums,
                    }),
                );
            }
        }
        Message::GalleryData {
            id,
            mid,
            seq,
            last,
            data,
        } => {
            if let Some(img) = assemble(*id, mid, *seq, *last, data) {
                let _ = app.emit(
                    "nc-gallery-image",
                    ImageEvent {
                        id: *id,
                        mid,
                        url: img.map(|b| format!("data:image/jpeg;base64,{b}")),
                    },
                );
            }
        }
        Message::GalleryStatus { state } => {
            let _ = app.emit(
                "nc-gallery-status",
                serde_json::json!({ "peer_id": peer, "state": state }),
            );
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // L'état est global : un seul test enchaîne les cas pour éviter les interférences.
    #[test]
    fn password_lock_key_and_images() {
        let dir = std::env::temp_dir().join(format!("nc-gallery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        init(&dir);
        assert!(!state().has_password);
        assert!(require().is_err(), "verrouillé sans mot de passe");
        assert!(set_password(None, "abc").is_err(), "trop court");

        set_password(None, "1234").unwrap();
        let (_, key) = require().unwrap();
        assert_eq!(key.len(), 64);
        assert!(!std::fs::read_to_string(dir.join(FILE))
            .unwrap()
            .contains("1234"));

        // Image en deux morceaux, refusée une fois verrouillé.
        assert_eq!(assemble(1, "i1", 0, false, "QUJD"), None);
        assert_eq!(
            assemble(1, "i1", 1, true, "REVG"),
            Some(Some("QUJDREVG".into()))
        );
        assert_eq!(assemble(1, "i2", 0, true, ""), Some(None));
        assert_eq!(assemble(1, "i3", 0, true, "<script>"), None);

        lock();
        assert!(require().is_err());
        assert_eq!(assemble(2, "i1", 0, true, "QUJD"), None);

        // Rechargement depuis le disque, mauvais puis bon mot de passe : même clé.
        init(&dir);
        assert!(unlock("0000").is_err());
        unlock("1234").unwrap();
        assert_eq!(require().unwrap().1, key);

        // Changement : ancien mot de passe exigé, clé conservée.
        assert!(set_password(Some("0000"), "abcd").is_err());
        set_password(Some("1234"), "abcd").unwrap();
        lock();
        unlock("abcd").unwrap();
        assert_eq!(require().unwrap().1, key);

        // Originaux demandés : acceptés seulement s'ils correspondent.
        expect_fetch("p1", vec!["IMG_1.jpg".into()]);
        let f = |n: &str| TransferFileView {
            rel_path: n.into(),
            size: 1,
        };
        assert!(!claim("p2", &[f("IMG_1.jpg")]));
        assert!(!claim("p1", &[f("autre.exe")]));
        assert!(claim("p1", &[f("IMG_1.jpg")]));
        assert!(!claim("p1", &[f("IMG_1.jpg")]), "une seule fois");

        // Trop d'essais : attente imposée, conservée au redémarrage.
        lock();
        for _ in 0..FREE_TRIES {
            let _ = unlock("faux");
        }
        assert!(state().wait_s > 0);
        init(&dir);
        assert!(unlock("abcd").is_err(), "attente en cours");

        // Mot de passe oublié : nouvelle clé.
        reset().unwrap();
        assert!(!state().has_password);
        set_password(None, "5678").unwrap();
        assert_ne!(require().unwrap().1, key);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
