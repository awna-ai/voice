# VF66 brief: the crew_decisions speed tests bound the matcher's steps, not its CPU time

Lane V, runner V1, 2026-12-08. Card `iyiymWmH`. Spec: `~/.flightdeck/projects/voice/handoffs/lane-v.md` § VF66 and
the answer to V-Q41 (A: bound the work, not the time).

Read first: `AGENTS.md` (no real people, no fixed paths), `~/.codex/skills/tdd-skill/SKILL.md` and
`~/.codex/skills/code-quality/SKILL.md`. Change only `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

## Why

VF65 moved the speed bounds in `tests/crew_decisions_test.py` from wall time to `time.process_time()`. On a loaded
Mac the process's CPU time still grows about eight times (the equal-pairs key sweep took 19.6 s to 24.2 s of CPU
against its 30 s bound, and about 2.6 s at rest), so the bounds still go red under load, and a 30 s bound lets a
matcher ten times slower than today pass. A count of the matcher's own steps is the same on every machine at every
load. The tests bound that count instead.

## 1. The counter (scripts/crew_decisions.py)

Add one module-level dict next to `key_clusters` (above `key_in`):

```python
# Steps each matcher took, summed over every call. Only the speed tests read it: a count of work, which a loaded
# machine doesn't change the way it changes CPU time.
WORK_STEPS = {"key_in": 0, "dashed_in": 0, "hub": 0}
```

Each function keeps a local `work = 0`, adds to it in its loop, and adds `work` to its entry once when it returns,
through `try: … finally: WORK_STEPS[...] += work` around the loop (so every `return` inside the loop counts). A
`return` before the loop starts (the empty-key and too-many-marks returns in `key_in`, the empty-spelling return
in `dashed_in`, the three early returns in `hub_compartment`) counts nothing. Results and behaviour do not change:
add no other logic, rename nothing, reorder nothing.

- **`key_in`:** at the top of the `for position, char in enumerate(name):` body, before anything else,
  `work += 1 + len(states)` (one step per name character, plus one per state visited for it). Inside the nested
  `dashed(current)`, on a cache miss only (after the `if current in dash_steps:` return), declare `nonlocal work`
  and add `1 + len(producers.get("" if done else starter, ()))` once, where it computes `starter`, i.e. just
  before the `for produced, units, covers_ascii in producers.get(...)` loop. Reuse the same expression the loop
  uses: assign it to a local (`entries = producers.get("" if done else starter, ())`), add `1 + len(entries)`, and
  loop over `entries`.
- **`dashed_in`:** at the top of the `for char in name:` body, `work += 1 + len(positions)`; and inside the
  `if char == "-":` branch, before `for t in runs:`, `work += len(runs)`. `dashed_prefix` is not counted.
- **`hub_compartment`:** wrap the `for record in records:` loop (through its end, before `routes.discard`) in the
  `try`/`finally`. For each string value that reaches `folded_value = fold(value)`, add `1 + len(value)` right
  after that line (before the `last_components` check, so a skipped value still counts the fold). For each regex
  match, right after `prefix = fold(...)`, add `1 + len(prefix) + len(folded_forms)`.

`key_in` and `dashed_in` stay `functools.lru_cache`d. A cache hit runs no body, so it counts zero, which is
correct: no work was done.

## 2. The tests (tests/crew_decisions_test.py)

Add one module-level helper next to `claude_code_spelling`:

```python
def matcher_steps(c, call, *kinds):
    """Run call() with key_in's and dashed_in's caches empty; return its result and the steps it took in kinds."""
    c.key_in.cache_clear()
    c.dashed_in.cache_clear()
    before = sum(c.WORK_STEPS[kind] for kind in kinds)
    result = call()
    return result, sum(c.WORK_STEPS[kind] for kind in kinds) - before
```

Then, at each site below, replace the `time.process_time()` bound with a step bound from `matcher_steps`. Each
bound is a module-level constant named for its site (for example `EQUAL_PAIRS_SWEEP_STEPS`), defined in one block
above the first test that uses it, each with a comment `# measured <n> on 2026-12-08; bound about 3 times that`.
To set them: first run each site with a temporary `print` of its step count, then set the bound to the measured
count times 3, rounded up to two significant figures (so 1 234 567 becomes 3 800 000). Remove the temporary prints.
Never set a bound at or above 10 times the measured count. Steps don't depend on load, so one measurement is
enough; run the file twice and check the counts are identical.

