use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{ScreenPoint, WindowToken};

/// Événement émis lorsque la séquence Ctrl+C+C est détectée.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TriggerEvent {
    pub clipboard_text: String,
    pub origin: WindowToken,
    pub sequence_ms: u64,
    /// Position caret / sélection (écran) si disponible — pour placer la popup.
    pub caret: Option<ScreenPoint>,
    /// `true` pour l'événement preview immédiat avant lecture presse-papiers.
    #[serde(default)]
    pub is_preview: bool,
}

/// Diagnostic et réglages Linux Wayland/X11 exposés dans Paramètres > Système.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct LinuxTriggerInfo {
    /// Type de session détectée (`"wayland"`, `"x11"`, `"unknown"`).
    pub session_type: String,
    /// `true` si le compositeur expose `ext-data-control` ou `wlr-data-control`.
    pub has_data_control: bool,
    /// `true` si l'option `linux_evdev_opt_in` est activée.
    pub evdev_opt_in: bool,
    /// `true` si au moins un `/dev/input/event*` est lisible (permissions groupe `input` OK).
    pub evdev_accessible: bool,
    /// Raccourci portail XDG GlobalShortcuts configuré (ex. `"CTRL+SHIFT+SPACE"`).
    pub portal_shortcut: String,
    /// Commande prête à copier si le groupe `input` manque.
    pub input_group_command: Option<String>,
}

/// État courant du déclencheur OS exposé à l'UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TriggerRuntimeInfo {
    pub os: String,
    pub backend_label: String,
    pub active: bool,
    pub sequence_window_ms: u64,
    pub detail: Option<String>,
    /// Diagnostic spécifique Linux (`None` hors Linux).
    #[serde(default)]
    pub linux_info: Option<LinuxTriggerInfo>,
}

/// Noms d'événements IPC (source unique pour le front généré).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IpcEvent {
    TriggerFired,
    Inference,
    ModelDownload,
    UiThemeChanged,
    UpdateStatus,
}

impl IpcEvent {
    pub const fn event_name(self) -> &'static str {
        match self {
            Self::TriggerFired => "trigger_fired",
            Self::Inference => "inference",
            Self::ModelDownload => "model_download",
            Self::UiThemeChanged => "ui_theme_changed",
            Self::UpdateStatus => "update_status",
        }
    }
}
