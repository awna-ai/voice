# VF77 fix-up 3: the last missing form, and two short JSON escapes

From the Verifier's repeat pass on fix-up 2. Test first: see each new case fail on its assertion.
Skills as in `VF77-check-text.md`. Invented names only. Commit nothing; builds with `-j2`. Change
only `builder/panel-runner/src/guard.rs` and `builder/cli/tests/check_text.rs`, in under 60 added lines.

1. **A separator beside a hidden character.** `shared_text_findings` never reads a text whose
   hidden separator became a space *and* whose other hidden character was then removed, so
   `hidden\u200bfam\u0007ily detail` reads as clean. Build the forms in one loop: for each of the text and
   its unescaped copy, and for each of that and its control-stripped copy, insert the value itself,
   `scrub(value)`, `clean(value)`, `clean(&scrub(value))` and `scrub(&clean(value))`, all with
   `usize::MAX`. The five old lines go; keep the function short.
2. **`\b` and `\f`.** `unescaped` leaves JSON's two other short escapes as they are, so
   `hidden fam\bily detail` and `Peb\fble Freight` read as clean while `\u0008` is found. Decode them
   to U+0008 and U+000C. The panel guard shares this function and also checks the raw text, so
   nothing it finds today is lost.
3. **Tests.** Extend `combined_json_escaped_hidden_characters_cannot_hide_a_personal_filter` (short
   and after 8,000 characters) with, as literal escapes: `hidden\u200bfam\u0007ily detail`,
   `hidden fam\u0007ily\u200bdetail`, `hidden\u200bfam\u00adily detail`, `hidden fam\bily detail`,
   `hidden fam\fily detail`. Extend `json_escaped_control_characters_cannot_hide_a_term` with
   `Peb\bble Freight` and `Peb\fble Freight`.

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, all of
`voice-panel-runner`'s tests that need no listener, and `check_text.rs` without `model_server`.
