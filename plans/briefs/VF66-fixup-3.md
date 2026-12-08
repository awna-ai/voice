# VF66 fix-up 3: the slice bound doesn't move with TMPDIR, and can't pass empty

Lane V, runner V1, 2026-12-08. Card `iyiymWmH`. Change only `test_hub_routing_slices_stay_linear` in
`tests/crew_decisions_test.py`. Do not commit.

The delta Verifier measured that the total sliced grows with the temporary HOME's path, which is part of hub
routing's window: with a 146-character TMPDIR it is 20 611 098, over today's bound of 75 × 262 144 = 19 660 800.
The quadratic mutants slice 3 616 869 750 (about 13 800 times the value's length).

1. Change the bound from `75 * len(value)` to `1000 * len(value)`, and rewrite its comment to:
   `# Measured 9,816,905 for 262,144 characters with the default TMPDIR (37 times); the window holds the temporary`
   `# HOME's path, so this grows with TMPDIR. A slice from the start at each match is about 13,800 times.`
2. Just before that assertion add `self.assertGreater(sliced[0], len(value))`, so the test fails if the subclass
   stops reaching the loop (a later `str()` on the way would leave `sliced[0]` at 0).

Done means `python3 tests/crew_decisions_test.py -k hub_routing_slices` passes, and with
`~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh scripts/crew_decisions.py
'prefix = folded(value[max(0, match.start() - window):match.start()])' 'prefix = folded(value[:match.start()][-window:])'
-- python3 tests/crew_decisions_test.py -k hub_routing_slices` the mutant is killed. Report both.
