# VF77 fix-up 8: the person's own patterns get every reading, and the help names two limits

Found by V1's own probe of the closed list after fix-up 7 (each listed spelling, one at a time, against every kind of
phrase). Test first: see each new case fail on its assertion. Skills as in `VF77-check-text.md`. Invented names only.
Commit nothing; builds with `-j2`. Change only `builder/panel-runner/src/guard.rs`,
`builder/ingest/src/anonymize.rs`, `builder/ingest/src/anonymize/scan.rs`, `builder/cli/src/main.rs` (the help) and
`builder/cli/tests/check_text.rs`. Readings are added, never replaced.

1. **The hole.** The `patterns` in the person's `private.json` (the kind `your pattern`) are checked on each form but not on
   the three extra readings (`single_spaced`, `filter_reading`, `undecorated`), which only the member's filters get. With the
   pattern `maple orchard (?:plan|budget)`, a double space, a line wrap, `> ` on the next line, `**maple** orchard budget`,
   `maple orchard | budget` and `maple orchard-budget` all read as clean (exit 0).
   - Add `pub fn pattern_kind(text: &str, rules: &Rules) -> Option<&'static str>` to `anonymize.rs`, over a helper in
     `scan.rs`: scrub, `mask` as `scan::kinds` does (so an allowed phrase still passes), then only `rules.patterns`;
     `Some("your pattern")` on a match. Return early when there are no patterns. Never run the number, email or
     key detectors, or the terms, on these readings: they would join unrelated numbers.
   - `scan` uses the same kind word; keep the word in one place.
   - In `shared_text_findings`, put the three readings of every form in one set, so that equal readings are checked once,
     and check each with `filter_kind` and `pattern_kind`. `post_findings_refs`, `guard_input` and `scan`'s other callers do
     not change what they report.
2. **The help, two exact limits.** After the sentence that lists the readings:
   - a pattern that has a `#`, `/`, `\`, `-` or `_` of its own is not found when one of those marks stands where it has
     a space (`x-ray/results` and `x-ray - results` for `x-ray results`);
   - hidden characters are read between words or inside a word, not both in one phrase.
   Say too that the readings are for the member's filters and the person's own patterns, and that email addresses, keys
   and numbers are found only as they are normally written. Plain words, short sentences; keep every phrase the help
   tests look for.
3. **Tests** (the command's, with `checked_spellings`, short and after 8,001 characters):
   - `patterns: ["maple orchard (?:plan|budget)", "t-minus list"]`, terms kept: two spaces, a tab, `\n`, `\r\n`, `\n> `, a literal
     `\n`, U+00A0, `**maple** orchard budget`, `maple orchard _budget_`, `maple orchard | budget`, `maple orchard-budget`,
     `**t-minus** list`, `t-minus\n> list`, all `your pattern`;
   - with `allow: ["maple orchard budget sample"]`: `maple orchard\nbudget sample` is clean, and
     `maple orchard\nbudget` is still `your pattern`; with `allow: ["maple orchard"]`, `maple orchard\nbudget` is still
     `your pattern`;
   - `Order 1234\n5678 trees` stays clean with patterns set;
   - the help names both limits.
   - every other test from fix-ups 1 to 7 stays green, unchanged.

Run formatting, clippy for `voice-cli`, `voice-ingest` and `voice-panel-runner` with warnings denied, the library tests of
`voice-ingest` and `voice-panel-runner`, and `check_text.rs` without `model_server`.
