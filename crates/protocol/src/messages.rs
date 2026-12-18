//! Messages de contrôle (JSON, étiquetés par `"t"`).
//!
//! Règle de compatibilité : on peut **ajouter** des champs optionnels (`#[serde(default)]`)
//! sans changer `PROTOCOL_VERSION`. Supprimer/renommer un champ ou changer un type exige
//! d'incrémenter la version.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Android,
}

/// Identité publique d'un appareil (échangée après le handshake).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub platform: Platform,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Version Android (ex. "14") ou Windows (ex. "10.0.22631").
    #[serde(default)]
    pub os_version: Option<String>,
    pub app_version: String,
    /// Fonctions réellement disponibles sur cet appareil (voir [`Capability`]).
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

/// Capacités annoncées. L'interface n'affiche une fonction que si le pair l'annonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    FileTransfer,
    ShareText,
    DeviceStatus,
    Notifications,
    NotificationActions,
    MediaControl,
    Ring,
    Vibrate,
    MediaVolume,
    DoNotDisturb,
    /// Synchronisation du presse-papiers (texte).
    Clipboard,
    /// Le téléphone peut diffuser son écran (MediaProjection).
    ScreenMirror,
    /// Le téléphone accepte le contrôle à distance (service d'accessibilité activé).
    MirrorControl,
    /// Le téléphone peut diffuser son audio (AudioPlaybackCapture).
    PhoneAudio,
    /// L'appareil peut lire un flux audio reçu.
    AudioPlayback,
    /// Le PC peut créer un écran étendu (pilote installé) / le téléphone peut l'afficher.
    ExtendedDisplay,
    /// Le PC accepte le toucher multipoint et les gestes/le clavier de l'écran étendu (`display_input`).
    DisplayTouch,
    /// Le PC suspend l'écran étendu quand le téléphone le quitte (`display_pause`).
    DisplayPause,
    /// Rapport de diagnostic sur demande (`diag_request` / `diag_report`).
    Diagnostic,
    /// Le PC reçoit les touches d'une télécommande de présentation (`present_key`).
    Presentation,
    /// Le téléphone montre sa galerie au PC (`gallery_*`), après accord sur le téléphone.
    Gallery,
    #[serde(other)]
    Unknown,
}

/// Flux temps réel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum StreamKind {
    /// Écran du téléphone vers le PC (H.264).
    Mirror = 1,
    /// Son du téléphone vers le PC (PCM).
    PhoneAudio = 2,
    /// Son du PC vers le téléphone (PCM).
    PcAudio = 3,
    /// Écran étendu Windows vers le téléphone.
    Display = 4,
}

impl StreamKind {
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            1 => Self::Mirror,
            2 => Self::PhoneAudio,
            3 => Self::PcAudio,
            4 => Self::Display,
            _ => return None,
        })
    }
}

/// Paramètres d'un flux. Champs absents = choix automatique de l'émetteur.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamParams {
    /// "h264", "jpeg", "pcm_s16le".
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Plus grand côté souhaité (mise à l'échelle par l'émetteur).
    pub max_size: Option<u32>,
    pub fps: Option<u32>,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// Pour le miroir : inclure aussi le son.
    pub with_audio: Option<bool>,
    /// Pour l'écran étendu : densité (dpi) et fréquence proposées par le téléphone.
    pub dpi: Option<u32>,
    pub refresh_hz: Option<u32>,
    /// Pour l'écran étendu : orientation demandée au téléphone.
    pub portrait: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhoneKey {
    Back,
    Home,
    Recents,
    Notifications,
}

/// Commande de contrôle à distance du téléphone (coordonnées normalisées 0..1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "i", rename_all = "snake_case")]
pub enum InputEvent {
    Tap {
        x: f32,
        y: f32,
    },
    LongPress {
        x: f32,
        y: f32,
    },
    Swipe {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        duration_ms: u32,
    },
    Key {
        key: PhoneKey,
    },
    Text {
        text: String,
    },
}

