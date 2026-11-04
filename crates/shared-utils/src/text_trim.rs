/// Nettoie la sortie brute du LLM (fences, guillemets, JSON parasite, préambules).
pub fn trim_model_output(raw: &str) -> String {
    let mut text = raw.trim().to_string();
    if text.is_empty() {
        return text;
    }

    text = strip_markdown_fence(&text);
    text = text.trim().to_string();
    text = strip_wrapping_quotes(&text);
    text = text.trim().to_string();

    if let Some(extracted) = extract_json_text_field(&text) {
        text = extracted.trim().to_string();
        text = strip_wrapping_quotes(&text);
        text = text.trim().to_string();
    }

    text = strip_conversational_prefix(&text);
    text = strip_wrapping_quotes(&text);
    text.trim().to_string()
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
        "texte reformulé :",
        "texte reformule :",
        "voici la traduction :",
        "traduction proposée :",
        "traduction proposee :",
        "traduction :",
        "here is the corrected text:",
        "corrected text:",
        "here is the translation:",
        "translation:",
    ];

    let lower = text.to_lowercase();
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            return text[prefix.len()..].trim().to_string();
        }
    }
    text.to_string()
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
}
