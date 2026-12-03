//! Diagnostic exportable : un .zip avec l'état du PC, des liaisons (latence mesurée), de
//! l'écran étendu, de l'USB et du pare-feu, les journaux du PC et le rapport de chaque
//! téléphone connecté. Aucune clé ni secret : seuls les identifiants publics des appareils.

use crate::AppState;
use nc_core::protocol::{Capability, Message};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Rapports en cours de réception : id → (morceaux, terminé).
type Pending = HashMap<u32, (Vec<String>, bool)>;
static REPORTS: Mutex<Option<Pending>> = Mutex::new(None);
static ARRIVED: Condvar = Condvar::new();
/// Taille maximale d'un rapport de téléphone.
const MAX_REPORT: usize = 4 << 20;
/// Taille maximale conservée par fichier journal (la fin, la plus récente).
const MAX_LOG: u64 = 2 << 20;

/// Morceau de rapport reçu d'un téléphone (`diag_report`).
pub fn on_report(id: u32, last: bool, text: &str) {
    let mut g = REPORTS.lock().unwrap();
    if let Some((parts, done)) = g.as_mut().and_then(|m| m.get_mut(&id)) {
        if parts.iter().map(String::len).sum::<usize>() + text.len() <= MAX_REPORT {
            parts.push(text.to_owned());
        }
        *done |= last;
        ARRIVED.notify_all();
    }
}

fn wait_report(id: u32, until: Instant) -> Option<String> {
    let mut g = REPORTS.lock().unwrap();
    loop {
        if let Some((parts, true)) = g.as_ref().and_then(|m| m.get(&id)) {
            let text = parts.concat();
            g.as_mut().unwrap().remove(&id);
            return Some(text);
        }
        let left = until.checked_duration_since(Instant::now())?;
        g = ARRIVED.wait_timeout(g, left).unwrap().0;
    }
}