/// Touche d'une télécommande de présentation (comme un pointeur de présentation USB :
/// Page suivante / précédente, F5, Maj+F5, Échap, B), envoyée à la fenêtre active du PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentKey {
    /// Diapositive suivante (Page suivante).
    Next,
    /// Diapositive précédente (Page précédente).
    Prev,
    /// Lancer le diaporama depuis le début (F5).
    Start,
    /// Lancer le diaporama depuis la diapositive actuelle (Maj+F5).
    StartHere,
    /// Terminer le diaporama (Échap).
    End,
    /// Écran noir / retour (B).
    Black,
    /// Touche d'une version plus récente : ignorée.
    #[serde(other)]
    Unknown,
}

/// Une photo ou une vidéo de la galerie du téléphone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GalleryItem {
    /// Identifiant MediaStore préfixé (`i…` image, `v…` vidéo).
    pub mid: String,
    pub name: String,
    pub mime: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub size: u64,
    /// Date de prise de vue (ou d'ajout), en millisecondes depuis 1970.
    #[serde(default)]
    pub taken_ms: i64,
    #[serde(default)]
    pub video: bool,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

/// Album (dossier) de la galerie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GalleryAlbum {
    pub id: String,
    pub name: String,
    pub count: u32,
}

/// Accès à la galerie vu du téléphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GalleryState {
    /// Accès accordé à ce PC.
    Ready,
    /// Demande affichée sur le téléphone, en attente de réponse.
    Pending,
    /// Refusé sur le téléphone.
    Denied,
    /// Accordé, mais Android n'autorise pas (ou plus) la lecture des photos.
    NoPermission,
    #[serde(other)]
    Unknown,
}

/// Touche ou geste envoyé par le téléphone pendant l'écran étendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayKey {
    /// Geste « retour » d'Android : page précédente (navigateur, Explorateur).
    Back,
    /// Trois doigts vers le haut : vue des tâches.
    TaskView,
    /// Trois doigts vers le bas : bureau.
    ShowDesktop,
    /// Trois doigts vers la gauche / la droite : application précédente / suivante.
    PrevApp,
    NextApp,
    /// Quatre doigts vers la gauche / la droite : bureau virtuel précédent / suivant.
    PrevDesktop,
    NextDesktop,
    /// Affiche ou masque le clavier tactile de Windows.
    TouchKeyboard,
    Backspace,
    Delete,
    Enter,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
    #[serde(other)]
    Unknown,
}

