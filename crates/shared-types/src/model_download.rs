use serde::{Deserialize, Serialize};
use specta::Type;

use crate::RunaError;

/// Profil de modèle GGUF local (catalogue milieu de gamme à précision).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelProfileId {
    /// Ministral 3 3B Q5_K_M — recommandé par défaut (PC milieu de gamme).
    #[default]
    Fast,
    /// Qwen3 4B Instruct 2507 Q5_K_M — polyvalent 7 langues.
    Balanced,
    /// Ministral 3 8B Q4_K_M — précision française maximale (GPU >= 6 Go conseillé).
    Precision,
    /// Ancien modèle par défaut (Qwen2.5-3B Q4_K_M) pour rétrocompatibilité.
    Legacy,
}

/// Métadonnées et état local d'un profil de modèle.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ModelProfileInfo {
    pub id: ModelProfileId,
    pub name: String,
    pub description: String,
    pub filename: String,
    pub size_bytes: u64,
    pub recommended_vram_gb: u8,
    pub installed: bool,
    pub active: bool,
    pub recommended: bool,
}

/// État d'exécution réel du moteur IA local.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiRuntimeInfo {
    pub llama_enabled: bool,
    pub gpu_compiled: bool,
    pub gpu_available: bool,
    pub active_model_name: String,
    pub active_profile: ModelProfileId,
}

/// Progression du téléchargement explicite du modèle GGUF.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModelDownloadEvent {
    Started {
        total_bytes: Option<u64>,
        #[serde(default)]
        profile_id: Option<ModelProfileId>,
    },
    Progress {
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        #[serde(default)]
        profile_id: Option<ModelProfileId>,
    },
    Done {
        path: String,
        #[serde(default)]
        profile_id: Option<ModelProfileId>,
    },
    Error {
        error: RunaError,
        #[serde(default)]
        profile_id: Option<ModelProfileId>,
    },
}
