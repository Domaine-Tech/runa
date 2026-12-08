use serde::{Deserialize, Serialize};
use specta::Type;

/// Contexte de rédaction pour la reformulation (axe orthogonal au ton).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum WritingContext {
    #[default]
    General,
    Mail,
    Chat,
    Note,
}

impl WritingContext {
    pub const fn as_prompt_label(self) -> &'static str {
        match self {
            Self::General => "Général",
            Self::Mail => "Mail",
            Self::Chat => "Chat",
            Self::Note => "Mémo",
        }
    }
}
