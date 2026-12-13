//! The quote file: one quote per line, `"Text" - Author`, optionally followed by
//! ` | Source` (work, section, translator). Lines starting with # are comments.

use anyhow::{Context, Result};
use std::fs;

#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    pub text: String,
    pub author: Option<String>,
    pub source: Option<String>,
}

pub fn load(path: &str) -> Result<Vec<Quote>> {
    let content = fs::read_to_string(path).with_context(|| format!("reading quotes file {}", path))?;
    Ok(content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(parse)
        .collect())
}

pub fn parse(line: &str) -> Quote {
    let (body, source) = match line.rsplit_once(" | ") {
        Some((b, s)) => (b.trim(), Some(s.trim().to_string())),
        None => (line.trim(), None),
    };
    let (text, author) = match body.rsplit_once(" - ") {
        Some((t, a)) if t.trim_end().ends_with('"') || t.trim_end().ends_with('”') => (t, Some(a.trim().to_string())),
        Some((t, a)) if !a.contains('"') => (t, Some(a.trim().to_string())),
        _ => (body, None),
    };
    // Strip one pair of outer quotes only, so a quote that ends in a quotation keeps it.
    let t = text.trim();
    let t = t.strip_prefix('"').or_else(|| t.strip_prefix('“')).unwrap_or(t);
    let t = t.strip_suffix('"').or_else(|| t.strip_suffix('”')).unwrap_or(t);
    let text = t.trim().to_string();
    Quote { text, author, source }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain() {
        let q = parse(r#""Waste no more time arguing what a good man should be. Be one." - Marcus Aurelius"#);
        assert_eq!(q.text, "Waste no more time arguing what a good man should be. Be one.");
        assert_eq!(q.author.as_deref(), Some("Marcus Aurelius"));
        assert_eq!(q.source, None);
    }

    #[test]
    fn with_source() {
        let q = parse(r#""Nothing, Lucilius, is ours, except time." - Seneca | Moral Letters to Lucilius, I · tr. Gummere (1917)"#);
        assert_eq!(q.text, "Nothing, Lucilius, is ours, except time.");
        assert_eq!(q.author.as_deref(), Some("Seneca"));
        assert_eq!(q.source.as_deref(), Some("Moral Letters to Lucilius, I · tr. Gummere (1917)"));
    }

    #[test]
    fn dash_inside_text_and_no_author() {
        let q = parse(r#""Well done is better than well said - always.""#);
        assert_eq!(q.author, None);
        assert_eq!(q.text, "Well done is better than well said - always.");
    }

    #[test]
    fn existing_file_parses() {
        let qs = load("quotes.txt").unwrap();
        assert!(qs.len() > 100);
        assert!(qs.iter().all(|q| !q.text.is_empty()));
        // Every quote is sourced (tools/quotes_check.py verifies the wording).
        for q in &qs {
            let a = q.author.as_deref().unwrap_or_else(|| panic!("no author: {}", q.text));
            let s = q.source.as_deref().unwrap_or_else(|| panic!("no source: {}", q.text));
            assert!(!a.is_empty() && !s.is_empty() && !a.contains('"') && !a.contains(" | "), "{:?}", q);
            assert!(!q.text.starts_with('"') && !q.text.ends_with('"'), "{:?}", q.text);
        }
    }

    #[test]
    fn inner_quotation_at_the_end_survives() {
        let q = parse(r#""He said, ‘Know thyself.’" - Someone | Work"#);
        assert_eq!(q.text, "He said, ‘Know thyself.’");
        let q = parse(r#""They call it “virtue”" - Someone"#);
        assert_eq!(q.text, "They call it “virtue”");
    }
}
