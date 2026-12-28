# VF97: the updater's agent starts a copy that green keeps current

Card: https://trello.com/c/RbG53PJh. Branch `lane-v9/vf97`, off `main` `fa5c300a`. Read `AGENTS.md` first. This is a
public repo: invented fixtures only. Work test-first, by the tdd, code-quality and security-and-hardening skills.

## The bug

The LaunchAgent starts `scripts/voice-update.sh` in the Mac's main checkout. That copy looks up green, then hands over to
green's own copy when the two differ. Nothing updates the checkout, so the look-up is always made by an old script: a fix
to it (VF96) never reaches the copy that needs it.

## The change

- **The agent starts `~/.local/state/voice/update/starter.sh`**, with the checkout in `VOICE_UPDATE_REPO`, since the starter
  sits outside any checkout. `scripts/install-voice-updater.sh` puts the updater beside itself there, renamed into place,
  and refuses a repo that is not an absolute path to a checkout with an `origin`. `--uninstall` removes the starter.
- **Green's updater replaces the starter**, renamed into place, under the update lock and before it builds, so a failed or
  waiting build does not hold it back. Only when: a starter exists (an older agent gets none it would not run), this run's
  fetch worked, the running copy is green's own, and the starter differs.
- **A dry run** only says what it would do.

## How a broken green copy can't stop later updates

The starter must always be able to reach the next fix. So green's copy becomes the starter only after:

1. it has itself fetched, read green and taken the lock, in this run;
2. `bash -n` reads it to its end;
3. a rehearsed start fetches green and hands over to it. The rehearsal is started just as launchd starts the agent: in `/`,
   with no arguments and only launchd's environment, and `VOICE_UPDATE_REHEARSE=1` to end it once it has handed over. The
   rehearsed copy has one line more than green's, since a start hands over only to a copy that differs. A rehearsal whose
   fetch fails is a failed one: outside a rehearsal the updater goes on with the last green. The updater's copies of
   green and `main` are removed first, and put back after if need be, so a fetch that brings nothing shows too; green's
   reflog starts again at each rehearsal. After 300 seconds a rehearsal is killed, with what it started; one that had
   already handed over still counts. What it printed is in `rehearsal.log`.

Otherwise the run logs that the starter was not replaced, keeps the old one, and goes on with the update; the next run
tries again. The old starter hands over to each later green, so the fix gets in. A fetch that needs a variable set for
every job (`launchctl setenv`) or added to the plist by hand is refused too, since the rehearsal has only launchd's usual
ones; updates still go on. If a starter ever does strand a Mac, running the installer again puts a good one back.

## A Mac that already has the agent

Its agent still starts the checkout's copy, and this change makes no starter for it. Once per Mac, by hand, after green
carries this. It moves the checkout to green, not to `main`, whose newest commit may not have passed yet:

    git -C <voice checkout> fetch origin refs/green/main
    git -C <voice checkout> merge --ff-only FETCH_HEAD
    grep -c starter.sh <voice checkout>/scripts/voice-update.sh     # not 0
    <voice checkout>/scripts/install-voice-updater.sh [--gate <path> [--hold-on-battery]]

with the flags that Mac already uses (`plutil -p ~/Library/LaunchAgents/ai.awna.voice.updater.plist` shows them as
`VOICE_UPDATE_GATE` and `RESOURCE_GATE_HOLD_ON_BATTERY`; a reinstall without them drops them). After that the checkout
never has to move again. The updater does not rewrite the plist itself: reloading the agent would kill the run doing it.

## Tests

- `tests/voice_update_test.sh`, `starter_agent`: the real installer, then the starter its plist names. After one run the next
  starts from green's copy, with the old checkout still in place. Then one case per way a green copy can be broken, each
  leaving the old starter, and the fix after it getting in.
- `tests/install_voice_updater_test.sh`: the starter is the installer's own neighbour, the plist names it and the checkout,
  bad repos are refused, `--uninstall` removes it.
- `scripts/ci-local.sh`: each of the two scripts now picks both tests, pinned in `tests/ci_local_test.sh`.

## Not in this card

Flightdeck finds Voice's checkout by the script's path in the plist (`desktop/core/src/updater_skew.rs`). It has to read
`VOICE_UPDATE_REPO` instead; its own card does that.
