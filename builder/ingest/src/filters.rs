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
    personal: Regex,
    secret: Regex,
    personal_loose: Option<Regex>,
    secret_loose: Option<Regex>,
    pasted: Vec<String>,
}
impl Filters {
    pub fn compile(filters: &voice_core::member::Filters) -> Result<Self> {
        Ok(Self {
            excluded: compile("excluded_folders", &filters.excluded_folders)?,
            personal: compile("personal", &filters.personal)?,
            secret: compile("secret", &filters.secret)?,
            personal_loose: compile_loose(&filters.personal),
            secret_loose: compile_loose(&filters.secret),
            pasted: filters.pasted_prefixes.clone(),
        })
    }
    pub fn excluded(&self, folder_name: &str) -> bool {
        self.excluded.is_match(folder_name)
    }
    pub fn pasted_prefixes(&self) -> &[String] {
        &self.pasted
    }
    pub fn kind(&self, text: &str) -> Option<Kind> {
        let plain = plain_copy(text);
        if self.secret.is_match(text)
            || self
                .secret_loose
                .as_ref()
                .is_some_and(|p| p.is_match(&plain))
        {
            Some(Kind::Secret)
        } else if self.personal.is_match(text)
            || self
                .personal_loose
                .as_ref()
                .is_some_and(|p| p.is_match(&plain))
        {
            Some(Kind::Personal)
        } else {
            None
        }
    }
    pub fn lines(&self, text: &str) -> Vec<(usize, Kind)> {
        let plain = plain_copy(text);
        let mut found = BTreeMap::new();
        for (kind, raw, loose) in [
            (Kind::Personal, &self.personal, &self.personal_loose),
            (Kind::Secret, &self.secret, &self.secret_loose),
        ] {
            raw_lines(&mut found, kind, raw, text);
            if let Some(pattern) = loose {
                loose_lines(&mut found, kind, pattern, &plain);
            }
        }
        found.into_iter().collect()
    }
}

fn plain_copy(text: &str) -> Cow<'_, str> {
    let plain = loose::plain(text);
    if plain == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(plain)
    }
}

fn compile_loose(pattern: &str) -> Option<Regex> {
    fn build(pattern: &str) -> Option<Regex> {
        RegexBuilder::new(pattern)
            .case_insensitive(true)
            .size_limit(100 * 1024 * 1024)
            .dfa_size_limit(32 * 1024 * 1024)
            .build()
            .ok()
    }
    let joined = loose::loosen(pattern)?;
    build(&joined).or_else(|| {
        let alternatives: Vec<_> = loose::loosen_alternatives(pattern)
            .into_iter()
            .filter(|part| build(part).is_some())
            .map(|part| format!("(?:{part})"))
            .collect();
        if alternatives.is_empty() {
            None
        } else {
            build(&alternatives.join("|"))
        }
    })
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
        let leading = hit
            .as_str()
            .char_indices()
            .find(|&(_, c)| !" \n\r\x01>*_~`\\-".contains(c))
            .map_or(0, |(offset, _)| offset);
        let start = hit.start() + leading;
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
            let actual = loosen(pattern);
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
}
