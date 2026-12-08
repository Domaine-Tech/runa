//! Accélération pure Rust pour l'inférence locale :
//! - Longest Common Prefix pour réutilisation du KV cache
//! - Prompt Lookup Decoding (spéculation n-gram sans draft model)
//! - Tampon UTF-8 incrémental pour éviter les caractères tronqués en streaming.

/// Longueur du préfixe commun entre deux séquences de tokens.
pub fn common_prefix_len<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

/// Recherche un motif de fin de `generated` (n-gram de taille 3 puis 2) dans `source`
/// et propose jusqu'à `max_draft` tokens suivants issus de `source`.
/// Retourne `(nouveau_curseur, tranche_brouillon)`.
pub fn find_ngram_draft<'a>(
    source: &'a [i32],
    generated: &[i32],
    cursor: usize,
    max_draft: usize,
) -> Option<(usize, &'a [i32])> {
    if max_draft == 0 || source.len() < 3 || generated.len() < 2 {
        return None;
    }

    for n in [3_usize, 2_usize] {
        if generated.len() < n || source.len() <= n {
            continue;
        }
        let needle = &generated[generated.len() - n..];
        let forward_start = cursor.saturating_sub(n).min(source.len().saturating_sub(n));

        if let Some(pos) = find_subslice(source, needle, forward_start, source.len()) {
            let match_end = pos + n;
            if match_end < source.len() {
                let end = (match_end + max_draft).min(source.len());
                return Some((match_end, &source[match_end..end]));
            }
        }

        if forward_start > 0 {
            let fallback_end = (forward_start + n - 1).min(source.len());
            if let Some(pos) = find_subslice(source, needle, 0, fallback_end) {
                let match_end = pos + n;
                if match_end < source.len() {
                    let end = (match_end + max_draft).min(source.len());
                    return Some((match_end, &source[match_end..end]));
                }
            }
        }
    }

    None
}

fn find_subslice(haystack: &[i32], needle: &[i32], start: usize, end: usize) -> Option<usize> {
    if start >= end || end - start < needle.len() {
        return None;
    }
    haystack[start..end]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|rel| start + rel)
}

/// Tampon d'octets BPE qui n'émet que des séquences UTF-8 complètes.
#[derive(Debug, Default)]
pub struct Utf8StreamBuffer {
    pending: Vec<u8>,
}

impl Utf8StreamBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute des octets bruts et retourne la partie UTF-8 valide complète.
    pub fn push_bytes(&mut self, bytes: &[u8]) -> String {
        if bytes.is_empty() && self.pending.is_empty() {
            return String::new();
        }
        self.pending.extend_from_slice(bytes);
        let mut out = String::new();

        loop {
            match std::str::from_utf8(&self.pending) {
                Ok(valid) => {
                    out.push_str(valid);
                    self.pending.clear();
                    break;
                }
                Err(err) => {
                    let valid_up_to = err.valid_up_to();
                    if valid_up_to > 0 {
                        if let Ok(valid) = std::str::from_utf8(&self.pending[..valid_up_to]) {
                            out.push_str(valid);
                        }
                        self.pending.drain(..valid_up_to);
                    }
                    match err.error_len() {
                        Some(invalid_len) => {
                            out.push('\u{FFFD}');
                            let drop_len = invalid_len.min(self.pending.len());
                            self.pending.drain(..drop_len);
                        }
                        None => break,
                    }
                }
            }
        }

        out
    }

    /// Vide les éventuels octets résiduels en fin de génération.
    pub fn flush_lossy(&mut self) -> String {
        if self.pending.is_empty() {
            return String::new();
        }
        let s = String::from_utf8_lossy(&self.pending).into_owned();
        self.pending.clear();
        s
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn lcp_computes_prefix_length() {
        assert_eq!(common_prefix_len(&[1, 2, 3, 4], &[1, 2, 9, 4]), 2);
        assert_eq!(common_prefix_len::<i32>(&[], &[1, 2]), 0);
        assert_eq!(common_prefix_len(&[5, 6], &[5, 6]), 2);
    }

    #[test]
    fn ngram_draft_finds_forward_continuation() {
        let source = [10, 20, 30, 40, 50, 60, 70];
        let generated = [10, 99, 20, 30, 40];
        let (cursor, draft) = find_ngram_draft(&source, &generated, 1, 3).expect("draft expected");
        assert_eq!(cursor, 4);
        assert_eq!(draft, &[50, 60, 70]);
    }

    #[test]
    fn ngram_draft_falls_back_to_bigram_and_returns_none_at_end() {
        let source = [1, 2, 3, 4, 5];
        let generated = [8, 3, 4];
        let (cursor, draft) = find_ngram_draft(&source, &generated, 0, 4).expect("bigram match");
        assert_eq!(cursor, 4);
        assert_eq!(draft, &[5]);

        let at_end = [8, 4, 5];
        assert!(find_ngram_draft(&source, &at_end, 4, 4).is_none());
    }

    #[test]
    fn utf8_stream_buffer_joins_split_accented_chars() {
        let mut buf = Utf8StreamBuffer::new();
        // 'é' = [0xC3, 0xA9]
        assert_eq!(buf.push_bytes(&[b'C', b'a', b'f', 0xC3]), "Caf");
        assert_eq!(buf.push_bytes(&[0xA9, b'!']), "é!");
        assert_eq!(buf.flush_lossy(), "");
    }
}
