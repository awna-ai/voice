#!/usr/bin/env bash
# Install a LaunchAgent that checks Voice's green build every 15 minutes and at login.
# The agent starts starter.sh in the update state folder: the updater beside this script, put there by the
# install and then kept current by green's own updater. The checkout is only read, and may fall behind.
# --gate names an executable gate; --hold-on-battery changes its power answer;
# --uninstall removes the agent and its starter, keeping the app and the rest of the update state.
# VOICE_UPDATE_REPO overrides the main checkout found from this script's clone.
# VOICE_UPDATE_LAUNCHCTL names one launchctl executable path for tests.
set -euo pipefail
usage() { echo 'Usage: scripts/install-voice-updater.sh [--gate <path> [--hold-on-battery] | --uninstall]' >&2; exit 2; }
gate=
hold=0
uninstall=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --gate) [ -z "$gate" ] && [ "$#" -ge 2 ] || usage; gate=$2; [ -n "$gate" ] || usage; shift ;;
    --hold-on-battery) [ "$hold" = 0 ] || usage; hold=1 ;;
    --uninstall) [ "$uninstall" = 0 ] || usage; uninstall=1 ;;
    *) usage ;;
  esac
  shift
done
if [ "$uninstall" = 1 ] && { [ -n "$gate" ] || [ "$hold" = 1 ]; }; then usage; fi
if [ "$hold" = 1 ] && [ -z "$gate" ]; then
  echo 'install-voice-updater: --hold-on-battery needs --gate (it only changes what the gate answers)' >&2
  exit 2
fi
if [ "$(uname -s)" != Darwin ]; then
  echo 'install-voice-updater: macOS only' >&2
  exit 1
fi
if [ -n "$gate" ] && { [[ "$gate" != /* ]] || [ ! -f "$gate" ] || [ ! -x "$gate" ]; }; then
  echo "install-voice-updater: the gate must be an absolute path to an executable file: $gate" >&2
  exit 2
fi
if [ -n "$gate" ]; then
  if ! target=$(/usr/bin/readlink -f "$gate") || [ -z "$target" ]; then
    echo "install-voice-updater: the gate and its folder must belong to you or root and be writable only by their owner: $gate" >&2
    exit 2
  fi
  uid=$(id -u)
  for path in "$(dirname "$gate")" "$target" "$(dirname "$target")"; do
    if ! owner=$(stat -L -f %u "$path") || ! mode=$(stat -L -f %Lp "$path") ||
       { [ "$owner" != "$uid" ] && [ "$owner" != 0 ]; } || [ "$((8#$mode & 8#022))" != 0 ]; then
      echo "install-voice-updater: the gate and its folder must belong to you or root and be writable only by their owner: $gate" >&2
      exit 2
    fi
  done
fi
label=ai.awna.voice.updater
dest="$HOME/Library/LaunchAgents/$label.plist"
domain="gui/$(id -u)"
state="$HOME/.local/state/voice/update"
starter="$state/starter.sh"
launchctl=${VOICE_UPDATE_LAUNCHCTL:-/bin/launchctl}
if [ "$uninstall" = 1 ]; then
  "$launchctl" bootout "$domain/$label" >/dev/null 2>&1 || true
  rm -f "$dest" "$starter" "$starter".??????
  echo "Removed ai.awna.voice.updater. Kept ~/Applications/Voice.app and $state."
  exit 0
fi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=${VOICE_UPDATE_REPO:-$(cd "$here" && cd "$(git rev-parse --git-common-dir)/.." && pwd)}
updater="$here/voice-update.sh"
if [ ! -f "$updater" ]; then
  echo "install-voice-updater: $updater is missing" >&2
  exit 1
fi
if [[ "$repo" != /* ]] || ! git -C "$repo" remote get-url origin >/dev/null 2>&1; then
  echo "install-voice-updater: $repo is not a checkout with an origin; set VOICE_UPDATE_REPO to the main checkout's absolute path" >&2
  exit 1
fi
mkdir -p "$HOME/Library/LaunchAgents" "$state"
chmod 700 "$state"
stage=$(mktemp "$HOME/Library/LaunchAgents/.$label.XXXXXX")
next=
trap 'rm -f "$stage" ${next:+"$next"}' EXIT
cat >"$stage" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>ai.awna.voice.updater</string>
  <key>ProgramArguments</key><array><string>/bin/bash</string></array>
  <key>StartInterval</key><integer>900</integer>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Background</string>
  <key>Nice</key><integer>10</integer>
  <key>LowPriorityIO</key><true/>
</dict>
</plist>
PLIST
/usr/bin/plutil -insert ProgramArguments.1 -string "$starter" "$stage"
/usr/bin/plutil -insert StandardOutPath -string "$state/agent.log" "$stage"
/usr/bin/plutil -insert StandardErrorPath -string "$state/agent.log" "$stage"
/usr/bin/plutil -insert EnvironmentVariables -dictionary "$stage"
/usr/bin/plutil -insert EnvironmentVariables.VOICE_UPDATE_REPO -string "$repo" "$stage"
if [ -n "$gate" ]; then
  /usr/bin/plutil -insert EnvironmentVariables.VOICE_UPDATE_GATE -string "$gate" "$stage"
  if [ "$hold" = 1 ]; then
    /usr/bin/plutil -insert EnvironmentVariables.RESOURCE_GATE_HOLD_ON_BATTERY -string 1 "$stage"
  fi
fi
/usr/bin/plutil -lint "$stage" >/dev/null
chmod 644 "$stage"
# Renamed into place, since a run may be reading the old one.
next=$(mktemp "$starter.XXXXXX")
cp "$updater" "$next"
mv -f "$next" "$starter"
mv -f "$stage" "$dest"
"$launchctl" bootout "$domain/$label" >/dev/null 2>&1 || true
if ! "$launchctl" bootstrap "$domain" "$dest"; then
  sleep 1
  if ! "$launchctl" bootstrap "$domain" "$dest"; then
    echo "install-voice-updater: launchctl could not load $dest; run this again to load it" >&2
    exit 1
  fi
fi
echo 'Installed ai.awna.voice.updater: checks refs/green/main every 15 minutes and at login.'
echo "Gate:      ${gate:-none}"
if [ "$hold" = 1 ]; then
  echo 'Power:     builds only on AC power (a reinstall without --hold-on-battery drops this)'
fi
echo "Log:       $state/update.log (build output: $state/last-build.log)"
echo "Run now:   launchctl kickstart -k $domain/$label"
echo 'Uninstall: scripts/install-voice-updater.sh --uninstall'
