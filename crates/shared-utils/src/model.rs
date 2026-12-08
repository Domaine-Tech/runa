use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use shared_types::{ModelProfileId, RunaError};

/// Ancien fichier GGUF par défaut (Qwen2.5-3B-Instruct Q4_K_M, rétrocompatibilité).
pub const DEFAULT_MODEL_FILENAME: &str = "qwen2.5-3b-instruct-q4_k_m.gguf";

/// URL Hugging Face de l'ancien modèle (rétrocompatibilité).
pub const DEFAULT_MODEL_URL: &str = "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf";

/// Blake3 hex de l'ancien modèle `qwen2.5-3b-instruct-q4_k_m.gguf`.
pub const DEFAULT_MODEL_BLAKE3: &str =
    "04a7a2e6f6ea3e59da99acf27aa0bdaf55cb197853c68420f9bdb78f8c2f71d1";

/// SHA-256 LFS de l'ancien modèle `qwen2.5-3b-instruct-q4_k_m.gguf`.
pub const LEGACY_QWEN25_SHA256: &str =
    "626b4a6678b86442240e33df819e00132d3ba7dddfe1cdc4fbb18e0a9615c62d";

/// Entrée statique du catalogue de modèles locaux recommandés.
#[derive(Debug, Clone, Copy)]
pub struct ModelCatalogEntry {
    pub id: ModelProfileId,
    pub name: &'static str,
    pub description: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
    pub recommended_vram_gb: u8,
    pub recommended: bool,
}

const CATALOG: [ModelCatalogEntry; 3] = [
    ModelCatalogEntry {
        id: ModelProfileId::Fast,
        name: "Ministral 3 3B · Rapide (FR natif)",
        description: "Idéal PC milieu de gamme · 2,5 Go · Français natif · Apache 2.0",
        filename: "mistralai_Ministral-3-3B-Instruct-2512-Q5_K_M.gguf",
        url: "https://huggingface.co/bartowski/mistralai_Ministral-3-3B-Instruct-2512-GGUF/resolve/main/mistralai_Ministral-3-3B-Instruct-2512-Q5_K_M.gguf",
        sha256: "bab7737388cfbc3835cff2552638f199cc758153396ba3706d639d717348dbee",
        size_bytes: 2_473_654_240,
        recommended_vram_gb: 4,
        recommended: true,
    },
    ModelCatalogEntry {
        id: ModelProfileId::Balanced,
        name: "Qwen3 4B · Polyvalent (7 langues)",
        description: "Excellent suivi d’instructions & traduction · 2,9 Go · Apache 2.0",
        filename: "Qwen3-4B-Instruct-2507-Q5_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/main/Qwen3-4B-Instruct-2507-Q5_K_M.gguf",
        sha256: "5bde5e9d883622acb02bf77fe7dcbc56a8b9a9ad4be78a72ca23a532658b4ecb",
        size_bytes: 2_889_514_080,
        recommended_vram_gb: 4,
        recommended: false,
    },
    ModelCatalogEntry {
        id: ModelProfileId::Precision,
        name: "Ministral 3 8B · Précision FR",
        description: "Meilleure orthographe & nuances FR · 5,2 Go · GPU ≥ 6 Go conseillé",
        filename: "mistralai_Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/mistralai_Ministral-3-8B-Instruct-2512-GGUF/resolve/main/mistralai_Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
        sha256: "7deb50ecb3afca928f0aa6dccdb87ed4ce4ab3991797e5fc0e0dedb92754802a",
        size_bytes: 5_198_387_456,
        recommended_vram_gb: 6,
        recommended: false,
    },
];

const LEGACY_ENTRY: ModelCatalogEntry = ModelCatalogEntry {
    id: ModelProfileId::Legacy,
    name: "Qwen2.5 3B · Legacy",
    description: "Ancien modèle par défaut · 2,1 Go",
    filename: DEFAULT_MODEL_FILENAME,
    url: DEFAULT_MODEL_URL,
    sha256: LEGACY_QWEN25_SHA256,
    size_bytes: 2_104_932_768,
    recommended_vram_gb: 4,
    recommended: false,
};

/// Catalogue officiel des profils recommandés.
pub fn model_catalog() -> &'static [ModelCatalogEntry] {
    &CATALOG
}

/// Résout l'entrée de catalogue correspondant à un profil.
pub fn catalog_entry(profile: ModelProfileId) -> &'static ModelCatalogEntry {
    match profile {
        ModelProfileId::Fast => &CATALOG[0],
        ModelProfileId::Balanced => &CATALOG[1],
        ModelProfileId::Precision => &CATALOG[2],
        ModelProfileId::Legacy => &LEGACY_ENTRY,
    }
}

/// Répertoire `{data_dir}/models`.
pub fn models_dir() -> Result<PathBuf, RunaError> {
    let dirs = ProjectDirs::from("app", "runa", "Runa").ok_or_else(|| RunaError::Config {
        message: "impossible de résoudre le répertoire data".into(),
    })?;
    Ok(dirs.data_dir().join("models"))
}

/// Chemin local d'un profil de modèle.
pub fn model_path_for(profile: ModelProfileId) -> Result<PathBuf, RunaError> {
    Ok(models_dir()?.join(catalog_entry(profile).filename))
}

/// Chemin par défaut du GGUF local (profil Fast recommandé).
pub fn default_model_path() -> Result<PathBuf, RunaError> {
    model_path_for(ModelProfileId::Fast)
}

/// Détecte le profil correspondant à un chemin de fichier `.gguf`.
pub fn detect_profile_from_path(path: &str) -> ModelProfileId {
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    for entry in CATALOG {
        if entry.filename == name {
            return entry.id;
        }
    }
    if name == DEFAULT_MODEL_FILENAME {
        return ModelProfileId::Legacy;
    }
    ModelProfileId::Fast
}

/// Nom lisible du modèle actif pour l'UI.
pub fn model_display_name(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return "Aucun modèle".into();
    }
    let name = Path::new(trimmed)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(trimmed);
    for entry in CATALOG {
        if entry.filename == name {
            return entry.name.to_string();
        }
    }
    if name == DEFAULT_MODEL_FILENAME {
        return LEGACY_ENTRY.name.to_string();
    }
    name.trim_end_matches(".gguf").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_entries_have_valid_sha256_and_unique_ids() {
        let entries = model_catalog();
        assert_eq!(entries.len(), 3);
        for entry in entries {
            assert_eq!(entry.sha256.len(), 64, "sha256 invalid for {}", entry.filename);
            assert!(entry.url.starts_with("https://huggingface.co/"));
            assert!(entry.size_bytes > 0);
        }
        assert_eq!(
            detect_profile_from_path("/tmp/mistralai_Ministral-3-3B-Instruct-2512-Q5_K_M.gguf"),
            ModelProfileId::Fast
        );
        assert_eq!(
            detect_profile_from_path("/tmp/Qwen3-4B-Instruct-2507-Q5_K_M.gguf"),
            ModelProfileId::Balanced
        );
        assert_eq!(
            detect_profile_from_path("/tmp/qwen2.5-3b-instruct-q4_k_m.gguf"),
            ModelProfileId::Legacy
        );
    }
}
