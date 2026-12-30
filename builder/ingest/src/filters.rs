mod loose;

use regex::{Regex, RegexBuilder};
use std::{borrow::Cow, collections::BTreeMap};
use voice_core::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Personal,
    Secret,
}
impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Secret => "secret",
        }
    }
}

pub struct Filters {
    excluded: Regex,
    personal: Filter,
    secret: Filter,
    pasted: Vec<String>,
}
struct Filter {
    raw: Regex,
    loose: Loose,
}
impl Filter {
    fn compile(key: &str, pattern: &str) -> Result<Self> {
        Ok(Self {
            raw: compile(key, pattern)?,
            loose: compile_loose(pattern, 100 << 20, 32 << 20),
        })
    }
    fn is_match(&self, copies: &Copies<'_>) -> bool {
        self.raw.is_match(copies.text)
            || copies.shown.as_ref().is_some_and(|t| self.raw.is_match(t))
            || self
                .loose
                .regex
                .as_ref()
                .is_some_and(|p| p.is_match(&copies.plain))
    }
}

/// A text as it stands beside the copies the filters also read. Every copy keeps the text's lines.
struct Copies<'a> {
    text: &'a str,
    /// The text with its hidden characters taken out, when it has any: a number's shape, a key or an
    /// address is only read as written, so a hidden character inside one would hide it.
    shown: Option<String>,
    plain: Cow<'a, str>,
}
impl<'a> Copies<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            shown: text
                .contains(loose::hidden)
                .then(|| text.replace(loose::hidden, "")),
            plain: plain_copy(text),
        }
    }
}

impl Filters {
    pub fn compile(filters: &voice_core::member::Filters) -> Result<Self> {
        Ok(Self {
            excluded: compile("excluded_folders", &filters.excluded_folders)?,
            personal: Filter::compile("personal", &filters.personal)?,
            secret: Filter::compile("secret", &filters.secret)?,
            pasted: filters.pasted_prefixes.clone(),
        })
    }
    pub fn excluded(&self, folder_name: &str) -> bool {
        self.excluded.is_match(folder_name)
    }
    pub fn pasted_prefixes(&self) -> &[String] {
        &self.pasted
    }
    /// The fields with a part that Voice can't loosen, so it is only read as it is written.
    pub fn only_as_written(&self) -> Vec<&'static str> {
        [("personal", &self.personal), ("secret", &self.secret)]
            .into_iter()
            .filter_map(|(key, filter)| (!filter.loose.whole).then_some(key))
            .collect()
    }
    pub fn kind(&self, text: &str) -> Option<Kind> {
        let copies = Copies::new(text);
        if self.secret.is_match(&copies) {
            Some(Kind::Secret)
        } else if self.personal.is_match(&copies) {
            Some(Kind::Personal)
        } else {
            None
        }
    }
    pub fn lines(&self, text: &str) -> Vec<(usize, Kind)> {
        let copies = Copies::new(text);
        let mut found = BTreeMap::new();
        for (kind, filter) in [
            (Kind::Personal, &self.personal),
            (Kind::Secret, &self.secret),
        ] {
            raw_lines(&mut found, kind, &filter.raw, text);
            if let Some(shown) = &copies.shown {
                raw_lines(&mut found, kind, &filter.raw, shown);
            }
            if let Some(pattern) = &filter.loose.regex {
                loose_lines(&mut found, kind, pattern, &copies.plain);
            }
        }
        found.into_iter().collect()
    }
}

/// The copy of a text that a looser pattern is made for. It keeps the text's newlines.
pub(crate) fn plain_copy(text: &str) -> Cow<'_, str> {
    let plain = loose::plain(text);
    if plain == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(plain)
    }
}

/// A pattern's looser form, to run on a plain copy beside the pattern as written, never instead of it.
pub(crate) struct Loose {
    pub regex: Option<Regex>,
    /// False when an alternative has no looser form because Voice can't read it or it is too long.
    pub whole: bool,
}

pub(crate) fn compile_loose(pattern: &str, size_limit: usize, dfa_size_limit: usize) -> Loose {
    let build = |pattern: &str| {
        RegexBuilder::new(pattern)
            .case_insensitive(true)
            .size_limit(size_limit)
            .dfa_size_limit(dfa_size_limit)
            .build()
            .ok()
    };
    let loosened = loose::loosen(pattern);
    let Some(joined) = loosened.joined() else {
        return Loose {
            regex: None,
            whole: !loosened.unread,
        };
    };
    if let Some(regex) = build(&joined) {
        return Loose {
            regex: Some(regex),
            whole: !loosened.unread,
        };
    }
    let kept = loose::Loosened {
        alternatives: loosened
            .alternatives
            .into_iter()
            .filter(|part| build(part).is_some())
            .collect(),
        unread: true,
    };
    Loose {
        regex: kept.joined().and_then(|joined| build(&joined)),
        whole: false,
    }
}

