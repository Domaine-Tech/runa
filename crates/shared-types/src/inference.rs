use serde::{Deserialize, Serialize};
use specta::Type;

use crate::RunaError;

/// Métriques d'une génération locale (jamais de texte utilisateur).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Default, PartialEq)]
pub struct InferenceMetrics {
    pub duration_ms: u64,
    pub ttft_ms: u64,
    pub tokens_generated: u32,
    pub tokens_per_sec: f32,
    pub using_gpu: bool,
    pub from_cache: bool,
}

/// Événements de streaming du moteur IA vers l'UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InferenceEvent {
    Started {
        generation_id: u64,
    },
    Token {
        generation_id: u64,
        text: String,
    },
    Done {
        generation_id: u64,
        full_text: String,
        #[serde(default)]
        metrics: Option<InferenceMetrics>,
    },
    Cancelled {
        generation_id: u64,
    },
    Error {
        generation_id: u64,
        error: RunaError,
    },
}
