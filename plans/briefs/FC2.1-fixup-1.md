# FC2.1 fix-up 1 brief: the review findings on `voice-update.sh`

Work on top of `HEAD` in this worktree. Read `plans/briefs/FC2.1-voice-update.md` (the first brief) and
`AGENTS.md` first. Same skills, same rules: leave every change uncommitted, scratch only under a fresh
`mktemp -d`, at most 2 heavy processes. Tests first: each new case below must fail on `HEAD` on its assertion
(say which), then pass. Change only `scripts/voice-update.sh`, `tests/voice_update_test.sh`,
`scripts/ci-local.sh` and `tests/ci_local_test.sh`.

## Must-fix

1. **The green copy is written beside, then renamed into place.** Today `git show … >"$state/updater.sh"`
   rewrites the file in place, before the lock, while another run may be executing it (bash reads a script by
   offset, so that run resumes in the middle of other text, or stops silently). Write it to
   `mktemp "$state/updater.XXXXXX"`, then `mv -f` it over `$state/updater.sh` (a rename leaves the running shell
   its old file). Comment why. Case: after a re-exec run, note `stat -f %i "$state/updater.sh"`; move green to a
   different updater and run again; the inode differs and no `updater.*` temp file is left.

## Should-fix

2. **Green must be on `main`.** The fetch also takes main:
   `"$net_git" -C "$repo" fetch --quiet origin +refs/green/main:refs/remotes/origin/green-main
   +refs/heads/main:refs/remotes/origin/main` (one command). Right after the "no green commit" check, and
   **before** the re-exec, when `git -C "$repo" merge-base --is-ancestor "$commit" refs/remotes/origin/main`
   fails, refuse: unless `failed-commit` already equals that commit, write it there, log
   `FAILED <short>: green is not on main` and notify once (the same notify text shape as `fail()`), then exit 1.
   Move the `commit`/`short` computation and the notify helper up so this works before the lock; keep `fail()`
   for the rest. Comment: someone who can push only to `main` must not be able to run code here through green.
   Cases: green pushed to a commit that is not on main (and whose `scripts/voice-update.sh` differs) is
   refused, exit 1, one notification, nothing built, no re-exec (the re-exec marker is absent); a second run
   notifies nothing more. Update case 1's expected net-git arguments.
3. **Cleanup never wedges the lock.** In `remove_worktree` and `cleanup`, every step is non-fatal (`|| true`),
   and before `rm -rf "$worktree"` run `chmod -R u+w "$worktree" 2>/dev/null || true` so a read-only folder a
   build left can be removed. Drop the bare `git worktree prune` (it also forgets the person's own worktrees
   whose folder is missing at that moment); instead `worktree add` gets `--force`, which re-uses a path that is
   registered but missing. Case: a build stand-in mode that leaves a read-only folder (`chmod 555` on a folder
   holding a file) and then succeeds; afterwards `lock/` and `worktree/` are gone; move green and the next run
   installs.
4. **The lock has an owner.** After `mkdir "$lock"`, write a token (`$$` plus `$RANDOM`, or a `mktemp -u` name)
   to `$lock/owner`. `cleanup` removes the lock (`rm -rf`) only when `$lock/owner` still holds this run's token.
   A stale lock (older than 180 minutes) is first renamed to `mktemp -u "$state/lock.stale.XXXXXX"` and the
   renamed copy removed, so two runs meeting one stale lock can't both take the new one. Cases: a build stand-in
   mode that overwrites `$state/lock/owner` with `other` mid-build: after the run, `lock/` still exists; a lock
   dated 170 minutes ago (`touch -t "$(date -v-170M +%Y%m%d%H%M)"`) still skips; the existing over-180 case
   still builds and leaves no `lock.stale.*`.
5. **Every step reports its failure.** `git worktree add` failing → `fail 'could not make the scratch
   worktree'`; `mktemp -d` for the unzip failing → `fail 'could not unpack the app zip'`; `ditto -x` failing →
   `fail 'could not unpack the app zip'` (only the folder check keeps `the app zip has no Voice folder`).
   Case: a pre-existing non-empty, unregistered `$state/worktree` that can't be removed is not practical; instead
   a case with a stale **registered** leftover worktree at `$state/worktree` (made by
   `git -C clone worktree add --detach "$state/worktree" HEAD` plus a junk file) builds and installs normally.
6. **The state folder is private.** `chmod 700 "$state"` after `mkdir -p` (build logs carry paths). Case: the
   mode reads `700` (`stat -f %Lp`).
7. **Pin the real build contract, and fix the picks.** Add a case that reads the repository's real
   `scripts/build-mac-app.sh` and `builder/install/install.sh` (not copies) and asserts, with `grep -F`, the
   lines the updater relies on: `name="voice-$version-mac-$label"`, `zip="$repo/dist/$name.zip"`,
   `package="$staging/Voice"`, `cp builder/install/install.sh "$package/install.sh"`, and in the installer
   `1:--no-open) no_open=true ;;`. In `scripts/ci-local.sh` keep the `voice_update` picks for
   `scripts/build-mac-app.sh` and `builder/install/*` (now true), drop them from `scripts/fetch-radio.sh` and
   `tests/build_mac_app_test.sh`, give the new `scripts/voice-update.sh)` line a comment like its neighbours,
   and mirror all of it in `tests/ci_local_test.sh`.
8. **Close the surviving mutations** with assertions in existing or new cases:
   - `last-build.log` is truncated per build: the build stand-in echoes a per-run marker (for example the
     sha), and after the second build the log holds only the second marker;
   - the `PATH` line: the build stand-in records `$PATH`; it starts with `$HOME/.cargo/bin:`;
   - gate output is discarded: neither `update.log` nor the run's stdout holds `discard gate stdout`;
   - the re-exec passes the repo: the re-exec stub also records `$VOICE_UPDATE_REPO`; it equals the clone;
   - the pre-build worktree removal: covered by item 5's leftover case;
   - `rm -rf "$worktree"`: covered by item 3's read-only case.

## Mutations to report (scratch copy, `cp` back, `cmp`; never `git checkout --`)

Each must turn a case red: write `updater.sh` in place again; drop the on-main check; make one cleanup step
fatal again; remove the lock without checking its owner; reap a stale lock with `rmdir` instead of the rename;
drop `chmod 700`; append `last-build.log`; drop the `PATH` line; stop discarding gate output; re-exec without
`VOICE_UPDATE_REPO`; drop the pre-build `remove_worktree`.

## Run

`shellcheck` on the four files; `bash tests/voice_update_test.sh`; `bash tests/ci_local_test.sh`. Report: each
new case's red reason on `HEAD`, the mutation results, totals.
