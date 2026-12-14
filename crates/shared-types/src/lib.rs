//! Source unique de vérité pour les types Runa (domaine, DTO, IPC, erreurs).

pub mod config;
pub mod diff;
pub mod error;
pub mod events;
pub mod geometry;
pub mod history;
pub mod inference;
pub mod language;
pub mod model_download;
pub mod requests;
pub mod tone;
pub mod updater;
pub mod window;
pub mod writing_context;

pub use config::{
    AccentPreset, AiConfig, AppConfig, CustomTone, ThemeMode, TriggerConfig, UiConfig, UiDensity,
};
pub use diff::{DiffKind, DiffSpan};
pub use error::RunaError;
pub use events::{IpcEvent, LinuxTriggerInfo, TriggerEvent, TriggerRuntimeInfo};
pub use geometry::ScreenPoint;
pub use history::{HistoryConfig, HistoryEntry, HistoryMode};
pub use inference::{InferenceEvent, InferenceMetrics};
pub use language::Language;
pub use model_download::{AiRuntimeInfo, ModelDownloadEvent, ModelProfileId, ModelProfileInfo};
pub use requests::{ApplyReplacementRequest, CorrectRequest, TranslateRequest};
pub use tone::Tone;
pub use updater::UpdateStatus;
pub use window::WindowToken;
pub use writing_context::WritingContext;
