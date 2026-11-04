use serde::{Deserialize, Serialize};
use specta::Type;

/// Configuration de l'historique des corrections / traductions (BL-001).
/// Désactivé par défaut (opt-in strict pour respect des PII).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct HistoryConfig {
    pub enabled: bool,
    pub max_entries: usize,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_entries: 50,
        }
    }
}

/// Mode d'opération consigné dans l'historique (BL-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HistoryMode {
    Correct,
    Translate,
}

/// Entrée d'historique local.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp_ms: u64,
    pub mode: HistoryMode,
    pub source_text: String,
    pub result_text: String,
}
