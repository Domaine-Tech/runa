/// Nettoie la sortie brute du LLM (blocs `<think>`, fences, balises `<texte>`, guillemets, JSON parasite, préambules, méta-notes finales).
pub fn trim_model_output(raw: &str) -> String {
    let mut text = strip_think_blocks(raw).trim().to_string();
    if text.is_empty() {
        return text;
    }

    text = strip_markdown_fence(&text);
    text = text.trim().to_string();
    text = strip_texte_tags(&text);
    text = strip_wrapping_quotes(&text);
    text = text.trim().to_string();

    if let Some(extracted) = extract_json_text_field(&text) {
        text = extracted.trim().to_string();
        text = strip_texte_tags(&text);
        text = strip_wrapping_quotes(&text);
        text = text.trim().to_string();
    }

    text = strip_conversational_prefix(&text);
    text = strip_texte_tags(&text);
    text = strip_trailing_meta_notes(&text);
    text = strip_wrapping_quotes(&text);
    text.trim().to_string()
}

fn strip_texte_tags(text: &str) -> String {
    let mut current = text.trim();
    loop {
        let mut changed = false;
        let lower = current.to_ascii_lowercase();
        if lower.starts_with("<texte>") {
            current = current["<texte>".len()..].trim_start();
            changed = true;
        }
        let lower_end = current.to_ascii_lowercase();
        if lower_end.ends_with("</texte>") {
            let new_len = current.len() - "</texte>".len();
            current = current[..new_len].trim_end();
            changed = true;
        }
        if !changed {
            break;
        }
    }
    current.to_string()
}

fn strip_think_blocks(text: &str) -> String {
    let mut result = text.to_string();
    while let Some(start) = result.find("<think>") {
        if let Some(rel_end) = result[start..].find("</think>") {
            let end = start + rel_end + "</think>".len();
            result.replace_range(start..end, "");
        } else {
            result.truncate(start);
            break;
        }
    }
    result
}

/// Applique les espaces fines insécables françaises (`\u{202F}`) avant `? ! ; :`
/// tout en protégeant URLs, chemins, heures, namespaces `::` et blocs entre backticks.
pub fn apply_french_typography(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = text;

    while let Some(open) = rest.find('`') {
        let (before, after_open) = rest.split_at(open);
        out.push_str(&apply_typography_plain(before));
        if let Some(close_rel) = after_open[1..].find('`') {
            let end = 1 + close_rel + 1;
            out.push_str(&after_open[..end]);
            rest = &after_open[end..];
        } else {
            out.push_str(&apply_typography_plain(after_open));
            rest = "";
            break;
        }
    }
    if !rest.is_empty() {
        out.push_str(&apply_typography_plain(rest));
    }
    out
}

fn apply_typography_plain(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len() + 4);
    for line in segment.split_inclusive('\n') {
        let (content, newline) = if let Some(stripped) = line.strip_suffix("\r\n") {
            (stripped, "\r\n")
        } else if let Some(stripped) = line.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (line, "")
        };
        out.push_str(&apply_typography_line(content));
        out.push_str(newline);
    }
    out
}

#[derive(Debug)]
enum LinePart<'a> {
    Space(&'a str),
    Token(&'a str),
}

fn split_line_parts(line: &str) -> Vec<LinePart<'_>> {
    let mut parts = Vec::new();
    let mut iter = line.char_indices().peekable();
    while let Some(&(start, first)) = iter.peek() {
        let is_space = first == ' ' || first == '\t' || first == '\u{00A0}' || first == '\u{202F}';
        let mut end = start + first.len_utf8();
        iter.next();
        while let Some(&(idx, ch)) = iter.peek() {
            let ch_space = ch == ' ' || ch == '\t' || ch == '\u{00A0}' || ch == '\u{202F}';
            if ch_space != is_space {
                break;
            }
            end = idx + ch.len_utf8();
            iter.next();
        }
        if is_space {
            parts.push(LinePart::Space(&line[start..end]));
        } else {
            parts.push(LinePart::Token(&line[start..end]));
        }
    }
    parts
}

