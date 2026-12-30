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
    let unescaped = unescaped(text, false);
    let mut found = BTreeSet::new();
    for value in [text, decoded.as_str(), unescaped.as_str()] {
        found.extend(text_findings(value));
        let scrubbed = scrub(value);
        let forwarded = forwarded(value);
        for filter in filters {
            for checked in [value, scrubbed.as_str(), forwarded.as_str()] {
                found.extend(filter_kind(checked, filter));
            }
        }
    }
    found.into_iter().collect()
}

fn filter_kind(text: &str, filter: &Filters) -> Option<&'static str> {
    match filter.kind(text) {
        Some(Kind::Personal) => Some("private"),
        Some(Kind::Secret) => Some("secret"),
        None => None,
    }
}

// Only filters and the person's patterns read this copy; joining lines joins unrelated numbers. A looser
// pattern leaves a digit's side as written (`ref > \d{4}`), and the two copies below take its mark out.
fn single_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Only filters and the person's patterns read this copy. Their looser forms don't cross a slash, a bar or
// the mark of a comment, a heading or a list item; this copy does. Keep number separators unchanged.
fn filter_reading(text: &str) -> String {
    static SEPARATORS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\s>#*_~`|/\\-]+").expect("fixed filter separators"));
    SEPARATORS
        .replace_all(text, |captures: &regex::Captures<'_>| {
            let matched = captures.get(0).expect("separator match");
            let before = text[..matched.start()].chars().next_back();
            let after = text[matched.end()..].chars().next();
            if before.is_some_and(char::is_numeric) && after.is_some_and(char::is_numeric) {
                matched.as_str().to_owned()
            } else {
                " ".to_owned()
            }
        })
        .into_owned()
}

