#!/usr/bin/env bash
# Exercise the LaunchAgent installer with disposable homes and launchctl.
set -euo pipefail
if [ "$(uname -s)" != Darwin ]; then
  echo 'install_voice_updater_test: skipped (macOS only)'
  exit 0
fi
repo=$(cd "$(dirname "$0")/.." && pwd)
script="$repo/scripts/install-voice-updater.sh"
fail() { echo "install_voice_updater_test: $*" >&2; exit 1; }
[ -f "$script" ] || fail 'scripts/install-voice-updater.sh is missing'
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tmp=$(cd "$tmp" && pwd -P)
mkdir -p "$tmp/bin" "$tmp/repo & clone/scripts"
fixture_repo="$tmp/repo & clone"
# The checkout's own updater, older than the installer's neighbour: never what the agent starts (VF97).
printf '#!/bin/bash\nexit 0\n' >"$fixture_repo/scripts/voice-update.sh"
git_q() {
  git -c core.hooksPath=/dev/null -c commit.gpgsign=false -c user.name=t -c user.email=t@example.invalid \
    "$@" >"$tmp/git.out" 2>"$tmp/git.err"
}
git_q init -q -b main "$fixture_repo"
git_q -C "$fixture_repo" remote add origin "$tmp/origin.git"
cat >"$tmp/bin/launchctl" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >>"$CASE/launchctl"
if [ "$1" = bootstrap ]; then
  if [ -f "$CASE/bootstrap-fail" ]; then exit 5; fi
  if [ -f "$CASE/bootstrap-fail-once" ]; then rm "$CASE/bootstrap-fail-once"; exit 5; fi
fi
if [ -f "$CASE/launchctl-code" ]; then exit "$(cat "$CASE/launchctl-code")"; fi
STUB
chmod +x "$tmp/bin/launchctl"
new_case() {
  export CASE="$tmp/case-$1"
  home="$CASE/home"
  dest="$home/Library/LaunchAgents/ai.awna.voice.updater.plist"
  state="$home/.local/state/voice/update"
  starter="$state/starter.sh"
  mkdir -p "$home"
}
run() {
  rc=0
  env HOME="$home" VOICE_UPDATE_REPO="$fixture_repo" VOICE_UPDATE_LAUNCHCTL="$tmp/bin/launchctl" \
    /bin/bash "$script" "$@" >"$CASE/out" 2>"$CASE/err" || rc=$?
}
status() { [ "$rc" = "$1" ] || { cat "$CASE/out" "$CASE/err" >&2; fail "expected exit $1, got $rc"; }; }
value() {
  [ "$(/usr/bin/plutil -extract "$1" raw -o - "$dest")" = "$2" ] || fail "wrong $1"
}
absent() {
  if /usr/bin/plutil -extract "$1" xml1 -o - "$dest" >/dev/null 2>&1; then fail "unexpected $1"; fi
}
contains() { grep -Fq -- "$2" "$1" || fail "missing '$2' in $1"; }
starter_installed() {
  cmp "$repo/scripts/voice-update.sh" "$starter" || fail 'the starter is not the updater beside the installer'
  [ -z "$(find "$state" -name 'starter.sh.*')" ] || fail 'a partial starter remains'
}
new_case default
run
status 0
/usr/bin/plutil -lint "$dest" >/dev/null
[ "$(stat -f %Lp "$dest")" = 644 ] || fail 'wrong plist mode'
[ "$(stat -f %Lp "$state")" = 700 ] || fail 'wrong state mode'
value Label ai.awna.voice.updater
value ProgramArguments.0 /bin/bash
value ProgramArguments.1 "$starter"
value EnvironmentVariables.VOICE_UPDATE_REPO "$fixture_repo"
absent EnvironmentVariables.VOICE_UPDATE_GATE
starter_installed
value StartInterval 900
value RunAtLoad true
value ProcessType Background
value Nice 10
value LowPriorityIO true
value StandardOutPath "$state/agent.log"
value StandardErrorPath "$state/agent.log"
printf 'bootout gui/%s/ai.awna.voice.updater\nbootstrap gui/%s %s\n' "$(id -u)" "$(id -u)" "$dest" >"$CASE/expected"
cmp "$CASE/expected" "$CASE/launchctl" || fail 'wrong launchctl calls'
[ -z "$(find "$home/Library/LaunchAgents" -name '.ai.awna.voice.updater.*')" ] || fail 'stage remains'
contains "$CASE/out" 'Installed ai.awna.voice.updater: checks refs/green/main every 15 minutes and at login.'
contains "$CASE/out" 'Gate:      none'
contains "$CASE/out" "Log:       $state/update.log (build output: $state/last-build.log)"
contains "$CASE/out" "Run now:   launchctl kickstart -k gui/$(id -u)/ai.awna.voice.updater"
contains "$CASE/out" 'Uninstall: scripts/install-voice-updater.sh --uninstall'
# Installing again puts a good starter back, in a new file: a run may still be reading the old one.
echo broken >"$starter"
exec 9<"$starter"
inode=$(stat -f %i "$starter")
run
status 0
starter_installed
[ "$(stat -f %i "$starter")" != "$inode" ] || fail 'the starter was overwritten in place'
exec 9<&-
echo 'install_voice_updater_test: default passed'
new_case gate
gate="$tmp/bin/gate & check"
printf '#!/bin/bash\nexit 0\n' >"$gate"
chmod 755 "$gate"
chmod 755 "$tmp/bin"
run --gate "$gate"
status 0
value EnvironmentVariables.VOICE_UPDATE_GATE "$gate"
absent EnvironmentVariables.RESOURCE_GATE_HOLD_ON_BATTERY
/usr/bin/plutil -lint "$dest" >/dev/null
run --gate "$gate" --hold-on-battery
status 0
value EnvironmentVariables.VOICE_UPDATE_REPO "$fixture_repo"
value EnvironmentVariables.VOICE_UPDATE_GATE "$gate"
value EnvironmentVariables.RESOURCE_GATE_HOLD_ON_BATTERY 1
contains "$CASE/out" 'Power:     builds only on AC power (a reinstall without --hold-on-battery drops this)'
run
status 0
value EnvironmentVariables.VOICE_UPDATE_REPO "$fixture_repo"
absent EnvironmentVariables.VOICE_UPDATE_GATE
absent EnvironmentVariables.RESOURCE_GATE_HOLD_ON_BATTERY
echo 'install_voice_updater_test: gate, battery and reinstall passed'
for unsafe in gate-mode folder-mode; do
  new_case "$unsafe"
  case "$unsafe" in
    gate-mode) chmod 775 "$gate" ;;
    folder-mode) chmod 777 "$tmp/bin" ;;
  esac
  run --gate "$gate"
  status 2
  [ ! -e "$home/Library" ] && [ ! -e "$state" ] && [ ! -e "$CASE/launchctl" ] || fail 'unsafe gate wrote files or called launchctl'
  contains "$CASE/err" "install-voice-updater: the gate and its folder must belong to you or root and be writable only by their owner: $gate"
  chmod 755 "$gate" "$tmp/bin"
