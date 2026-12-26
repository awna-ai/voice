# VF77 fix-up 9: hidden characters at a line wrap, and a help text that claims only what is true

From the Verifier's pass on fix-up 8 (FAIL). Every pass so far found another combination of formatting that the copies miss,
because rewriting the text cannot cover each combination with a pattern's own marks. So this fix-up closes the one ordinary
miss in code, and the help stops promising a list. The general fix (let the patterns themselves allow formatting between
their words) is VF91's. Test first: see each new case fail on its assertion. Skills as in `VF77-check-text.md`. Invented
names only. Commit nothing; builds with `-j2`. Change only `builder/panel-runner/src/guard.rs`,
`builder/cli/src/main.rs` (the help) and `builder/cli/tests/check_text.rs`. Forms are added, never replaced.

1. **A hidden character at a wrap.** `my doc-<U+200B>\ntor`, `my doc-\n<U+200B>tor` and `my<U+00AD>doc-\ntor` read as clean, because a
   line wrap is undone before hidden characters are taken out. In `shared_text_findings`, also undo the wrap (hyphen dropped
   and hyphen kept) in `scrub(form)` and in `invisible_spaced`. Equal forms stay checked once, so an ordinary text costs
   no more.
2. **The help.** Replace the paragraph's sentence "An allowed phrase from the person's list passes unchanged." with:
   "An allowed phrase on the person's list is skipped by that list's own checks. The member's filters and Voice's other
   checks can still report it, and so can a simplified copy that changes the phrase."
   Replace everything from "Exit 0 means" up to "Exit 3 means" with:
   "Exit 0 means none of the patterns Voice and the person listed was found in the text, or in the simplified copies of it
   that Voice also reads; stdout is empty. It is not a promise that nothing private is in it. The copies undo common
   formatting: extra spaces, tabs and line breaks; a hyphen at the end of a line; the marks > # * _ ~ | / \ - and a backtick
   between words; curly apostrophes and hyphens; most hidden characters; JSON escapes. A listed phrase can still be missed
   when several of these are combined, when a mark is inside a word or beside a number, or when the pattern has a mark of its own:
   x-ray/results and **x**-ray results are not found for x-ray results. A word broken without a hyphen, a different
   spelling or HTML between the words is not found. Email addresses, keys and numbers are found only as they are
   normally written: (202)555-0147 and 202/555/0147 are not found."
   Merge the two help tests from fix-ups 7 and 8 into one that looks for the phrases of this text; the older help test keeps
   its phrases, except one this text no longer has.
3. **Tests** (the command's, with `checked_spellings`, short and after 8,001 characters): the filter `my doctor` with the three
   inputs of item 1 and the JSON form `my doc-\u200b\ntor`; the term `Pebble Freight` as `Peb-<U+200B>\nble Freight`; the pattern
   `maple orchard budget` as `maple orch-<U+200B>\nard budget`. Every other test stays green, unchanged.

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, the library tests of
`voice-panel-runner`, and `check_text.rs` without `model_server`.
