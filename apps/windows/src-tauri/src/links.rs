//! Liens et textes partagés depuis le téléphone (menu Partager d'Android) : ouverture dans le
//! navigateur ou copie, et historique des derniers reçus (fichier `shares.json`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_ITEMS: usize = 30;

static FILE: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Received {
    /// Horodatage (ms depuis 1970).
    pub at: i64,
    pub peer_id: String,
    /// Lien http(s) extrait du partage, s'il y en a un.
    pub url: Option<String>,
    /// Contenu partagé tel quel (titre + lien, texte…).
    pub content: String,
}

pub fn init(data_dir: &std::path::Path) {
    let _ = FILE.set(data_dir.join("shares.json"));
}

/// Premier lien http(s) du texte (« Titre de la vidéo https://youtu.be/… »). Seuls ces deux
/// schémas sont acceptés : un partage ne doit jamais ouvrir un fichier ou un programme.
pub fn extract_url(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|w| {
        let w = w.trim_start_matches(['(', '<', '"', '\'', '«']);
        let lower = w.to_ascii_lowercase();
        let start = lower.find("https://").or_else(|| lower.find("http://"))?;
        let url = w[start..].trim_end_matches([')', '>', '"', '\'', '»', ',', ';', '.', '!', '?']);
        let rest = url.split_once("://")?.1;
        (!rest.is_empty() && !rest.starts_with('/') && url.len() <= 8192).then(|| url.to_owned())
    })
}

pub fn list() -> Vec<Received> {
    let _g = LOCK.lock().unwrap();
    load()
}

pub fn record(item: Received) {
    let _g = LOCK.lock().unwrap();
    let mut items = load();
    items.insert(0, item);
    items.truncate(MAX_ITEMS);
    save(&items);
}

pub fn clear() {
    let _g = LOCK.lock().unwrap();
    save(&[]);
}

fn load() -> Vec<Received> {
    FILE.get()
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(items: &[Received]) {
    let Some(f) = FILE.get() else { return };
    if let Ok(b) = serde_json::to_vec(items) {
        let tmp = f.with_extension("json.tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(&tmp, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_links() {
        assert_eq!(
            extract_url("https://youtu.be/abc?si=x").as_deref(),
            Some("https://youtu.be/abc?si=x")
        );
        assert_eq!(
            extract_url("Regarde ça : Super vidéo\nhttps://www.youtube.com/watch?v=1&t=30s")
                .as_deref(),
            Some("https://www.youtube.com/watch?v=1&t=30s")
        );
        assert_eq!(
            extract_url("(voir HTTPS://exemple.fr/a).").as_deref(),
            Some("HTTPS://exemple.fr/a")
        );
        assert_eq!(extract_url("juste du texte"), None);
        assert_eq!(extract_url("file:///C:/Windows/x.exe"), None);
        assert_eq!(extract_url("javascript:alert(1)"), None);
        assert_eq!(extract_url("https://"), None);
        assert_eq!(extract_url("https:///etc"), None);
    }
}