fn is_high_punct(ch: char) -> bool {
    matches!(ch, '?' | '!' | ';' | ':')
}

fn starts_with_high_punct_token(tok: &str) -> bool {
    let mut chars = tok.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !is_high_punct(first) {
        return false;
    }
    if first == ':' {
        // Éviter émoticônes :-) :) :( :D :P :/ ou ::
        if let Some(second) = chars.next() {
            return is_high_punct(second) || second == '"' || second == '\u{00BB}';
        }
    }
    true
}

fn is_protected_token(tok: &str) -> bool {
    tok.contains("://")
        || tok.starts_with("mailto:")
        || tok.contains("::")
        || tok.contains(":\\")
        || tok.contains('/')
        || tok.contains('@')
}

fn format_single_token(tok: &str) -> String {
    if is_protected_token(tok) {
        return tok.to_string();
    }
    // Séparer d'éventuels guillemets fermants après ponctuation ? Non, traiter suffixe [?!;:]+ en fin de mot.
    let chars: Vec<(usize, char)> = tok.char_indices().collect();
    if chars.len() < 2 {
        return tok.to_string();
    }
    // Trouver le début du suffixe composé uniquement de [?!;:]
    let mut punct_start = chars.len();
    while punct_start > 0 && is_high_punct(chars[punct_start - 1].1) {
        punct_start -= 1;
    }
    if punct_start == 0 || punct_start == chars.len() {
        return tok.to_string();
    }
    let prev_char = chars[punct_start - 1].1;
    let first_punct = chars[punct_start].1;
    // Protéger lecteur Windows type "C:"
    if first_punct == ':' && punct_start == 1 && prev_char.is_ascii_alphabetic() {
        return tok.to_string();
    }
    // Insérer \u{202F} si le caractère précédent est alphanumérique, », ) ou "
    if prev_char.is_alphanumeric() || matches!(prev_char, '\u{00BB}' | ')' | ']' | '"') {
        let byte_split = chars[punct_start].0;
        let (head, tail) = tok.split_at(byte_split);
        // Éviter si head finit déjà par un espace insécable
        if head.ends_with('\u{202F}') || head.ends_with('\u{00A0}') {
            return tok.to_string();
        }
        return format!("{head}\u{202F}{tail}");
    }
    tok.to_string()
}

fn apply_typography_line(line: &str) -> String {
    let parts = split_line_parts(line);
    if parts.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(line.len() + 4);
    for (idx, part) in parts.iter().enumerate() {
        match part {
            LinePart::Token(tok) => {
                out.push_str(&format_single_token(tok));
            }
            LinePart::Space(ws) => {
                let prev_is_tok = idx > 0 && matches!(parts.get(idx - 1), Some(LinePart::Token(_)));
                let next_is_punct = match parts.get(idx + 1) {
                    Some(LinePart::Token(next_tok)) => starts_with_high_punct_token(next_tok),
                    _ => false,
                };
                if prev_is_tok && next_is_punct {
                    out.push('\u{202F}');
                } else {
                    out.push_str(ws);
                }
            }
        }
    }
    out
}

fn strip_markdown_fence(text: &str) -> String {
    let trimmed = text.trim();
    if !trimmed.starts_with("```") {
        return trimmed.to_string();
    }
    let mut lines = trimmed.lines();
    let first = lines.next().unwrap_or("");
    if !first.starts_with("```") {
        return trimmed.to_string();
    }
    let mut body: Vec<&str> = lines.collect();
    if body
        .last()
        .is_some_and(|line| line.trim().starts_with("```"))
    {
        body.pop();
    }
    body.join("\n").trim().to_string()
}

fn strip_wrapping_quotes(text: &str) -> String {
    let t = text.trim();
    let bytes = t.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return t[1..t.len() - 1].to_string();
        }
    }
    // Guillemets typographiques “…” (U+201C / U+201D)
    if t.starts_with('\u{201c}') && t.ends_with('\u{201d}') {
        let inner = t
            .trim_start_matches('\u{201c}')
            .trim_end_matches('\u{201d}');
        return inner.to_string();
    }
    t.to_string()
}

