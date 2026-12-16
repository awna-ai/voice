# VF71: the crew_decisions test children get a 300-second base limit

Card VF71 (`eripX4aj`, Persona Builder board). Test-only slice: it changes `tests/crew_decisions_test.py` and nothing
else outside this brief and the record.

## Why

`tests/crew_decisions_test.py` runs `scripts/crew_decisions.py` as a child with `timeout=subprocess_timeout()`.
`subprocess_timeout(base=60)` returns `base * min(10, max(1, load1 / os.cpu_count()))`.

Measured on Teo (12 cores, 2026-12-16):

- At load1 about 11, each `mine` child of
  `Compartments.test_filter_override_grid_only_adds_its_own_records` takes 5.0 to 7.2 s (limit 60 s).
- In VF60's land attempt 2 (load1 about 23), the same child ran past its limit of 114.6 s and the gate went red with
  `subprocess.TimeoutExpired`. The whole suite took 2,173 s that run, against 285 to 391 s on its green runs.

So a child slowed 16 times or more while load1 over cores said 1.9. The load average does not see what slows the
child (memory pressure, swap), so no formula on it can be trusted to hold. A hung child must still fail, so the limit
stays; it gets more room.

## The change (decided; do not choose another)

1. In `tests/crew_decisions_test.py`, change the default of `subprocess_timeout` from `base=60` to `base=300`. Keep
   the load stretch and the 10x cap exactly as they are. Update its docstring only if it names 60.
2. Pin it first (test-first): in `LoadProofTiming.test_subprocess_timeout_grows_with_load`, the default-base
   expectations become `(4 * cores, 1200)`, `(1.0, 300)`, `(1000.0, 3000)`, and the `OSError` case `300`. Keep the
   `subprocess_timeout(5) == 5` line as it is (an explicit base is not stretched at load == cores).
3. Change nothing else: no call site, no other file, no new helper.

## Order and checks

1. Edit the test expectations; run
   `python3 -m unittest tests.crew_decisions_test.LoadProofTiming -v` from the repo root and confirm it FAILS on the
   assertion (`60 != 300` or alike).
2. Change the default; run the same command and confirm it passes.
3. Do not run the whole suite (the reviewer runs it); do not commit.

Skill: `~/.codex/skills/tdd-skill/SKILL.md` (red, then green). The repo is public: no real person's name or path in
anything you write.