/// Crée le fichier de diagnostic dans Téléchargements et renvoie son chemin.
pub fn export(app: &AppHandle) -> Result<PathBuf, String> {
    let state = app.state::<AppState>();
    let (devices, links, settings) = {
        let node = state.node.lock().unwrap();
        (
            node.devices().map_err(|e| e.to_string())?,
            node.connected_peers(),
            node.settings(),
        )
    };

    // Demande un rapport à chaque téléphone connecté qui sait en produire.
    let mut asked = Vec::new();
    for l in &links {
        let can = devices
            .iter()
            .any(|d| d.id == l.peer_id && d.capabilities.contains(&Capability::Diagnostic));
        if !can {
            continue;
        }
        let id = rand_id();
        REPORTS
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(id, (Vec::new(), false));
        let sent = state
            .node
            .lock()
            .unwrap()
            .send(&l.peer_id, Message::DiagRequest { id })
            .is_ok();
        if sent {
            asked.push((l.peer_id.clone(), id));
        }
    }

    // Latence : 10 allers-retours par liaison (pendant que les téléphones préparent leur rapport).
    let mut rtts: HashMap<String, Vec<Duration>> = HashMap::new();
    for i in 0..10u64 {
        for l in &links {
            let nonce = (1u64 << 62) + i;
            let before = state.node.lock().unwrap().last_rtt(&l.peer_id);
            if !state.node.lock().unwrap().ping(&l.peer_id, nonce) {
                continue;
            }
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(1500) {
                std::thread::sleep(Duration::from_millis(3));
                let now = state.node.lock().unwrap().last_rtt(&l.peer_id);
                if let Some(r) = now.filter(|r| Some(*r) != before) {
                    rtts.entry(l.peer_id.clone()).or_default().push(r);
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }

    let until = Instant::now() + Duration::from_secs(12);
    let mut phones = Vec::new();
    for (peer, id) in asked {
        let text = wait_report(id, until).unwrap_or_else(|| {
            REPORTS.lock().unwrap().as_mut().and_then(|m| m.remove(&id));
            "(pas de réponse du téléphone dans les 12 s)\n".into()
        });
        phones.push((peer, text));
    }

    // Résumé lisible.
    let mut r = String::new();
    let name = |id: &str| {
        devices
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.display_name().to_owned())
            .unwrap_or_else(|| id.to_owned())
    };
    r += &format!(
        "NOTHING CONNECT {} — diagnostic du {}\n\n",
        env!("CARGO_PKG_VERSION"),
        now_text()
    );
    r += &format!("Système :\n{}\n", system_info());
    r += &format!("\nAppareils associés : {}\n", devices.len());
    for d in &devices {
        r += &format!(
            "- {} ({:?}, {} {}, appli {}) — vu {}\n",
            d.display_name(),
            d.platform,
            d.manufacturer.as_deref().unwrap_or(""),
            d.model.as_deref().unwrap_or(""),
            d.app_version.as_deref().unwrap_or("?"),
            d.last_seen.map(ms_text).unwrap_or_else(|| "jamais".into()),
        );
    }
    r += "\nConnexions :\n";
    if links.is_empty() {
        r += "- aucune\n";
    }
    for l in &links {
        let v = rtts.get(&l.peer_id).cloned().unwrap_or_default();
        r += &format!(
            "- {} par {} ({}) — latence {}\n",
            name(&l.peer_id),
            if l.link == "usb" {
                "câble USB"
            } else {
                "Wi-Fi"
            },
            l.addr,
            rtt_text(&v),
        );
    }
    let display = state.media.display.status(app);
    r += &format!(
        "\nÉcran étendu : pilote {} ({}), {}\n",
        if display.installed || display.vdd_installed {
            "installé"
        } else {
            "absent"
        },
        display.backend.as_deref().unwrap_or("aucun"),
        if display.active_peer.is_some() {
            format!(
                "actif {}×{} à {} Hz, {} im/s, {} kbit/s, {}{}",
                display.width,
                display.height,
                display.refresh_hz,
                display.fps,
                display.kbps,
                display
                    .encoder
                    .as_deref()
                    .or(display.codec.as_deref())
                    .unwrap_or("?"),
                if display.paused { " (en pause)" } else { "" }
            )
        } else {
            "inactif".into()
        }
    );
    let usb = crate::adb::STATUS.lock().unwrap().clone();
    r += &format!(
        "USB : liaison {}, outils {}, téléphones vus par adb : {}\n",
        if settings.usb_adb {
            "activée"
        } else {
            "désactivée"
        },
        match usb.as_ref().and_then(|u| u.adb.clone()) {
            Some(p) => format!("présents ({p})"),
            None => "absents".into(),
        },
        usb.as_ref()
            .map(|u| {
                if u.devices.is_empty() {
                    "aucun".into()
                } else {
                    u.devices
                        .iter()
                        .map(|(s, st)| format!("{}… {st}", s.chars().take(4).collect::<String>()))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            })
            .unwrap_or_else(|| "?".into())
    );
    let fw = crate::firewall::status();
    r += &format!(
        "Pare-feu : {}\n",
        serde_json::to_string(&fw).unwrap_or_default()
    );
    r += &format!(
        "\nRéglages : {}\n",
        serde_json::to_string(&settings).unwrap_or_default()
    );

    // Archive.
    let dir = dirs::download_dir()
        .unwrap_or_else(|| state.data_dir.clone())
        .join("NOTHING CONNECT");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("diagnostic-{}.zip", file_stamp()));
    let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> Result<(), String> {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(data).map_err(|e| e.to_string())
    };
    add("rapport.txt", r.as_bytes())?;
    add(
        "appareils.json",
        serde_json::to_string_pretty(&devices)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    add(
        "ecran-etendu.json",
        serde_json::to_string_pretty(&display)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    for (peer, text) in &phones {
        add(
            &format!("telephone-{}.txt", safe_name(&name(peer))),
            text.as_bytes(),
        )?;
    }
    for (n, data) in recent_logs(&state.data_dir.join("logs"), 4) {
        add(&format!("journaux-pc/{n}"), &data)?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(path)
}

fn rtt_text(v: &[Duration]) -> String {
    if v.is_empty() {
        return "non mesurée".into();
    }
    let mut ms: Vec<f64> = v.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    ms.sort_by(|a, b| a.total_cmp(b));
    format!(
        "médiane {:.1} ms (min {:.1}, max {:.1}, {} mesures)",
        ms[ms.len() / 2],
        ms[0],
        ms[ms.len() - 1],
        ms.len()
    )
}

/// Les `n` journaux les plus récents, limités à leurs 2 derniers Mo.
fn recent_logs(dir: &Path, n: usize) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().ok(), e.path(), m.len()))
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files
        .into_iter()
        .take(n)
        .filter_map(|(_, p, len)| {
            use std::io::{Read, Seek, SeekFrom};
            let mut f = std::fs::File::open(&p).ok()?;
            f.seek(SeekFrom::Start(len.saturating_sub(MAX_LOG))).ok()?;
            let mut data = Vec::new();
            f.read_to_end(&mut data).ok()?;
            Some((p.file_name()?.to_string_lossy().into_owned(), data))
        })
        .collect()
}

fn safe_name(s: &str) -> String {
    let n: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    if n.is_empty() {
        "telephone".into()
    } else {
        n
    }
}

fn rand_id() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    (h.finish() as u32) | 1
}

#[cfg(windows)]
fn system_info() -> String {
    let script = r#"$ErrorActionPreference='SilentlyContinue'
$o = Get-CimInstance Win32_OperatingSystem
"Windows : $($o.Caption) $($o.Version) ($($o.OSArchitecture))"
$c = Get-CimInstance Win32_Processor | Select-Object -First 1
"Processeur : $($c.Name)"
"Mémoire : $([math]::Round($o.TotalVisibleMemorySize / 1MB, 1)) Go"
Get-CimInstance Win32_VideoController | ForEach-Object { "Carte graphique : $($_.Name) (pilote $($_.DriverVersion))" }
Get-NetConnectionProfile | ForEach-Object { "Réseau : $($_.InterfaceAlias), profil $($_.NetworkCategory)" }"#;
    match crate::firewall::powershell(script) {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_owned(),
        Err(e) => format!("indisponible ({e})"),
    }
}

#[cfg(not(windows))]
fn system_info() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Date civile UTC (sans dépendance) : (année, mois, jour, heure, minute, seconde).
fn civil(ms: i64) -> (i64, u32, u32, u32, u32, u32) {
    let secs = ms.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Algorithme de Howard Hinnant (days_from_civil inversé).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        m,
        d,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    )
}

