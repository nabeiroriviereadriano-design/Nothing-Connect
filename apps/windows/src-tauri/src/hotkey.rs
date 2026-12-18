//! Raccourci clavier global (Ctrl+Alt+P par défaut) : envoie au téléphone ce qui est copié,
//! même fenêtre fermée. Fichiers copiés dans l'Explorateur → envoi des fichiers ; texte ou
//! lien → partage (le téléphone le copie) ; image (capture Win+Maj+S…) → envoi en PNG.

use crate::{i18n, AppState};
use nc_core::protocol::{Message, ShareKind};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Raccourcis proposés dans les Paramètres (le premier est celui par défaut).
pub const PRESETS: [&str; 3] = ["Ctrl+Alt+P", "Ctrl+Alt+N", "Ctrl+Alt+Space"];

/// (Re)déclare le raccourci ; chaîne vide = désactivé.
pub fn apply(app: &AppHandle, accel: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    register_panic(app);
    if accel.is_empty() {
        return Ok(());
    }
    let sc = accel.parse::<Shortcut>().map_err(|e| {
        i18n::tf(
            "Raccourci invalide ({erreur})",
            &[("erreur", &e.to_string())],
        )
    })?;
    gs.on_shortcut(sc, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            let app = app.clone();
            std::thread::spawn(move || send_clipboard(&app));
        }
    })
    .map_err(|e| {
        tracing::warn!("raccourci {accel} : {e}");
        i18n::tf(
            "{raccourci} est déjà utilisé par une autre application : choisissez-en un autre.",
            &[("raccourci", accel)],
        )
    })
}

/// Bouton panique de la page Photos (Ctrl+Alt+H), actif même fenêtre au second plan.
fn register_panic(app: &AppHandle) {
    let Ok(sc) = crate::gallery::PANIC_SHORTCUT.parse::<Shortcut>() else {
        return;
    };
    if let Err(e) = app.global_shortcut().on_shortcut(sc, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            crate::gallery::panic(app);
        }
    }) {
        tracing::warn!("raccourci panique {} : {e}", crate::gallery::PANIC_SHORTCUT);
    }
}

/// Ce que contient le presse-papiers, dans l'ordre de priorité.
enum Copied {
    Files(Vec<PathBuf>),
    Text(String),
    Image(arboard::ImageData<'static>),
    Nothing,
}

fn read_clipboard() -> Copied {
    let Ok(mut cb) = arboard::Clipboard::new() else {
        return Copied::Nothing;
    };
    if let Ok(files) = cb.get().file_list() {
        let files: Vec<PathBuf> = files.into_iter().filter(|p| p.exists()).collect();
        if !files.is_empty() {
            return Copied::Files(files);
        }
    }
    if let Ok(t) = cb.get_text() {
        if !t.trim().is_empty() {
            return Copied::Text(t);
        }
    }
    match cb.get_image() {
        Ok(img) => Copied::Image(img.to_owned_img()),
        Err(_) => Copied::Nothing,
    }
}

fn send_clipboard(app: &AppHandle) {
    let state = app.state::<AppState>();
    let peer = {
        let node = state.node.lock().unwrap();
        node.connected_peers().into_iter().next().map(|l| l.peer_id)
    };
    let Some(peer) = peer else {
        toast(app, &i18n::t("Aucun téléphone connecté"), None);
        return;
    };
    let name = state
        .node
        .lock()
        .unwrap()
        .devices()
        .ok()
        .and_then(|d| d.into_iter().find(|d| d.id == peer))
        .map(|d| d.display_name().to_owned())
        .unwrap_or_else(|| i18n::t("le téléphone"));

    let result = match read_clipboard() {
        Copied::Files(files) => {
            let n = files.len();
            state
                .node
                .lock()
                .unwrap()
                .send_paths(&peer, files)
                .map(|_| {
                    i18n::tf(
                        "{n} élément(s) envoyé(s) à {nom}",
                        &[("n", &n.to_string()), ("nom", &name)],
                    )
                })
                .map_err(|e| e.to_string())
        }
        Copied::Text(t) => share_text(&state.node.lock().unwrap(), &peer, &t).map(|link| {
            if link {
                i18n::tf("Lien envoyé à {nom}", &[("nom", &name)])
            } else {
                i18n::tf("Texte envoyé à {nom}", &[("nom", &name)])
            }
        }),
        Copied::Image(img) => save_png(&img).and_then(|p| {
            state
                .node
                .lock()
                .unwrap()
                .send_paths(&peer, vec![p])
                .map(|_| i18n::tf("Image envoyée à {nom}", &[("nom", &name)]))
                .map_err(|e| e.to_string())
        }),
        Copied::Nothing => Err(i18n::t(
            "Le presse-papiers est vide : copiez d'abord un texte, un fichier ou une image.",
        )),
    };
    match result {
        Ok(msg) => toast(app, &msg, None),
        Err(e) => toast(app, &i18n::t("Envoi impossible"), Some(&e)),
    }
}

/// Partage un texte avec un téléphone (`true` si c'est un lien).
pub fn share_text(node: &nc_core::Node, peer: &str, content: &str) -> Result<bool, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err(i18n::t("Texte vide"));
    }
    let is_link = !trimmed.contains(char::is_whitespace)
        && (trimmed.starts_with("http://") || trimmed.starts_with("https://"));
    node.send(
        peer,
        Message::Share {
            kind: if is_link {
                ShareKind::Link
            } else {
                ShareKind::Text
            },
            content: trimmed.into(),
        },
    )
    .map(|_| is_link)
    .map_err(|e| e.to_string())
}

/// Image copiée → PNG dans le dossier temporaire (nettoyé des envois de plus d'un jour).
fn save_png(img: &arboard::ImageData) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("NOTHING CONNECT");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(86_400));
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("image-copiee-{stamp}.png"));
    let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(f),
        img.width as u32,
        img.height as u32,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&img.bytes))
        .map_err(|e| e.to_string())?;
    Ok(path)
}

fn toast(app: &AppHandle, title: &str, body: Option<&str>) {
    use tauri_plugin_notification::NotificationExt;
    let mut b = app.notification().builder().title(title);
    if let Some(body) = body {
        b = b.body(body);
    }
    let _ = b.show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_parse() {
        for p in PRESETS {
            p.parse::<Shortcut>()
                .unwrap_or_else(|e| panic!("{p} : {e}"));
        }
    }
}
