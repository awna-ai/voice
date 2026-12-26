# VF91a fix-up 2: long matches, gap classes with their own marks, number groups, and a `#` under a paragraph

From the Verifier's repeat pass on `b9227d89` (PASS-WITH-SHOULD-FIX). Skills and rules as in `VF91a-filters-allow-formatting.md`; the latest
brief wins. Test first: see each new case fail on its assertion. Invented phrases only. Commit nothing. `-j2`. Change only
`builder/ingest/src/filters.rs`, `builder/ingest/src/filters/loose.rs`, `builder/ingest/tests/filters.rs` and the table.

1. **`lines` over long matches.** `(?s)maple.*orchard` on 48 KB of `maple` lines took 7.3 s in a debug build, because each line started the search again. The filter as written goes back to
   plain `find_iter`, which is what `main` does. The looser one goes on from the end of a hit that crosses a line break, and otherwise from the start of the next line. Test: the looser and the written
   readings together still report every line `find_iter` reports for the filter as written (the generated test).
2. **A gap class keeps every mark it names.** `_`, `*`, `~` and `\` count as extra marks too, in both `extra |=` lists. Found: `credit[ _-]card number` in `credit_card` / `number`;
   `garden[ _]club dues` in `garden_club` / `dues`; `maple[ *]orchard day` in `maple*orchard` / `day`. One table row each.
3. **Number groups are left as written.** `W` goes between two atoms only when at least one of them holds a literal **letter** (a group's letters count), or both are single literal characters. Otherwise nothing is printed there and the
   alternative doesn't count as changed. Clean: `(?:\+1)?(?:\(\d{3}\)|\d{3})[-. ]\d{3}[-. ]\d{4}` and `(?:\d{3})(?:[ -]\d{3,4}){2}` on `512\t640\t1024`. The filter `plan 9 2024 budget` still finds its phrase over a line break.
4. **A `#` under a paragraph.** When the atom after a gap, or the first atom of a branch of the group after it, is a literal `#`, the gap is printed without its line breaks. Clean with the template: `We briefed the participant` / `# 3 Results`, and
   `We briefed the participant` / `#3 is next`. Found: `**Participant** #4`.
5. **Marks beside a mark** no longer include `|` or `>`: `|-----|Begin|` is clean for `-----BEGIN`. `ops | legal **review**` is still found for `ops \| legal review`.

Accepted, change nothing: `## Tax` with `Return the form` on the very next line, `--credit --card`, `my-son-app`, `for each participant - 3 visits`, a key prefix that wraps, and a space as one branch of a group (`maple( |-)orchard`).

Done when fmt, clippy (the four packages of the first brief) and the tests of `voice-ingest`, `voice-panel-runner` and `voice-grow` are green. Report as before.