/// Saisie depuis le téléphone vers le PC (écran étendu).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "a", rename_all = "snake_case")]
pub enum DisplayAction {
    Key { key: DisplayKey },
    Text { text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerAction {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DeviceStatus {
    pub battery_percent: Option<u8>,
    pub charging: Option<bool>,
    pub battery_temp_c: Option<f32>,
    pub storage_free_bytes: Option<u64>,
    pub storage_total_bytes: Option<u64>,
    pub wifi_connected: Option<bool>,
    pub wifi_ssid: Option<String>,
    pub bluetooth_enabled: Option<bool>,
    pub mobile_network: Option<String>,
    pub media_volume_percent: Option<u8>,
    pub dnd_enabled: Option<bool>,
    /// Fréquence maximale de l'écran du téléphone (Hz), pour l'écran étendu.
    #[serde(default)]
    pub display_max_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "c", rename_all = "snake_case")]
pub enum RemoteCommand {
    Ring,
    StopRing,
    Vibrate { millis: u32 },
    SetMediaVolume { percent: u8 },
    SetDoNotDisturb { enabled: bool },
    RefreshStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationActionInfo {
    pub index: u32,
    pub title: String,
    /// Vrai si l'action accepte une réponse texte (RemoteInput).
    pub accepts_text: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneNotification {
    /// Clé Android (`StatusBarNotification.key`), stable pour mises à jour/suppression.
    pub key: String,
    pub package: String,
    pub app_name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    /// Millisecondes Unix.
    pub posted_at: i64,
    /// Icône PNG en base64 (petite, ≤ 8 Ko) envoyée seulement si non connue du PC.
    #[serde(default)]
    pub icon_png_b64: Option<String>,
    #[serde(default)]
    pub actions: Vec<NotificationActionInfo>,
    /// Le téléphone signale un contenu marqué privé (VISIBILITY_PRIVATE/SECRET).
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub package: String,
    pub app_name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
    Buffering,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaSessionInfo {
    pub id: String,
    pub package: String,
    pub app_name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub position_ms: Option<u64>,
    pub state: PlaybackState,
    #[serde(default)]
    pub artwork_jpeg_b64: Option<String>,
    #[serde(default)]
    pub can_skip_next: bool,
    #[serde(default)]
    pub can_skip_prev: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaAction {
    Play,
    Pause,
    TogglePlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferedFile {
    /// Chemin relatif (séparateur `/`) — conserve l'arborescence d'un dossier envoyé.
    pub rel_path: String,
    pub size: u64,
    /// Date de modification (ms Unix) pour information.
    #[serde(default)]
    pub modified_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareKind {
    Text,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    UserDeclined,
    NotTrusted,
    InsufficientSpace,
    Busy,
    Invalid,
}

/// Messages de contrôle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Message {
    /// Premier message de chaque session, dans les deux sens.
    Hello {
        protocol: u16,
        device: DeviceInfo,
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
    /// Fin propre de session.
    Bye,
    /// L'expéditeur a révoqué l'association : le destinataire supprime aussi l'appareil.
    Unpaired,

    // --- association (dans le canal Noise XXpsk3) ---
    /// Le PC confirme l'association après validation par l'utilisateur.
    PairingAccepted,
    PairingRejected,

    // --- état et commandes ---
    Status(DeviceStatus),
    Command {
        id: u64,
        command: RemoteCommand,
    },
    CommandResult {
        id: u64,
        ok: bool,
        #[serde(default)]
        error: Option<String>,
    },

    // --- notifications ---
    NotificationPosted(PhoneNotification),
    NotificationRemoved {
        key: String,
    },
    /// PC → téléphone : déclencher une action (réponse rapide si `reply` présent).
    NotificationAction {
        key: String,
        action_index: u32,
        #[serde(default)]
        reply: Option<String>,
    },
    /// PC → téléphone : ignorer / supprimer la notification sur le téléphone.
    NotificationDismiss {
        key: String,
    },
    /// PC → téléphone : ouvrir l'application associée sur le téléphone.
    NotificationOpen {
        key: String,
    },
    /// Téléphone → PC : liste des applis vues par le service de notification.
    NotificationApps {
        apps: Vec<AppEntry>,
    },
    /// PC → téléphone : filtre par application, appliqué **sur le téléphone** avant envoi.
    NotificationFilter {
        package: String,
        enabled: bool,
    },

    // --- multimédia ---
    MediaSessions {
        sessions: Vec<MediaSessionInfo>,
    },
    MediaCommand {
        session_id: String,
        action: MediaAction,
    },

    // --- partage rapide ---
    Share {
        kind: ShareKind,
        content: String,
    },

    // --- transferts ---
    TransferOffer {
        id: Uuid,
        files: Vec<OfferedFile>,
    },
    /// Le récepteur accepte et indique, par fichier, l'offset déjà reçu (reprise).
    TransferAccept {
        id: Uuid,
        offsets: Vec<u64>,
    },
    TransferReject {
        id: Uuid,
        reason: RejectReason,
    },
    /// Fin d'un fichier côté émetteur, avec l'empreinte SHA-256 (hex) du fichier entier.
    TransferFileEnd {
        id: Uuid,
        file_index: u32,
        sha256: String,
    },
    /// Le récepteur confirme l'intégrité d'un fichier.
    TransferFileVerified {
        id: Uuid,
        file_index: u32,
        ok: bool,
    },
    TransferPause {
        id: Uuid,
    },
    /// Le récepteur relance l'envoi à partir des offsets indiqués.
    TransferResume {
        id: Uuid,
        offsets: Vec<u64>,
    },
    TransferCancel {
        id: Uuid,
    },

    /// Mise à jour des capacités en cours de session (ex. contrôle à distance activé).
    Capabilities {
        capabilities: Vec<Capability>,
    },

    // --- presse-papiers ---
    Clipboard {
        content: String,
    },

    // --- flux temps réel ---
    /// Demande au pair de démarrer un flux (ex. le PC demande l'écran du téléphone).
    StreamRequest {
        kind: StreamKind,
        #[serde(default)]
        params: StreamParams,
    },
    /// L'émetteur annonce le format réel du flux.
    StreamStart {
        kind: StreamKind,
        params: StreamParams,
    },
    StreamStop {
        kind: StreamKind,
        #[serde(default)]
        reason: Option<String>,
    },
    /// Demande d'image clé (après perte ou au démarrage du décodeur).
    StreamKeyframe {
        kind: StreamKind,
    },
    /// PC → téléphone : contrôle du miroir.
    Input(InputEvent),
    /// Téléphone → PC : toucher sur l'écran étendu (coordonnées normalisées 0..1).
    DisplayPointer {
        action: PointerAction,
        pointer: u32,
        x: f32,
        y: f32,
    },
    /// Téléphone → PC : geste, touche ou texte pendant l'écran étendu (si le PC annonce
    /// la capacité `display_touch`).
    DisplayInput(DisplayAction),
    /// Téléphone → PC : l'écran étendu passe en arrière-plan (`true`) ou revient (`false`) ;
    /// le PC suspend alors la capture et l'encodage.
    DisplayPause {
        paused: bool,
    },
    /// Téléphone → PC : touche de la télécommande de présentation.
    PresentKey {
        key: PresentKey,
    },
    /// Téléphone → PC : batterie faible → l'écran étendu passe en mode économie (`true`), ou
    /// revient à la normale (`false`). Le PC plafonne images/s et qualité.
    DisplayPowerSave {
        save: bool,
    },
    /// PC → téléphone : demande un rapport de diagnostic (version, réglages, journaux).
    DiagRequest {
        id: u32,
    },
    /// Téléphone → PC : un morceau du rapport (texte), `last` sur le dernier.
    DiagReport {
        id: u32,
        seq: u32,
        last: bool,
        text: String,
    },
    // --- galerie du téléphone (photos et vidéos) ---
    // Chaque demande du PC porte `key`, une clé aléatoire que le PC ne peut lire qu'avec le mot
    // de passe de sa page Photos. Le téléphone ne répond que si cette clé a été acceptée sur
    // le téléphone ; une nouvelle clé (mot de passe réinitialisé) redemande l'accord.
    /// PC → téléphone : une page de la galerie, la plus récente d'abord. `album` filtre un
    /// dossier ; `videos` : `None` tout, `Some(false)` photos seules, `Some(true)` vidéos seules.
    GalleryList {
        id: u32,
        key: String,
        offset: u32,
        limit: u32,
        #[serde(default)]
        album: Option<String>,
        #[serde(default)]
        videos: Option<bool>,
    },
    /// Téléphone → PC : la page demandée et les albums.
    GalleryPage {
        id: u32,
        offset: u32,
        total: u32,
        items: Vec<GalleryItem>,
        #[serde(default)]
        albums: Vec<GalleryAlbum>,
    },
    /// PC → téléphone : images JPEG réduites (côté le plus long ≤ `size` px) : miniatures
    /// ou aperçu plein écran.
    GalleryGet {
        id: u32,
        key: String,
        mids: Vec<String>,
        size: u32,
    },
    /// Téléphone → PC : un morceau d'image JPEG en base64 (un message de contrôle est limité à
    /// 64 Ko), `last` sur le dernier ; `data` vide et `last` : image introuvable.
    GalleryData {
        id: u32,
        mid: String,
        seq: u32,
        last: bool,
        data: String,
    },
    /// PC → téléphone : envoyer les originaux (transfert de fichiers habituel).
    GalleryFetch {
        key: String,
        mids: Vec<String>,
    },
    /// Téléphone → PC : état de l'accès (en attente d'accord, refusé, autorisation Android…).
    GalleryStatus {
        state: GalleryState,
    },
    /// Message d'une version plus récente : ignoré au lieu de couper la connexion.
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_message_type_is_tolerated() {
        let m: Message =
            serde_json::from_str(r#"{"t":"something_from_the_future","x":1}"#).unwrap();
        assert_eq!(m, Message::Unknown);
    }

    #[test]
    fn display_input_json_shape() {
        let m = Message::DisplayInput(DisplayAction::Key {
            key: DisplayKey::TaskView,
        });
        assert_eq!(
            serde_json::to_string(&m).unwrap(),
            r#"{"t":"display_input","a":"key","key":"task_view"}"#
        );
        let t: Message =
            serde_json::from_str(r#"{"t":"display_input","a":"text","text":"é"}"#).unwrap();
        assert_eq!(
            t,
            Message::DisplayInput(DisplayAction::Text { text: "é".into() })
        );
    }

    #[test]
    fn present_key_json_shape() {
        let m: Message = serde_json::from_str(r#"{"t":"present_key","key":"start_here"}"#).unwrap();
        assert_eq!(
            m,
            Message::PresentKey {
                key: PresentKey::StartHere
            }
        );
        let m: Message = serde_json::from_str(r#"{"t":"display_power_save","save":true}"#).unwrap();
        assert_eq!(m, Message::DisplayPowerSave { save: true });
        let m: Message = serde_json::from_str(r#"{"t":"present_key","key":"laser"}"#).unwrap();
        assert_eq!(
            m,
            Message::PresentKey {
                key: PresentKey::Unknown
            }
        );
    }

    #[test]
    fn diag_json_shape() {
        let m: Message =
            serde_json::from_str(r#"{"t":"diag_report","id":3,"seq":0,"last":true,"text":"ok"}"#)
                .unwrap();
        assert_eq!(
            m,
            Message::DiagReport {
                id: 3,
                seq: 0,
                last: true,
                text: "ok".into()
            }
        );
        assert_eq!(
            serde_json::to_string(&Message::DiagRequest { id: 3 }).unwrap(),
            r#"{"t":"diag_request","id":3}"#
        );
    }

    #[test]
    fn gallery_json_shape() {
        let m: Message = serde_json::from_str(
            r#"{"t":"gallery_page","id":1,"offset":0,"total":2,"items":[{"mid":"i5","name":"a.jpg","mime":"image/jpeg","taken_ms":7}],"albums":[{"id":"9","name":"Camera","count":2}]}"#,
        )
        .unwrap();
        let Message::GalleryPage { items, albums, .. } = m else {
            panic!("{m:?}")
        };
        assert_eq!(items[0].mid, "i5");
        assert!(!items[0].video);
        assert_eq!(albums[0].count, 2);
        let m: Message = serde_json::from_str(
            r#"{"t":"gallery_list","id":4,"key":"ab","offset":0,"limit":120}"#,
        )
        .unwrap();
        assert_eq!(
            m,
            Message::GalleryList {
                id: 4,
                key: "ab".into(),
                offset: 0,
                limit: 120,
                album: None,
                videos: None
            }
        );
        let m: Message =
            serde_json::from_str(r#"{"t":"gallery_status","state":"no_permission"}"#).unwrap();
        assert_eq!(
            m,
            Message::GalleryStatus {
                state: GalleryState::NoPermission
            }
        );
    }

    #[test]
    fn unknown_capability_is_tolerated() {
        let c: Vec<Capability> = serde_json::from_str(r#"["ring","future_thing"]"#).unwrap();
        assert_eq!(c, vec![Capability::Ring, Capability::Unknown]);
    }

    #[test]
    fn tagged_json_shape() {
        let m = Message::Command {
            id: 1,
            command: RemoteCommand::Vibrate { millis: 300 },
        };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(
            s,
            r#"{"t":"command","id":1,"command":{"c":"vibrate","millis":300}}"#
        );
    }

    #[test]
    fn stream_messages_shape() {
        let m = Message::StreamRequest {
            kind: StreamKind::Mirror,
            params: StreamParams {
                max_size: Some(1280),
                ..Default::default()
            },
        };
        let s = serde_json::to_string(&m).unwrap();
        assert!(s.starts_with(r#"{"t":"stream_request","kind":"mirror""#));
        assert_eq!(serde_json::from_str::<Message>(&s).unwrap(), m);
        let i = Message::Input(InputEvent::Tap { x: 0.5, y: 0.25 });
        assert_eq!(
            serde_json::to_string(&i).unwrap(),
            r#"{"t":"input","i":"tap","x":0.5,"y":0.25}"#
        );
    }

    #[test]
    fn optional_fields_default() {
        let m: Message =
            serde_json::from_str(r#"{"t":"command_result","id":3,"ok":true}"#).unwrap();
        assert_eq!(
            m,
            Message::CommandResult {
                id: 3,
                ok: true,
                error: None
            }
        );
    }
}