fn strip_conversational_prefix(text: &str) -> String {
    let prefixes = [
        "voici le texte corrigé :",
        "voici le texte corrige :",
        "voici la version corrigée :",
        "voici la version corrigee :",
        "voici votre texte corrigé :",
        "voici votre texte corrige :",
        "voici la correction :",
        "texte corrigé :",
        "texte corrige :",
        "version corrigée :",
        "version corrigee :",
        "correction proposée :",
        "correction proposee :",
        "correction :",
        "voici le texte reformulé :",
        "voici le texte reformule :",
        "voici la reformulation :",
        "voici le texte :",
        "texte reformulé :",
        "texte reformule :",
        "reformulation :",
        "texte final :",
        "voici la traduction :",
        "traduction proposée :",
        "traduction proposee :",
        "traduction :",
        "here is the corrected text:",
        "corrected text:",
        "here is the rewritten text:",
        "rewritten text:",
        "here is the translation:",
        "translation:",
    ];

    let lower = text.to_lowercase();
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            let char_count = prefix.chars().count();
            if let Some((byte_idx, _)) = text.char_indices().nth(char_count) {
                return text[byte_idx..].trim().to_string();
            }
            return String::new();
        }
    }
    text.to_string()
}

fn is_meta_note_line(line: &str) -> bool {
    let normalized = line.trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '*' | '_' | '(' | '[' | '—' | '-')
    });
    let lower = normalized.to_lowercase();
    const MARKERS: &[&str] = &[
        "note :",
        "note:",
        "remarque :",
        "remarque:",
        "explication :",
        "explication:",
        "explications :",
        "explications:",
        "modification :",
        "modification:",
        "modifications :",
        "modifications:",
        "modifications effectuées :",
        "modifications effectuees :",
        "corrections effectuées :",
        "corrections effectuees :",
        "nb :",
        "nb:",
        "n.b. :",
        "n.b.:",
        "ps :",
        "ps:",
        "p.s. :",
        "p.s.:",
    ];
    MARKERS.iter().any(|m| lower.starts_with(m))
}

fn is_markdown_hr(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 3 {
        return false;
    }
    trimmed.chars().all(|c| c == '-')
        || trimmed.chars().all(|c| c == '*')
        || trimmed.chars().all(|c| c == '_')
}

fn strip_trailing_hr_lines(mut s: &str) -> &str {
    while let Some(nl_pos) = s.rfind('\n') {
        let before = s[..nl_pos].trim_end();
        let last = s[nl_pos + 1..].trim();
        if !before.is_empty() && (last.is_empty() || is_markdown_hr(last)) {
            s = before;
        } else {
            break;
        }
    }
    s
}

fn strip_inline_trailing_meta_note(text: &str) -> Option<&str> {
    let lower = text.to_lowercase();
    for needle in ["*(note", "_(note", "*(remarque", "_(remarque"] {
        if let Some(pos) = lower.rfind(needle) {
            let after_prefix = &lower[pos + needle.len()..];
            let valid_delim = after_prefix.starts_with(':')
                || after_prefix.starts_with(' ')
                || after_prefix.starts_with(')');
            let ends_italic_paren = lower.ends_with(")*") || lower.ends_with(")_");
            if valid_delim && ends_italic_paren {
                let before = text[..pos].trim_end();
                if !before.is_empty() {
                    return Some(before);
                }
            }
        }
    }
    None
}

fn strip_trailing_meta_notes(text: &str) -> String {
    let mut current = text.trim();
    loop {
        if let Some(before) = strip_inline_trailing_meta_note(current) {
            current = strip_trailing_hr_lines(before).trim_end();
            continue;
        }
        if let Some(para_pos) = current.rfind("\n\n") {
            let before = current[..para_pos].trim_end();
            let para = current[para_pos + 2..].trim();
            if !before.is_empty() && is_meta_note_line(para) {
                current = strip_trailing_hr_lines(before).trim_end();
                continue;
            }
        }
        if let Some(nl_pos) = current.rfind('\n') {
            let before = current[..nl_pos].trim_end();
            let last_line = current[nl_pos + 1..].trim();
            if !before.is_empty() && is_meta_note_line(last_line) {
                current = strip_trailing_hr_lines(before).trim_end();
                continue;
            }
        }
        break;
    }
    current.to_string()
}

