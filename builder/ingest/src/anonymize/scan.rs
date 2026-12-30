//! Shared masks and scans, with one line index per scanned text.
use super::{Rules, detect, looser, overlap::Allowed, terms};
use regex::Regex;
use std::{collections::BTreeSet, ops::Range, sync::LazyLock};

const PATTERN_KIND: &str = "your pattern";

pub(super) static BUILTIN_MASKS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    ["git@github.com", "git@gitlab.com", "git@bitbucket.org"]
        .iter()
        .map(|s| Regex::new(&format!("(?i){}", regex::escape(s))).expect("fixed mask"))
        .collect()
});

pub(super) fn mask(text: &str, rules: &Rules, inserted: &[Range<usize>]) -> String {
    mask_with(text, rules, inserted, |allowed| {
        let mut hits: Vec<_> = detect::reaching(text, allowed)
            .map(|(range, _)| range)
            .collect();
        hits.extend(
            term_hits(text, rules)
                .into_iter()
                .filter(|hit| !allowed.holds(hit)),
        );
        hits
    })
}

fn mask_with(
    text: &str,
    rules: &Rules,
    inserted: &[Range<usize>],
    other_hits: impl FnOnce(&Allowed) -> Vec<Range<usize>>,
) -> String {
    let mut masked = text.as_bytes().to_vec();
    for range in inserted {
        masked[range.clone()].fill(b' ');
    }
    let before = masked.clone();
    let mut allowed = Vec::new();
    for pattern in rules.allow.iter().chain(BUILTIN_MASKS.iter()) {
        for (start, end) in terms::matches(text, pattern) {
            masked[start..end].fill(b' ');
            allowed.push(start..end);
        }
    }
    if !allowed.is_empty() {
        let allowed = Allowed::new(allowed);
        let mut hits = other_hits(&allowed);
        for pattern in &rules.patterns {
            hits.extend(pattern.reaching(text, &allowed));
        }
        for hit in hits {
            // Regex assertions look at most one character past either end of a match.
            let start = text[..hit.start]
                .char_indices()
                .next_back()
                .map_or(hit.start, |(offset, _)| offset);
            let end = text[hit.end..]
                .chars()
                .next()
                .map_or(hit.end, |c| hit.end + c.len_utf8());
            masked[start..end].copy_from_slice(&before[start..end]);
        }
    }
    String::from_utf8(masked).expect("space masking preserves utf8")
}

pub(super) fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            text.bytes()
                .enumerate()
                .filter_map(|(i, b)| (b == b'\n').then_some(i + 1)),
        )
        .collect()
}

pub(super) fn scan(
    text: &str,
    rules: &Rules,
    lines: &[usize],
    eof: usize,
    scan_terms: bool,
    found: &mut BTreeSet<(usize, &'static str)>,
) {
    let starts = line_starts(text);
    let mut add = |offset, kind| {
        let index = starts.partition_point(|start| *start <= offset) - 1;
        let line = lines.get(index).copied().unwrap_or(eof);
        found.insert((line, kind));
    };
    for (range, kind) in detect::find(text) {
        add(range.start, kind);
    }
    for pattern in &rules.patterns {
        for m in pattern.find_iter(text) {
            add(m.start, PATTERN_KIND);
        }
    }
    if rules
        .terms
        .iter()
        .any(|t| t.text.chars().any(|c| c.is_alphabetic() && !c.is_ascii()))
    {
        for (offset, c) in text.char_indices() {
            if ('\u{0300}'..='\u{036f}').contains(&c) {
                add(offset, "accent mark");
            }
        }
    }
    if scan_terms {
        term_findings(text, &starts, rules, lines, eof, found);
    }
}

/// Add the person's patterns that only a looser reading finds.
pub(super) fn looser(
    text: &str,
    rules: &Rules,
    inserted: &[Range<usize>],
    lines: &[usize],
    eof: usize,
    found: &mut BTreeSet<(usize, &'static str)>,
) {
    for index in looser::lines(text, rules, inserted) {
        found.insert((lines.get(index).copied().unwrap_or(eof), PATTERN_KIND));
    }
}

fn term_findings(
    text: &str,
    starts: &[usize],
    rules: &Rules,
    lines: &[usize],
    eof: usize,
    found: &mut BTreeSet<(usize, &'static str)>,
) {
    for hit in term_hits(text, rules) {
        let index = starts.partition_point(|offset| *offset <= hit.start) - 1;
        found.insert((lines.get(index).copied().unwrap_or(eof), "your term"));
    }
}

fn narrow(text: &str) -> (String, Vec<usize>) {
    let mut narrowed = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (offset, c) in text.char_indices() {
        if ('\u{ff01}'..='\u{ff5e}').contains(&c) {
            narrowed.push(char::from_u32(c as u32 - 0xfee0).expect("ASCII"));
            offsets.push(offset);
        } else {
            narrowed.push(c);
            offsets.extend(offset..offset + c.len_utf8());
        }
    }
    offsets.push(text.len());
    (narrowed, offsets)
}

fn term_hits(text: &str, rules: &Rules) -> Vec<Range<usize>> {
    let (narrowed, offsets) = narrow(text);
    let mut hits = Vec::new();
    for (copy, narrowed_copy) in [(text, false), (narrowed.as_str(), true)] {
        for term in &rules.terms {
            for (pattern, bounded) in &term.rescans {
                let mut add = |start: usize, end: usize| {
                    hits.push(if narrowed_copy {
                        offsets[start]..offsets[end]
                    } else {
                        start..end
                    });
                };
                for (start, end) in terms::search(copy, pattern, *bounded) {
                    add(start, end);
                }
            }
        }
    }
    hits
}

pub(super) fn kinds(text: &str, rules: &Rules) -> BTreeSet<&'static str> {
    let mut kinds = BTreeSet::new();
    if rules
        .terms
        .iter()
        .any(|t| t.text.chars().any(|c| c.is_alphabetic() && !c.is_ascii()))
        && text.chars().any(|c| ('\u{0300}'..='\u{036f}').contains(&c))
    {
        kinds.insert("accent mark");
    }
    let given = text;
    let text = super::scrub(text);
    let masked = mask(&text, rules, &[]);
    let mut found = BTreeSet::new();
    scan(&masked, rules, &[], 1, true, &mut found);
    kinds.extend(found.into_iter().map(|(_, kind)| kind));
    if !kinds.contains(PATTERN_KIND) && looser_match(given, &text, rules) {
        kinds.insert(PATTERN_KIND);
    }
    kinds
}

/// A hidden character between two words is a gap, and one inside a word is nothing, so both copies are read.
fn looser_match(given: &str, scrubbed: &str, rules: &Rules) -> bool {
    looser::is_match(scrubbed, rules) || (given != scrubbed && looser::is_match(given, rules))
}

pub(super) fn pattern_kind(text: &str, rules: &Rules) -> Option<&'static str> {
    if rules.patterns.is_empty() {
        return None;
    }
    let given = text;
    let text = super::scrub(text);
    let masked = mask_with(&text, rules, &[], |_| Vec::new());
    let written = rules
        .patterns
        .iter()
        .any(|pattern| pattern.is_match(&masked));
    (written || looser_match(given, &text, rules)).then_some(PATTERN_KIND)
}

pub(super) fn private_name(text: &str, rules: &Rules) -> bool {
    !kinds(text, rules).is_empty()
}