fn ms_text(ms: i64) -> String {
    let (y, mo, d, h, mi, s) = civil(ms);
    format!("{d:02}/{mo:02}/{y} {h:02}:{mi:02}:{s:02} UTC")
}

fn now_text() -> String {
    ms_text(unix_ms())
}

fn file_stamp() -> String {
    let (y, mo, d, h, mi, s) = civil(unix_ms());
    format!("{y}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0, 0));
        // 2026-12-03 00:11:05 UTC
        assert_eq!(civil(1_796_256_665_000), (2026, 12, 3, 0, 11, 5));
        assert_eq!(civil(1_709_164_800_000), (2024, 2, 29, 0, 0, 0));
    }

    #[test]
    fn report_chunks_are_joined() {
        let id = 77;
        REPORTS
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(id, (Vec::new(), false));
        on_report(id, false, "a");
        on_report(id, true, "b");
        on_report(999, true, "ignoré");
        assert_eq!(
            wait_report(id, Instant::now() + Duration::from_secs(1)).as_deref(),
            Some("ab")
        );
        assert!(wait_report(1234, Instant::now() + Duration::from_millis(10)).is_none());
    }

    #[test]
    fn rtt_summary() {
        let v = [3, 1, 2].map(Duration::from_millis);
        assert!(rtt_text(&v).starts_with("médiane 2.0 ms (min 1.0, max 3.0"));
        assert_eq!(rtt_text(&[]), "non mesurée");
    }
}
