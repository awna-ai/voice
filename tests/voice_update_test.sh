#!/usr/bin/env bash
# Exercise the real updater with disposable repositories, homes, and executable stand-ins.
set -euo pipefail
if [ "$(uname -s)" != Darwin ]; then
  echo 'voice_update_test: skipped (macOS only)'
  exit 0
fi
repo=$(cd "$(dirname "$0")/.." && pwd)
script="$repo/scripts/voice-update.sh"
fail() { echo "voice_update_test: $*" >&2; exit 1; }
[ -f "$script" ] || fail 'scripts/voice-update.sh is missing'
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# Resolve /var's symlink so pwd and worktree paths compare byte for byte.
tmp=$(cd "$tmp" && pwd -P)
git_q() {
  git -c core.hooksPath=/dev/null -c commit.gpgsign=false \
    -c user.name=t -c user.email=t@example.invalid "$@" >"$tmp/git.out" 2>"$tmp/git.err"
}
git_q init -q --bare -b main "$tmp/origin.git"
git_q clone -q "$tmp/origin.git" "$tmp/upstream"
mkdir "$tmp/upstream/scripts" "$tmp/bin"
cp "$script" "$tmp/upstream/scripts/voice-update.sh"
land() {
  git_q -C "$tmp/upstream" add -A
  git_q -C "$tmp/upstream" commit -q --allow-empty -m fixture
  git_q -C "$tmp/upstream" push -q origin HEAD:refs/heads/main HEAD:refs/green/main
  green=$(git -C "$tmp/upstream" rev-parse HEAD)
  short=${green:0:12}
}
land
git_q clone -q "$tmp/origin.git" "$tmp/clone"
clone_head=$(git -C "$tmp/clone" rev-parse HEAD)
# Keep the checkout behind green, including a dirty file that must survive every run.
printf 'untouched\n' >"$tmp/clone/local-file"
clone_status=$(git -C "$tmp/clone" status --porcelain)
land
cat >"$tmp/bin/net-git" <<'STUB'
#!/bin/bash
printf '%s\n' "$@" >>"$CASE/net"
[ ! -f "$CASE/net-fail" ] || exit 128
exec git "$@"
STUB
cat >"$tmp/bin/build" <<'STUB'
#!/bin/bash
set -euo pipefail
pwd -P >>"$CASE/build-cwd"
git rev-parse HEAD >>"$CASE/build-sha"
echo 'build stdout'
echo 'build stderr' >&2
mode=$(cat "$CASE/build-mode")
[ "$mode" != fail ] || exit 1
[ "$mode" != no-zip ] || exit 0
mkdir -p dist/Voice/Voice.app
printf '#!/bin/bash\nexit 0\n' >dist/Voice/install.sh
if [ "$mode" = no-folder ]; then rm dist/Voice/install.sh; fi
/usr/bin/ditto -c -k --keepParent dist/Voice dist/voice-9.9.9-mac-arm64.zip
if [ "$mode" = two-zips ]; then cp dist/voice-9.9.9-mac-arm64.zip dist/voice-9.9.8-mac-arm64.zip; fi
STUB
cat >"$tmp/bin/install" <<'STUB'
#!/bin/bash
set -euo pipefail
[ "$#" = 1 ] && [ -f "$1/install.sh" ] && [ -d "$1/Voice.app" ]
printf '%s\n' "$1" >>"$CASE/install"
echo 'install stdout'
echo 'install stderr' >&2
[ ! -f "$CASE/install-fail" ] || exit 1
mkdir -p "$HOME/Applications/Voice.app"
STUB
cat >"$tmp/bin/notify" <<'STUB'
#!/bin/bash
printf '%s\n' "$@" >>"$CASE/notify"
STUB
cat >"$tmp/bin/gate" <<'STUB'
#!/bin/bash
[ "$#" = 0 ] || exit 99
echo gate >>"$CASE/gate"
echo 'discard gate stdout'
echo 'discard gate stderr' >&2
exit "$(cat "$CASE/gate-code")"
STUB
chmod +x "$tmp/bin/"*
new_case() {
  export CASE="$tmp/case-$1"
  mkdir -p "$CASE/home"
  home="$CASE/home"
  state="$home/.local/state/voice/update"
  echo good >"$CASE/build-mode"
  echo 0 >"$CASE/gate-code"
}
run() {
  rc=0
  HOME="$home" TMPDIR="$CASE" VOICE_UPDATE_REPO="$tmp/clone" \
    VOICE_UPDATE_NET_GIT="$tmp/bin/net-git" VOICE_UPDATE_BUILD_CMD="$tmp/bin/build" \
    VOICE_UPDATE_INSTALL_CMD="$tmp/bin/install" VOICE_UPDATE_NOTIFY="$tmp/bin/notify" \
    VOICE_UPDATE_GATE="${gate_path-$tmp/bin/gate}" \
    bash "$script" "$@" >"$CASE/out" 2>"$CASE/err" || rc=$?
}
status() {
  [ "$rc" = "$1" ] || { cat "$CASE/out" "$CASE/err" >&2; fail "expected exit $1, got $rc"; }
}
lines() {
  local count=0
  if [ -f "$CASE/$1" ]; then count=$(wc -l <"$CASE/$1" | tr -d ' '); fi
  [ "$count" = "$2" ] || fail "$1: expected $2 lines, got $count"
}
contains() { grep -Fq -- "$2" "$1" || fail "missing '$2' in $1"; }
cleaned() {
  [ ! -e "$state/worktree" ] && [ ! -e "$state/lock" ] || fail 'scratch worktree or lock remains'
  [ "$(git -C "$tmp/clone" worktree list --porcelain | grep -c '^worktree ')" = 1 ] || fail 'registered scratch worktree remains'
}
installed() {
  [ "$(cat "$state/installed-commit")" = "$green" ] || fail 'wrong installed commit'
  grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}$' "$state/installed-at" || fail 'missing install date'
  [ ! -e "$state/failed-commit" ] || fail 'failure marker remains'
  [ -d "$home/Applications/Voice.app" ] || fail 'app missing'
  cleaned
}
failed() {
  status 1
  [ "$(cat "$state/failed-commit")" = "$green" ] || fail 'wrong failed commit'
  [ "$(cat "$state/installed-commit")" = previous ] || fail 'failed run changed installed commit'
  lines notify 2
  contains "$CASE/notify" "Updating Voice to $short failed: $1. Log: $state/last-build.log"
  contains "$state/update.log" "FAILED $short: $1 (log: $state/last-build.log)"
  cleaned
}

