# VF66 fix-up 1: hub routing counts what it folds; one many-accents bound per leaf

Lane V, runner V1, 2026-12-08. Card `iyiymWmH`. Follows `plans/briefs/VF66-step-bounds.md` (read it first; its
rules still hold). Change only `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`. Do not commit (your
sandbox can't write the git index); leave the changes in the working tree.

## 1. Must-fix: hub_compartment counts the text it hands to fold, not the cut result

Today the match loop adds `1 + len(prefix) + len(folded_forms)`, where `prefix` is the folded window after it was
cut. A quadratic variant, `prefix = fold(value[:match.start()])[-window:]`, folds the whole text before each match
but leaves `len(prefix)` unchanged, so every test passes (the Verifier measured 0.15 s → 12.3 s with equal counts).

Inside `hub_compartment`, just after `work = 0`, define a local helper and use it for both folds in the loop:

```python
    def folded(text):
        # Count what fold is handed, so a wider slice counts even when the result is cut afterwards.
        nonlocal work
        work += 1 + len(text)
        return fold(text)
```

- `folded_value = fold(value)` becomes `folded_value = folded(value)`, and the separate `work += 1 + len(value)`
  line goes.
- `prefix = fold(value[max(0, match.start() - window):match.start()])` becomes
  `prefix = folded(value[max(0, match.start() - window):match.start()])`, and the per-match line becomes
  `work += len(folded_forms)`.

The counts stay the same as today for today's code (check: the two hub constants' measured numbers should not move).

Then add the regression test for it, in the same class as `test_matcher_steps_grow_linearly`:
`test_hub_steps_count_the_folded_text`. Build the 256 KiB mention value as `test_matcher_steps_grow_linearly`
does. Then, with `patch.object(self.c, "fold", wraps=self.c.fold) as spy`, run `matcher_steps` over the same
`hub_compartment` call, and assert the steps are at least the sum of `len(arg)` over every call in
`spy.call_args_list` whose first argument is a `str` longer than 64 characters (the folds before the loop, of the
hub paths and home, are shorter; the windows and the value itself are longer). Don't search the value for each
argument: that would be quadratic.

Check by hand and report both: with the Verifier's mutant applied through the wrapper
(`prefix = folded(value[:match.start()])[-window:]`) the hub step bounds fail; with the wrapper bypassed
(`prefix = fold(value[:match.start()])[-window:]`) `test_hub_steps_count_the_folded_text` fails. Use
`~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh <file> <old> <new> -- <test command>` for each; it restores
the file.

## 2. Should-fix: one many-accents bound per leaf

`MANY_ACCENTS_MATCH_STEPS = 80_000` covers three leaves measured about 26 400, 5 150 and 25 400 steps, so the
second leaf's bound is over 15 times its count. Make it a dict keyed by the leaf string, as
`NO_CAP_OR_BLOW_UP_STEPS` is, one entry per leaf, each about three times its own measured count rounded up to two
significant figures, with its measured number in a comment, and look up `MANY_ACCENTS_MATCH_STEPS[leaf]` in the
test.

## 3. Nit: say the counts move with the temp folder's path

The fixtures spell paths under the test's temporary HOME, so the measured counts move a little with the length of
`TMPDIR` (the Verifier measured 26 380 / 1 020 / 1 303 / 176 071 against 26 401 / 1 041 / 1 324 / 178 203). Above the
block of constants add one comment line: `# The counts include the temporary HOME's path, so they move a little with
TMPDIR's length; the headroom covers it.`

## Done means

`python3 tests/crew_decisions_test.py` passes. Report each constant's new measured count and bound, and the two
mutant results above.
