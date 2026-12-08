//! Utilitaires purs et partagés — aucune logique métier OS/UI ici.

pub mod config;
pub mod hash;
pub mod history;
pub mod language_detect;
pub mod logging;
pub mod model;
pub mod sequence;
pub mod text_diff;
pub mod text_trim;
pub mod time;

pub use config::{config_path, load_config, save_config};
pub use hash::{blake3_file, blake3_hex, sha256_file, sha256_hex};
pub use history::{clear_history_store, load_history, record_history_entry, save_history};
pub use language_detect::{detect_language, resolve_translate_target};
pub use logging::init_tracing;
pub use model::{
    DEFAULT_MODEL_BLAKE3, DEFAULT_MODEL_FILENAME, DEFAULT_MODEL_URL, LEGACY_QWEN25_SHA256,
    ModelCatalogEntry, catalog_entry, default_model_path, detect_profile_from_path, model_catalog,
    model_display_name, model_path_for, models_dir,
};
pub use sequence::{SequenceDetector, SequenceOutcome};
pub use text_diff::word_diff;
pub use text_trim::{apply_french_typography, trim_model_output};
pub use time::{InstantMillis, elapsed_ms, should_emit_impulse};
