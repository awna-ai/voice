# VF92 fix-up 1: the start right after a held match

Follows `plans/briefs/VF92-allowed-overlap.md`; its rules hold. Test first, do not commit. Only
`builder/ingest/src/anonymize/overlap.rs` and `builder/ingest/tests/anonymize_overlap.rs` change.

**The miss.** Pattern `maple|\b|-orchard-`, allow `maple-orchard`, text `maple-orchard-` reads as clean. `find_iter`
returns `maple` (0..5), then drops the empty match at 5, because it touches the match before it, and goes on from 6. So
start 5, where `-orchard-` (5..14) begins, is never looked at, and no allowed phrase holds that match.

1. Red: that case in `anonymize_overlap.rs`, through `file`, `text_kinds` and `pattern_kind`, and the allowed phrase
   alone staying clean as far as it does before this change (check `maple-orchard` on its own and say what it gives).
2. Red: in `overlap.rs`, make the exhaustive test cover patterns that look at the character beside them. Its oracle
   becomes a `regex_automata::nfa::thompson::pikevm::PikeVM` built with `MatchKind::All`: a slice `start..end` matches when an
   anchored search over `Input::new(&text).span(start..end)` returns a match that ends at `end`. A span keeps the characters
   around it visible, which a cut slice does not. Keep every pattern there now and add at least `a|\b| b `, `a|\B|ab`,
   `\ba|a b`, `b$|ab`, `^a|a `, `(?:a|\b)(?: b)?`. Keep the old slice check too for the patterns without `\b`, `\B`, `^` or `$`, since it
   does not share an engine with the code. Under 8 seconds in a debug build; shrink the longest text if needed.
3. Green: `reaching` also looks again at `hit.end` of a held hit that is not empty. Write the starts as one plain iterator
   (each character start in the hit, then its end), without the special case for the first one if that reads simpler, and an
   empty hit must give its one start once. Correct the doc comment: say that `find_iter` also skips an empty match that touches
   the match before it, so the end of a held hit is looked at too.

Then run `cargo fmt`, `cargo clippy --offline --locked -p voice-ingest --all-targets -- -D warnings`, and
`cargo test --offline --locked -p voice-ingest --lib --test anonymize_overlap --test anonymize_file` with two threads.
Report each red you saw, with its message.
