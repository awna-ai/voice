# VF91a fix-up 1: a tighter gap, digits left to the filter as written, and no slow texts

From the Verifier's FAIL and the security review of `624145be`. Skills and rules as in `VF91a-filters-allow-formatting.md`; where the
two differ, this file wins. Test first: see each new case fail on its assertion. Invented phrases only. Commit nothing. `-j2`.
Change only `builder/ingest/src/filters.rs`, `builder/ingest/src/filters/loose.rs`, `builder/ingest/tests/filters.rs` and the table.
You have about 18 minutes: do the items in order, keep the tree compiling, and say which you did not reach.

1. **The placeholder is ASCII.** `plain` writes hidden characters as U+0001, not U+200B, and the printed pieces use `\x01`
   (Z below). The non-ASCII one made 5 MiB of control characters take 10 seconds.
2. **The gap `G`** crosses at most one line break, never a blank line, a table bar, a slash, a `#`, or a list mark at the start of a line, and an
   underscore alone is not a gap. With `K` = ``[*_~`\\Z]`` and `B` = `[\n\r][ >Z]*`:
   ``G = K*(?:[ Z-][ Z*_~`\\-]*(?:B)?|B)K*`` (wrapped in `(?:…)`).
3. **The word junk `W`** also takes a hidden character at a wrap with no hyphen: `(?:(?:-[ Z]*|Z+ *)[\n\r][ >Z]*|Z)*`.
4. **A gap class with an extra mark** (`[. ]`, as written `C`): no quantifier prints `(?:C|G)`; `+` or `{n,…}` with n over 0 prints `(?:C*GC*|C+)`; one
   that allows none prints the `+` form in `(?:…)?`. Today the quantifier is dropped, so `maple[. ]+orchard` misses `maple. **orchard**`.
5. **The line break after a mark** is allowed only when a word-like atom comes before that mark in its sequence. `-----` / `Begin by installing` must be clean for `-----BEGIN`.
6. **Each alternative stands alone.** `loosen` splits the pattern at its top-level `|` (a small splitter that knows escapes, classes and parentheses), and does the same
   inside an alternative that is exactly one `(?:…)` with no quantifier, because a private filter is joined to the public one as `(?:a)|(?:b)`. Then:
   - an alternative the tokenizer can't read is left out, and the others keep their looser form. A bare flag group (`(?i)`) at a level reaches its later alternatives, so a
     level that has one is not split, and one with `x`, or that turns `u` off, gives `None`;
   - an alternative in which no junk and no gap was printed (`_*\b_*` alone doesn't count) is left out: it only runs as written. So digit shapes, emails and keys never read the plain copy, where a
     tab or an en dash has become a space or a hyphen;
   - nothing left gives `None`. If the joined pattern doesn't compile, compile the alternatives one at a time and join those that do.
7. **`lines` is linear.** After a hit, go on from the start of the line after the hit's reported line (`find_at`, so `\b` still sees what is before), for the filter as written and the looser one. Every line
   `find_iter` reported is still reported. Add `.dfa_size_limit(32 * 1024 * 1024)` to the looser build: a 20 KB filter took 0.8 s on 64 KiB, and 2 ms with it.
8. **Small ones.** A pattern's own U+2018, U+2019, U+02BC, U+2010 to U+2015 and U+2212 outside a class are read as `plain` reads them. A gap that is first in a group is loosened when the group isn't first
   in its own sequence (`my(?: old)? orchard`). `\b{start}`, `\b{end}` and their `-half` forms are one zero-width piece, copied. `]` right after `[^` is a literal.

**Tests to add.** *Clean*, by `kind` and `lines`, with the template's filters: `512\t640\t1024`, `123\u{a0}456\u{a0}7890`, `123–45–6789`; `We briefed the participant` / blank / `## 3 Results`; `each participant` / `- 3 sessions`;
`| Sessions per participant | 12 |`; `| Subject | Number |`; `The subject` / blank / `Number of trials: 4`; `## Tax` / blank / `Return the form`; `- child` / `- support`; `| my | partner |`; `per participant / 3 visits`; `credit_card`, `bank_account`,
`participant_id`, `fn my_son()`, `docs/bank/account.md`, `https://example.com/my/family`; `-----` / `Begin by installing`; `Title` / `-----` / `Beginning`.
*Found*: `credit-card`, `credit` / `card`, `**credit** card`, `maple orch<U+00AD>` / `ard` (and with U+200B), items 4 and 8's examples, and a wrapped template phrase when a private filter `(?x) maple \s orchard` or `maple {1, 3}orchard` is
joined to the template as `member.rs` joins them. *Lines*: a filter that matches across lines still reports every line `find_iter` reports (the generated test, with two such filters added).
Move `x-ray/results` and `plan 9/2024 budget` from *found* to *clean*: a slash between two words can't be told from a path. `x-ray - results` stays found. Update the table by hand from these rules, not by pasting the output.

Done when the brief's fmt, clippy and `voice-ingest` tests are green, then `voice-panel-runner` if time allows. Report as before.