done
echo 'install_voice_updater_test: unsafe gate modes passed'
mkdir -p "$tmp/gate-links" "$tmp/gate-targets"
chmod 755 "$tmp/gate-links" "$tmp/gate-targets"
target="$tmp/gate-targets/gate & check"
cp "$gate" "$target"
gate="$tmp/gate-links/gate & check"
ln -s "$target" "$gate"
for unsafe in symlink-target-mode symlink-folder-mode; do
  new_case "$unsafe"
  case "$unsafe" in
    symlink-target-mode) chmod 777 "$target" ;;
    symlink-folder-mode) chmod 777 "$tmp/gate-targets" ;;
  esac
  run --gate "$gate"
  status 2
  [ ! -e "$home/Library" ] && [ ! -e "$state" ] && [ ! -e "$CASE/launchctl" ] || fail 'unsafe symlinked gate wrote files or called launchctl'
  contains "$CASE/err" "install-voice-updater: the gate and its folder must belong to you or root and be writable only by their owner: $gate"
  chmod 755 "$target" "$tmp/gate-targets"
done
new_case symlink-safe
run --gate "$gate"
status 0
value EnvironmentVariables.VOICE_UPDATE_GATE "$gate"
echo 'install_voice_updater_test: symlink target modes and original path passed'
printf '#!/bin/bash\n' >"$tmp/not-executable"
for refusal in relative not-executable folder missing-value battery uninstall unknown duplicate-gate duplicate-battery duplicate-uninstall; do
  new_case "$refusal"
  case "$refusal" in
    relative) run --gate relative ;;
    not-executable) run --gate "$tmp/not-executable" ;;
    folder) run --gate "$tmp/bin" ;;
    missing-value) run --gate ;;
    battery) run --hold-on-battery ;;
    uninstall) run --uninstall --gate x ;;
    unknown) run --unknown ;;
    duplicate-gate) run --gate "$gate" --gate "$gate" ;;
    duplicate-battery) run --gate "$gate" --hold-on-battery --hold-on-battery ;;
    duplicate-uninstall) run --uninstall --uninstall ;;
  esac
  status 2
  [ ! -e "$dest" ] && [ ! -e "$CASE/launchctl" ] || fail 'refusal wrote or loaded plist'
  case "$refusal" in
    relative|not-executable|folder) contains "$CASE/err" 'the gate must be an absolute path to an executable file:' ;;
    battery) contains "$CASE/err" 'install-voice-updater: --hold-on-battery needs --gate (it only changes what the gate answers)' ;;
    *) [ "$(cat "$CASE/err")" = 'Usage: scripts/install-voice-updater.sh [--gate <path> [--hold-on-battery] | --uninstall]' ] || fail 'wrong usage' ;;
  esac
