//! The person's patterns and allowed phrases, read past formatting and line wraps.
//!
//! Each looser pattern runs on a plain copy of the text, beside the pattern as written and never instead of it.
//! A looser hit is quiet only when one allowed phrase, read the same way, holds all of it.
use super::{
    Rules,
    overlap::{Allowed, Pattern},
    scan::{BUILTIN_MASKS, line_starts},
    terms,
};
use crate::filters::{compile_loose, plain_copy, visible_start};
use regex::Regex;
use std::{borrow::Cow, cell::LazyCell, ops::Range};

/// A list may hold 500 patterns, so each gets less room than a member's two filters do.
const SIZE_LIMIT: usize = 10 << 20;
const DFA_SIZE_LIMIT: usize = 2 << 20;

/// An allowed phrase is at most 200 characters, so a hit much longer than one is padded with marks.
const LONGEST_HELD: usize = 1 << 10;

/// An allowed phrase as it reads in a plain copy, and its looser form.
pub(super) struct Allow {
    written: Option<Regex>,
    looser: Option<Regex>,
}

pub(super) struct Looser {
    pattern: Pattern,
    /// Whether the underscores at a hit's ends can only be the ones Markdown puts around a phrase.
    trims_underscores: bool,
}

impl Looser {
    pub fn new(source: &str) -> Option<Self> {
        let first = compile_loose(source, SIZE_LIMIT, DFA_SIZE_LIMIT).regex?;
        Some(Self {
            pattern: Pattern::from_regex(first, true, SIZE_LIMIT).ok()?,
            trims_underscores: !can_match_underscore(source),
        })
    }
}

/// Errs towards yes: a hit is then reported with its underscores, never quieted without them.
fn can_match_underscore(source: &str) -> bool {
    source.contains(['_', '.', '['])
        || ["\\w", "\\S", "\\D", "\\p", "\\P", "\\x", "\\u", "\\U"]
            .iter()
            .any(|atom| source.contains(atom))
}

impl Allow {
    pub fn new(phrase: &str) -> Self {
        let plain = regex::escape(&plain_copy(phrase));
        Self {
            written: regex::RegexBuilder::new(&plain)
                .case_insensitive(true)
                .size_limit(SIZE_LIMIT)
                .build()
                .ok(),
            looser: compile_loose(&plain, SIZE_LIMIT, DFA_SIZE_LIMIT).regex,
        }
    }

    fn ranges(&self, plain: &str) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        if let Some(pattern) = &self.written {
            ranges.extend(terms::matches(plain, pattern).map(|(start, end)| start..end));
        }
        if let Some(pattern) = &self.looser {
            // A looser match can be as long as the text, so it is not searched again from each of its characters.
            ranges.extend(
                pattern
                    .find_iter(plain)
                    .map(|hit| hit.range())
                    .filter(|hit| terms::at_boundary(plain, hit)),
            );
        }
        ranges
    }
}

/// The lines, from 0, where a looser hit starts. `inserted` holds the anonymizer's own placeholders.
pub(super) fn lines(text: &str, rules: &Rules, inserted: &[Range<usize>]) -> Vec<usize> {
    if rules.looser.is_empty() {
        return vec![];
    }
    // No looser gap crosses two line breaks, so a placeholder joins nothing. A lone \r is not a line here.
    let text = if inserted.is_empty() {
        Cow::Borrowed(text)
    } else {
        let mut bytes = text.as_bytes().to_vec();
        for range in inserted {
            bytes[range.clone()].fill(b'\r');
        }
        Cow::Owned(String::from_utf8(bytes).expect("placeholders are whole characters"))
    };
    let plain = plain_copy(&text);
    let starts = line_starts(&plain);
    hits(&plain, rules)
        .map(|start| starts.partition_point(|line| *line <= start) - 1)
        .collect()
}

pub(super) fn is_match(text: &str, rules: &Rules) -> bool {
    !rules.looser.is_empty() && hits(&plain_copy(text), rules).next().is_some()
}

fn hits<'a>(plain: &'a str, rules: &'a Rules) -> impl Iterator<Item = usize> + 'a {
    let allowed = LazyCell::new(|| {
        Allowed::new(
            rules
                .looser_allow
                .iter()
                .flat_map(|allow| allow.ranges(plain))
                .chain(BUILTIN_MASKS.iter().flat_map(|pattern| {
                    terms::matches(plain, pattern).map(|(start, end)| start..end)
                }))
                .collect(),
        )
    });
    rules.looser.iter().flat_map(move |looser| {
        looser
            .pattern
            .reaching_past(
                plain,
                |hit| {
                    if looser.trims_underscores {
                        without_underscores(plain, hit)
                    } else {
                        hit.clone()
                    }
                },
                |hit| allowed.holds(hit),
                LONGEST_HELD,
            )
            .into_iter()
            .map(|hit| visible_start(plain, &hit))
            .collect::<Vec<_>>()
    })
}

fn without_underscores(text: &str, hit: &Range<usize>) -> Range<usize> {
    let shown = text[hit.clone()].trim_matches('_');
    if shown.is_empty() {
        return hit.clone();
    }
    let start = hit.end - text[hit.clone()].trim_start_matches('_').len();
    start..start + shown.len()
}