fn extract_json_text_field(text: &str) -> Option<String> {
    let t = text.trim();
    if !(t.starts_with('{') && t.ends_with('}')) {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(t).ok()?;
    let obj = value.as_object()?;
    for key in ["text", "correction", "translation"] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            return Some(s.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_unchanged() {
        assert_eq!(trim_model_output("Bonjour le monde"), "Bonjour le monde");
    }

    #[test]
    fn strips_fences_and_quotes() {
        let raw = "```\n\"Hello\"\n```";
        assert_eq!(trim_model_output(raw), "Hello");
    }

    #[test]
    fn extracts_json_correction() {
        let raw = r#"{"correction": "Texte corrigé."}"#;
        assert_eq!(trim_model_output(raw), "Texte corrigé.");
    }

    #[test]
    fn extracts_json_translation() {
        let raw = "```json\n{\"translation\": \"Hello\"}\n```";
        assert_eq!(trim_model_output(raw), "Hello");
    }

    #[test]
    fn strips_conversational_prefixes() {
        assert_eq!(
            trim_model_output("Voici le texte corrigé : Bonjour tout le monde."),
            "Bonjour tout le monde."
        );
        assert_eq!(
            trim_model_output("Correction : C'est une bonne idée."),
            "C'est une bonne idée."
        );
        assert_eq!(
            trim_model_output("Voici la traduction : \"Hello world\""),
            "Hello world"
        );
        assert_eq!(
            trim_model_output("Translation: Good morning!"),
            "Good morning!"
        );
    }

    #[test]
    fn strips_think_blocks() {
        assert_eq!(
            trim_model_output("<think>réflexion interne</think>Bonjour à tous."),
            "Bonjour à tous."
        );
    }

    #[test]
    fn french_typography_adds_narrow_nbsp_and_protects_urls_and_times() {
        assert_eq!(
            apply_french_typography("Bonjour ! Comment ça va ?"),
            "Bonjour\u{202F}! Comment ça va\u{202F}?"
        );
        assert_eq!(
            apply_french_typography("Vraiment? Oui! Note: ok; merci."),
            "Vraiment\u{202F}? Oui\u{202F}! Note\u{202F}: ok\u{202F}; merci."
        );
        assert_eq!(
            apply_french_typography("Rendez-vous à 14:30 sur https://runa.app/test?a=1 !"),
            "Rendez-vous à 14:30 sur https://runa.app/test?a=1\u{202F}!"
        );
        assert_eq!(
            apply_french_typography("Chemin C:\\Users\\Sublix et `code: ok!` et std::io"),
            "Chemin C:\\Users\\Sublix et `code: ok!` et std::io"
        );
        assert_eq!(apply_french_typography("Super :)"), "Super :)");
    }

    #[test]
    fn strips_trailing_meta_notes_and_texte_tags_without_touching_real_notes() {
        assert_eq!(
            trim_model_output(
                "Je ne comprends pas ce que tu me dis.\n\n*(Note : suppression de la faute orthographique et reformulation pour fluidité, tout en conservant le sens initial.)*"
            ),
            "Je ne comprends pas ce que tu me dis."
        );
        assert_eq!(
            trim_model_output("Bonjour.\n\n(Note : orthographe corrigée)"),
            "Bonjour."
        );
        assert_eq!(
            trim_model_output("Salut !\n\nRemarque : j'ai gardé le tutoiement."),
            "Salut !"
        );
        assert_eq!(
            trim_model_output("Texte propre.\n---\nNote : aucune modification."),
            "Texte propre."
        );
        assert_eq!(
            trim_model_output("Je ne comprends pas ce que tu me dis. *(Note : correction orthographique.)*"),
            "Je ne comprends pas ce que tu me dis."
        );
        assert_eq!(
            trim_model_output("<texte>\nBonjour.\n</texte>"),
            "Bonjour."
        );
        assert_eq!(
            trim_model_output("Note : penser à acheter du pain."),
            "Note : penser à acheter du pain."
        );
    }
}
