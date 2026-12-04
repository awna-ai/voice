# Brief: record mode, fix-up 1 (Verifier should-fixes; card QWEieziJ, lane V)

Read first: `plans/briefs/record-mode.md` (the original brief), commit `c8896d6b`, and
`~/.codex/skills/tdd-skill/SKILL.md`. **Tests only. Do not change any non-test code.**

The Verifier found two gaps where removing a guard would leave every test green. Close them:

1. **An invalid `--mode` passed as a flag** is untested in both languages. Deleting the Rust
   `value_parser(["tactical", "linear"])` in `builder/cli/src/record.rs`, or the Python
   `choices=("tactical", "linear")` on `--mode` in `scripts/crew_decisions.py`, would still pass.
   - Rust, `builder/cli/tests/record.rs`: add `--mode strategic` (and `--mode Linear`) as cases in
     the test that checks member flags and choices are usage errors without writing (around line
     496, `member_flags_and_choices_are_usage_errors_without_writing`). Expect exit 2 and no log.
   - Python, `tests/crew_decisions_test.py`: add a test that `record` with valid flags plus
     `--mode strategic` exits 2 and writes no log.
2. **"mode is the last key on a member with compartments"** is untested: the only key-order check
   uses a member without compartments, so moving the `line["mode"] = …` insert above the
   compartments block would still pass.
   - Python: add a test that records with `--mode tactical` for a member whose config has
     compartments (reuse the existing fixtures for compartment members in
     `tests/crew_decisions_test.py`; find them with `grep -n compartments tests/crew_decisions_test.py`),
     and asserts the row's keys end with `compartment` then `mode`. When the existing fixture
     produces `fence_folder_resolved`, the order ends `fence_folder, fence_folder_resolved,
     compartment, mode`.
3. Small additions:
   - In `help_shows_member_flags_without_writing` (Rust), add `--mode` to the flags the help must show.
   - Add `"mode": ""` to the stdin refusal cases in both languages (Rust near line 259, Python near line 321).

Red-check each new test: temporarily remove the guard it protects, confirm the test fails, then
restore the guard exactly (use `git diff` on the non-test files to prove they are unchanged
before you finish).

Verification: `cargo test -j 2 -p voice-cli --test record` and
`python3 -m unittest tests.crew_decisions_test`. Do not run `ci-local.sh`. Do not commit.