/// Where a looser hit's own words start: a match can begin in the marks before them.
pub(crate) fn visible_start(plain: &str, hit: &std::ops::Range<usize>) -> usize {
    hit.start
        + plain[hit.clone()]
            .char_indices()
            .find(|&(_, c)| !" \n\r\x01>*_~`\\-".contains(c))
            .map_or(0, |(offset, _)| offset)
}

struct LineCounter {
    offset: usize,
    line: usize,
}
impl LineCounter {
    fn new() -> Self {
        Self { offset: 0, line: 1 }
    }

    fn advance(&mut self, text: &str, position: usize) -> usize {
        self.line += text.as_bytes()[self.offset..position]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        self.offset = position;
        self.line
    }
}

fn raw_lines(found: &mut BTreeMap<usize, Kind>, kind: Kind, pattern: &Regex, text: &str) {
    let mut counter = LineCounter::new();
    for hit in pattern.find_iter(text) {
        found.insert(counter.advance(text, hit.start()), kind);
    }
}

fn loose_lines(found: &mut BTreeMap<usize, Kind>, kind: Kind, pattern: &Regex, text: &str) {
    let mut counter = LineCounter::new();
    let mut search = 0;
    while let Some(hit) = pattern.find_at(text, search) {
        let start = visible_start(text, &hit.range());
        found.insert(counter.advance(text, start), kind);
        // Do not search the same long, cross-line hit again from every line.
        if hit.as_str().contains('\n') {
            search = hit.end();
            continue;
        }
        // Keep the full haystack so word boundaries still see the preceding character.
        let Some(newline) = text.as_bytes()[start..].iter().position(|&b| b == b'\n') else {
            break;
        };
        search = start + newline + 1;
    }
}

fn compile(key: &str, pattern: &str) -> Result<Regex> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .map_err(|_| Error::Invalid(format!("member config: filters.{key} is not a valid regex, or it uses look-around or a backreference, which Voice can't read")))
}

/// Check a private filter with the same regex builder used at runtime.
pub fn check_pattern(key: &str, pattern: &str) -> Result<()> {
    let regex = compile(key, pattern)?;
    if regex.is_match("") {
        return Err(Error::Invalid(format!(
            "member config: filters.{key} matches empty text, so it would match everything"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixup3_check_pattern_refuses_empty_matches() {
        let results = ["(?:)", "a*", "secret"]
            .map(|pattern| check_pattern("secret", pattern).map_err(|error| error.to_string()));
        let message =
            "member config: filters.secret matches empty text, so it would match everything";
        assert_eq!(results, [Err(message.into()), Err(message.into()), Ok(())]);
    }
}

#[cfg(test)]
mod loose_tests {
    use super::loose::{loosen, plain};

    #[test]
    fn shared_pattern_table() {
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/fixtures/loose_patterns.json")).unwrap();
        assert!(rows.len() >= 25);
        let mut differences = vec![];
        for row in rows {
            let pattern = row["pattern"].as_str().unwrap();
            let expected = row["loose"].as_str();
            let actual = loosen(pattern).joined();
            if actual.as_deref() != expected {
                differences.push(pattern.to_owned());
            }
        }
        assert!(differences.is_empty(), "table rows differ: {differences:?}");
    }

    #[test]
    fn plain_normalizes_without_changing_newline_count() {
        let text = "a\r\nb\rc\u{b}d\u{c}e\u{85}f\u{2028}g\u{2029}\n\t\u{a0}‘’ʼ‐‑‒–—―−！Ａｚ９";
        assert_eq!(plain(text), "a\nb\rc\rd\re\rf\rg\r\n  '''-------!Az9");
        for c in (0..=0x10ffff).filter_map(char::from_u32) {
            if crate::anonymize::invisible(c)
                || matches!(c, '\u{2800}' | '\u{fff9}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{e0080}'..='\u{e00ff}')
                || (c.is_control()
                    && !matches!(c, '\n' | '\r' | '\t' | '\u{b}' | '\u{c}' | '\u{85}'))
            {
                assert_eq!(plain(&c.to_string()), "\x01");
            }
        }
        assert_eq!(plain("unchanged\nwords"), "unchanged\nwords");
    }

    #[test]
    fn a_part_too_long_for_its_looser_form_is_not_whole() {
        use super::compile_loose;
        for (pattern, found, whole) in [
            ("maple orchard", true, true),
            (r"\d{3}-\d{4}", false, true),
            ("maple orchard|(?:birch grove){40}", true, false),
            ("(?:birch grove){40}", false, false),
        ] {
            let loose = compile_loose(pattern, 1 << 18, 1 << 20);
            assert_eq!(loose.regex.is_some(), found, "{pattern}");
            assert_eq!(loose.whole, whole, "{pattern}");
        }
    }
}
