#!/usr/bin/env bash
# Build and install Voice from origin's refs/green/main, without changing the checkout
# itself. Relaunch a running Voice older than the install, only between 04:00 and 04:59
# local time. A pending reopen is retried at any hour.
# Usage: scripts/voice-update.sh [--force | --dry-run]
# --force rebuilds and retries a failed commit; --dry-run only reports what would build.
# launchd starts starter.sh (below), a copy install-voice-updater.sh puts there, because nothing moves the
# checkout. When green's updater differs, the starter hands over to it. Once green's updater has itself
# fetched green and taken the lock, it rehearses a start (VOICE_UPDATE_REHEARSE: a run that ends once it
# has handed over) and replaces the starter, so a fix here reaches the next run. One that fails any of that
# never does, so the old starter can still reach the fix. To put a good starter back by hand, install again.
# VOICE_UPDATE_REPO overrides the main checkout found from this script's clone; the starter needs it.
# VOICE_UPDATE_REEXEC prevents a second handoff to the green copy of this updater.
# VOICE_UPDATE_REHEARSE_WAIT sets how many seconds a rehearsal may take (default 300).
# VOICE_UPDATE_GATE optionally names an executable that can defer a build.
# Test stand-ins: VOICE_UPDATE_NET_GIT fetches, VOICE_UPDATE_BUILD_CMD builds in the
# scratch worktree, VOICE_UPDATE_INSTALL_CMD takes the unpacked Voice folder, and
# VOICE_UPDATE_NOTIFY takes the notification title and text. Each is one executable path.
# Relaunch stand-ins: VOICE_UPDATE_DATE is the clock (+%H or +%s), VOICE_UPDATE_PS
# lists our processes (-xww -U <uid> -o pid=,etime=,command=), VOICE_UPDATE_KILL sends -TERM <pid>,
# and VOICE_UPDATE_OPEN takes the app path. Each is one executable path.
# VOICE_UPDATE_QUIT_WAIT sets the quit timeout in seconds (default 30).
# State in ~/.local/state/voice/update/: update.log records runs; last-build.log keeps
# build and install output; installed-commit and installed-at record the last install;
# reopen-pending retries a reopen; failed-commit suppresses build retries; lock/ excludes
# other runs; worktree/ is the scratch checkout; updater.sh is the green updater used for a handoff;
# starter.sh is the copy the agent starts; rehearsal.log is what the last rehearsal of one printed.
set -euo pipefail
if [ "$(uname -s)" != Darwin ]; then
  echo 'voice-update: macOS only' >&2
  exit 1
fi
# A scheduler's PATH has none of cargo, pnpm or Homebrew's node.
export PATH="$HOME/.cargo/bin:$HOME/Library/pnpm:$HOME/Library/pnpm/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
usage() { echo 'Usage: scripts/voice-update.sh [--force | --dry-run]' >&2; exit 2; }
force=0
dry_run=0
# In the environment, not an argument: a rehearsal is started just as launchd starts the real thing.
rehearse=${VOICE_UPDATE_REHEARSE:+1}
for arg in "$@"; do
  case "$arg" in
    --force) [ "$force" = 0 ] && [ "$dry_run" = 0 ] || usage; force=1 ;;
    --dry-run) [ "$dry_run" = 0 ] && [ "$force" = 0 ] || usage; dry_run=1 ;;
    *) usage ;;
  esac
done
if [ -n "$rehearse" ] && [ -n "${VOICE_UPDATE_REEXEC:-}" ]; then
  echo 'handed over'
  exit 0
