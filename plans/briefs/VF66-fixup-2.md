# VF66 fix-up 2: hub routing's slices are bounded by what it reads

Lane V, runner V1, 2026-12-08. Card `iyiymWmH`. Follows `plans/briefs/VF66-step-bounds.md` and
`plans/briefs/VF66-fixup-1.md`. Change only `tests/crew_decisions_test.py`: no change to `scripts/`. Do not commit.

## Why

The repeat Verifier found two quadratic hub mutants that the step counter can't see, because they never pass the
wider text through `folded()`:

- `prefix = unicodedata.normalize("NFC", value[:match.start()]).casefold()[-window:]` (fold written inline), and
- `prefix = folded(value[:match.start()][-window:])` (slice from 0, then cut, then fold).

Both slice the value from its start at every match. A test that measures how much of the value the loop slices
catches both, whatever is done with the slice afterwards.

## What to add

In the class that holds `test_hub_steps_count_the_folded_text`, add `test_hub_routing_slices_stay_linear`:

- Define, inside the test, `class SliceCountingStr(str)` with an `__getitem__(self, index)` that, when `index` is a
  `slice`, adds `len(range(*index.indices(len(self))))` to a counter list or attribute (for example a closure over a
  one-item list `sliced = [0]`), and in every case returns `str.__getitem__(self, index)` (a plain `str`).
- Build the 256 KiB mention value exactly as `test_hub_steps_count_the_folded_text` does, and wrap it:
  `value = SliceCountingStr(plain)`.
- Build the record directly, not through `self.write_tool` (it may convert the value with `str()`, which drops the
  subclass): read `write_tool` in this file and build the same record shape with `value` as the string, so that the
  string `hub_compartment` reads is the `SliceCountingStr` object itself. First assert that this is so: the record
  round-trips the same object (`assertIs`), by reaching it the way `write_tool`'s shape holds it.
- Call `hub_compartment(self.config, ENCODED_HOME + "--hub", "work", [record])`, assert it returns `"client"`, and
  assert `sliced[0] <= 4 * len(value)`. Today each match slices at most the window, so the total is a small
  multiple of the value's length; slicing from the start at each of about 27 000 matches is thousands of times it.
  Measure today's `sliced[0]` and put it in a comment; if it is over `2 * len(value)`, raise the factor to about
  twice the measured ratio and say so in your report instead.

## Done means

`python3 tests/crew_decisions_test.py` passes. With `~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh
scripts/crew_decisions.py <old> <new> -- python3 tests/crew_decisions_test.py -k hub`, where `<old>` is
`prefix = folded(value[max(0, match.start() - window):match.start()])`, both of these fail the new test:
`prefix = unicodedata.normalize("NFC", value[:match.start()]).casefold()[-window:]` and
`prefix = folded(value[:match.start()][-window:])`. Report the measured `sliced[0]`, `len(value)`, and both mutant
results.
