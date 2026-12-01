# FC2.2 fix-up 1 brief: the Verifier's and the security review's should-fixes

You are Codex; implement this in the worktree you were started in, on top of `HEAD`, with the same rules as
`plans/briefs/FC2.2-voice-updater-agent.md` (read it first: skills, Bash 3.2, uncommitted changes, scratch only in
`mktemp -d`). Tests first: each new case must go red before its fix. Change nothing the five items below don't need.

## 1. `--uninstall` works with the checkout gone (`scripts/install-voice-updater.sh`)

Today the repo and updater checks run before the uninstall branch, so `--uninstall` exits 1 when the checkout was
moved or deleted. Move the uninstall branch (and the names it needs: `label`, `dest`, `domain`, `state`,
`launchctl`) above the repo resolution, so uninstall never resolves the repo or needs git. Test: `--uninstall`
with `VOICE_UPDATE_REPO` naming a folder that does not exist exits 0, calls `bootout`, removes the plist.

## 2. Only our own processes (`scripts/voice-update.sh`)

Both `ps` calls in `relaunch_if_due` become `"$ps" -xww -U "$(id -u)" -o pid=,etime=,command=` (read `id -u` once
into a local). Comment: another user's process can carry the same path, and our TERM to it would fail and stall
the relaunch. Test: the `ps` stand-in's recorded arguments equal exactly `-xww -U <uid> -o pid=,etime=,command=`.

## 3. A gate nobody else can change (`scripts/install-voice-updater.sh`)

The agent runs the gate as this user every 15 minutes, so a gate another user can write is their code running as
us. After the existing absolute/regular/executable check, refuse (exit 2, nothing written, launchctl never
called) unless both the gate file and its parent folder are owned by the current user or by root
(`stat -f %u`) and are writable by neither group nor others (`stat -f %Lp`: the group and other digits have no
`2` bit; test with arithmetic on the octal mode, e.g. `$(( 8#$mode & 8#022 ))` is 0). Message:
`install-voice-updater: the gate and its folder must belong to you or root and be writable only by their owner: <path>`.
Tests: a gate with mode 775 is refused; a gate in a folder with mode 777 is refused; the existing good gate
(mode 755 in a 755 folder the test owns) still installs. (Owner-is-someone-else can't be made without root; don't
test it.)

## 4. Voice is never left closed (`scripts/voice-update.sh`)

Once `relaunch_if_due` has sent TERM, three exits return without opening Voice (the wait loop's `ps` failing, the
quit timeout, `sleep` failing), and a failed `open` leaves it closed too; the next run then sees no Voice and does
nothing. Fix with a marker:

- Right after the TERM loop, `: >"$state/reopen-pending"` (failure ignored).
- After a successful `open`, `rm -f "$state/reopen-pending"`.
- New function `reopen_if_pending`, called as `reopen_if_pending || true` once per run, right **before** the first
  `relaunch_if_due` call (under the lock, only when `dry_run` is 0), at **any hour**: when the marker exists, scan
  `ps` as in item 2 for a process at exactly `$exe` (same exact-path rule; read the executable name the same way;
  any read failure returns). One is running: remove the marker (Voice is back), no log. None is running: `"$open"
  "$app"`; success removes the marker and logs `reopened Voice after the 04:00 relaunch`; failure logs
  `could not reopen Voice after quitting it` and keeps the marker. Share the executable-name read and the
  exact-path scan with `relaunch_if_due` through small helpers rather than copying them.
- Change the timeout line to `Voice did not quit within <n> s; it reopens once it has quit` (the old "trying again
  on the next run" is no longer what happens).

Tests: (a) stubborn in the window: marker written, no open; then a second run at hour `12` with the process gone
opens Voice once, logs the reopened line, removes the marker. (b) open fails: marker kept; a second run at hour
`12` with open working opens and clears it. (c) marker present and Voice running at hour `12`: no open, marker
removed. (d) a successful relaunch leaves no marker. (e) `--dry-run` with a marker and no Voice: no open, marker
kept. (f) the first `ps` scan failing (`ps-fail`) in the window: nothing killed or opened. (g) an `Info.plist` with
no `CFBundleExecutable` in the window: nothing killed or opened, the `could not read Voice's executable name` line
logged.

## 5. A failed load says what to do (`scripts/install-voice-updater.sh`)

When `bootstrap` fails, wait 1 second and try once more (launchd can still be tearing down the old job). If the
second try fails too: `install-voice-updater: launchctl could not load <dest>; run this again to load it` on
stderr, exit 1. Test: a launchctl stand-in that fails the first `bootstrap` and passes the second installs (exit
0, two bootstrap lines); one that always fails exits 1 with the new line after two tries.

## Run

As in the first brief: shellcheck on touched files, `/bin/bash tests/install_voice_updater_test.sh`,
`/bin/bash tests/voice_update_test.sh`, `bash tests/ci_local_test.sh`. Mutations (scratch copy, `cp` back, `cmp`),
each must go red: `-U` dropped; the uninstall branch moved back below the repo check; the gate mode check removed;
the marker not written after TERM; `reopen_if_pending` opening while Voice runs; the bootstrap retry removed.
End with a short report: red reasons, mutation results, totals.
