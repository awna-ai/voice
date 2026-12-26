# VF77 fix-up 2: two disguises together, and a text with nothing visible

From the Verifier's first pass on `e8161c33` and the mutation checks. Test first: see each new test
fail on its assertion. Skills as in `VF77-check-text.md`. Invented names only. Commit nothing;
builds with `-j2`.

1. **Two hidden characters together.** `builder/panel-runner/src/guard.rs`, `shared_text_findings`:
   the control-stripped form is never scrubbed or cleaned before the member's filters read it, so
   a JSON-escaped control character beside a second hidden character gets a filtered phrase past
   them, with exit 0. Add `scrub` of the control-stripped form, and `clean(…, usize::MAX)` of that.
   Tests, with the filter phrase `hidden family detail`, as literal JSON escapes, both short and
   after 8,000 characters of filler: `hidden fam\u0007\u200bily detail`,
   `hidden fam\u007f\u00adily detail`, `hidden family\u2028det\u0007ail`.
2. **Nothing visible.** `builder/cli/src/check_text.rs`: a text of only U+200B or only U+FEFF reads
   as clean. Refuse it as white space is refused: test for emptiness on
   `voice_ingest::anonymize::scrub(text)`. CLI test: both, exit 1.
3. **The surviving mutant.** `clean(form)` and `clean(&scrub(form))` cover for each other in the
   tests. Add two unit tests past 8,000 characters that only one of them catches:
   `hidden family\u{200b}detail` (only `clean(form)`) and `hidden fam\u{200b}ily\u{2028}detail`
   (only `clean(&scrub(form))`). Check each by taking its form out and seeing its test fail; if a
   form added in item 1 also catches one, say so and choose a phrase it doesn't catch.

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, the
`voice-panel-runner` library tests and the non-listener tests of `builder/cli/tests/check_text.rs`.