new_case first
run
status 0
installed
lines build-cwd 1
[ "$(cat "$CASE/build-cwd")" = "$state/worktree" ] || fail 'build ran outside scratch worktree'
[ "$(cat "$CASE/build-sha")" = "$green" ] || fail 'build used wrong commit'
lines install 1
[ ! -e "$(cat "$CASE/install")" ] || fail 'unzip scratch remains'
[ "$(git -C "$tmp/clone" rev-parse HEAD)" = "$clone_head" ] || fail 'clone HEAD changed'
[ "$(git -C "$tmp/clone" status --porcelain)" = "$clone_status" ] || fail 'clone status changed'
printf '%s\n' -C "$tmp/clone" fetch --quiet origin +refs/green/main:refs/remotes/origin/green-main >"$CASE/expected-net"
cmp "$CASE/net" "$CASE/expected-net" || fail 'net git ran something other than fetch'
for text in 'build stdout' 'build stderr' 'install stdout' 'install stderr'; do contains "$state/last-build.log" "$text"; done
lines notify 0
# Second run of this case proves the decision uses the recorded installation.
run
status 0
lines build-cwd 1
lines install 1
lines gate 1
[ ! -s "$CASE/out" ] || fail 'up-to-date run logged work'
# Green moving is the third case, retaining the prior installation as its baseline.
land
run
status 0
installed
lines build-cwd 2
[ "$(tail -n 1 "$CASE/build-sha")" = "$green" ] || fail 'moved green not built'
echo 'voice_update_test: cases 1-3 passed'

new_case build-failure
mkdir -p "$state" "$home/Applications/Voice.app"
echo previous >"$state/installed-commit"
echo fail >"$CASE/build-mode"
run
failed 'the build failed'
lines install 0
[ -d "$home/Applications/Voice.app" ] || fail 'failed build removed old app'
run
status 0
lines build-cwd 1
lines notify 2
lines install 0
echo good >"$CASE/build-mode"
run --force
status 0
installed
lines build-cwd 2
lines notify 2
echo 'voice_update_test: case 4 passed'

