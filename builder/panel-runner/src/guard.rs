//! Check posts for private details before sharing them.
use radio_panels::Block;
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};
use voice_ingest::{
    anonymize::Rules,
    filters::{Filters, Kind},
};

static PATHS: LazyLock<[Result<Regex, regex::Error>; 5]> = LazyLock::new(|| {
    [
        Regex::new(r"(?i)\bfile:/"),
        Regex::new(r"(?:^|[^\w])[A-Za-z]:[\\/]"),
        Regex::new(r"\\\\[\w.$-]+\\"),
        Regex::new(r"(?:^|[^\w])~+/|\w~/"),
        Regex::new(r"(?:^|[^\w])~+[^\W\d][\w.-]*/"),
    ]
});
static EMAILS: LazyLock<[Result<Regex, regex::Error>; 2]> = LazyLock::new(|| {
    [
        Regex::new(r"[\w.+-]+[@＠﹫][\w-]+"),
        Regex::new(
            r"(?i)[\w.+-]+\s*(?:@|＠|﹫|\(at\)|\[at\])\s*[\w-]+(?:\s*(?:\.|\(dot\)|\[dot\])\s*[a-z]{2,})+",
        ),
    ]
});

pub use voice_ingest::anonymize::scrub;

/// The exact text shared as a previous post in the next round's brief.
pub fn forwarded(text: &str) -> String {
    radio_panels::clean(&scrub(text), 8000)
}

/// Sorted categories of private details found in text.
pub fn text_findings(text: &str) -> Vec<&'static str> {
    let scrubbed = scrub(text);
    let forwarded = forwarded(text);
    let mut found = BTreeSet::new();
    for value in [text, scrubbed.as_str(), forwarded.as_str()] {
        found.extend(radio_panels::leak_findings(value, &[]));
        for (category, patterns) in [("path", PATHS.as_slice()), ("email", EMAILS.as_slice())] {
            if patterns.iter().any(|pattern| {
                pattern
                    .as_ref()
                    .map_or(true, |pattern| pattern.is_match(value))
            }) {
                found.insert(category);
            }
        }
    }
    found.into_iter().collect()
}

/// Check the text and decoded block against all assistants' filters.
pub fn post_findings(text: &str, block: Option<&Block>, filters: &[Filters]) -> Vec<&'static str> {
    post_findings_refs(text, block, &filters.iter().collect::<Vec<_>>())
}

/// Check against borrowed filters held by the running panel.
pub fn post_findings_refs(
    text: &str,
    block: Option<&Block>,
    filters: &[&Filters],
) -> Vec<&'static str> {
    let mut decoded = Vec::new();
    if let Some(block) = block {
        decoded.extend(block.items.iter().map(String::as_str));
        decoded.extend(block.draft.as_deref());
        decoded.extend(block.agree_with.as_deref());
        decoded.push(&block.objections);
    }
    let decoded = decoded.join("\n");
    let unescaped = unescaped(text);
    let mut found = BTreeSet::new();
    for value in [text, decoded.as_str(), unescaped.as_str()] {
        found.extend(text_findings(value));
        let scrubbed = scrub(value);
        let forwarded = forwarded(value);
        for filter in filters {
            for checked in [value, scrubbed.as_str(), forwarded.as_str()] {
                match filter.kind(checked) {
                    Some(Kind::Personal) => {
                        found.insert("private");
                    }
                    Some(Kind::Secret) => {
                        found.insert("secret");
                    }
                    None => {}
                }
            }
        }
    }
    found.into_iter().collect()
}

/// Sorted kinds of private details in a text shared without changing it.
pub fn shared_text_findings(text: &str, filters: &Filters, rules: &Rules) -> Vec<&'static str> {
    let mut found: BTreeSet<_> = post_findings_refs(text, None, &[filters])
        .into_iter()
        .collect();
    let unescaped = unescaped(text);
    let cleaned = radio_panels::clean(text, usize::MAX);
    for value in [text, unescaped.as_str(), cleaned.as_str()] {
        found.extend(voice_ingest::anonymize::text_kinds(value, rules));
    }
    found.into_iter().collect()
}

// The text with its JSON escapes read as characters: a model reads them so in any block or prose, and
// only the last block is decoded.
fn unescaped(text: &str) -> String {
    let mut units = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('\\') {
        units.extend(rest[..start].encode_utf16());
        rest = &rest[start + 1..];
        let code = rest
            .strip_prefix('u')
            .and_then(|hex| hex.get(..4))
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u16::from_str_radix(hex, 16).ok());
        let (unit, length) = match (code, rest.as_bytes().first()) {
            (Some(code), _) => (code, 5),
            (None, Some(b'n' | b'r' | b't')) => (u16::from(b' '), 1),
            (None, Some(&c @ (b'\\' | b'/' | b'"'))) => (u16::from(c), 1),
            _ => (u16::from(b'\\'), 0),
        };
        units.push(unit);
        rest = &rest[length..];
    }
    units.extend(rest.encode_utf16());
    String::from_utf16_lossy(&units)
}

/// Refuse private details in a question, background or steer.
pub fn guard_input(text: &str) -> Result<(), String> {
    let mut found = text_findings(text);
    found.extend(text_findings(&radio_panels::clean(text, usize::MAX)));
    found.sort_unstable();
    found.dedup();
    if found.is_empty() {
        Ok(())
    } else {
        Err(crate::text::input_findings(&found))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn shared_text_keeps_every_post_finding_and_checks_all_text_forms() {
        let member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        let filters = Filters::compile(&member.filters).unwrap();
        let rules =
            Rules::from_value(Some(&json!({"terms":["Pebble Freight"]})), Path::new(".")).unwrap();
        let text = "robin@pebble.example.com 212-555-0199 /Users/Robin/notes\n<!-- private -->\nPebble Freight";
        let post = post_findings(text, None, &[filters]);
        assert!(!post.is_empty());
        let filters = Filters::compile(&member.filters).unwrap();
        let shared = shared_text_findings(text, &filters, &rules);
        for kind in post {
            assert!(shared.contains(&kind), "missing {kind}");
        }
        for kind in ["home folder", "private marker", "your term"] {
            assert!(shared.contains(&kind), "missing {kind}");
        }
        assert!(shared.windows(2).all(|pair| pair[0] < pair[1]));
        for text in [r"\u0050ebble Freight", "Pebble\u{7}Freight"] {
            assert!(shared_text_findings(text, &filters, &rules).contains(&"your term"));
        }
    }
}
