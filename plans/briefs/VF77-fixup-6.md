# VF77 fix-up 6: readings are added, never replaced

From the Verifier's pass on fix-up 5, which failed because the new filter reading took the place of the
single-spaced one: a filter with its own `-`, `/`, `_` or `#` in it (`x-ray results`, and the shipped
`patient #4`) stopped being found across a line wrap. Test first: see each new case fail on its assertion.
Skills as in `VF77-check-text.md`. Invented names only. Commit nothing; builds with `-j2`. Change only
`builder/panel-runner/src/guard.rs` and `builder/cli/tests/check_text.rs`.

The rule, as a comment above `shared_text_findings`: every reading is checked beside the others and none
replaces another, because a filter may hold the very mark another reading takes out.

1. **Two filter readings.** The member's filters read each form three ways: as it is; with each run of white space
   made one space (`single_spaced`, fix-up 4's reading, back as it was); and with the marks between words as one
   space too (`filter_reading`, as in fix-up 5, its digit rule kept).
2. **Typographic marks.** One small helper, `plain_marks`, turns U+2019, U+2018 and U+02BC into `'`, and U+2010, U+2011,
   U+2012 and U+2013 into `-`. `unwrapped` starts from its result, so every check reads it, and `filter_reading`
   no longer replaces apostrophes itself.
3. **A hyphen at the wrap, both ways.** `unwrapped` takes `keep_hyphen: bool`: between two letters the hyphen at a
   break is dropped (`cus-`, break, `tody`) or kept (`x-`, break, `ray results`). `shared_text_findings` builds its forms
   from both copies. Beside a digit the hyphen is always kept, as now.
4. **Tests** (the command's, in table loops, short and after 8,001 characters):
   - with the shipped template's own `secret` filter kept for this test: `patient` then `#4`, separated by LF, CRLF,
     two spaces, U+00A0, and LF and `> `, is `secret`;
   - with `x-ray results|blue/green house|garden_club dues` as the personal filter: each phrase with its space as LF, two
     spaces, U+00A0, and LF and `> `, and `x-` LF `ray results`, is `private`;
   - with the shipped `secret` filter, `202  555  0147` and `202-555  0147` are `secret` (the detectors and the anonymizer's
     rules never read the single-spaced copy: joining lines would join unrelated numbers); `hidden<U+2011>family detail` is `private`; and
     `202<U+2011>555<U+2011>0147` and the same with U+2013 are found.
   - `100  200  3000` is now a finding, and that is accepted, because it can't be told from a spaced phone number: take
     it out of the test of ordinary text that stays clean, and keep the Markdown table and the sentence there.
   - Every other test from fix-ups 1 to 5 stays green, unchanged.

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, the library tests of
`voice-panel-runner`, and `check_text.rs` without `model_server`.