new_case install-failure
mkdir -p "$state" "$home/Applications/Voice.app"
echo previous >"$state/installed-commit"
: >"$CASE/install-fail"
run
failed 'the install failed'
lines install 1
[ -d "$home/Applications/Voice.app" ] || fail 'failed install removed old app'
echo 'voice_update_test: case 5 passed'

for mode in no-zip two-zips no-folder; do
  new_case "$mode"
  mkdir -p "$state"
  echo previous >"$state/installed-commit"
  echo "$mode" >"$CASE/build-mode"
  run
  reason='the build left no single app zip'
  if [ "$mode" = no-folder ]; then reason='the app zip has no Voice folder'; fi
  failed "$reason"
  lines install 0
done
echo 'voice_update_test: case 6 passed (no zip, multiple zips, incomplete folder)'

new_case gate
for code in 2 1; do
  echo "$code" >"$CASE/gate-code"
  run
  status 0
  lines notify 0
  if [ "$code" = 2 ]; then
    lines build-cwd 0
    [ ! -e "$state/failed-commit" ] && [ ! -e "$state/installed-commit" ] || fail 'wait recorded state'
    contains "$state/update.log" "the gate says wait; trying $short again on the next run"
  else
    installed
    contains "$state/update.log" 'the gate exited 1; building anyway'
  fi
done
new_case no-gate
gate_path=
run
unset gate_path
status 0
installed
lines gate 0
lines build-cwd 1
echo 'voice_update_test: case 7 passed'

new_case lock
mkdir -p "$state/lock"
run
status 0
lines build-cwd 0
lines notify 0
[ -d "$state/lock" ] || fail 'removed another run lock'
contains "$state/update.log" 'another update is running; skipping'
touch -t 202001010000 "$state/lock"
run
status 0
installed
lines build-cwd 1
echo 'voice_update_test: case 8 passed'

new_case dry-run
echo 2 >"$CASE/gate-code"
run --dry-run
status 0
[ "$(cat "$CASE/out")" = "would build $short from refs/green/main" ] || fail 'wrong dry-run output'
lines build-cwd 0
lines install 0
lines gate 0
lines notify 0
for file in installed-commit installed-at failed-commit last-build.log; do
  [ ! -e "$state/$file" ] || fail "dry-run wrote $file"
done
for args in unknown conflict reverse repeat-force repeat-dry; do
  case "$args" in
    unknown) run --unknown ;;
    conflict) run --force --dry-run ;;
    reverse) run --dry-run --force ;;
    repeat-force) run --force --force ;;
    repeat-dry) run --dry-run --dry-run ;;
  esac
  status 2
  [ "$(cat "$CASE/err")" = 'Usage: scripts/voice-update.sh [--force | --dry-run]' ] || fail 'wrong usage'
done
echo 'voice_update_test: case 9 passed'

new_case missing-app
mkdir -p "$state"
echo "$green" >"$state/installed-commit"
run
status 0
installed
lines build-cwd 1
run --force
status 0
installed
lines build-cwd 2
echo 'voice_update_test: case 10 passed'

new_case offline
: >"$CASE/net-fail"
run
status 0
installed
lines build-cwd 1
lines notify 0
contains "$state/update.log" 'fetch failed; using the last fetched green'
new_case no-green
git -C "$tmp/clone" update-ref -d refs/remotes/origin/green-main
: >"$CASE/net-fail"
run
status 0
lines build-cwd 0
lines install 0
lines notify 0
[ ! -e "$state/failed-commit" ] && [ ! -e "$state/installed-commit" ] || fail 'missing green recorded state'
contains "$state/update.log" 'no green commit fetched yet; nothing to update'
echo 'voice_update_test: case 11 passed'

new_case reexec
cat >"$tmp/upstream/scripts/voice-update.sh" <<'STUB'
#!/bin/bash
printf '%s\n' "$VOICE_UPDATE_REEXEC" >"$CASE/reexec"
STUB
land
run
status 0
[ "$(cat "$CASE/reexec")" = 1 ] || fail 'green updater did not re-exec'
cmp "$tmp/upstream/scripts/voice-update.sh" "$state/updater.sh" || fail 'wrong updater copied'
lines build-cwd 0
lines install 0
lines notify 0
[ ! -e "$state/installed-commit" ] || fail 'original updater continued after re-exec'
echo 'voice_update_test: case 12 passed'
echo 'voice_update_test: all 12 cases passed'
