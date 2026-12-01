# FC2.2 fix-up 2 brief: a symlinked gate is checked where it really lives

You are Codex; same rules as `plans/briefs/FC2.2-voice-updater-agent.md` (read it first). Tests first: the new
case must go red before the fix. Change only what this item needs.

The repeat review found that the installer's gate check (`scripts/install-voice-updater.sh`, the loop over the gate
and its folder) reads a symlink itself, not its target (BSD `stat -f` without `-L`), so a gate that is a link to a
world-writable file in a world-writable folder installs. Real gates are often links (a scripts folder linking to
another checkout), so **symlinks stay allowed**; check where the gate really lives instead:

- `target=$(/usr/bin/readlink -f "$gate")`; empty or failed: refuse with the existing message, exit 2.
- Check three paths with the existing owner and mode rule, each with `stat -L -f`: the folder the given path sits
  in (`dirname "$gate"`: whoever can write it can swap the link), the resolved `target`, and the target's folder
  (`dirname "$target"`). Any failing: the existing message, exit 2, nothing written, launchctl never called.
- The plist keeps the path as given (unchanged).

Tests (`tests/install_voice_updater_test.sh`): a gate that is a link (in a 755 folder) to a mode 777 file is
refused; a link to a 755 file in a 777 folder is refused; a link to a 755 file in a 755 folder installs, and
`EnvironmentVariables.VOICE_UPDATE_GATE` reads back as the link's path, not the target's.

Run shellcheck on the two files, `/bin/bash tests/install_voice_updater_test.sh`, and one mutation (drop `-L`
from the stat calls: the 777-target case must go red; `cp` back, `cmp`). Report briefly.
