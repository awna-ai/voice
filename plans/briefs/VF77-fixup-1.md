# VF77 fix-up 1: the security review's findings

The review of `voice check-text` (brief: `VF77-check-text.md`) found ways a text could read as clean
without being fully checked. Fix these, test first: write each test, see it fail on its assertion,
then fix. Skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`.
Invented names only. Commit nothing. Where this brief and `VF77-check-text.md` differ, this one wins.

1. **Control characters.** `builder/cli/src/check_text.rs`: a text holding any control character
   (`char::is_control`) other than `\n`, `\r` and `\t` is not checked: a fixed sentence, exit 1. This
   catches UTF-16 piped without a byte-order mark. In `shared_text_findings`, also check a copy with
   those characters removed, for the text and for its unescaped form, because `Peb\u0007ble Freight`
   written as a JSON escape has no raw control character.
2. **Every form at full length.** `builder/panel-runner/src/guard.rs`: `post_findings_refs` sees the
   cleaned text only through `forwarded`, which stops at 8,000 characters. In
   `shared_text_findings`, for each of the text and `unescaped(text)`, build these full-length forms:
   as given; `clean(form, usize::MAX)`; `clean(&scrub(form), usize::MAX)`; and with control
   characters removed. Run `text_findings`, the member's filters and `text_kinds` over every form,
   skipping repeats. Pull the filter-to-kind match out of `post_findings_refs` into one small private
   helper both use. `post_findings_refs`' results must not change. Tests: `robin\u{7}@pebble.com`, and
   a personal-filter phrase split by `\u{2028}`, each after more than 8,000 characters of filler.
3. **The person's own list.** New exit **5**: Voice's own checks found nothing, but this assistant
   has no `anonymizer` list, so nothing of the person's own was looked for. It applies when
   `member.extra` has no `anonymizer` key, whether `private.json` is missing or just lacks the key
   (or misspells it). An `anonymizer` that is there, even `{}`, counts as a list. Order: found (3),
   then no list (5), then model check not run (4); every note that applies goes to stderr. Reword the
   note to match. A `private.json` that exists and isn't a regular file (use `symlink_metadata`) is
   damaged settings: exit 1. Replace the two tests that pinned exit 0 for these.
4. **The model check's size.** A model server may silently cut a long prompt to its window, so an
   answer about a long text can't be trusted. In `builder/api/src/check_text.rs`, a text over 8 KiB
   isn't sent: `model_not_run` with a fixed sentence that says the text is too long for the model
   check. Test 8 KiB exactly (sent) and one byte more (not sent, exit 4), with the fake server's
   call count.
5. **Private markers anywhere.** `text_kinds`: either marker, in any letter case, anywhere in the
   scrubbed text is `"private marker"`, not only alone on a line. `sections` keeps its line rule.
   Tests: quoted (`> <!-- private -->`), inline, and with JSON-escaped newlines through the command.
6. **Long help** (`main.rs`): add exit 5; say the text is only ever read from stdin and must not be
   given as an argument; say an allowed phrase from the person's list passes unchanged; and tell a
   program that calls it to put `--` before the folder, because `--help` also exits 0.
7. `.ai/SECURITY.md`: bring this command's row up to date (exit 5, control characters, 8 KiB).

Run `cargo fmt --check`,
`cargo clippy -p voice-cli -p voice-api -p voice-panel-runner -p voice-ingest --all-targets --locked -- -D warnings`,
the voice-ingest and voice-panel-runner library tests, and the non-listener tests of
`builder/cli/tests/check_text.rs`, with `-j4`. Report briefly what ran and what failed.

## Correction, after review of the first pass

Commit nothing; builds with `-j2`; a behaviour change starts with a failing test.

1. `shared_text_findings`: the control-stripped form removed every control character, so it joined
   lines: `Order 1234\n5678 trees` became `12345678`, a false "long number". Keep `\n`, `\r` and
   `\t` in that form. Unit test: that text gives no findings.
2. Same function: start `found` from `post_findings_refs(text, None, &[filters])` and extend it with
   the full-length forms, so it keeps every kind the panel guard gives by construction. Add
   `scrub(form)` as a form. The doc comment says why the forms are there: the panel guard cuts its
   cleaned copy at 8,000 characters.
3. `builder/api/src/check_text.rs`: name the 8 KiB limit and its sentence as constants,
   `MODEL_MAX_BYTES` (one comment line: a server may silently cut a longer prompt to its window) and
   `TOO_LONG`, used by the code and the test.
4. `builder/cli/src/check_text.rs` and its test: a straight apostrophe in `NO_PRIVATE_LIST`.

Run the formatting, clippy, `voice-panel-runner` library tests and non-listener CLI tests as above.
