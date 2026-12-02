# VF50b fix-up 3 — the accent limit counts every accent a producer can merge

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `bm3EesJG`. Branch `lane-v1/VF50b`, on top of fix-up 2 (code
`9c903f0`). Fix-up 2's repeat Verifier (Opus) passed with two should-fixes, and the delta security review raised the
same first one plus a second, each checked by V1. Everything else stands.

## Findings

1. `MAX_CLUSTER_MARKS` counts distinct accents (`len(set(marks))`), but `key_in`'s states inside a cluster are
   sub-multisets, so their number is the product of (times each accent repeats + 1). The fence `a` + U+0300..U+030B
   each typed twice + `b` loads, and one `key_in` near miss takes 6.5 s (measured).
2. A producer that spans several clusters (up to 3: ﬃ, and the Hangul syllables; measured, 10,776 entries span 3)
   merges the leftover accents of every cluster it spans into one state. The fence `~/w/f` + U+0300..U+0309 + `f` +
   U+0316..U+031F + `q` (10 and 10) loads, and a near miss takes 22 s through the ﬀ producer (measured).
3. The refusal message prints the fence raw; every other fence message prints `shown(value)` (control characters as
   `?`).

## Decisions (settled)

1. Replace the per-cluster distinct count with one helper, `too_many_marks(clusters)`: true when some run of up to
   `MAX_PRODUCER_SPAN` consecutive clusters holds more than `MAX_CLUSTER_MARKS` marks in total, repeats counted
   (`len(marks)`, not `len(set(marks))`). `MAX_PRODUCER_SPAN = 3`, with a one-line comment that no producer's key spans
   more clusters (the test below checks it). Use it in both places: `key_in` returns true at once for such a key, and
   `check_compartments` refuses such a fence.
2. The message becomes `compartments: the fenced folder {shown(value)} has more than 12 accents on one letter or on
   letters next to each other; Voice can't check it quickly. Rename the folder or fence the folder around it.`, with
   `12` from `MAX_CLUSTER_MARKS`.
3. No other behaviour changes.

## Tests first (red before the code)

Extend `test_key_matcher_many_accents` (keep what it checks, updating the message):
- refused at load: `a` + U+0300..U+0306 each twice + `b` (14 accents, 7 distinct); and `f` + U+0300..U+0306 + `f` +
  U+0316..U+031B + `q` (7 and 6 on neighbouring letters).
- loads, and a near miss through `folder_compartment` takes under 0.25 s: `a` + U+0300..U+0305 each twice + `b`
  (12 in all); and `f` + U+0300..U+0305 + `f` + U+0316..U+031B + `q` (6 and 6).
- `key_in` returns true at once for the two refused keys against any name.
- a fence holding a control character and 13 accents shows it as `?` in the message.
- every producer entry spans at most `MAX_PRODUCER_SPAN` clusters.

## Run

`python3 tests/crew_decisions_test.py Compartments` red, then green; then the whole file once. At most 2 workers.

## Don'ts

Do not commit (the sandbox can't write this worktree's git metadata). Don't touch `.ai/**`, `plans/**`, Rust or other
scripts. Invented names only.

## Report

One line per file changed; the red count; the final line of each command.
