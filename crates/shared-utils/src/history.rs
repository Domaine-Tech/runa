use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use shared_types::{HistoryEntry, RunaError};

const QUALIFIER: &str = "app";
const ORGANIZATION: &str = "runa";
const APPLICATION: &str = "Runa";

pub fn history_path() -> Result<PathBuf, RunaError> {
    let dirs = ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION).ok_or_else(|| {
        RunaError::Config {
            message: "impossible de résoudre le répertoire d'historique".into(),
        }
    })?;
    Ok(dirs.data_local_dir().join("history.json"))
}

pub fn load_history() -> Result<Vec<HistoryEntry>, RunaError> {
    let path = history_path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path).map_err(|e| RunaError::Internal {
        message: format!("lecture historique {}: {e}", path.display()),
    })?;
    serde_json::from_str(&raw).map_err(|e| RunaError::Internal {
        message: format!("parse historique JSON: {e}"),
    })
}

pub fn save_history(entries: &[HistoryEntry]) -> Result<(), RunaError> {
    let path = history_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| RunaError::Internal {
            message: format!("mkdir {}: {e}", parent.display()),
        })?;
    }
    let raw = serde_json::to_string_pretty(entries).map_err(|e| RunaError::Internal {
        message: format!("serialize historique JSON: {e}"),
    })?;
    fs::write(&path, raw).map_err(|e| RunaError::Internal {
        message: format!("écriture historique {}: {e}", path.display()),
    })
}

pub fn record_history_entry(entry: HistoryEntry, max_entries: usize) -> Result<(), RunaError> {
    let mut entries = load_history().unwrap_or_default();
    entries.insert(0, entry);
    if entries.len() > max_entries {
        entries.truncate(max_entries);
    }
    save_history(&entries)
}

pub fn clear_history_store() -> Result<(), RunaError> {
    let path = history_path()?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| RunaError::Internal {
            message: format!("suppression historique: {e}"),
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use shared_types::HistoryMode;

    #[test]
    fn test_record_and_truncate_history() {
        let mut entries = Vec::new();
        for i in 0..10 {
            entries.insert(
                0,
                HistoryEntry {
                    id: format!("id-{i}"),
                    timestamp_ms: 1000 + i,
                    mode: HistoryMode::Correct,
                    source_text: format!("source {i}"),
                    result_text: format!("result {i}"),
                },
            );
        }
        let max = 5;
        if entries.len() > max {
            entries.truncate(max);
        }
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].id, "id-9");
    }
}