fi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# Read now: a run beside this one can put another green's updater at updater.sh.
self=$(git hash-object "${BASH_SOURCE[0]}")
repo=${VOICE_UPDATE_REPO:-$(cd "$here" && cd "$(git rev-parse --git-common-dir)/.." && pwd)}
state="$HOME/.local/state/voice/update"
starter="$state/starter.sh"
mkdir -p "$state"
chmod 700 "$state"
log() { printf '%s %s\n' "$(date '+%F %T')" "$*" | tee -a "$state/update.log"; }
notify() {
  local message="Updating Voice to $short failed: $1. Log: $state/last-build.log"
  if [ -n "${VOICE_UPDATE_NOTIFY:-}" ]; then
    "$VOICE_UPDATE_NOTIFY" Voice "$message" >/dev/null 2>&1 || true
  else
    /usr/bin/osascript -e 'on run argv' \
      -e 'display notification (item 2 of argv) with title (item 1 of argv)' \
      -e 'end run' Voice "$message" >/dev/null 2>&1 || true
  fi
}
voice_executable() {
  local executable
  executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$1/Contents/Info.plist" 2>/dev/null) || return 1
  [ -n "$executable" ] && [[ "$executable" != */* ]] || return 1
  # The bundle also carries the voice CLI and radio, and a dev build may share the
  # executable's name, so only this exact path is ever matched.
  printf '%s/Contents/MacOS/%s\n' "$1" "$executable"
}
voice_processes() {
  local ps=${VOICE_UPDATE_PS:-/bin/ps} exe=$1 uid=$2
  local processes pid etime command
  # Another user's process can carry the same path; our TERM would fail and stall the relaunch.
  processes=$("$ps" -xww -U "$uid" -o pid=,etime=,command= 2>/dev/null) || return 1
  while read -r pid etime command; do
    [[ "$command" == "$exe" || "$command" == "$exe "* ]] || continue
    printf '%s %s %s\n' "$pid" "$etime" "$command"
  done <<<"$processes"
}
reopen_if_pending() {
  local app="$HOME/Applications/Voice.app" open=${VOICE_UPDATE_OPEN:-/usr/bin/open}
  local exe processes uid
  [ -f "$state/reopen-pending" ] || return 0
  exe=$(voice_executable "$app") || return 0
  uid=$(id -u) || return 0
  processes=$(voice_processes "$exe" "$uid") || return 0
  if [ -n "$processes" ]; then
    rm -f "$state/reopen-pending"
    return 0
  fi
  if "$open" "$app"; then
    rm -f "$state/reopen-pending"
    log 'reopened Voice after the 04:00 relaunch' || true
  else
    log 'could not reopen Voice after quitting it' || true
  fi
  return 0
}
relaunch_if_due() {
  local clock=${VOICE_UPDATE_DATE:-/bin/date}
  local kill=${VOICE_UPDATE_KILL:-/bin/kill} open=${VOICE_UPDATE_OPEN:-/usr/bin/open}
  local wait=${VOICE_UPDATE_QUIT_WAIT:-30} app="$HOME/Applications/Voice.app"
  local exe installed_epoch now processes pid etime command age old_pids=
  local days hours minutes seconds elapsed remaining attempts installed uid
  [ "$("$clock" +%H 2>/dev/null)" = 04 ] || return 0
  [ -f "$state/installed-at" ] && [ -f "$app/Contents/Info.plist" ] || return 0
  if ! exe=$(voice_executable "$app"); then
    log "could not read Voice's executable name; not relaunching" || true
    return 0
  fi
  uid=$(id -u) || return 0
  installed_epoch=$(stat -f %m "$state/installed-at" 2>/dev/null) || return 0
  now=$("$clock" +%s 2>/dev/null) || return 0
  case "$installed_epoch" in ''|*[!0-9]*) return 0 ;; esac
  case "$now" in ''|*[!0-9]*) return 0 ;; esac
  processes=$(voice_processes "$exe" "$uid") || return 0
  while read -r pid etime command; do
    case "$pid" in ''|*[!0-9]*) continue ;; esac
    # ps emits mm:ss, hh:mm:ss, or dd-hh:mm:ss; validate before arithmetic.
    [[ "$etime" =~ ^([0-9]+-)?[0-9]+:[0-9]+:[0-9]+$ || "$etime" =~ ^[0-9]+:[0-9]+$ ]] || continue
    days=0
    hours=0
    elapsed=$etime
    if [[ "$elapsed" == *-* ]]; then
      days=${elapsed%%-*}
      elapsed=${elapsed#*-}
    fi
    seconds=${elapsed##*:}
    elapsed=${elapsed%:*}
    minutes=${elapsed##*:}
    if [[ "$elapsed" == *:* ]]; then hours=${elapsed%:*}; fi
    age=$((10#$days * 86400 + 10#$hours * 3600 + 10#$minutes * 60 + 10#$seconds))
    if [ "$((now - age))" -lt "$installed_epoch" ]; then old_pids="$old_pids $pid"; fi
  done <<<"$processes"
  [ -n "$old_pids" ] || return 0
  # Voice handles no quit request of its own, so TERM ends it as Quit does. An
  # Apple Event quit could need Automation consent nobody is awake to give at 04:00.
  for pid in $old_pids; do "$kill" -TERM "$pid" 2>/dev/null || true; done
  : >"$state/reopen-pending" || true
  case "$wait" in ''|*[!0-9]*) wait=30 ;; esac
  wait=$((10#$wait))
  attempts=0
  while :; do
    processes=$(voice_processes "$exe" "$uid") || return 0
    remaining=
    while read -r pid etime command; do
      [ -n "$pid" ] || continue
      case " $old_pids " in *" $pid "*) remaining=1 ;; esac
    done <<<"$processes"
    [ -n "$remaining" ] || break
    if [ "$attempts" -ge "$wait" ]; then
      log "Voice did not quit within $wait s; it reopens once it has quit" || true
      return 0
    fi
    sleep 1 || return 0
    attempts=$((attempts + 1))
  done
  if ! "$open" "$app"; then
    log 'could not reopen Voice after quitting it' || true
    return 0
  fi
  rm -f "$state/reopen-pending"
  installed=$(cat "$state/installed-commit" 2>/dev/null) || return 0
  log "relaunched Voice: it started before the install of ${installed:0:12}" || true
  return 0
}
# A background process on macOS can be refused the local network unless the binary
# is Apple's own git; the green ref may live on a machine on that network.
net_git=${VOICE_UPDATE_NET_GIT:-/usr/bin/git}
if [ -z "${VOICE_UPDATE_NET_GIT:-}" ] && [ ! -x /usr/bin/git ]; then net_git=git; fi
# Our own copies, outside refs/remotes/origin/, where every fetch puts origin's branches: a branch
# named green-main (or Green-main or Main, on a disk that ignores case) would stand in for them there.
# git keeps a reflog out here only when told to; green's shows when it moved.
# The pattern matches full names only: with no green on origin, a plain refs/green/main would take a
# branch or tag of that name. It is no wider, so that refs/green/Main can't stand in either. No tags,
# no pruning and an empty refmap: only green and main move, and a clash elsewhere can't fail this fetch.
green_ref=refs/voice-updater/green/main
main_ref=refs/voice-updater/main
fetched=1
if ! "$net_git" -C "$repo" -c core.logAllRefUpdates=always fetch --quiet --no-tags --no-prune \
  --refmap= origin '+refs/green/main*:refs/voice-updater/green/main*' "+refs/heads/main:$main_ref"; then
  # A starter that can't fetch would never see a later green.
  [ -z "$rehearse" ] || exit 1
  fetched=0
  log 'fetch failed; using the last fetched green'
fi
# Read each once, so that no ref moving mid-run changes this run. show-ref reads the exact name, where
# rev-parse would take a tag of that name when the ref is missing.
if ! commit=$(git -C "$repo" show-ref --verify --hash "$green_ref" 2>/dev/null) ||
  ! main=$(git -C "$repo" show-ref --verify --hash "$main_ref" 2>/dev/null); then
  log 'no green commit fetched yet; nothing to update'
  exit 0
fi
short=${commit:0:12}
# A commit that green points at but main does not hold has had no review: never build or run it.
if ! git -C "$repo" merge-base --is-ancestor "$commit" "$main"; then
  if [ -z "$rehearse" ] && [ "$(cat "$state/failed-commit" 2>/dev/null || true)" != "$commit" ]; then
    printf '%s\n' "$commit" >"$state/failed-commit"
    log "FAILED $short: green is not on main"
    notify 'green is not on main'
  fi
  exit 1
fi
# Whoever moves green already decides what is built, so running its updater adds no trust.
if [ -z "${VOICE_UPDATE_REEXEC:-}" ] &&
  upstream=$(git -C "$repo" rev-parse --verify --quiet "$commit:scripts/voice-update.sh") &&
  [ "$upstream" != "$self" ]; then
  # Rename a new file into place so a shell still reading the old copy keeps its bytes.
  updater=$(mktemp "$state/updater.XXXXXX")
  git -C "$repo" show "$upstream" >"$updater"
  mv -f "$updater" "$state/updater.sh"
  VOICE_UPDATE_REEXEC=1 VOICE_UPDATE_REPO="$repo" exec bash "$state/updater.sh" "$@"
fi
[ -z "$rehearse" ] || exit 1
lock="$state/lock"
if [ -d "$lock" ] && [ -n "$(find "$lock" -maxdepth 0 -mmin +180)" ]; then
  stale=$(mktemp -u "$state/lock.stale.XXXXXX")
  if mv "$lock" "$stale" 2>/dev/null; then
    if [ -n "$(find "$stale" -maxdepth 0 -mmin +180)" ]; then
      rm -rf "$stale" || true
    else
      mv "$stale" "$lock" 2>/dev/null || true
      log 'another update is running; skipping'
      exit 0
    fi
  fi
fi
mkdir "$lock" 2>/dev/null || { log 'another update is running; skipping'; exit 0; }
owner="$$-$RANDOM"
printf '%s\n' "$owner" >"$lock/owner"
worktree="$state/worktree"
unpacked=
remove_worktree() {
  git -C "$repo" worktree remove --force "$worktree" >/dev/null 2>&1 || true
  chmod -R u+w "$worktree" 2>/dev/null || true
  rm -rf "$worktree" || true
}
cleanup() {
  remove_worktree || true
  if [ -n "$unpacked" ]; then
    chmod -R u+w "$unpacked" 2>/dev/null || true
    rm -rf "$unpacked" || true
  fi
  if [ "$(cat "$lock/owner" 2>/dev/null || true)" = "$owner" ]; then
    rm -rf "$lock" 2>/dev/null || true
  fi
}
trap cleanup EXIT
# Run a command for at most $1 seconds, then end it with all it started. An alarm in the command itself
# would not do: bash 3.2 sits one out while a trap is set. A session of its own has no terminal, as under
# launchd, so nothing can wait at a prompt.
at_most() {
  /usr/bin/perl -MPOSIX=setsid -e 'my $wait = shift; my $pid = fork; defined $pid or exit 1;
    if (!$pid) { setsid; exec @ARGV or exit 1 }
    $SIG{ALRM} = sub { kill KILL => -$pid }; alarm $wait;
    waitpid $pid, 0; kill KILL => -$pid' "$@"
}
# Only green's own copy gets past this function's checks, and by now it has fetched green and taken the lock.
renew_starter() {
  local blob ref tmp='' rehearsal="$state/rehearsal.log" wait=${VOICE_UPDATE_REHEARSE_WAIT:-300}
  [ "$fetched" = 1 ] && [ -f "$starter" ] || return 0
  blob=$(git -C "$repo" rev-parse --verify --quiet "$commit:scripts/voice-update.sh") || return 0
  [ "$blob" = "$self" ] && [ "$blob" != "$(git hash-object "$starter")" ] || return 0
  if [ "$dry_run" = 1 ]; then
    echo "would start the updater from $short next time"
    return 0
  fi
  # What a run killed halfway left behind.
  find "$state" -maxdepth 1 \( -name 'starter.sh.??????' -o -name 'updater.??????' \) -mmin +60 \
    -exec rm -f {} + 2>/dev/null || true
  # The copy that rehearses has a line more than green's, since a start hands over only to a copy that differs.
  # It starts as launchd starts it, in / and with nothing of this run's environment, which may hold what only
  # this run has. Our copies of green and main go first, so that only its own fetch can give it any: an older
  # starter's would hide a fetch that brings nothing. (Green's reflog starts again there.)
  if tmp=$(mktemp "$starter.XXXXXX") && git -C "$repo" cat-file blob "$blob" >"$tmp" &&
    /bin/bash -n "$tmp" 2>"$rehearsal" && printf '\n# rehearsal\n' >>"$tmp" &&
    git -C "$repo" update-ref -d "$green_ref" && git -C "$repo" update-ref -d "$main_ref" &&
    (cd / && at_most "$wait" \
      /usr/bin/env -i HOME="$HOME" USER="$(id -un)" LOGNAME="$(id -un)" SHELL=/bin/bash \
      PATH=/usr/bin:/bin:/usr/sbin:/sbin ${TMPDIR:+"TMPDIR=$TMPDIR"} ${SSH_AUTH_SOCK:+"SSH_AUTH_SOCK=$SSH_AUTH_SOCK"} \
      VOICE_UPDATE_REPO="$repo" VOICE_UPDATE_REHEARSE=1 /bin/bash "$tmp") >"$rehearsal" 2>&1 </dev/null &&
    [ "$(tail -n 1 "$rehearsal")" = 'handed over' ] &&
    git -C "$repo" cat-file blob "$blob" >"$tmp" && mv -f "$tmp" "$starter"; then
    log "the agent now starts the updater from $short" || true
  else
    [ -z "$tmp" ] || rm -f "$tmp" || true
    log "the updater from $short did not replace the copy the agent starts (its rehearsal: $rehearsal)" || true
  fi
  for ref in "$green_ref $commit" "$main_ref $main"; do
    git -C "$repo" show-ref --verify --quiet "${ref% *}" ||
      git -C "$repo" -c core.logAllRefUpdates=always update-ref "${ref% *}" "${ref#* }" || true
  done
}
renew_starter
if [ "$dry_run" = 0 ]; then
  reopen_if_pending || true
  relaunch_if_due || true
fi
if [ "$force" = 0 ]; then
  if { [ "$(cat "$state/installed-commit" 2>/dev/null || true)" = "$commit" ] &&
       [ -e "$HOME/Applications/Voice.app" ]; } ||
     [ "$(cat "$state/failed-commit" 2>/dev/null || true)" = "$commit" ]; then
    exit 0
  fi
fi
if [ "$dry_run" = 1 ]; then
  echo "would build $short from refs/green/main"
  exit 0
fi
# Gate contract: 0 goes, 2 waits; any other code never blocks updates forever.
if [ -n "${VOICE_UPDATE_GATE:-}" ]; then
  gate_rc=0
  "$VOICE_UPDATE_GATE" >/dev/null 2>&1 || gate_rc=$?
  if [ "$gate_rc" = 2 ]; then
    log "the gate says wait; trying $short again on the next run"
    exit 0
  elif [ "$gate_rc" != 0 ]; then
    log "the gate exited $gate_rc; building anyway"
  fi
fi
fail() {
  printf '%s\n' "$commit" >"$state/failed-commit"
  log "FAILED $short: $1 (log: $state/last-build.log)"
  notify "$1"
  exit 1
}
remove_worktree
git -C "$repo" worktree add --force --detach --quiet "$worktree" "$commit" || fail 'could not make the scratch worktree'
log "building $short"
if ! (
  cd "$worktree" || exit 1
  if [ -n "${VOICE_UPDATE_BUILD_CMD:-}" ]; then
    "$VOICE_UPDATE_BUILD_CMD"
  else
    bash scripts/build-mac-app.sh
  fi
) >"$state/last-build.log" 2>&1; then
  fail 'the build failed'
fi
shopt -s nullglob
zips=("$worktree"/dist/voice-*-mac-*.zip)
[ "${#zips[@]}" = 1 ] || fail 'the build left no single app zip'
unpacked=$(mktemp -d "$state/unpack.XXXXXX") || fail 'could not unpack the app zip'
if ! /usr/bin/ditto -x -k "${zips[0]}" "$unpacked" >>"$state/last-build.log" 2>&1; then
  fail 'could not unpack the app zip'
fi
folder="$unpacked/Voice"
[ -f "$folder/install.sh" ] && [ -d "$folder/Voice.app" ] || fail 'the app zip has no Voice folder'
if ! (
  if [ -n "${VOICE_UPDATE_INSTALL_CMD:-}" ]; then
    "$VOICE_UPDATE_INSTALL_CMD" "$folder"
  else
    bash "$folder/install.sh" --no-open
  fi
) >>"$state/last-build.log" 2>&1; then
  fail 'the install failed'
fi
printf '%s\n' "$commit" >"$state/installed-commit"
date '+%F %T' >"$state/installed-at"
rm -f "$state/failed-commit"
log "installed $short"
if [ "$dry_run" = 0 ]; then relaunch_if_due || true; fi
