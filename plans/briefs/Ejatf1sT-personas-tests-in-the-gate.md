# The gate also runs ai-personas' tests

Lane V, runner V2, 2026-12-25. Card `Ejatf1sT`. The private `ai-personas` repo imports this repo's
`scripts/crew_decisions.py`. A change here (`bcb01ff`) turned three of its tests red for two days, because this repo's
gate never ran them. The gate now runs them when that checkout is on the machine, and says so in one line when it isn't.

## What to change

Only `scripts/ci-local.sh`, `tests/ci_local_test.sh`, the `scripts/ci-local.sh` row of `README.md`'s table and the
`scripts/ci-local.sh` row of `.ai/PROJECT.md`'s table.

### `scripts/ci-local.sh`

1. Two functions beside `screens_steps`:
   - `personas_tests` runs `VOICE_DIR=$PWD bash "$personas_dir/scripts/ci.sh"`. The script has already changed to the
     repo's root, so `$PWD` is the checkout under test. Its failure must end the gate with its own exit code.
   - `personas_steps` finds the checkout, then adds one step or prints one note:
     - `personas_dir` is `$AI_PERSONAS_DIR` when that is set and not empty. Otherwise it is the folder `ai-personas`
       beside this repo's **main** checkout, so it also works from a linked git worktree: take
       `git rev-parse --path-format=absolute --git-common-dir` (the main checkout's `.git`), go up to the folder that
       holds the main checkout, and add `ai-personas`. If git can't answer, use `$PWD/.git` in its place; the gate must not
       stop there.
     - When `$personas_dir/scripts/ci.sh` is a file: `add 'ai-personas: bash scripts/ci.sh' personas_tests`. The label
       holds no path, because labels must be the same on every machine.
     - Otherwise: `note` exactly this one line and add nothing:
       `ci-local: no ai-personas checkout at <personas_dir>, skipping its tests (set AI_PERSONAS_DIR to run them)`
   - A short comment above them says why the gate runs another repo's tests. Don't write a real path in it.
2. Full tier: call `personas_steps` after the Rust block (after its `if $cargo_present … fi`) and before
   `screens_steps`. It comes after Rust because those tests use `target/debug/voice` when it exists, and by then it is
   the code under test.
3. Touched tier: run it only when a path matching `scripts/crew_*.py` changed. Use a flag like `screens` (`personas=false`,
   set in `map_path`). `scripts/crew_*.py` and `tests/crew_*.py` share one `case` arm today: keep that arm's picks for both, and set
   the flag only for the `scripts/` ones. Place the call after the Rust block, before `if $screens`. When the flag is
   off, print no note.

Change nothing else in the script. It must keep working in macOS's `/bin/bash` 3.2 with `set -euo pipefail`.

### `tests/ci_local_test.sh`

The test must never reach a real `ai-personas` checkout. Near the top, before the first run of the gate,
`export AI_PERSONAS_DIR="$tmp/no-personas"` (it never exists), with a one-line comment. The golden list stays as it is.

Add one new section, after the block that ends `Mac-only suite coverage and touched refusals passed`. It uses the
existing helpers and stubs, and everything in it lives under `$tmp`. Fixtures:

- `$tmp/beside/voice`, a `git clone -q` of `$tmp/wt` (its suites are already stubs), and `$tmp/linked`, a linked git worktree
  added from that clone (detached).
- `$tmp/beside/ai-personas/scripts/ci.sh`, a stub that appends `personas beside <VOICE_DIR>` to `$CI_LOCAL_MARKER` and exits
  `${CI_PERSONAS_EXIT:-0}`. `$tmp/named/scripts/ci.sh`, the same with `personas named <VOICE_DIR>`.

Cases, each with its own failure message. Run the gate with the `Darwin` `uname` stub (`gate_on Darwin`), from the
folder the case names, and compare folders by their physical paths (`pwd -P`): a Mac's temp folder is behind a link.

1. From `$tmp/beside/voice` with `AI_PERSONAS_DIR` unset: exit 0, the marker holds `personas beside` with that
   checkout's own folder exactly once, the output has the label `ai-personas: bash scripts/ci.sh`, no skip note.
2. From `$tmp/linked` with it unset: the same sibling runs, and `VOICE_DIR` is `$tmp/linked`, not the main checkout.
3. Case 1 with `CI_PERSONAS_EXIT=3`: the gate exits 3 and never prints `ci-local: all passed`.
4. From `$tmp/beside/voice` with `AI_PERSONAS_DIR="$tmp/named"`: `personas named` runs and `personas beside` does not.
5. From `$tmp/beside/voice` with `AI_PERSONAS_DIR="$tmp/no-personas"`: exit 0, `ci-local: all passed`, no `personas` line in the
   marker, and stderr has the exact skip line exactly once.
6. `--list` in case 1's setup prints the label and runs nothing (the marker stays empty).
7. Touched tier, listed: a change to `scripts/crew_decisions.py` lists the label. A change to
   `scripts/slack_mine.py`, and one to `tests/crew_decisions_test.py`, does not list it and prints no skip note.
8. When cargo is present: in a `--list` of the full tier the label comes after the last `cargo` line and before the first `pnpm`
   line.

End the section with `echo 'ci_local_test: ai-personas run, failure and skip passed'`, and leave the shell in `$tmp/wt`
with `AI_PERSONAS_DIR` set to the missing folder again, as the rest of the test expects.

This file has a drift guard that scans test files for paths they read. If the new section trips it, reshape
the section, not the guard, and say so in your report.

### The two table rows

One added sentence each, in plain words: the gate also runs `ai-personas`' tests, a private repo that uses
`scripts/crew_decisions.py`, when that checkout is beside this one or `AI_PERSONAS_DIR` names it, and prints a line when it skips them.

## Tests first

Write the test section first and run `bash tests/ci_local_test.sh`. It must fail on case 1's own assertion, not on a
setup error. Then change the script and run it again until it passes. Report the red line and both exit codes.

## Run (report each exit code)

```
bash tests/ci_local_test.sh
shellcheck scripts/ci-local.sh tests/ci_local_test.sh
```

Don't run the full `scripts/ci-local.sh`: it runs for a long time, and another run may be using this machine. Don't
commit. Touch no other file. No real person's name, handle or path anywhere.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/code-quality/SKILL.md`.

## Fix-up 1 (review of the first pass)

1. `personas_steps` in `scripts/ci-local.sh`: drop the `2>/dev/null` and the `|| common_dir=$PWD/.git` fallback, so the line is
   only `common_dir=$(git rev-parse --path-format=absolute --git-common-dir)`. The gate can't pass outside a git
   checkout anyway (`tests/ci_local_test.sh` adds a worktree), so the fallback is an untested branch. This replaces the
   brief's sentence about git not answering.
2. In both table rows (`README.md`, `.ai/PROJECT.md`), replace the added sentence with: ``When a checkout of `ai-personas`
   (a private repo that uses `scripts/crew_decisions.py`) is beside this one, or `AI_PERSONAS_DIR` names it, it also
   runs that repo's tests; otherwise it prints a line saying it skipped them``. On one line, as a table row needs.

Run `bash tests/ci_local_test.sh` and the two-file shellcheck again. Touch nothing else, and don't commit.

## Fix-up 2 (the Verifier and the security review)

Files: `scripts/ci-local.sh`, `tests/ci_local_test.sh`, `.ai/SECURITY.md`. Write each test first and see it fail.

1. **Only the user's own checkout runs.** Someone else's folder beside a clone in a shared place must not run. In
   `personas_steps`, the step is added only when `$personas_dir/scripts/ci.sh` is a file and both `$personas_dir` and that
   file are owned by the user (`[ -O … ]`). Otherwise the note, now worded:
   `ci-local: no ai-personas checkout of yours at <personas_dir>, skipping its tests (set AI_PERSONAS_DIR to run them)`.
   Test, as case 9: `AI_PERSONAS_DIR` names a folder whose `scripts/ci.sh` is a symlink to `/bin/ls` (a file root owns).
   The gate exits 0, runs nothing there, and prints that note once. Skip the case with a printed line when `id -u` is 0.
2. **Say what was judged.** `personas_tests` first prints one line to stdout, because the checkout is used as it stands:
   `ci-local: ai-personas at <short sha>`, plus `, with uncommitted changes` when
   `git -C "$personas_dir" status --porcelain` prints anything. When the folder is not a git checkout, the line is
   `ci-local: ai-personas at an unknown commit`, and git's own error is not shown. A failing git call must never end the gate here. Test:
   cases 1 and 4 have plain folders, so assert the unknown line in case 1. For case 4 make `$tmp/named` a git repo with one
   commit: assert the short sha line, then add an untracked file and assert the longer line in a second run.
   `$tmp` is not inside a git checkout; keep it so.
3. **The vacuous half of case 7.** For `scripts/slack_mine.py` and `tests/crew_decisions_test.py`, also list with
   `AI_PERSONAS_DIR="$tmp/no-personas"` and assert there is no skip note. For `scripts/crew_decisions.py`, with the same
   missing folder, assert the note is printed once.
4. `.ai/SECURITY.md`: one row at the end of the *Controls* table. Risk: the gate runs a script from outside this
   repo. Control: `scripts/ci-local.sh` runs only `scripts/ci.sh` in the `ai-personas` checkout that `AI_PERSONAS_DIR` names or
   that sits beside the main checkout, only when the user owns the folder and the script, and prints the commit it
   ran and whether it had uncommitted changes. Its output can hold private text, so it stays in the local log and is never
   quoted in this repo. Proven how: `tests/ci_local_test.sh`.

Run `bash tests/ci_local_test.sh` and the two-file shellcheck again. Touch nothing else, and don't commit.

## Fix-up 3 (the second Verifier pass)

Files: `scripts/ci-local.sh`, `tests/ci_local_test.sh`, `.ai/SECURITY.md`. Test first.

1. `personas_tests`: when the commit is known but `git status` fails, the line must not read as clean. It ends
   `, changes unknown`. Run that status as `git --no-optional-locks -C "$personas_dir" status --porcelain`, so it never writes the other checkout's
   index. The unknown-commit line stays exactly as it is, with no suffix. Test: a third run in case 4 with
   `$tmp/named/.git/index` overwritten by the word `broken` asserts
   `ci-local: ai-personas at <short sha>, changes unknown`, exit 0, and that the named script still ran once.
2. A one-line comment at case 9: it covers the script's owner only, because a folder another account owns can't be made
   without root.
3. The new row of `.ai/SECURITY.md`: the control says it prints the commit it ran, or that the commit or its changes are
   unknown; the output goes only to the gate's own output, and not quoting it in this repo is a rule for people, not
   enforced. *Proven how* becomes: `tests/ci_local_test.sh` (the script's owner; the folder's owner is checked by reading only).

Run `bash tests/ci_local_test.sh` and the two-file shellcheck again. Touch nothing else, and don't commit.
