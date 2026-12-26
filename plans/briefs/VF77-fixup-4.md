# VF77 fix-up 4: a line break inside a private phrase, and the panel guard left as it was

From the Verifier's pass on fix-up 3, which failed on item 1. Test first: see each new case fail on its
assertion. Skills as in `VF77-check-text.md`. Invented names only. Commit nothing; builds with `-j2`.
Change only `builder/panel-runner/src/guard.rs`, `builder/ingest/src/anonymize.rs` and
`builder/cli/tests/check_text.rs`.

1. **Ordinary spacing.** A member's filter is written with plain spaces, so `hidden`, a line break,
   `family detail` reads as clean; so do CRLF, a tab, two spaces and a no-break space. In
   `shared_text_findings`, run the member's filters on every form as now **and** on that form with each run
   of white space made one space (`split_whitespace` joined with a space, in a small named helper). Only the
   filters read that copy: the detectors and the anonymizer's rules must not, because joining lines joins
   unrelated numbers (`shared_text_keeps_line_breaks_between_short_numbers` stays green).
2. **A hidden character alone between two words.** `hidden<U+3164>family detail` and the same with U+00AD
   read as clean, because those are only ever removed. Beside the text and its control-stripped copy, build the
   five forms from a third copy too, in which every character `scrub` removes is a space. Put that beside
   `scrub` in `anonymize.rs` as a small `pub fn`, both using one private `invisible(char)` test.
3. **Give the panel guard back its own reading.** Fix-up 3 made `unescaped` decode `\b` and `\f`. The panel
   guard shares it, so ordinary code (`sed 's/\bfoo\b/bar/g'`) became a `path` finding there and
   `C\u003a\build` stopped being one. Take the two arms out again, so `unescaped` is what it was, and decode the
   two only here: read the text, `unescaped(text)`, and `unescaped` of the text with `\b` written as `\u0008`
   and `\f` as `\u000c`. A finding here on code with `\b` in it is accepted: it errs toward "found".
4. **Tests.**
   - Command: each of LF, CRLF, tab, two spaces, U+00A0, U+3164 and U+00AD between `hidden` and
     `family detail`, and the literal escapes `\n`, `\u000a` and `\u00a0` there, short and after 8,000 characters
     of filler: exit 3, `private`. One case for the secret filter, `hidden access`, LF, `phrase`: `secret`.
   - Guard: `post_findings` returns nothing for `sed 's/\bfoo\b/bar/g'` and still returns `path` for
     `C\u003a\build` (both literal text), with the template's filters.
   - Every test from fix-ups 1 to 3 stays green.

Run formatting, clippy for `voice-cli`, `voice-panel-runner` and `voice-ingest` with warnings denied, the
library tests of `voice-panel-runner` and `voice-ingest`, and `check_text.rs` without `model_server`.
