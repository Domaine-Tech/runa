//! Cache LRU en mémoire pour réponses identiques (0 ms au re-déclenchement).

use std::collections::{HashMap, VecDeque};

use shared_types::{Language, Tone, WritingContext};
use shared_utils::blake3_hex;

/// Construit une clé déterministe isolant modèle, opération, options et texte.
#[allow(clippy::too_many_arguments)]
pub fn cache_key(
    model_path: &str,
    op_kind: &str,
    tone: Option<Tone>,
    context: Option<WritingContext>,
    custom_instruction: Option<&str>,
    source: Option<Language>,
    target: Option<Language>,
    french_typography: bool,
    user_text: &str,
) -> String {
    let payload = format!(
        "{model_path}\x1f{op_kind}\x1f{tone:?}\x1f{context:?}\x1f{}\x1f{source:?}\x1f{target:?}\x1f{french_typography}\x1f{user_text}",
        custom_instruction.unwrap_or("")
    );
    blake3_hex(payload.as_bytes())
}

/// Cache LRU borné en mémoire vive (non persisté sur disque pour zéro fuite PII).
#[derive(Debug)]
pub struct InferenceCache {
    capacity: usize,
    entries: HashMap<String, String>,
    order: VecDeque<String>,
}

impl InferenceCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn get(&mut self, key: &str) -> Option<String> {
        let value = self.entries.get(key)?.clone();
        self.touch(key);
        Some(value)
    }

    pub fn insert(&mut self, key: String, value: String) {
        if self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), value);
            self.touch(&key);
            return;
        }
        while self.entries.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, value);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn cache_lru_evicts_least_recently_used() {
        let mut cache = InferenceCache::new(2);
        cache.insert("k1".into(), "v1".into());
        cache.insert("k2".into(), "v2".into());
        assert_eq!(cache.get("k1").as_deref(), Some("v1"));
        cache.insert("k3".into(), "v3".into());
        assert_eq!(cache.get("k2"), None);
        assert_eq!(cache.get("k1").as_deref(), Some("v1"));
        assert_eq!(cache.get("k3").as_deref(), Some("v3"));
    }

    #[test]
    fn cache_key_isolates_options_and_models() {
        let a = cache_key(
            "m1.gguf",
            "correct",
            Some(Tone::Faithful),
            Some(WritingContext::Note),
            None,
            None,
            None,
            false,
            "bonjour",
        );
        let b = cache_key(
            "m2.gguf",
            "correct",
            Some(Tone::Faithful),
            Some(WritingContext::Note),
            None,
            None,
            None,
            false,
            "bonjour",
        );
        let c = cache_key(
            "m1.gguf",
            "correct",
            Some(Tone::Formal),
            Some(WritingContext::Note),
            None,
            None,
            None,
            false,
            "bonjour",
        );
        let d = cache_key(
            "m1.gguf",
            "correct",
            Some(Tone::Faithful),
            Some(WritingContext::Note),
            None,
            None,
            None,
            true,
            "bonjour",
        );
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }
}
