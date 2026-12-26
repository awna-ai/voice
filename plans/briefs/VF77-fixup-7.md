# VF77 fix-up 7: markup beside a filter's own mark, and the promise as a closed list

From the Verifier's pass on fix-up 6 (FAIL on item 1). Test first: see each new case fail on its assertion.
Skills as in `VF77-check-text.md`. Invented names only. Commit nothing; builds with `-j2`. Change only
`builder/panel-runner/src/guard.rs`, `builder/cli/src/main.rs` (the help) and `builder/cli/tests/check_text.rs`.
Readings are added, never replaced (fix-up 6's rule).

1. **Markup taken off, the filter's own marks kept.** `**Patient** #4`, `**x-ray** results` and `| patient | #4 |` read as
   clean: the one reading that takes out `*` also takes out the filter's `#`, `-` or `/`. Add a fourth reading for the
   filters, `undecorated`: `*`, `` ` ``, `~`, `|`, `>`, and a `_` that does not stand between two letters or digits,
   each become a space, then white space is made single. `#`, `-`, `/` and an inner `_` stay.
2. **Plain marks for every copy.** `plain_marks` runs only inside `unwrapped`, so `I’m<U+3164>pregnant` and `I’m preg\u0007nant`,
   found at `61b77967`, are missed. Read `plain_marks(input)` as an input beside each of the three (the text and
   its two unescaped copies), not inside one form; `unwrapped` then no longer calls it. Drop inputs that are equal,
   so an ordinary text costs no more than now.
3. **A JSON line break is a line break.** `202-555-\n0147` and `my doc-\ntor` with a literal `\n` are missed, because
   `unescaped` makes it a space. When its flag is true, also decode `\n`, `\r` and `\t` as themselves, and rename the flag
   for what it now means. The panel guard still passes false and reads exactly what it read on `main`.
4. **The promise as a closed list.** In the help, name what is read, and say that anything else is not: spaces, tabs and
   line breaks; a hyphen at the end of a line; the marks `> # * _ ~ | / \ -` and a backtick between words; curly
   apostrophes and hyphens; hidden characters. Say that a phone number is found only as the patterns write it
   (`(202)555-0147` and `202/555/0147` are not). Keep every phrase the help test looks for that is still true.
5. **Tests** (the command's, in table loops, short and after 8,001 characters):
   - the template's `secret` filter: `**Patient** #4`, `Patient **#4**`, `_patient #4_`, `` `patient` #4 ``,
     `> **Patient** #4`, `| patient | #4 |` are `secret`;
   - with `x-ray results|c# lessons|blue/green house|garden_club dues`: `**x-ray** results`, `x-ray **results**`,
     `**c#** lessons`, `**blue/green** house` and `` `garden_club` dues `` are `private`;
   - with `i'm pregnant`: the two inputs of item 2 are `private`; and item 3's two inputs are found;
   - every other test from fix-ups 1 to 6 stays green, unchanged.

**After it (V1):** compare the new build with `61b77967` and `8cad65c6` on random inputs, and find no loss; run the
command's error paths and a 64 KiB timing, which the last pass did not reach. Then make `.ai/DECISIONS.md`, the
SECURITY.md row and the item record name the same closed list. **The stopping rule:** the next Verifier judges against that
list. A spelling outside it is a limit the help already states, so it goes on VF91's card and does not hold the land;
a listed spelling that is missed, a loss, a leak or a false statement does.

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, the library tests of
`voice-panel-runner`, and `check_text.rs` without `model_server`.
