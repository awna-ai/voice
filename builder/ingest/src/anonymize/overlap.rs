//! Find private matches that reach outside a single allowed phrase.
use regex::{Regex, RegexBuilder};
use regex_automata::{Anchored, Input, MatchKind, meta, util::syntax};
use std::ops::Range;

pub(super) struct Allowed {
    ranges: Vec<Range<usize>>,
}

impl Allowed {
    pub fn new(mut ranges: Vec<Range<usize>>) -> Self {
        ranges.sort_by_key(|range| range.start);
        let mut end = 0;
        for range in &mut ranges {
            end = end.max(range.end);
            range.end = end;
        }
        Self { ranges }
    }

    pub fn holds(&self, hit: &Range<usize>) -> bool {
        let index = self
            .ranges
            .partition_point(|range| range.start <= hit.start);
        index > 0 && self.ranges[index - 1].end >= hit.end
    }
}

pub(super) struct Pattern {
    first: Regex,
    longest: meta::Regex,
}

impl Pattern {
    pub fn new(source: &str, case_insensitive: bool, size_limit: usize) -> Result<Self, ()> {
        let first = RegexBuilder::new(source)
            .case_insensitive(case_insensitive)
            .size_limit(size_limit)
            .build()
            .map_err(|_| ())?;
        let longest = meta::Regex::builder()
            .configure(
                meta::Regex::config()
                    .nfa_size_limit(Some(size_limit))
                    .match_kind(MatchKind::All),
            )
            .syntax(syntax::Config::new().case_insensitive(case_insensitive))
            .build(source)
            .map_err(|_| ())?;
        Ok(Self { first, longest })
    }

    pub fn find_iter<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
        self.first.find_iter(text).map(|hit| hit.range())
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.first.is_match(text)
    }

    /// Only a hit held by one allowed range can hide another match: every other hit
    /// is already a finding. Revisit starts inside held hits, taking the longest
    /// match at each start, which reaches outside if any match at that start does.
    pub fn reaching(&self, text: &str, allowed: &Allowed) -> Vec<Range<usize>> {
        let mut hits = Vec::new();
        for hit in self.find_iter(text) {
            if !allowed.holds(&hit) {
                hits.push(hit);
                continue;
            }
            for start in std::iter::once(hit.start).chain(
                text[hit.clone()]
                    .char_indices()
                    .skip(1)
                    .map(|(offset, _)| hit.start + offset),
            ) {
                let input = Input::new(text)
                    .span(start..text.len())
                    .anchored(Anchored::Yes);
                if let Some(found) = self.longest.find(input) {
                    let range = found.range();
                    if !allowed.holds(&range) {
                        hits.push(range);
                    }
                }
            }
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_range_must_hold_the_whole_hit() {
        let allowed = Allowed::new(vec![5..9, 0..5, 1..3]);
        assert!(allowed.holds(&(2..5)));
        assert!(allowed.holds(&(5..9)));
        assert!(!allowed.holds(&(2..9)));
        assert!(!allowed.holds(&(0..10)));
        assert!(!Allowed::new(vec![]).holds(&(0..0)));
    }

    #[test]
    fn reaching_agrees_with_exhaustive_slices() {
        for source in [
            "a|ab", "ab|a", "a|ba", "ba|a", "a+?", "a+", "ab?", "a*?", "",
        ] {
            let pattern = Pattern::new(source, false, 1 << 20).unwrap();
            let whole = Regex::new(&format!(r"\A(?:{source})\z")).unwrap();
            for len in 0..=7 {
                for mut number in 0..3usize.pow(len as u32) {
                    let text: String = (0..len)
                        .map(|_| {
                            let c = ['a', 'b', ' '][number % 3];
                            number /= 3;
                            c
                        })
                        .collect();
                    let mut matches = Vec::new();
                    for start in 0..=len {
                        for end in start..=len {
                            if whole.is_match(&text[start..end]) {
                                matches.push(start..end);
                            }
                        }
                    }
                    for start in 0..len {
                        for end in start + 1..=len.min(start + 4) {
                            let allowed = Allowed::new(std::iter::once(start..end).collect());
                            let expected = matches.iter().any(|hit| !allowed.holds(hit));
                            assert_eq!(
                                !pattern.reaching(&text, &allowed).is_empty(),
                                expected,
                                "pattern {source:?}, text {text:?}, allow {start}..{end}"
                            );
                        }
                    }
                }
            }
        }
    }
}
