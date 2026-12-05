# VF65 brief: the crew_decisions speed checks measure CPU time, and the subprocess timeout grows with load

Lane V, runner V1, 2026-12-05. Card `Cyx65S33`. Spec: `~/.flightdeck/projects/voice/handoffs/lane-v.md` § VF65.
Test-only slice: change only `tests/crew_decisions_test.py`. Do not touch any file under `scripts/`, `builder/` or
anywhere else.

## Why

At RU2.6f3's land on 2026-12-05 the gate ran on a Mac under heavy load (load1 about 200% of its cores), and
`tests/crew_decisions_test.py` failed five checks that are wall-clock limits, not wrong answers:

- `test_key_matcher_equal_pairs_sweep`: 203 s against its 30 s bound (an unloaded run measures about 3 s).
- `test_key_matcher_many_accents`, two subtests: 0.85 s and 1.09 s against a 0.25 s bound.
- `test_filter_override_grid_only_adds_its_own_records`, two subtests: the `mine` subprocess hit the harness's 60 s
  `timeout`.

The bounds guard a real regression (a key matcher that goes quadratic), so they stay. They must stop measuring how
busy the rest of the machine is.

## What to change

### 1. Every in-process speed bound measures this process's CPU time

The key matcher runs in this process (`self.c` is the imported module), so `time.process_time()` measures its work
and ignores time spent waiting for a core. The file already does this at the `hub_compartment` checks
(`time.process_time()` around line 5153 and line 5559): match that convention.

Change exactly these six sites from `time.perf_counter()` to `time.process_time()`, keeping each bound's number
as it is:

1. `test_key_matcher_many_accents`, the "fail closed" subtest (`started = time.perf_counter()` and its
   `assertLess(..., 0.25)`).
2. `test_key_matcher_many_accents`, the "load 12 accents and match quickly" subtest (same shape, 0.25).
3. `test_key_matcher_equal_pairs_sweep` (`started` and `elapsed`, bound 30).
4. `test_key_matcher_sweeps_characters_nfc_changes` (`started` and `elapsed`, bound 30).
5. `test_key_matcher_no_cap_or_blow_up` (bound 0.25).

That is five tests and six `started = time.perf_counter()` lines; after the change `grep -n perf_counter
tests/crew_decisions_test.py` prints nothing. If grep finds any other `perf_counter` in this file, stop and report it
instead of changing it.

- The two sweep tests print a line such as `key sweep: … ordered pairs; 2.752s measured`. Change `measured` to
  `CPU measured` in both prints so the log says which clock it is. Change nothing else in those prints.
- In `test_key_matcher_no_cap_or_blow_up`, the comment says "a loaded machine slows even a fast check". Replace that
  second sentence with: `The limit is loose on purpose: a blow-up would take seconds. It counts this process's CPU
  time, so a loaded machine doesn't slow it.` Keep the comment's first line as it is.

### 2. The subprocess timeout grows with the machine's load

Add one module-level function right after the `ENCODED_HOME` / `HOME_PATCH` lines near the top of the file:

```python
def subprocess_timeout(base=60):
    """A child's time limit: base seconds, stretched by how far the load average is over this machine's cores."""
    try:
        load = os.getloadavg()[0]
    except (AttributeError, OSError):
        return base
    return base * min(10, max(1, load / (os.cpu_count() or 1)))
```

- Read the load at each call (a suite runs for most of an hour and the load changes), never once at import.
- It never shortens the limit (at least `base`) and never makes it more than ten times `base` (a hung child still
  ends).
- Replace `timeout=60` with `timeout=subprocess_timeout()` at the five sites that pass 60 today: `Harness.run`
  (around line 97), `tripwire_crew` (around 129), the `stdin` helper (around 257), `BadConfig.test_no_member_is_an_error`
  (around 673) and the `xattr` loop (around 1867). Leave `timeout=10` (around 2100) and `timeout=600` (around 5904)
  as they are.

## Tests first (red, then green)

Add one test class `LoadProofTiming(unittest.TestCase)` beside the other test classes (after `BadConfig` is fine),
with these tests. Write them first and watch the first two go red before changing anything else.

1. `test_subprocess_timeout_grows_with_load`: with `patch("os.getloadavg", return_value=(4 * cores, 0, 0))` and
   `patch("os.cpu_count", return_value=cores)` for `cores = 4`, `subprocess_timeout()` returns 240; with load
   `(1.0, 0, 0)` it returns 60 (never below base); with load `(1000.0, 0, 0)` it returns 600 (the cap); with
   `os.getloadavg` raising `OSError` it returns 60; `subprocess_timeout(5)` with load equal to cores returns 5.
2. `test_no_wall_clock_speed_bounds`: reads this test file's own text (`Path(__file__).read_text()`) and asserts
   `"perf_counter"` does not occur in it outside this test's own body. Simplest way: assert
   `Path(__file__).read_text().count("perf_counter") == 1` and put the single literal in that assertion, with a
   comment saying why the count is 1.
3. `test_speed_bound_counts_cpu_not_waiting`: proves the clock choice. Inside the test,
   `started = time.process_time(); time.sleep(0.3); self.assertLess(time.process_time() - started, 0.25)`. A
   sleeping process (what a loaded host looks like to a test) spends almost no CPU time, so the 0.25 s bound still
   holds.

Use invented names only. No real person's name, folder or text anywhere.

## Mutation checks (do them, then undo them with `cp`, never `git checkout --`)

Before each, `cp scripts/crew_decisions.py /tmp/vf65-crew-backup.py`; after, `cp /tmp/vf65-crew-backup.py
scripts/crew_decisions.py` and `cmp` the two. Report each result.

1. **A slow matcher still fails.** Make `key_in` burn CPU: at its first line insert
   `_t = time.process_time()` and `while time.process_time() - _t < 0.3: pass` (import `time` if the module doesn't).
   Run `python3 tests/crew_decisions_test.py Compartments.test_key_matcher_many_accents
   Compartments.test_key_matcher_no_cap_or_blow_up` (use the class name these tests are in; check with grep). They
   must fail on the 0.25 bound.
2. **A load-only slowdown no longer fails.** Same insertion but `time.sleep(0.3)` instead of the busy loop. The same
   two tests must pass.
3. Revert `subprocess_timeout` to `return base` as its only line: `test_subprocess_timeout_grows_with_load` must fail.
   Restore it from your own backup of the test file the same way.

## How to run it

- The suite: `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1 python3 tests/crew_decisions_test.py` from the repo
  root. It takes a long time on a loaded machine; run only the classes you touched while iterating
  (`python3 tests/crew_decisions_test.py LoadProofTiming Compartments`), then the whole file once at the end.
- The machine is loaded: never run more than one suite at a time.
- `cargo fmt --check` must still pass (you touch no Rust).

## Commits

One commit for the tests and the change, message in a file (`git commit -F`), subject line
`tests: VF65, the crew_decisions speed checks count CPU time and the subprocess limit grows with load (written by
Codex; lane: V1)`. No AI attribution trailer. Do not push.

Skills: `~/.codex/skills/tdd-skill/SKILL.md`.

## Report back

The diff summary, the red output of tests 1 and 2 before the change, the three mutation results, and the last lines
of the full-file run (its `Ran … tests` and `OK` lines, and both sweep print lines).
