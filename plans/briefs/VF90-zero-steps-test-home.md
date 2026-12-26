# VF90: the zero-matcher-steps test gets a home with a fixed name

**Test-only change, one test, one file:** `tests/crew_decisions_test.py`,
`Compartments.test_unrelated_folder_takes_zero_matcher_steps`. Change no script and no other test.

## What is wrong

The test says a folder that has nothing to do with a fence costs zero matcher steps. The matchers skip a name when a
fixed stretch of the fence's spelling is missing from it (`fixed_text`, `fixed_key_text` in
`scripts/crew_decisions.py`). `~/straße` folds to `strasse`; `st` and `ss` may each be typed as one letter that
Claude Code writes as `-`, so the fixed stretches left are the home's part, `ra` and `e`. The home is part of both
the fence and the folder, and here it is a random temporary folder. When its name holds `ra`, nothing is missing, the
matcher runs, and the test fails. The matcher is right; the test's home is not fixed.

Red, every time:

    mkdir -p /tmp/x/straq
    TMPDIR=/tmp/x/straq python3 -I tests/crew_decisions_test.py \
      Compartments.test_unrelated_folder_takes_zero_matcher_steps

## The change

- Inside that test, run everything, the `name` line included, under
  `with patch.dict(os.environ, {"HOME": "/Users/sam"}):`, the invented home that
  `test_record_mined_under_another_home_is_fenced_by_a_home_fence` already uses. The folder need not exist.
- Above the `with`, a comment of at most two lines: a random home can hold a fence's fixed letters (`ra` of
  `strasse`), and the matcher then rightly runs.
- Keep the four fences, both assertions and the `subTest`s as they are.

## Checks

- The command above passes, and so does the test with the default `TMPDIR`.
- The test fails when `fixed_text` returns `()`, and when `fixed_key_text` returns `()` (each on its own). Restore
  the script after each; `git diff` must show only the test file.
- Do not commit.
