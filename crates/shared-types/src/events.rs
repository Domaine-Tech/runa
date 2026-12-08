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

/// État courant du déclencheur OS exposé à l'UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TriggerRuntimeInfo {
    pub os: String,
    pub backend_label: String,
    pub active: bool,
    pub sequence_window_ms: u64,
    pub detail: Option<String>,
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
