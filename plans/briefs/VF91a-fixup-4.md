# VF91a fix-up 4: a number filter with an optional word stays as written, and `\B#` after a gap

From the Verifier's pass on `c842f310` (PASS-WITH-SHOULD-FIX). Skills and rules as in `VF91a-filters-allow-formatting.md`; the latest
brief wins. Test first: see each new case fail on its assertion. Invented phrases only. Commit nothing. `-j2`. Change only
`builder/ingest/src/filters/loose.rs`, `builder/ingest/tests/filters.rs` and the table. At most 60 added lines in all.

1. **An alternative needs a letter it can't do without.** An alternative gets a looser form only when one of its branches either holds no `other` atom (so `4417 1234` keeps its looser form), or requires a letter: it has an
   atom whose quantifier doesn't allow none, and that atom is a literal letter, or a group in which every branch requires a letter. Otherwise it only runs as written. The rule is one small function on the parsed pieces, and
   "allows none" is the check `print_gap` already makes, shared.
   Clean on `512\t640\t1024`, alone and joined with the template's filter: `\d{3}[-. ]\d{3}[-. ]\d{4}(?: ?x\d+)?`, `(?:tel:? ?)?\d{3}[ -]\d{3}[ -]\d{4}`,
   `(?:\+1[-. ])?\(?\d{3}\)?[-. ]\d{3}[-. ]\d{4}(?:\s*(?:x|ext\.?)\s*\d+)?`. Still found: `(?:big )?maple orchard` in `maple` / `orchard`; `room \d+(?: ?b)?` in `**room** 12`. Two table rows (`null`).
2. **A zero-width piece after a gap that waits for its `#`.** The gap is printed before it, not after: without line breaks when the next atom starts with a `#`, the ordinary gap otherwise.
   Found: `maple \B#4` in `maple **#4**`. Clean: the same on `maple` / `#4`. One table row.

Done when fmt, clippy (the four packages of the first brief) and the tests of `voice-ingest` are green. Report as before.

## After the Verifier's pass on this fix-up

- A group counts as requiring a letter when **some** branch of it does, not every one: `\b(?:maple orchard|\d{9})\b` and `(?:mrn|#) ?\d{6}` keep their looser form. A missed phrase costs more than a table row.
- After a gap and a zero-width piece, the gap loses its line breaks only when the next atom is itself a literal `#`, not a group with a `#` branch: `maple \b(?:day|#4)` finds `maple` / `day`.
