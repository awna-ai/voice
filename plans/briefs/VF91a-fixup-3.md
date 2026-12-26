# VF91a fix-up 3: a gap for each branch, and digits need a letter or a literal beside them

From the Verifier's pass on `b6760edd` (PASS-WITH-SHOULD-FIX). Skills and rules as in `VF91a-filters-allow-formatting.md`; the latest
brief wins. Test first: see each new case fail on its assertion. Invented phrases only. Commit nothing. `-j2`. Change only
`builder/ingest/src/filters/loose.rs`, `builder/ingest/tests/filters.rs` and the table.

1. **The gap before a `#` is chosen for each branch.** Today one branch that starts with `#` takes the line break away from every branch of the group. Instead, when the
   atom after a gap starts with a literal `#`, the gap is printed together with that atom:
   - a literal `#`: the gap without its line breaks, then the `#`;
   - a group: the gap moves inside, at the start of each branch: without its line breaks where that branch's first atom starts with a `#` (the same rule again for a group inside a group), and the
     ordinary gap where it doesn't, an empty branch included;
   - an atom with the quantifier `?` prints `(?:<the two together, with no ?>|<the ordinary gap>)`. Any other quantifier on the atom keeps today's form, one gap without line breaks before it.
   The gap's own class, extra marks and quantifier are kept in every copy. One small function prints a gap in either form, so there is one place for that rule.
   Found with the shipped template: `The file is sorted by patient` / `ID, then by date.`; `participant` / `number 12`; `student` / `no. 4`; `> the student` / `> number is on the form`; `**Participant** #4`.
   Found: `participant #?\d+` in `participant` / `4` and `participant **#4**`; `room #?4 key` in `room` / `4 key`; `maple ?(?:#4|day)` in `maple` / `day`.
   Clean: `We briefed the participant` / `# 3 Results` and `/ #3 is next` with the template; `maple ?(?:#4|day)` on `maple` / `#4`; `room #?4 key` on `room` / `#4 key`.
2. **A gap beside digits.** A gap is loosened only when a neighbour is letter-like, or both neighbours are single literal characters (`plan 9 2024 budget`). Clean on `512\t640\t1024`:
   `(?:\+?1[-. ]?)?\(?\d{3}\)?[-. ]?\d{3}[-. ]?\d{4}`, `(?:\+1[-. ])?\d{3}[-. ]\d{3}[-. ]\d{4}` and `\+?1?[-. ]?\(?\d{3}\)?[-. ]\d{3}[-. ]\d{4}`, alone and each joined with the template's filter as
   `(?:a)|(?:b)`; and `\b123 \d{4}\b` on `123\t4567`. Table rows for them (`null`).
3. **Marks between two literal characters.** Junk beside a mark is allowed when a neighbour is letter-like (as now), or when the atoms on both sides of the mark are single literal characters.
   Found: `24/7 clinic` in `24/` / `7 clinic`, `24/**7** clinic` and `24\/7 clinic`; `12-14 maple street` in `12-` / `14 maple street`; `p0-3 case` in `p0-` / `3 case`.
   `(?:\+1)?` still stays as written.

Remove a helper that nothing uses after this. Accepted, change nothing: a looser phrase inside a longer cross-line hit isn't listed on its own line; `maple[ #]+orchard`, `maple [#]4` and `(?:maple )#4` over a line break.

Done when fmt, clippy (the four packages of the first brief) and the tests of `voice-ingest` are green; the reviewer runs `voice-panel-runner` and `voice-grow` outside your sandbox. Report as before.