1. `test_key_matcher_many_accents`, "fail closed" subtest: `kinds` `("key_in",)` (it calls `key_in` directly).
2. `test_key_matcher_many_accents`, "load 12 accents and match quickly" subtest: the `folder_compartment` call,
   `kinds` `("key_in", "dashed_in")`. Keep the `self.c.key_producers()` warm-up above it.
3. `test_key_matcher_no_cap_or_blow_up`: the near-miss `folder_compartment` call, `kinds`
   `("key_in", "dashed_in")`; one bound per subtest name (two constants, or a dict keyed by `name`).
4. `test_key_matcher_equal_pairs_sweep`: count the whole matcher loop (`for key, texts in groups.items(): …`), not
   the group-building loop above it, `kinds` `("key_in",)`: clear both caches and read `WORK_STEPS["key_in"]`
   just before that loop, and read it again after; don't wrap the loop in a lambda. Remove `started`, `elapsed` and
   the `assertLess(elapsed, 30)`. Its print becomes
   `print(f"key sweep: {pairs} ordered pairs; {steps} matcher steps", flush=True)`.
5. `test_key_matcher_sweeps_characters_nfc_changes`: same shape as 4 over its whole loop; print
   `print(f"NFC changes sweep: {swept} characters; {steps} matcher steps", flush=True)`; remove the 30 s bound.
6. `test_hub_routing_megabyte_strings_are_linear`: one step bound per value (kinds `("hub",)`), replacing
   `assertLess(elapsed, 2)` and the `elapsed`/`start` lines. Keep the `SIGPROF` handler and `ITIMER_PROF` timer only
   as a hang guard: raise it from 2 to 120 seconds and change its message to `"hub routing ran 120 seconds of CPU
   time: it hangs"`. Add a comment above it: the step bound is the check; the timer only stops a hang.
7. `test_hub_distinct_megabyte_names_with_two_fences`: the same; replace `assertLess(elapsed, 15)` with a step
   bound, and its `ITIMER_PROF` 15 becomes 120 with the same hang-guard message and comment.

After the change `grep -n process_time tests/crew_decisions_test.py` finds only `test_speed_bound_counts_cpu_not_waiting`.
Delete that test too: no bound uses CPU time any more. Keep `test_no_wall_clock_speed_bounds` as it is.

Add two tests in the class that holds `test_key_matcher_no_cap_or_blow_up`:

- `test_matcher_steps_count_work_not_cache_hits`: with an invented fence (`~/projects/work/` plus `"ş" * 7 +
  "-notes"`), `matcher_steps` of one `key_in(fence_key, near_miss_spelling)` call is greater than 0; calling the same
  `key_in` again without clearing the cache adds 0 to `WORK_STEPS["key_in"]`; a second `matcher_steps` of the same
  call returns exactly the first count.
- `test_matcher_steps_grow_linearly`: for `key_in` with a near-miss name of 2 000 characters and one of 4 000 (the
  same repeated pattern, for example `"-a" * 1000 + "-b"` and `"-a" * 2000 + "-b"` against the fence
  `"śa" * 18`), the larger name's steps are at most 2.5 times the smaller's; and for `hub_compartment` the same with
  the mention value of `test_hub_routing_megabyte_strings_are_linear` at 256 KiB and 512 KiB. A quadratic matcher
  quadruples.

## 3. Done means

- `python3 tests/crew_decisions_test.py` passes (it is macOS-only; you are on a Mac), twice, with the printed step
  counts identical between runs.
- `git diff --stat` shows only the two files above plus this brief untouched.
- No real person, path or name in any new text; invented fixtures only.
- Commit in two commits with messages in a file (`git commit -F`), each ending `(lane: V1)`: first
  `agent: VF66, the key and hub matchers count their steps` (the script and its two new tests), then
  `agent: VF66, the crew_decisions speed tests bound steps, not CPU time` (the bound changes). Do not push.

Report: the measured count and bound for each constant, and the two runs' test totals.
