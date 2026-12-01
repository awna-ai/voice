# FC2.1 brief: Voice's updater builds and installs from green

You are Codex; implement this in the worktree you were started in, on top of `HEAD`. Read `AGENTS.md` first
(public repo: no real person, no private machine, product or team name, no fixed path to anyone's clone).
Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/infrastructure/SKILL.md`. Leave every change
uncommitted (your sandbox can't write git metadata); Claude commits. Scratch only under a fresh `mktemp -d`,
removed when done. At most 2 heavy processes at a time.

Your launch prompt names a **reference updater and its test** from another project. Read both for their
structure (lock, state files, stand-in seams, a disposable bare origin and clone in the test); copy nothing that
names that project, and implement only what this brief decides. Where the two differ, this brief wins.

## What it is

A machine that builds Voice from source keeps its installed `~/Applications/Voice.app` on the repo's verified
green commit: the ref `refs/green/main` on `origin`. A scheduler (a later card: a LaunchAgent every 15 minutes)
runs `scripts/voice-update.sh`. This card is the script and its test only: no LaunchAgent, no relaunch of a
running Voice.

## `scripts/voice-update.sh` (new; decided, do exactly this)

`Usage: scripts/voice-update.sh [--force | --dry-run]`. Any other argument, or both flags, or one twice: the usage
line on stderr, exit 2.

- `--force`: build and install even when up to date, and retry a commit that failed.
- `--dry-run`: print `would build <short sha> from refs/green/main` (or nothing when up to date) on stdout; build,
  install and record nothing, and never take the gate.

Order of steps:

1. `set -euo pipefail`. Not on macOS (`uname -s` ≠ `Darwin`): `voice-update: macOS only` on stderr, exit 1.
2. `PATH` gets `$HOME/.cargo/bin:$HOME/Library/pnpm:$HOME/Library/pnpm/bin:/opt/homebrew/bin:/usr/local/bin`
   prepended (a scheduler's PATH has no cargo, pnpm or node). Comment why.
3. The repo is `VOICE_UPDATE_REPO`, else the main checkout of the clone the script sits in (from the script's own
   directory: `git rev-parse --git-common-dir`, its parent), so a copy in a worktree still finds the clone. State
   is `$HOME/.local/state/voice/update/` (`mkdir -p`). Files there: `update.log`, `last-build.log`,
   `installed-commit`, `installed-at`, `failed-commit`, `lock/`, `worktree/`, `updater.sh`.
4. `log()` appends `YYYY-MM-DD HH:MM:SS <text>` to `update.log` and prints the same line on stdout.
5. **Network git is Apple's git.** `net_git` is `VOICE_UPDATE_NET_GIT`, else `/usr/bin/git` when it is
   executable, else `git`. Comment why: a background process on macOS can be refused the local network unless
   the binary is Apple's own, and the green ref may live on a machine on the local network. Only the fetch uses
   it; every other git call is plain `git`.
   `"$net_git" -C "$repo" fetch --quiet origin +refs/green/main:refs/remotes/origin/green-main`. On failure log
   `fetch failed; using the last fetched green` and go on. Then, if `refs/remotes/origin/green-main` does not
   exist, log `no green commit fetched yet; nothing to update` and exit 0.
6. **Run the green copy of this script.** Unless `VOICE_UPDATE_REEXEC` is set: when
   `refs/remotes/origin/green-main:scripts/voice-update.sh` exists and its blob differs from
   `git hash-object` of the running script, write it to `$state/updater.sh` and
   `VOICE_UPDATE_REEXEC=1 VOICE_UPDATE_REPO="$repo" exec bash "$state/updater.sh" "$@"`. Comment: whoever moves
   green already decides what is built, so running its updater adds no trust.
7. **Lock.** `mkdir "$state/lock"`; a lock older than 180 minutes is removed first (a run that died); when held,
   log `another update is running; skipping` and exit 0. An `EXIT` trap removes the lock and the scratch worktree
   (step 11's removal).
8. **Decide.** `commit` = full sha of the green ref, `short` = 12 characters. Unless `--force`, nothing to do
   (exit 0, no log line) when `installed-commit` equals `commit` and `$HOME/Applications/Voice.app` exists, or
   when `failed-commit` equals `commit` (a commit that failed was already reported; wait for green to move or
   `--force`). `--dry-run` prints its line here and exits 0.
9. **Gate.** When `VOICE_UPDATE_GATE` is set and non-empty, run it as one executable path with no arguments and
   its output discarded. Exit 2 means wait: log `the gate says wait; trying <short> again on the next run`, exit 0.
   Any other exit code goes on (log a non-zero one: `the gate exited <n>; building anyway`). Comment the contract
   (0 go, 2 wait; any other code never blocks updates forever). Unset or empty means no gate.
10. **Build in a scratch worktree**, never in the clone's own working tree: remove any old
    `$state/worktree` (`git -C "$repo" worktree remove --force` when registered, then `rm -rf`, then
    `git -C "$repo" worktree prune`), then `git -C "$repo" worktree add --detach --quiet "$state/worktree"
    "$commit"`. In it, with its output (stdout and stderr) to `last-build.log`: `VOICE_UPDATE_BUILD_CMD` when set
    (run with no arguments, cwd the worktree), else `bash scripts/build-mac-app.sh`. Log
    `building <short>` before. A non-zero exit fails with `the build failed`.
    The build leaves one zip: `dist/voice-*-mac-*.zip` in the worktree. Not exactly one match fails with
    `the build left no single app zip`. Unzip it with `/usr/bin/ditto -x -k <zip> <a fresh mktemp -d>` (removed
    by the trap); the folder `Voice` inside must hold `install.sh` and `Voice.app`, else fail with
    `the app zip has no Voice folder`.
11. **Install.** With output appended to `last-build.log`: `VOICE_UPDATE_INSTALL_CMD "<that Voice folder>"`
    when set, else `bash "<that Voice folder>/install.sh" --no-open` (which replaces the app only after its own
    checks and runs `voice radio install`). A non-zero exit fails with `the install failed`. The old app stays
    unless the installer replaced it (the installer swaps it in only at its end).
12. **Record.** `commit` to `installed-commit`, `date '+%F %T'` to `installed-at`, remove `failed-commit`, log
    `installed <short>`. Remove the scratch worktree (as in step 10) and exit 0.
13. **fail()**: write `commit` to `failed-commit`, log `FAILED <short>: <why> (log: <state>/last-build.log)`,
    notify once, exit 1. Notify: `VOICE_UPDATE_NOTIFY "Voice" "<text>"` when set, else `/usr/bin/osascript` with
    the `on run argv` form (title and text as arguments, never spliced into the script), output dropped, its
    failure ignored. Text: `Updating Voice to <short> failed: <why>. Log: <state>/last-build.log`. Because a
    failed commit is skipped until green moves, each new failure notifies once. A gate wait and a fetch failure
    are never failures and never notify.

A header comment says what the script does, the flags, each environment variable (the stand-ins are for tests),
and the state files, in plain words. No private term anywhere.

## `tests/voice_update_test.sh` (new; write it first, red on the missing script)

macOS only: off a Mac print `voice_update_test: skipped (macOS only)` and exit 0. Build a disposable bare
`origin.git`, an `upstream` clone that commits and pushes `refs/green/main`, and the `clone` the script updates
(each commit carries a byte-identical copy of the real `scripts/voice-update.sh`, so no re-exec happens unless a
case wants it). Every case gets a fresh `HOME` under the scratch dir and runs the real script with
`VOICE_UPDATE_REPO`, plus stand-ins on disk:

- `VOICE_UPDATE_NET_GIT`: logs its arguments to a file, then `exec git "$@"`; a variant exits 128.
- `VOICE_UPDATE_BUILD_CMD`: records `pwd` and `git rev-parse HEAD`, then makes
  `dist/Voice/{install.sh,Voice.app/}` and zips it with `ditto -c -k --keepParent` to
  `dist/voice-9.9.9-mac-arm64.zip`; a variant exits 1; a variant leaves no zip.
- `VOICE_UPDATE_INSTALL_CMD`: records its argument, checks the folder holds `install.sh` and `Voice.app`, and
  creates `$HOME/Applications/Voice.app`; a variant exits 1.
- `VOICE_UPDATE_NOTIFY`: appends its arguments to a file.
- `VOICE_UPDATE_GATE`: exits with a code a file in the case names.

Cases (each asserts exit code, state files, and the stand-in records):

1. First run builds and installs green: exit 0; `installed-commit` = the green sha; the build ran in
   `$HOME/.local/state/voice/update/worktree` at that sha, never in the clone (the clone's `HEAD` and status are
   unchanged); the install got a folder holding `install.sh` and `Voice.app`; the net-git log holds the `fetch`
   and no other git command; the scratch worktree is gone and `git worktree list` shows only the clone.
2. A second run with green unchanged builds nothing.
3. Green moves: the new sha is built and recorded.
4. A failed build: exit 1, `failed-commit` = sha, `installed-commit` unchanged, no install, one notification
   naming the short sha; a second run builds nothing and notifies nothing more; `--force` builds it again.
5. A failed install: exit 1, `failed-commit` set, `installed-commit` unchanged, one notification.
6. A build that leaves no zip fails with its reason in `update.log`.
7. The gate: exit 2 builds nothing (exit 0, the wait line logged, no failure, no notification); exit 1 builds;
   unset builds.
8. The lock: a fresh `lock/` skips (exit 0, nothing built); one dated over 180 minutes ago (`touch -t`) is
   cleared and the run builds.
9. `--dry-run` prints the would-build line, builds nothing, writes no `installed-commit`; usage errors exit 2.
10. The app missing with `installed-commit` = green rebuilds.
11. A failing net git with a green fetched before: logs `fetch failed`, still installs the last fetched green;
    with nothing ever fetched: exit 0, `no green commit fetched yet` logged, nothing built.
12. Re-exec: a green commit whose `scripts/voice-update.sh` differs (a short script writing
    `$VOICE_UPDATE_REEXEC` to a marker file) runs instead: the marker reads `1`.

Mutations (scratch copy of the script, `cp` back, `cmp`; never `git checkout --`), each must turn a case red:
the decide step ignores `installed-commit`; the gate's exit 2 is ignored; the fetch uses plain `git`; the
`failed-commit` skip is dropped; the scratch worktree is not removed; the build runs in the clone.

## Wire it into the gate

`scripts/ci-local.sh` and `tests/ci_local_test.sh` list the shell suites in several places. Add `voice_update`
everywhere `build_mac_app` appears as a suite (the suite list, the shellcheck line with both new files, and the
touched-tier picks: `scripts/voice-update.sh` and `tests/voice_update_test.sh` pick `voice_update`, and
`scripts/build-mac-app.sh` picks it too, since the updater reads the build's zip), and mirror each in
`tests/ci_local_test.sh`. Change nothing else.

## Run

`shellcheck` on both new files; `bash tests/voice_update_test.sh`; `bash tests/ci_local_test.sh`;
`bash scripts/ci-local.sh --tier touched --list` shows the new suite. End with a short report: the red reason,
mutation results, and totals.