done
echo 'install_voice_updater_test: 10 refusals passed'
new_case uninstall
run
status 0
: >"$CASE/launchctl"
: >"$starter.kiLLed"
run --uninstall
status 0
[ ! -e "$dest" ] && [ -d "$state" ] || fail 'uninstall removed wrong files'
[ -z "$(find "$state" -name 'starter.sh*')" ] || fail 'uninstall left the starter'
printf 'bootout gui/%s/ai.awna.voice.updater\n' "$(id -u)" >"$CASE/expected"
cmp "$CASE/expected" "$CASE/launchctl" || fail 'wrong uninstall call'
contains "$CASE/out" "Removed ai.awna.voice.updater. Kept ~/Applications/Voice.app and $state."
echo 3 >"$CASE/launchctl-code"
run --uninstall
status 0
new_case uninstall-missing-checkout
run
status 0
: >"$CASE/launchctl"
saved_repo="$fixture_repo"
fixture_repo="$tmp/checkout-gone"
run --uninstall
status 0
[ ! -e "$dest" ] && [ -d "$state" ] || fail 'uninstall without checkout removed wrong files'
printf 'bootout gui/%s/ai.awna.voice.updater\n' "$(id -u)" >"$CASE/expected"
cmp "$CASE/expected" "$CASE/launchctl" || fail 'wrong uninstall without checkout call'
fixture_repo="$saved_repo"
echo 'install_voice_updater_test: uninstall without checkout passed'
new_case bootstrap-failure
: >"$CASE/bootstrap-fail"
run
status 1
contains "$CASE/err" "install-voice-updater: launchctl could not load $dest; run this again to load it"
[ "$(grep -c '^bootstrap ' "$CASE/launchctl")" = 2 ] || fail 'failed bootstrap was not retried'
new_case bootstrap-retry
: >"$CASE/bootstrap-fail-once"
run
status 0
[ "$(grep -c '^bootstrap ' "$CASE/launchctl")" = 2 ] || fail 'transient bootstrap was not retried'
echo 'install_voice_updater_test: bootstrap retry passed'
# launchd starts the agent in /, so a relative path would name nothing there.
saved_repo="$fixture_repo"
mkdir -p "$tmp/no-origin"
git_q init -q "$tmp/no-origin"
for bad in missing no-origin relative; do
  new_case "repo-$bad"
  fixture_repo="$tmp/$bad"
  if [ "$bad" = relative ]; then fixture_repo='repo & clone'; fi
  cd "$tmp"
  run
  cd "$repo"
  status 1
  contains "$CASE/err" "install-voice-updater: $fixture_repo is not a checkout with an origin; set VOICE_UPDATE_REPO to the main checkout's absolute path"
  [ ! -e "$dest" ] && [ ! -e "$state" ] && [ ! -e "$CASE/launchctl" ] || fail 'a bad repo wrote files or loaded the plist'
done
fixture_repo="$saved_repo"
new_case missing-updater
mkdir -p "$tmp/alone"
cp "$script" "$tmp/alone/install-voice-updater.sh"
rc=0
env HOME="$home" VOICE_UPDATE_REPO="$fixture_repo" VOICE_UPDATE_LAUNCHCTL="$tmp/bin/launchctl" \
  /bin/bash "$tmp/alone/install-voice-updater.sh" >"$CASE/out" 2>"$CASE/err" || rc=$?
status 1
contains "$CASE/err" "install-voice-updater: $tmp/alone/voice-update.sh is missing"
[ ! -e "$dest" ] && [ ! -e "$state" ] && [ ! -e "$CASE/launchctl" ] || fail 'missing updater wrote or loaded plist'
echo 'install_voice_updater_test: uninstall and failures passed'
new_case worktree
cp "$script" "$fixture_repo/scripts/install-voice-updater.sh"
git_q -C "$fixture_repo" add scripts
git_q -C "$fixture_repo" commit -qm fixture
git_q -C "$fixture_repo" worktree add -qb fixture "$tmp/worktree"
echo '# the worktree has its own' >>"$tmp/worktree/scripts/voice-update.sh"
rc=0
env -u VOICE_UPDATE_REPO HOME="$home" VOICE_UPDATE_LAUNCHCTL="$tmp/bin/launchctl" \
  /bin/bash "$tmp/worktree/scripts/install-voice-updater.sh" >"$CASE/out" 2>"$CASE/err" || rc=$?
status 0
value ProgramArguments.1 "$starter"
value EnvironmentVariables.VOICE_UPDATE_REPO "$fixture_repo"
cmp "$tmp/worktree/scripts/voice-update.sh" "$starter" || fail 'a worktree did not install its own updater'
echo 'install_voice_updater_test: all 9 original case groups and 10 added cases passed'
