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
        Self::from_regex(first, case_insensitive, size_limit)
    }

    /// The regex must have been built with the same `case_insensitive`.
    pub fn from_regex(first: Regex, case_insensitive: bool, size_limit: usize) -> Result<Self, ()> {
        let longest = meta::Regex::builder()
            .configure(
                meta::Regex::config()
                    .nfa_size_limit(Some(size_limit))
                    .match_kind(MatchKind::All),
            )
            .syntax(syntax::Config::new().case_insensitive(case_insensitive))
            .build(first.as_str())
            .map_err(|_| ())?;
        Ok(Self { first, longest })
    }

    pub fn find_iter<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
        self.first.find_iter(text).map(|hit| hit.range())
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.first.is_match(text)
    }

    /// Only held hits are looked into again: every other hit is returned as it is.
    /// Revisit their character starts and ends: find_iter also skips an empty match
    /// touching the previous match. The longest match reaches outside if any does.
    pub fn reaching(&self, text: &str, allowed: &Allowed) -> Vec<Range<usize>> {
        self.reaching_past(text, Range::clone, |hit| allowed.holds(hit), usize::MAX)
    }

    /// As `reaching`, for a pattern that takes in marks around a hit. `own` is the hit without them: only that
    /// has to be held, and no match may start in the marks but at the first of them, on either side. A hit of more than
    /// `longest` bytes is never held: looking into it again takes time in step with the square of its length.
    pub fn reaching_past(
        &self,
        text: &str,
        own: impl Fn(&Range<usize>) -> Range<usize>,
        held: impl Fn(&Range<usize>) -> bool,
        longest: usize,
    ) -> Vec<Range<usize>> {
        let mut hits = Vec::new();
        for hit in self.find_iter(text) {
            let inner = own(&hit);
            if hit.len() > longest || !held(&inner) {
                hits.push(hit);
                continue;
            }
            for start in std::iter::once(hit.start)
                .chain(
                    text[inner.clone()]
                        .char_indices()
                        .map(|(offset, _)| inner.start + offset),
                )
                .chain([inner.end, hit.end])
            {
                let input = Input::new(text)
                    .span(start..text.len())
                    .anchored(Anchored::Yes);
                if let Some(found) = self.longest.find(input) {
                    let range = found.range();
                    if !held(&own(&range)) {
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
    use regex_automata::nfa::thompson::pikevm::PikeVM;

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
    fn reaching_agrees_with_exhaustive_spans() {
        for source in [
            "a|ab",
            "ab|a",
            "a|ba",
            "ba|a",
            "a+?",
            "a+",
            "ab?",
            "a*?",
            "",
            r"a|\b| b ",
            r"a|\B|ab",
            r"\ba|a b",
            "b$|ab",
            "^a|a ",
            r"(?:a|\b)(?: b)?",
        ] {
            let pattern = Pattern::new(source, false, 1 << 20).unwrap();
            let oracle = PikeVM::builder()
                .configure(PikeVM::config().match_kind(MatchKind::All))
                .build(source)
                .unwrap();
            let mut cache = oracle.create_cache();
            let whole = if [r"\b", r"\B", "^", "$"].iter().any(|s| source.contains(s)) {
                None
            } else {
                Some(Regex::new(&format!(r"\A(?:{source})\z")).unwrap())
            };
            for len in 0..=6 {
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
                            let input = Input::new(&text).span(start..end).anchored(Anchored::Yes);
                            let matched = oracle
                                .find(&mut cache, input)
                                .is_some_and(|hit| hit.end() == end);
                            if let Some(whole) = &whole {
                                assert_eq!(matched, whole.is_match(&text[start..end]));
                            }
                            if matched {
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
