# VF93: an address Voice skips on purpose must not hide a real one that overlaps it

Card: https://trello.com/c/wPWPXBAJ. Follows VF92 (`VF92-allowed-overlap.md`). Invented text only.

## The bug

`counts` in `builder/ingest/src/anonymize/detect.rs` skips some matches on purpose: an email at a reserved domain, a
standard's name that looks like a ticket id, a private host with more name after it. The search never returns two matches that overlap,
so `z@w.test@…` reads as clean: `z@w.test` is skipped, and the address that starts at `w.test@` is never seen.

## The rule

- **Only an email can hide another.** No ticket id starts inside a skipped one (`SHA-256` has no second start), and every start
  inside a skipped private host ends where it ends. The tests try every start of every text made of up to five pieces.
- **One more look is enough,** at the character after the `@`. Every start before the `@` reads the same domain, so it is
  skipped too. A later start in the domain that finds an address ends where the one after the `@` ends.
- So don't look again at each start, as `Pattern::reaching` does for an allowed phrase (at most 200 characters). A skipped
  address has no length limit, and that would be quadratic on one long line.

## The change

1. `overlap.rs`: name the longest match from one start, `Pattern::longest_at`; `reaching` uses it. No behavior change.
2. `detect.rs`: `counted` gives the hit, or the one a skipped email hides. `find` and `reaching` both use it, and
   `reaching` drops what one allowed phrase holds.

## Tests, first

- Unit, in `detect.rs`: for each of the three kinds, `find` and `reaching` agree with a look from every start.
- `tests/anonymize_overlap.rs`: the card's two cases, `+x` and `.` before the second `@`, two skipped addresses in a row, the
  line number, an allowed phrase over part of the text, and what is skipped alone stays clean.