// Take off markup while keeping a filter or pattern's own #, hyphen, slash and inner underscore.
fn undecorated(text: &str) -> String {
    static MARKUP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[*`~|>_]").expect("fixed markup marks"));
    let undecorated = MARKUP.replace_all(text, |captures: &regex::Captures<'_>| {
        let matched = captures.get(0).expect("markup match");
        let before = text[..matched.start()].chars().next_back();
        let after = text[matched.end()..].chars().next();
        if matched.as_str() == "_"
            && before.is_some_and(char::is_alphanumeric)
            && after.is_some_and(char::is_alphanumeric)
        {
            "_"
        } else {
            " "
        }
    });
    single_spaced(&undecorated)
}

fn plain_marks(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{2019}' | '\u{2018}' | '\u{02bc}' => '\'',
            '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' => '-',
            _ => c,
        })
        .collect()
}

// Read wrapped words and phone numbers without joining separate lines of numbers or paragraphs.
fn unwrapped(text: &str, keep_hyphen: bool) -> String {
    static BREAKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[ \t]*\r?\n[ \t>]*").expect("fixed line breaks"));
    static HYPHEN_BREAKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"([\p{L}\p{N}])-\n").expect("fixed hyphen breaks"));
    let text = BREAKS.replace_all(text, "\n");
    HYPHEN_BREAKS
        .replace_all(&text, |captures: &regex::Captures<'_>| {
            let matched = captures.get(0).expect("hyphen break match");
            let before = captures[1].chars().next().expect("letter or digit");
            match text[matched.end()..].chars().next() {
                Some(after) if after.is_alphanumeric() => {
                    if !keep_hyphen && before.is_alphabetic() && after.is_alphabetic() {
                        before.to_string()
                    } else {
                        format!("{before}-")
                    }
                }
                _ => matched.as_str().to_owned(),
            }
        })
        .into_owned()
}

/// Sorted kinds of private details in a text shared without changing it.
/// Check full-length forms because the panel guard cuts its cleaned copy at 8,000 characters.
/// Check every reading beside the others; none replaces another, because a filter may hold
/// the very mark another reading takes out.
pub fn shared_text_findings(text: &str, filters: &Filters, rules: &Rules) -> Vec<&'static str> {
    let mut found: BTreeSet<_> = post_findings_refs(text, None, &[filters])
        .into_iter()
        .collect();
    let unescaped = unescaped(text, false);
    let json_unescaped = self::unescaped(text, true);
    let mut inputs = BTreeSet::new();
    for input in [text, unescaped.as_str(), json_unescaped.as_str()] {
        inputs.insert(input.to_owned());
        inputs.insert(plain_marks(input));
    }
    let mut forms = BTreeSet::new();
    for form in &inputs {
        let control_stripped: String = form
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
            .collect();
        let invisible_spaced = voice_ingest::anonymize::space_invisibles(form);
        let scrubbed = scrub(form);
        let joined = unwrapped(form, false);
        let hyphen_kept = unwrapped(form, true);
        let scrubbed_joined = unwrapped(&scrubbed, false);
        let scrubbed_hyphen_kept = unwrapped(&scrubbed, true);
        let invisible_spaced_joined = unwrapped(&invisible_spaced, false);
        let invisible_spaced_hyphen_kept = unwrapped(&invisible_spaced, true);
        for value in [
            form,
            control_stripped.as_str(),
            invisible_spaced.as_str(),
            joined.as_str(),
            hyphen_kept.as_str(),
            scrubbed_joined.as_str(),
            scrubbed_hyphen_kept.as_str(),
            invisible_spaced_joined.as_str(),
            invisible_spaced_hyphen_kept.as_str(),
        ] {
            forms.insert(value.to_owned());
            forms.insert(scrub(value));
            forms.insert(radio_panels::clean(value, usize::MAX));
            forms.insert(radio_panels::clean(&scrub(value), usize::MAX));
            forms.insert(scrub(&radio_panels::clean(value, usize::MAX)));
        }
    }
    let mut readings = BTreeSet::new();
    for value in forms {
        found.extend(text_findings(&value));
        found.extend(voice_ingest::anonymize::text_kinds(&value, rules));
        found.extend(filter_kind(&value, filters));
        readings.insert(single_spaced(&value));
        readings.insert(filter_reading(&value));
        readings.insert(undecorated(&value));
    }
    for reading in readings {
        found.extend(filter_kind(&reading, filters));
        found.extend(voice_ingest::anonymize::pattern_kind(&reading, rules));
    }
    found.into_iter().collect()
}

// The text with its JSON escapes read as characters: a model reads them so in any block or prose, and
// only the last block is decoded.
fn unescaped(text: &str, decode_controls: bool) -> String {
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
            (None, Some(b'b')) if decode_controls => (8, 1),
            (None, Some(b'f')) if decode_controls => (12, 1),
            (None, Some(b'n')) if decode_controls => (10, 1),
            (None, Some(b'r')) if decode_controls => (13, 1),
            (None, Some(b't')) if decode_controls => (9, 1),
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
    fn full_length_finding(tail: &str, kind: &str) {
        let mut member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        member.filters.personal = "hidden family detail".into();
        let filters = Filters::compile(&member.filters).unwrap();
        let rules =
            Rules::from_value(Some(&json!({"terms":["Pebble Freight"]})), Path::new(".")).unwrap();
        let text = format!("{} {tail}", "z".repeat(8001));
        assert!(
            shared_text_findings(&text, &filters, &rules).contains(&kind),
            "missing {kind}"
        );
    }

    #[test]
    fn shared_text_checks_full_length_control_stripped_email() {
        full_length_finding("robin\u{7}@pebble.com", "email");
    }

    #[test]
    fn shared_text_checks_full_length_cleaned_personal_filter() {
        full_length_finding("hidden family\u{2028}detail", "private");
    }

    #[test]
    fn shared_text_checks_full_length_cleaned_word_separator() {
        full_length_finding("hidden family\u{200b}detail", "private");
    }

    #[test]
    fn shared_text_checks_full_length_scrubbed_then_cleaned_personal_filter() {
        // Stripping the control would join words; cleaning it must keep their separator.
        full_length_finding("hidden\u{7}fam\u{200b}ily\u{2028}detail", "private");
    }

    #[test]
    fn shared_text_checks_full_length_unescaped_cleaned_personal_filter() {
        full_length_finding(r"hidden family\u2028detail", "private");
    }

    #[test]
    fn shared_text_checks_full_length_unescaped_control_stripped_term() {
        full_length_finding(r"Peb\u0007ble Freight", "your term");
    }

    #[test]
    fn post_findings_keeps_backslash_b_in_ordinary_code() {
        let member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        let filters = Filters::compile(&member.filters).unwrap();
        assert!(post_findings(r"sed 's/\bfoo\b/bar/g'", None, &[filters]).is_empty());
    }

    #[test]
    fn post_findings_keeps_backslash_b_after_an_escaped_drive_colon() {
        let member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        let filters = Filters::compile(&member.filters).unwrap();
        assert!(post_findings(r"C\u003a\build", None, &[filters]).contains(&"path"));
    }

    #[test]
    fn shared_text_keeps_line_breaks_between_short_numbers() {
        let member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        let filters = Filters::compile(&member.filters).unwrap();
        let rules = Rules::from_value(None, Path::new(".")).unwrap();
        assert!(shared_text_findings("Order 1234\n5678 trees", &filters, &rules).is_empty());
    }
}
