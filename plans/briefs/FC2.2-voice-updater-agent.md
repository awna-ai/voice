# FC2.2 brief: Voice's updater agent and its 04:00 relaunch

You are Codex; implement this in the worktree you were started in, on top of `HEAD`. Read `AGENTS.md` first
(public repo: no real person, no private machine, product or team name, no fixed path to anyone's clone).
Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/infrastructure/SKILL.md`. Leave every change
uncommitted (your sandbox can't write git metadata); Claude commits. Scratch only under a fresh `mktemp -d`,
removed when done. At most 2 heavy processes at a time.

Read `scripts/voice-update.sh` and `tests/voice_update_test.sh` first (FC2.1, landed): this card extends both
and copies their style (one executable path per stand-in, `log()`, a disposable bare origin in the test).

**Bash 3.2.** The agent runs `/bin/bash`, which is 3.2 on macOS. No associative arrays, `mapfile`, `${x,,}`,
`|&`, or `"${arr[@]}"` on a possibly empty array under `set -u`. Run both scripts' cases under `/bin/bash`.

## What it is

FC2.1's `scripts/voice-update.sh` builds and installs Voice from `refs/green/main`. This card adds (1) the
installer of the LaunchAgent that runs it every 15 minutes, and (2) a relaunch: after an install, a running
Voice older than the installed bundle is quit and reopened at the first run inside 04:00 to 04:59 local time,
never outside it.

## 1. `scripts/install-voice-updater.sh` (new, mode 755; decided, do exactly this)

`Usage: scripts/install-voice-updater.sh [--gate <path> [--hold-on-battery] | --uninstall]`. Any other argument,
a flag twice, `--gate` with no value, or `--uninstall` with anything else: that line on stderr, exit 2.
`--hold-on-battery` without `--gate`: `install-voice-updater: --hold-on-battery needs --gate (it only changes
what the gate answers)` on stderr, exit 2.

1. `set -euo pipefail`. Not macOS: `install-voice-updater: macOS only` on stderr, exit 1 (after argument
   parsing, so usage errors exit 2 everywhere).
2. `--gate <path>`: the path must start with `/`, be a regular file and be executable (`-f` and `-x`); else
   `install-voice-updater: the gate must be an absolute path to an executable file: <path>` on stderr, exit 2,
   nothing written, launchctl never called.
3. The repo is `VOICE_UPDATE_REPO`, else the main checkout of the clone the script sits in (exactly as
   `voice-update.sh` finds it: the script's directory, `git rev-parse --git-common-dir`, its parent), so an agent
   installed from a disposable worktree still runs the main checkout's updater. `updater="$repo/scripts/voice-update.sh"`;
   when it is not a regular file: `install-voice-updater: <updater> is missing; update the main checkout first`,
   exit 1.
4. Names: `label=ai.awna.voice.updater`, `dest="$HOME/Library/LaunchAgents/$label.plist"`,
   `domain="gui/$(id -u)"`, `state="$HOME/.local/state/voice/update"`. `launchctl` is
   `VOICE_UPDATE_LAUNCHCTL`, else `/bin/launchctl`. `plutil` is always `/usr/bin/plutil` (no stand-in).
5. **`--uninstall`:** `"$launchctl" bootout "$domain/$label"` (its failure and stderr ignored), `rm -f "$dest"`,
   print `Removed ai.awna.voice.updater. Kept ~/Applications/Voice.app and <state>.`, exit 0.
6. **Install:** `mkdir -p` the LaunchAgents folder and `$state`, `chmod 700 "$state"` (launchd opens the log path
   itself and never creates its folder). Stage in `mktemp "$HOME/Library/LaunchAgents/.$label.XXXXXX"` (same
   folder, so the final `mv` is a rename; an `EXIT` trap removes the stage). Write the constant part with a
   **quoted** heredoc (no variable is ever spliced into XML):
   `Label` = `ai.awna.voice.updater`; `ProgramArguments` = [`/bin/bash`]; `StartInterval` = 900;
   `RunAtLoad` = true; `ProcessType` = `Background`; `Nice` = 10; `LowPriorityIO` = true.
   Then add every path with `plutil` so it is escaped for you:
   `-insert ProgramArguments.1 -string "$updater"`, `-insert StandardOutPath -string "$state/agent.log"`,
   `-insert StandardErrorPath -string "$state/agent.log"`. With `--gate`: `-insert EnvironmentVariables -dictionary`,
   `-insert EnvironmentVariables.VOICE_UPDATE_GATE -string "$gate"`, and with `--hold-on-battery` also
   `-insert EnvironmentVariables.RESOURCE_GATE_HOLD_ON_BATTERY -string 1`. Without `--gate` there is no
   `EnvironmentVariables` key at all, so a reinstall without the flags drops them. `plutil -lint` the stage
   (output dropped), `chmod 644`, `mv -f` it to `$dest`.
7. Load: `"$launchctl" bootout "$domain/$label"` (failure and stderr ignored: nothing loaded yet is normal, and
   two copies would race for one lock), then `"$launchctl" bootstrap "$domain" "$dest"`; when that fails:
   `install-voice-updater: launchctl could not load <dest>` on stderr, exit 1.
8. Print, one per line: `Installed ai.awna.voice.updater: checks refs/green/main every 15 minutes and at login.`;
   `Gate:      <path>` or `Gate:      none`; with the battery flag
   `Power:     builds only on AC power (a reinstall without --hold-on-battery drops this)`;
   `Log:       <state>/update.log (build output: <state>/last-build.log)`;
   `Run now:   launchctl kickstart -k gui/<uid>/ai.awna.voice.updater`;
   `Uninstall: scripts/install-voice-updater.sh --uninstall`.

A header comment says what it does, the flags, and `VOICE_UPDATE_REPO` / `VOICE_UPDATE_LAUNCHCTL` (the second is
for tests), in plain words.

## 2. The relaunch, in `scripts/voice-update.sh`

New function `relaunch_if_due`. It must never fail the run: every step inside returns 0 on trouble, and it is
called as `relaunch_if_due || true`. New stand-ins (each one executable path, documented in the header with the
others): `VOICE_UPDATE_DATE` (the clock; called with `+%H` or `+%s`; default `/bin/date`), `VOICE_UPDATE_PS`
(default `/bin/ps`; called `-axww -o pid=,etime=,command=`), `VOICE_UPDATE_KILL` (default `/bin/kill`; called
`-TERM <pid>`), `VOICE_UPDATE_OPEN` (default `/usr/bin/open`; called with the app path). `VOICE_UPDATE_QUIT_WAIT`
is the seconds to wait for Voice to exit (default 30; a value that is not all digits means 30).

Steps:

1. `"$clock" +%H` is not `04`: return at once (no `ps` call, no log line). This is the only window.
2. `app="$HOME/Applications/Voice.app"`. Return when `$state/installed-at` or `$app/Contents/Info.plist` is
   missing.
3. `executable` = `/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist"`. Empty,
   containing `/`, or the read failed: log `could not read Voice's executable name; not relaunching` and return.
   `exe="$app/Contents/MacOS/$executable"`. Comment: the bundle also carries the `voice` CLI and `radio`, and a
   dev build may share the executable's name, so only this exact path is ever matched.
4. `installed_epoch=$(stat -f %m "$state/installed-at")`, `now=$("$clock" +%s)`; either not all digits: return.
5. Read the `ps` output line by line (`read -r pid etime command`). A line matches only when `command` equals
   `$exe` or starts with `$exe ` (path plus a space). Literal string comparison, never a regex or glob built from
   the path (quote the right-hand side of `==`). Parse `etime` (`[[dd-]hh:]mm:ss`, each part base 10, so
   `08` and `09` work: use `$((10#$part))`); an unparsable one skips that line. The process started at
   `now - age`; when that is earlier than `installed_epoch`, it is old: keep its pid (a space-separated string).
6. No old pid: return (Voice is not running, or already newer: **never open Voice when it was not running**).
7. For each old pid: `"$kill" -TERM "$pid"` (failure ignored). Comment: Voice handles no quit request of its
   own, so a TERM ends it as Quit does, and an Apple Event quit could need the person's Automation consent,
   which nobody is awake to give at 04:00.
8. Wait: up to `QUIT_WAIT` times, re-read `ps` and stop waiting once no old pid is still listed with a matching
   command; `sleep 1` between reads (no sleep when `QUIT_WAIT` is 0). Still listed after the wait: log
   `Voice did not quit within <n> s; trying again on the next run` and return (never `-KILL`, never open).
9. `"$open" "$app"`. Failure: log `could not reopen Voice after quitting it` and return. Success: log
   `relaunched Voice: it started before the install of <first 12 of installed-commit>`.

Where it runs (both only when `dry_run` is 0, and both under the lock, so a relaunch never races an install):

- right after `trap cleanup EXIT` (the lock is held), before the "nothing to do" check, so an up-to-date run in
  the window still relaunches;
- right after `log "installed $short"`, so an install that finishes inside the window relaunches at once.

Runs that end before the lock (no green fetched, green not on main, another run holds the lock) never relaunch.
Change the header's first lines: it no longer says it never relaunches; say it relaunches a running Voice
older than the install, only between 04:00 and 04:59 local time. Touch nothing else in the script.

## 3. Tests (write them first; red on the missing installer and the missing relaunch)

### `tests/install_voice_updater_test.sh` (new, mode 755)

macOS only: off a Mac print `install_voice_updater_test: skipped (macOS only)` and exit 0. Each case gets a fresh
`HOME` under the scratch dir, `VOICE_UPDATE_REPO` pointing at a scratch folder holding `scripts/voice-update.sh`,
and `VOICE_UPDATE_LAUNCHCTL` a stand-in that appends its arguments (one line per call) to a file and exits with a
code a file names (default 0). Read plist values with `/usr/bin/plutil -extract <key> raw -o - <file>` (and
`-extract <key> xml1` or a missing-key exit for absence). Run the script with `/bin/bash`. Cases:

1. Default install: exit 0; the plist is at `$HOME/Library/LaunchAgents/ai.awna.voice.updater.plist`, passes
   `plutil -lint`, mode 644; `Label`, `ProgramArguments.0` = `/bin/bash`, `ProgramArguments.1` = the repo's
   `scripts/voice-update.sh`, `StartInterval` 900, `RunAtLoad` true, `Nice` 10, `LowPriorityIO` true,
   `ProcessType` `Background`, both log paths `$HOME/.local/state/voice/update/agent.log`; no
   `EnvironmentVariables`; the state folder exists with mode 700; launchctl got exactly
   `bootout gui/<uid>/ai.awna.voice.updater` then `bootstrap gui/<uid> <dest>`, in that order; no stage file is
   left in LaunchAgents.
2. `--gate <abs exe>` whose path holds a space and an `&`: `EnvironmentVariables.VOICE_UPDATE_GATE` reads back
   byte for byte, the plist lints; no `RESOURCE_GATE_HOLD_ON_BATTERY`.
3. `--gate <exe> --hold-on-battery`: both variables set, the second `1`.
4. A reinstall with no flags after case 3 drops `EnvironmentVariables`.
5. Refusals, each exit 2, no plist written and launchctl never called: a relative gate, a gate that is not
   executable, a gate that is a folder, `--gate` with no value, `--hold-on-battery` alone, `--uninstall --gate x`,
   an unknown flag, a flag twice. Check the usage line text once.
6. `--uninstall` after an install: exit 0, the plist gone, launchctl got `bootout gui/<uid>/ai.awna.voice.updater`,
   the state folder kept; a second `--uninstall` with a launchctl that exits 3 still exits 0.
7. `bootstrap` failing (launchctl stand-in exits 5 on `bootstrap`): exit 1 with the `could not load` line.
8. A missing updater in the repo: exit 1 with the `is missing` line, nothing written.
9. Run from a git worktree of a scratch repo (no `VOICE_UPDATE_REPO`): `ProgramArguments.1` is the main checkout's
   `scripts/voice-update.sh`, not the worktree's.

### `tests/voice_update_test.sh` (extend)

Add stand-ins for the clock (`+%H` prints the hour a case file names; `+%s` prints a case file's number, else the
real `date +%s`), `ps` (logs each call; prints a case file's lines, leaving out a pid the kill stand-in recorded
unless a `stubborn` case file exists), `kill` (appends its arguments), and `open` (appends its argument; a case
file makes it exit 1). Cases use a fake installed `Voice.app` whose `Contents/Info.plist` names an executable
(write it with `plutil -create xml1` and `-insert`), and set `VOICE_UPDATE_QUIT_WAIT=1`. Existing cases must not
relaunch: give them an hour of `12` by default.

Relaunch cases (each asserts exit code, the kill/open records, and the `update.log` line):

1. Up to date, hour `04`, Voice running at `$exe` and started before `installed-at`'s mtime: one `-TERM <pid>`,
   one open of `$HOME/Applications/Voice.app`, the `relaunched Voice` line naming the installed short sha, exit 0,
   nothing built.
2. Hours `03` and `05`: no `ps` call, no kill, no open.
3. Hour `04`, Voice started after the install: nothing killed or opened.
4. Hour `04`, no Voice running: nothing opened.
5. Hour `04`, only look-alikes running, all old: `$app/Contents/MacOS/voice radio serve`,
   `$app/Contents/MacOS/radio`, `$exe-helper`, and `/tmp/dev/target/debug/<executable>`: nothing killed or opened.
6. `$exe --flag` (the path plus arguments) matches.
7. `etime` forms: `1-02:03:04` and `02:03:04` and `08:09` each parse (pick `now` so the first two are old and the
   third is new, and assert which pids were killed).
8. Stubborn: the process stays listed; the `did not quit` line, no open, exit 0.
9. The open fails: the `could not reopen` line, exit 0.
10. Green moves in the window with an old Voice running: it installs, then relaunches (the open is recorded and
    `installed-commit` is the new sha; the old pid is judged against the new `installed-at`).
11. `--dry-run` in the window with an old Voice: no kill, no open.
12. The lock held by another run in the window: no kill, no open.
13. No `installed-at`: no kill, no open.

### Mutations (scratch copy, `cp` back, `cmp`; never `git checkout --`), each must turn a case red

The hour check removed; the age comparison flipped; the prefix match widened to `$exe*`; the open sent when
nothing was killed; `-TERM` changed to `-KILL`; the relaunch call after install removed; the installer's
`EnvironmentVariables` kept on a reinstall without `--gate`; the installer splicing `$updater` into the heredoc.

## 4. Wire it into the gate

In `scripts/ci-local.sh`: add `install_voice_updater` right after `voice_update` in `shell_suites` and in
`mac_only_suites`; add `scripts/install-voice-updater.sh tests/install_voice_updater_test.sh` to `shellcheck_line`
right after `tests/voice_update_test.sh`; in the touched-tier picks add
`scripts/install-voice-updater.sh) shell_picked+='install_voice_updater crew_install ' ;;` (with a comment in the
style of its neighbours: the installer test reads it; the crew installer test copies `scripts/`) and
`tests/install_voice_updater_test.sh) shell_picked+='install_voice_updater ' ;;`. Mirror each in
`tests/ci_local_test.sh`: the golden full-gate list (`bash tests/install_voice_updater_test.sh` after the
voice_update line), its copy of `shellcheck_line`, and two touched cases in the path loop (the script expects the
installer suite and the crew installer suite and `no_tests`; the test file expects only its own suite and
`no_tests`; neither picks `voice_update`). Change nothing else.

## Run

`shellcheck` on every touched shell file; `/bin/bash tests/install_voice_updater_test.sh`;
`/bin/bash tests/voice_update_test.sh`; `bash tests/ci_local_test.sh`; `bash scripts/ci-local.sh --tier touched
--list` shows both suites. End with a short report: the red reasons, each mutation's result, and totals.
