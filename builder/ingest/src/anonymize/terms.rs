use super::{Mapping, Rules};
use regex::{Regex, RegexBuilder};
use std::ops::Range;
use std::sync::LazyLock;

pub(super) fn has_letter_or_digit(s: &str) -> bool {
    static LETTER_OR_DIGIT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]").expect("valid letter or digit regex"));
    LETTER_OR_DIGIT.is_match(s)
}

pub(super) struct Term {
    pub text: String,
    pub kind: String,
    pub exact: Regex,
    pub rescans: Vec<(Regex, bool)>,
}
pub(super) fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
impl Term {
    pub fn new(text: &str, kind: &str) -> Result<Self, regex::Error> {
        let compile = |pattern: &str| {
            RegexBuilder::new(pattern)
                .case_insensitive(true)
                .size_limit(1 << 20)
                .build()
        };
        let words = |value: &str| {
            value
                .split_whitespace()
                .filter(|word| has_letter_or_digit(word))
                .map(regex::escape)
                .collect::<Vec<_>>()
        };
        let exact = compile(&words(text).join(r"[^\p{L}\p{N}\n]+"))?;
        let mut rescans = Vec::new();
        let lowercase = text.to_lowercase();
        let folded = lowercase.replace('ß', "ss");
        let mut variants = vec![(text, false)];
        if lowercase.contains("ss") || lowercase != folded {
            variants = vec![(folded.as_str(), true)];
            if text != folded {
                variants.push((text, false));
            }
        }
        for (variant, fold_sharp_s) in variants {
            let escape = |piece: &str| {
                let escaped = regex::escape(piece);
                if fold_sharp_s {
                    escaped.replace("ss", "(?:ss|ß)")
                } else {
                    escaped
                }
            };
            let pattern = variant
                .split_whitespace()
                .filter(|word| has_letter_or_digit(word))
                .map(escape)
                .collect::<Vec<_>>()
                .join(r"[^\p{L}\p{N}]+");
            rescans.push((compile(&pattern)?, true));
            let runs: Vec<_> = variant
                .split(|c: char| !c.is_alphanumeric())
                .filter(|run| !run.is_empty())
                .collect();
            if runs.iter().map(|run| run.chars().count()).sum::<usize>() >= 4 {
                let pattern = runs
                    .iter()
                    .map(|run| escape(run))
                    .collect::<Vec<_>>()
                    .join(r"[^\p{L}\p{N}]*");
                rescans.push((compile(&pattern)?, false));
            }
        }
        Ok(Self {
            text: text.into(),
            kind: kind.into(),
            exact,
            rescans,
        })
    }
}
/// Whether no letter or digit touches either end.
pub(super) fn at_boundary(text: &str, range: &Range<usize>) -> bool {
    !text[..range.start]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
        && !text[range.end..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric)
}

pub(super) fn matches<'a>(
    text: &'a str,
    re: &'a Regex,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    search(text, re, true)
}

pub(super) fn search<'a>(
    text: &'a str,
    re: &'a Regex,
    bounded: bool,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let mut offset = 0;
    std::iter::from_fn(move || {
        while offset < text.len() {
            let m = re.find_at(text, offset)?;
            let at_boundary = at_boundary(text, &m.range());
            // Advance even after an empty match; literals and terms are nonempty by validation.
            offset = m.start() + text[m.start()..].chars().next()?.len_utf8();
            if !bounded || at_boundary {
                return Some((m.start(), m.end()));
            }
        }
        None
    })
}

pub(super) fn replace(
    text: &str,
    rules: &Rules,
    mapping: &mut Mapping,
) -> (String, Vec<Range<usize>>) {
    let mut found = vec![];
    for (index, term) in rules.terms.iter().enumerate() {
        for (start, end) in matches(text, &term.exact) {
            found.push((start, end, index));
        }
    }
    found.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let mut out = String::new();
    let mut inserted = Vec::new();
    let mut offset = 0;
    for (start, end, index) in found {
        if start < offset {
            continue;
        }
        out.push_str(&text[offset..start]);
        let term = &rules.terms[index];
        let placeholder_start = out.len();
        out.push_str(&mapping.placeholder(&term.kind, &term.text));
        inserted.push(placeholder_start..out.len());
        offset = end;
    }
    out.push_str(&text[offset..]);
    (out, inserted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounded(term: &Term) -> Vec<&str> {
        std::iter::once(term.exact.as_str())
            .chain(
                term.rescans
                    .iter()
                    .filter(|(_, bounded)| *bounded)
                    .map(|(pattern, _)| pattern.as_str()),
            )
            .collect()
    }

    #[test]
    fn letterless_words_are_left_out_of_bounded_patterns() {
        // A leading letterless word makes matches restart at every character in a long run of it.
        for text in ["- Rowan", "\u{0903} Rowan"] {
            let term = Term::new(text, "term").unwrap();
            assert_eq!(
                bounded(&term),
                bounded(&Term::new("Rowan", "term").unwrap()),
                "{text:?}"
            );
        }
    }

    #[test]
    fn term_patterns_stay_small() {
        // regex 1.13.1, largest pattern now / with 1425860 reverted: three-run 97128 / 764000, 12-word 532152 / 4206264.
        for (text, limit) in [
            ("zindle7-vorpet-glimnar", 1 << 18),
            (
                "zindle vorpet glimnar frindle plomvek snorbil drempik flontra brelvic quarnet spindal wexnor",
                1 << 20,
            ),
        ] {
            let term = Term::new(text, "term")
                .unwrap_or_else(|error| panic!("term {text:?} failed to build: {error}"));
            for re in std::iter::once(&term.exact).chain(term.rescans.iter().map(|(re, _)| re)) {
                let result = RegexBuilder::new(re.as_str())
                    .case_insensitive(true)
                    .size_limit(limit)
                    .build();
                assert!(
                    result.is_ok(),
                    "term {text:?}, pattern {:?}: {result:?}",
                    re.as_str()
                );
            }
        }
    }
}
