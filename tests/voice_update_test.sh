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
trap 'chmod -R u+w "$tmp" 2>/dev/null || true; rm -rf "$tmp"' EXIT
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
[ -f "$CASE/plain-fetch" ] || exec git "$@"
git "$@" || exit
# Another session's ordinary fetch, landing right after the updater's own.
exec git -C "$(cat "$CASE/plain-fetch")" fetch --quiet origin
STUB
cat >"$tmp/bin/build" <<'STUB'
#!/bin/bash
set -euo pipefail
pwd -P >>"$CASE/build-cwd"
git rev-parse HEAD >>"$CASE/build-sha"
git rev-parse HEAD
printf '%s\n' "$PATH" >"$CASE/build-path"
echo 'build stdout'
echo 'build stderr' >&2
mode=$(cat "$CASE/build-mode")
[ "$mode" != fail ] || exit 1
[ "$mode" != no-zip ] || exit 0
mkdir -p dist/Voice/Voice.app
printf '#!/bin/bash\nexit 0\n' >dist/Voice/install.sh
if [ "$mode" = no-folder ]; then rm dist/Voice/install.sh; fi
/usr/bin/ditto -c -k --keepParent dist/Voice dist/voice-9.9.9-mac-arm64.zip
if [ "$mode" = bad-zip ]; then echo invalid >dist/voice-9.9.9-mac-arm64.zip; fi
if [ "$mode" = two-zips ]; then cp dist/voice-9.9.9-mac-arm64.zip dist/voice-9.9.8-mac-arm64.zip; fi
if [ "$mode" = read-only ]; then
  mkdir read-only
  echo kept >read-only/file
  chmod 555 read-only
fi
if [ "$mode" = other-owner ]; then
  cat "$HOME/.local/state/voice/update/lock/owner" >"$CASE/original-owner" 2>/dev/null || true
  echo other >"$HOME/.local/state/voice/update/lock/owner"
fi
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
cat >"$tmp/bin/clock" <<'STUB'
#!/bin/bash
case "$1" in
  +%H) cat "$CASE/hour" ;;
  +%s) if [ -f "$CASE/now" ]; then cat "$CASE/now"; else /bin/date +%s; fi ;;
esac
STUB
cat >"$tmp/bin/ps" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >>"$CASE/ps-calls"
# A failed scan can still have written partial output; it must never be used.
if [ -f "$CASE/ps-fail" ]; then cat "$CASE/processes"; exit 1; fi
[ -f "$CASE/processes" ] || exit 0
while read -r pid rest; do
  if [ ! -f "$CASE/stubborn" ] && [ -f "$CASE/kill" ] && grep -Fxq -- "-TERM $pid" "$CASE/kill"; then continue; fi
  printf '%s %s\n' "$pid" "$rest"
done <"$CASE/processes"
STUB
cat >"$tmp/bin/kill" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >>"$CASE/kill"
STUB
cat >"$tmp/bin/open" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >>"$CASE/open"
[ ! -f "$CASE/open-fail" ]
STUB
chmod +x "$tmp/bin/"*
new_case() {
  export CASE="$tmp/case-$1"
  mkdir -p "$CASE/home"
  home="$CASE/home"
  state="$home/.local/state/voice/update"
  echo 12 >"$CASE/hour"
  echo good >"$CASE/build-mode"
  echo 0 >"$CASE/gate-code"
}
run() {
  local source="${start_from:-$script}"
  local repo_env=("VOICE_UPDATE_REPO=$tmp/clone")
  if [ "${infer_repo:-0}" = 1 ]; then
    source="$tmp/clone/scripts/voice-update.sh"
    repo_env=(-u VOICE_UPDATE_REPO)
  fi
  rc=0
  env "${repo_env[@]}" HOME="$home" TMPDIR="$CASE" \
    VOICE_UPDATE_NET_GIT="$tmp/bin/net-git" VOICE_UPDATE_BUILD_CMD="$tmp/bin/build" \
    VOICE_UPDATE_INSTALL_CMD="$tmp/bin/install" VOICE_UPDATE_NOTIFY="$tmp/bin/notify" \
    VOICE_UPDATE_GATE="${gate_path-$tmp/bin/gate}" \
    VOICE_UPDATE_DATE="$tmp/bin/clock" VOICE_UPDATE_PS="$tmp/bin/ps" \
    VOICE_UPDATE_KILL="$tmp/bin/kill" VOICE_UPDATE_OPEN="$tmp/bin/open" VOICE_UPDATE_QUIT_WAIT=1 \
    /bin/bash "$source" "$@" >"$CASE/out" 2>"$CASE/err" || rc=$?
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
  [ -z "$(find "$state" -maxdepth 1 -name 'unpack.*')" ] || fail 'unzip scratch remains'
  [ "$(git -C "$tmp/clone" worktree list --porcelain | grep -c '^worktree ')" = 1 ] || fail 'registered scratch worktree remains'
}
installed() {
  [ "$(cat "$state/installed-commit")" = "$green" ] || fail 'wrong installed commit'
  grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}$' "$state/installed-at" || fail 'missing install date'
  [ ! -e "$state/failed-commit" ] || fail 'failure marker remains'
  [ -d "$home/Applications/Voice.app" ] || fail 'app missing'
  case "$(tail -n 1 "$CASE/install")" in
    "$state"/unpack.*/Voice) ;;
    *) fail 'unzip scratch was outside the state folder' ;;
  esac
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

# Each fix-up can run alone to prove its assertion against the previous updater.
atomic_copy() {
  new_case atomic-copy
  cat >"$tmp/upstream/scripts/voice-update.sh" <<'STUB'
#!/bin/bash
printf '%s\n' "$VOICE_UPDATE_REEXEC" >"$CASE/reexec"
printf '%s\n' "${VOICE_UPDATE_REPO:-}" >"$CASE/reexec-repo"
STUB
  land
  infer_repo=1 run
  status 0
  [ "$(cat "$CASE/reexec")" = 1 ] || fail 'green updater did not re-exec'
  [ "$(cat "$CASE/reexec-repo")" = "$tmp/clone" ] || fail 're-exec lost the repo'
  inode=$(stat -f %i "$state/updater.sh")
  # Keep the old inode alive so a rename cannot immediately reuse its number.
  exec 9<"$state/updater.sh"
  echo '# changed green updater' >>"$tmp/upstream/scripts/voice-update.sh"
  land
  infer_repo=1 run
  status 0
  [ "$(stat -f %i "$state/updater.sh")" != "$inode" ] || fail 'green updater was overwritten in place'
  exec 9<&-
  [ -z "$(find "$state" -name 'updater.*' ! -name updater.sh)" ] || fail 'updater temp remains'
  cmp "$tmp/upstream/scripts/voice-update.sh" "$state/updater.sh" || fail 'wrong updater copied'
  cp "$script" "$tmp/upstream/scripts/voice-update.sh"
  land
}
off_main() {
  new_case off-main
  cat >"$tmp/upstream/scripts/voice-update.sh" <<'STUB'
#!/bin/bash
echo reexec >"$CASE/reexec"
STUB
  git_q -C "$tmp/upstream" add -A
  git_q -C "$tmp/upstream" commit -q -m off-main
  git_q -C "$tmp/upstream" push -q origin HEAD:refs/green/main
  green=$(git -C "$tmp/upstream" rev-parse HEAD)
  short=${green:0:12}
  # A rehearsal refuses it too, and leaves the telling to the run that rehearses.
  VOICE_UPDATE_REHEARSE=1 run
  status 1
  [ ! -e "$state/failed-commit" ] && [ ! -e "$CASE/notify" ] && [ ! -e "$CASE/reexec" ] || fail 'a rehearsal reported or ran off-main green'
  run
  status 1
  [ "$(cat "$state/failed-commit")" = "$green" ] || fail 'off-main failure not recorded'
  contains "$state/update.log" "FAILED $short: green is not on main"
  contains "$CASE/notify" "Updating Voice to $short failed: green is not on main. Log: $state/last-build.log"
  lines notify 2
  lines build-cwd 0
  lines install 0
  [ ! -e "$CASE/reexec" ] && [ ! -e "$state/updater.sh" ] || fail 'off-main updater ran'
  [ ! -e "$state/lock" ] || fail 'off-main refusal took the lock'
  run
  status 1
  lines notify 2
  [ ! -e "$CASE/reexec" ] || fail 'off-main updater ran on retry'
  cp "$script" "$tmp/upstream/scripts/voice-update.sh"
  land
}
# Written straight into origin's packed-refs: this disk may refuse Main beside main, and GitHub does not.
pack_origin_ref() {
  local packed="$tmp/origin.git/packed-refs"
  git_q -C "$tmp/origin.git" pack-refs --all
  { grep '^#' "$packed"
    { grep -v '^#' "$packed"; echo "$1 $2"; } | LC_ALL=C sort -k 2
  } >"$tmp/packed-refs"
  mv "$tmp/packed-refs" "$packed"
}
# A branch on origin must never stand in for green or main in the updater's own copies of them (VF96).
branch_twins() {
  local name older number=0
  for name in green-main Green-main Main; do
    # Numbered: two of the names are one folder on a disk that ignores case.
    number=$((number + 1))
    new_case "branch-twin-$number"
    cp -Rp "$tmp/clone" "$tmp/clone.saved"
    cp -Rp "$tmp/origin.git" "$tmp/origin.saved"
    older=$(git -C "$tmp/upstream" rev-parse HEAD)
    land
    run
    status 0
    installed
    git_q -C "$tmp/clone" fetch origin
    # With the clone's refs packed, a disk that ignores case reads Green-main as green-main.
    git_q -C "$tmp/clone" pack-refs --all
    pack_origin_ref "$older" "refs/heads/$name"
    [ "$(git -C "$tmp/origin.git" for-each-ref --format='%(objectname)' "refs/heads/$name")" = "$older" ] ||
      fail "origin has no branch $name"
    git_q -C "$tmp/clone" fetch origin
    printf '%s\n' "$tmp/clone" >"$CASE/plain-fetch"
    run --force
    status 0
    installed
    [ "$(tail -n 1 "$CASE/build-sha")" = "$green" ] || fail "a branch named $name stood in for green"
    lines build-cwd 2
    lines notify 0
    rm -rf "$tmp/clone" "$tmp/origin.git"
    mv "$tmp/clone.saved" "$tmp/clone"
    mv "$tmp/origin.saved" "$tmp/origin.git"
    # Bring origin back up to the upstream clone, whose newest commit it has just lost.
    land
  done
}
# The reflog shows when green moved; git keeps none out here by default.
green_reflog() {
  new_case green-reflog
  local first tracked
  tracked=$(git -C "$tmp/clone" rev-parse refs/remotes/origin/main)
  land
  first=$green
  run
  status 0
  land
  run
  status 0
  [ "$(git -C "$tmp/clone" log -g --format=%H refs/voice-updater/green/main | head -n 2)" = "$green
$first" ] || fail 'green has no reflog of its moves'
  # A clash there would report a good fetch as failed.
  [ "$(git -C "$tmp/clone" rev-parse refs/remotes/origin/main)" = "$tracked" ] ||
    fail "the updater's fetch wrote a remote-tracking ref"
}
# With the ref missing, git would read a tag or branch of its full name in its place.
green_tag() {
  new_case green-tag
  # A first run fetches both refs, so that only green is missing below.
  run --dry-run
  status 0
  git_q -C "$tmp/clone" update-ref -d refs/voice-updater/green/main
  git_q -C "$tmp/clone" update-ref refs/tags/refs/voice-updater/green/main "$clone_head"
  : >"$CASE/net-fail"
  run
  git_q -C "$tmp/clone" update-ref -d refs/tags/refs/voice-updater/green/main
  status 0
  lines build-cwd 0
  contains "$state/update.log" 'no green commit fetched yet; nothing to update'
}
# With no green on origin, git would fetch a branch or tag of its full name in its place. Origin's tags
# stay out of the clone, and one that clashes with a tag there does not fail the fetch.
green_lookalike() {
  new_case green-lookalike
  local kind
  git_q -C "$tmp/clone" update-ref -d refs/voice-updater/green/main
  git_q -C "$tmp/origin.git" update-ref -d refs/green/main
  git_q -C "$tmp/clone" update-ref refs/tags/clash "$clone_head"
  git_q -C "$tmp/origin.git" update-ref refs/tags/clash/tag "$clone_head"
  for kind in heads tags; do
    git_q -C "$tmp/origin.git" update-ref "refs/$kind/refs/green/main" "$clone_head"
    run
    status 0
    lines build-cwd 0
    contains "$state/update.log" 'no green commit fetched yet; nothing to update'
    ! grep -Fq 'fetch failed' "$state/update.log" || fail 'a tag clash failed the fetch'
    git_q -C "$tmp/origin.git" update-ref -d "refs/$kind/refs/green/main"
  done
  [ "$(git -C "$tmp/clone" tag)" = clash ] || fail "origin's tags reached the clone"
  git_q -C "$tmp/clone" update-ref -d refs/tags/clash
  git_q -C "$tmp/origin.git" update-ref -d refs/tags/clash/tag
  land
}
# Beside green on origin, a name differing only in case is not green; and with green gone from origin,
# the last one fetched stays, whatever the person's git config prunes.
green_kept() {
  new_case green-kept
  cp -Rp "$tmp/origin.git" "$tmp/origin.saved"
  pack_origin_ref "$clone_head" refs/green/Main
  run
  status 0
  installed
  git_q -C "$tmp/clone" config fetch.prune true
  rm -rf "$tmp/origin.git"
  mv "$tmp/origin.saved" "$tmp/origin.git"
  git_q -C "$tmp/origin.git" update-ref -d refs/green/main
  run --force
  git_q -C "$tmp/clone" config --unset fetch.prune
  status 0
  installed
  lines build-cwd 2
  land
}
# What launchd starts is the installed copy, never the checkout's, which nothing moves (VF97).
starter_fixture() {
  new_case "$1"
  starter="$state/starter.sh"
  mkdir -p "$state"
  cp "$script" "$starter"
}
start() { start_from="$starter" run "$@"; }
green_updater() { # <sed script for the updater under test>: land it, and make it green
  sed "$1" "$script" >"$tmp/upstream/scripts/voice-update.sh"
  ! cmp -s "$script" "$tmp/upstream/scripts/voice-update.sh" || fail 'the fixture changed nothing in the updater'
  land
}
# shellcheck disable=SC2016 # expanded by the updater it is added to, not here
says() { # <word>: a sed script; the updater notes the word and the copy it runs from, first thing
  printf '/^set -euo pipefail$/a\\\n[ -z "${CASE:-}" ] || echo "%s ${BASH_SOURCE[0]##*/} $#" >>"$CASE/started"\n' "$1"
}
starter_is() { # <commit>
  [ "$(git hash-object "$starter")" = "$(git -C "$tmp/upstream" rev-parse "$1:scripts/voice-update.sh")" ] ||
    fail "the copy the agent starts is not the one from ${1:0:12}"
  [ -z "$(find "$state" -maxdepth 1 -name 'starter.sh.*')" ] || fail 'a partial starter remains'
}
not_replaced() { # <commit the starter must still be from>
  starter_is "$1"
  contains "$state/update.log" "the updater from $short did not replace the copy the agent starts (its rehearsal: $state/rehearsal.log)"
}
upstream_restored() {
  cp "$script" "$tmp/upstream/scripts/voice-update.sh"
  land
}
starter_agent() {
  new_case starter-agent
  local plist="$home/Library/LaunchAgents/ai.awna.voice.updater.plist"
  env HOME="$home" VOICE_UPDATE_REPO="$tmp/clone" VOICE_UPDATE_LAUNCHCTL=/usr/bin/true \
    /bin/bash "$repo/scripts/install-voice-updater.sh" >"$CASE/installed" || fail 'the installer failed'
  # From here on, only what the agent's plist names.
  starter=$(/usr/bin/plutil -extract ProgramArguments.1 raw -o - "$plist")
  [ "$(/usr/bin/plutil -extract EnvironmentVariables.VOICE_UPDATE_REPO raw -o - "$plist")" = "$tmp/clone" ] ||
    fail 'the agent does not name the checkout'
  green_updater "$(says first)"
  start
  status 0
  installed
  [ "$(cat "$CASE/started")" = 'first updater.sh 0' ] || fail "the old copy did not hand over: $(cat "$CASE/started")"
  starter_is "$green"
  contains "$state/update.log" "the agent now starts the updater from $short"
  rm "$CASE/started"
  start
  status 0
  [ "$(cat "$CASE/started")" = 'first starter.sh 0' ] || fail "the next run did not start from green's copy: $(cat "$CASE/started")"
  [ ! -s "$CASE/out" ] || fail 'the next run logged work'
  [ "$(git -C "$tmp/clone" rev-parse HEAD)" = "$clone_head" ] || fail 'the checkout moved'
  [ "$(git -C "$tmp/clone" status --porcelain)" = "$clone_status" ] || fail 'the checkout changed'
  upstream_restored
}
# A build that waits or fails does not hold the new starter back.
starter_no_build() {
  starter_fixture starter-no-build
  green_updater "$(says waiting)"
  echo 2 >"$CASE/gate-code"
  start
  status 0
  lines build-cwd 0
  starter_is "$green"
  echo 0 >"$CASE/gate-code"
  green_updater "$(says failing)"
  echo fail >"$CASE/build-mode"
  start
  status 1
  starter_is "$green"
  upstream_restored
}
# Each of these copies could reach no later fix, so none may become the starter. Those that get as far as
# trying say so, and the update goes on.
starter_broken() {
  local good
  starter_fixture starter-broken
  green_updater "$(says good)"
  start
  status 0
  good=$green
  starter_is "$good"

  # It fails before it has read green.
  green_updater '/^set -euo pipefail$/a\
exit 9'
  start
  status 9
  starter_is "$good"

  # It cannot take the lock.
  # shellcheck disable=SC2016 # the updater's own variables, here and below
  green_updater 's|^lock="$state/lock"|lock="$state/missing/lock"|'
  start
  status 0
  starter_is "$good"

  # It does not parse to its end, which only a run that gets there would show.
  # shellcheck disable=SC2016 # sed's last line
  green_updater '$a\
if then'
  start
  not_replaced "$good"
  contains "$state/rehearsal.log" 'syntax error'

  # It cannot hand over.
  # shellcheck disable=SC2016
  green_updater 's|exec bash "$state/updater.sh"|exec bash "$state/gone.sh"|'
  start
  status 0
  installed
  not_replaced "$good"

  # It never tries to.
  # shellcheck disable=SC2016
  green_updater 's|^if \[ -z "${VOICE_UPDATE_REEXEC:-}" \] &&|if false \&\&|'
  start
  status 0
  not_replaced "$good"

  # It hands over only to its own copy.
  # shellcheck disable=SC2016
  green_updater 's|\[ "$upstream" != "$self" \]|[ "$upstream" = "$self" ]|'
  start
  status 0
  not_replaced "$good"

  # Nor does this one, and its rehearsal ends well, at the lock.
  # shellcheck disable=SC2016
  green_updater 's|^if \[ -z "${VOICE_UPDATE_REEXEC:-}" \] &&|if false \&\&|
s|^rehearse=.*|rehearse=|'
  start
  status 0
  not_replaced "$good"
  contains "$state/rehearsal.log" 'another update is running; skipping'

  # It does not mark its hand-over.
  # shellcheck disable=SC2016
  green_updater 's|VOICE_UPDATE_REEXEC=1 VOICE_UPDATE_REPO|VOICE_UPDATE_UNMARKED=1 VOICE_UPDATE_REPO|'
  start
  status 0
  installed
  not_replaced "$good"

  # It needs a tool that launchd's PATH does not find.
  mkdir -p "$tmp/extra"
  printf '#!/bin/bash\nexec git "$@"\n' >"$tmp/extra/only-here"
  chmod +x "$tmp/extra/only-here"
  green_updater '/^export PATH=/i\
only-here --version >/dev/null'
  PATH="$tmp/extra:$PATH" start
  status 0
  not_replaced "$good"

  # The same for its fetch alone. A run goes on with the last green then; a starter would never see a new one.
  # shellcheck disable=SC2016
  green_updater 's|"$net_git" -C "$repo"|only-here -C "$repo"|'
  PATH="$tmp/extra:$PATH" start
  status 0
  not_replaced "$good"

  # It hands over only when it was given an argument, which launchd gives none of: bash 3.2 has no empty array.
  # shellcheck disable=SC2016
  green_updater 's|exec bash "$state/updater.sh" "$@"|exec bash "$state/updater.sh" "${args[@]}"|
/^here=/i\
args=("$@")'
  start --force
  status 0
  not_replaced "$good"

  # It works only inside a repository, and launchd starts it in /.
  green_updater '/^here=/i\
git rev-parse --git-dir >/dev/null'
  start
  status 0
  not_replaced "$good"

  # It needs something in the environment that launchd does not give.
  # shellcheck disable=SC2016
  green_updater '/^here=/i\
: "$ONLY_IN_A_SHELL"'
  ONLY_IN_A_SHELL=1 start
  status 0
  not_replaced "$good"
  contains "$state/rehearsal.log" 'ONLY_IN_A_SHELL'

  # It never ends, neither does what it started, and its trap would have bash 3.2 sit an alarm out.
  # shellcheck disable=SC2016
  green_updater '/^here=/i\
if [ -n "${VOICE_UPDATE_REHEARSE:-}" ]; then trap : EXIT; hung=$(sleep 120); fi'
  local began=$SECONDS
  VOICE_UPDATE_REHEARSE_WAIT=1 start
  status 0
  installed
  not_replaced "$good"
  [ "$((SECONDS - began))" -lt 100 ] || fail 'the update waited for a rehearsal that never ends'
  ! pgrep -f "^/bin/bash $starter\." >/dev/null || fail 'the rehearsal is still running'

  # Its fetch works and brings no green, or puts main where it does not look. The old starter's copies of both
  # hide that from a run, but no later green would ever reach this one. They are there again after the refusal.
  # shellcheck disable=SC2016
  green_updater "s|'+refs/green/main\*:|'+refs/green/mian*:|"
  start
  status 0
  installed
  not_replaced "$good"
  [ "$(git -C "$tmp/clone" show-ref --hash refs/voice-updater/green/main)" = "$green" ] || fail 'green was not put back'
  # shellcheck disable=SC2016
  green_updater 's|"+refs/heads/main:$main_ref"|"+refs/heads/main:$main_ref-gone"|'
  start
  status 0
  installed
  not_replaced "$good"
  [ "$(git -C "$tmp/clone" show-ref --hash refs/voice-updater/main)" = "$green" ] || fail 'main was not put back'
  git_q -C "$tmp/clone" update-ref -d refs/voice-updater/main-gone

  # The old starter still reaches the fix, and clears what a run killed halfway left.
  : >"$starter.kiLLed"
  : >"$state/updater.kiLLed"
  touch -t 202001010000 "$starter.kiLLed" "$state/updater.kiLLed"
  : >"$state/updater.newOne"
  green_updater "$(says fixed)"
  start
  status 0
  installed
  starter_is "$green"
  [ ! -e "$state/updater.kiLLed" ] || fail 'an old partial updater remains'
  [ -e "$state/updater.newOne" ] || fail "removed another run's partial updater"
  upstream_restored
}
starter_kept() {
  local good
  starter_fixture starter-kept
  green_updater "$(says good)"
  start
  status 0
  good=$green

  # A dry run names the new starter and leaves it.
  green_updater "$(says next)"
  start --dry-run
  status 0
  contains "$CASE/out" "would start the updater from $short next time"
  starter_is "$good"

  # Offline, nothing shows that green's copy can fetch. That is not a fault of the copy, so it is not logged.
  : >"$CASE/net-fail"
  start
  rm "$CASE/net-fail"
  status 0
  starter_is "$good"
  ! grep -Fq 'did not replace' "$state/update.log" || fail 'an offline run blamed the updater'

  # A copy that is not green's own, though it was handed over to.
  VOICE_UPDATE_REEXEC=1 start
  status 0
  starter_is "$good"

  # A starter that can't be replaced never stops the update.
  mkdir -p "$home/.cargo/bin"
  cat >"$home/.cargo/bin/mv" <<'STUB'
#!/bin/bash
for last in "$@"; do :; done
[ "$last" != "$HOME/.local/state/voice/update/starter.sh" ] || exit 1
exec /bin/mv "$@"
STUB
  chmod +x "$home/.cargo/bin/mv"
  start --force
  status 0
  installed
  not_replaced "$good"
  rm "$home/.cargo/bin/mv"

  # A log that can't be written stops neither a run that keeps the starter nor one that replaces it.
  # shellcheck disable=SC2016 # sed's last line
  green_updater '$a\
if then'
  echo "$green" >"$state/installed-commit"
  chmod 444 "$state/update.log"
  start
  status 0
  starter_is "$good"
  green_updater "$(says unlogged)"
  echo "$green" >"$state/installed-commit"
  start
  status 0
  starter_is "$green"
  good=$green
  chmod 644 "$state/update.log"

  # A rehearsal with nothing to hand over to ends there: it never updates.
  upstream_restored
  rm "$CASE/build-cwd"
  VOICE_UPDATE_REHEARSE=1 run
  status 1
  lines build-cwd 0
  starter_is "$good"

  # The checkout's own copy, run by hand where it is green's, replaces an older starter too.
  infer_repo=1 run
  status 0
  starter_is "$green"

  # An agent that still starts the checkout's copy gets no starter it would not run.
  rm "$starter"
  infer_repo=1 run
  status 0
  [ ! -e "$starter" ] || fail 'a starter was made that no agent starts'
}
read_only() {
  new_case read-only
  echo read-only >"$CASE/build-mode"
  run
  status 0
  installed
  land
  run
  status 0
  installed
  lines build-cwd 2
}
cleanup_error() {
  new_case cleanup-error
  mkdir -p "$home/.cargo/bin"
  cat >"$home/.cargo/bin/rm" <<'STUB'
#!/bin/bash
/bin/rm "$@"
# Fail after removing the worktree, only once a build has actually run.
if [ -f "$CASE/build-cwd" ]; then
  case "${2:-}" in
    "$HOME/.local/state/voice/update/worktree"|"$HOME/.local/state/voice/update"/unpack.*) exit 1 ;;
  esac
fi
STUB
  cat >"$home/.cargo/bin/chmod" <<'STUB'
#!/bin/bash
/bin/chmod "$@"
case "${3:-}" in
  "$HOME/.local/state/voice/update"/unpack.*) exit 1 ;;
esac
STUB
  chmod +x "$home/.cargo/bin/rm" "$home/.cargo/bin/chmod"
  run
  status 0
  installed
}
lock_owner() {
  new_case lock-owner
  echo other-owner >"$CASE/build-mode"
  run
  status 0
  [ -s "$CASE/original-owner" ] || fail 'lock had no owner token'
  [ -d "$state/lock" ] || fail 'removed another owner lock'
  [ "$(cat "$state/lock/owner")" = other ] || fail 'changed another owner token'
  [ "$(cat "$state/installed-commit")" = "$green" ] || fail 'owner case did not install'
  [ ! -e "$state/worktree" ] || fail 'owner case left scratch worktree'
}
lock_age() {
  new_case lock-age
  mkdir -p "$state/lock"
  echo previous-owner >"$state/lock/owner"
  touch -t "$(date -v-170M +%Y%m%d%H%M)" "$state/lock"
  run
  status 0
  lines build-cwd 0
  [ "$(cat "$state/lock/owner")" = previous-owner ] || fail 'reaped a 170-minute lock'
  touch -t "$(date -v-181M +%Y%m%d%H%M)" "$state/lock"
  run
  status 0
  installed
  lines build-cwd 1
  [ -z "$(find "$state" -name 'lock.stale.*')" ] || fail 'stale lock temp remains'
}
leftover() {
  new_case leftover
  mkdir -p "$state"
  git_q -C "$tmp/clone" worktree add --detach "$state/worktree" HEAD
  echo junk >"$state/worktree/junk"
  run
  status 0
  installed
  lines build-cwd 1
}
missing_registered() {
  new_case missing-registered
  mkdir -p "$state"
  git_q -C "$tmp/clone" worktree add --detach "$state/worktree" HEAD
  rm -rf "$state/worktree"
  # Another person's missing worktree registration must not be pruned either.
  git_q -C "$tmp/clone" worktree add --detach "$CASE/kept" HEAD
  rm -rf "$CASE/kept"
  mkdir -p "$home/.cargo/bin"
  cat >"$home/.cargo/bin/git" <<'STUB'
#!/bin/bash
# Simulate a failed removal of the missing registration, not of a live worktree.
if [ "${3:-}" = worktree ] && [ "${4:-}" = remove ] &&
  [ "${6:-}" = "$HOME/.local/state/voice/update/worktree" ] && [ ! -e "$6" ]; then
  exit 1
fi
exec /usr/bin/git "$@"
STUB
  chmod +x "$home/.cargo/bin/git"
  run
  status 0
  [ "$(cat "$state/installed-commit")" = "$green" ] || fail 'missing registered worktree blocked install'
  [ ! -e "$state/lock" ] && [ ! -e "$state/worktree" ] || fail 'scratch remains'
  git -C "$tmp/clone" worktree list --porcelain >"$CASE/worktrees"
  contains "$CASE/worktrees" "worktree $CASE/kept"
  git_q -C "$tmp/clone" worktree remove --force "$CASE/kept"
}
private_state() {
  new_case private-state
  mkdir -p "$state"
  chmod 755 "$state"
  run
  status 0
  [ "$(stat -f %Lp "$state")" = 700 ] || fail 'state mode is not 700'
  installed
}
worktree_failure() {
  new_case worktree-failure
  mkdir -p "$state" "$home/.cargo/bin"
  echo previous >"$state/installed-commit"
  cat >"$home/.cargo/bin/git" <<'STUB'
#!/bin/bash
if [ "${3:-}" = worktree ] && [ "${4:-}" = add ]; then exit 1; fi
exec /usr/bin/git "$@"
STUB
  chmod +x "$home/.cargo/bin/git"
  run
  failed 'could not make the scratch worktree'
  lines build-cwd 0
  lines install 0
}
unpack_temp_failure() {
  new_case unpack-temp-failure
  mkdir -p "$state" "$home/.cargo/bin"
  echo previous >"$state/installed-commit"
  printf '#!/bin/bash\nexit 1\n' >"$home/.cargo/bin/mktemp"
  chmod +x "$home/.cargo/bin/mktemp"
  run
  failed 'could not unpack the app zip'
  lines build-cwd 1
  lines install 0
}
unpack_failure() {
  new_case unpack-failure
  mkdir -p "$state"
  echo previous >"$state/installed-commit"
  echo bad-zip >"$CASE/build-mode"
  run
  failed 'could not unpack the app zip'
  lines build-cwd 1
  lines install 0
}
build_contract() {
  # Escape the literal variables so the drift scanner sees only the real reads below.
  for line in "name=\"voice-\$version-mac-\$label\"" "zip=\"\$repo/dist/\$name.zip\"" \
    "package=\"\$staging/Voice\"" "cp builder/install/install.sh \"\$package/install.sh\""; do
    contains "$repo/scripts/build-mac-app.sh" "$line"
  done
  contains "$repo/builder/install/install.sh" '1:--no-open) no_open=true ;;'
}
build_output() {
  new_case build-output
  run
  status 0
  installed
  first_green=$green
  contains "$state/last-build.log" "$first_green"
  case "$(cat "$CASE/build-path")" in
    "$home/.cargo/bin:"*) ;;
    *) fail 'build PATH does not start with cargo bin' ;;
  esac
  for file in "$state/update.log" "$CASE/out"; do
    if grep -Fq 'discard gate stdout' "$file"; then fail 'gate output was not discarded'; fi
  done
  land
  run
  status 0
  installed
  contains "$state/last-build.log" "$green"
  if grep -Fq "$first_green" "$state/last-build.log"; then fail 'build log was appended'; fi
}
# A fake bundle and fixed clock make process ages independent of the test's duration.
relaunch_fixture() {
  new_case "$1"
  app="$home/Applications/Voice.app"
  executable='Voice [test] & app'
  exe="$app/Contents/MacOS/$executable"
  mkdir -p "$state" "$app/Contents/MacOS"
  /usr/bin/plutil -create xml1 "$app/Contents/Info.plist"
  /usr/bin/plutil -insert CFBundleExecutable -string "$executable" "$app/Contents/Info.plist"
  echo "$green" >"$state/installed-commit"
  echo installed >"$state/installed-at"
  epoch=$(stat -f %m "$state/installed-at")
  echo "$((epoch + 100))" >"$CASE/now"
  echo 04 >"$CASE/hour"
  printf '123 10:00 %s\n' "$exe" >"$CASE/processes"
}
no_relaunch() {
  status 0
  lines kill 0
  lines open 0
  if [ -f "$state/update.log" ] && grep -Eq 'relaunched Voice|did not quit|could not reopen' "$state/update.log"; then
    fail 'unexpected relaunch log'
  fi
}
relaunch_success() {
  status 0
  printf '%s\n' '-TERM 123' >"$CASE/expected-kill"
  cmp "$CASE/expected-kill" "$CASE/kill" || fail 'wrong quit signal or pid'
  lines open 1
  [ "$(cat "$CASE/open")" = "$app" ] || fail 'opened wrong app'
  contains "$state/update.log" "relaunched Voice: it started before the install of $short"
  [ ! -e "$state/reopen-pending" ] || fail 'successful relaunch kept pending marker'
}
relaunch_current() {
  relaunch_fixture relaunch-current
  run
  relaunch_success
  lines build-cwd 0
  printf '%s\n' "-xww -U $(id -u) -o pid=,etime=,command=" >"$CASE/expected-ps-line"
  lines ps-calls 2
  while IFS= read -r call; do
    [ "$call" = "$(cat "$CASE/expected-ps-line")" ] || fail "wrong ps arguments: $call"
  done <"$CASE/ps-calls"
}
relaunch_hours() {
  for hour in 03 05; do
    relaunch_fixture "relaunch-$hour"
    echo "$hour" >"$CASE/hour"
    run
    no_relaunch
    lines ps-calls 0
  done
}
relaunch_new() {
  relaunch_fixture relaunch-new
  printf '123 00:30 %s\n' "$exe" >"$CASE/processes"
  run
  no_relaunch
}
relaunch_absent() {
  relaunch_fixture relaunch-absent
  : >"$CASE/processes"
  run
  no_relaunch
}
relaunch_lookalikes() {
  relaunch_fixture relaunch-lookalikes
  printf '101 10:00 %s/Contents/MacOS/voice radio serve\n102 10:00 %s/Contents/MacOS/radio\n103 10:00 %s-helper\n104 10:00 /tmp/dev/target/debug/%s\n' \
    "$app" "$app" "$exe" "$executable" >"$CASE/processes"
  run
  no_relaunch
}
relaunch_args() {
  relaunch_fixture relaunch-args
  printf '123 10:00 %s --flag\n' "$exe" >"$CASE/processes"
  run
  relaunch_success
}
relaunch_ages() {
  relaunch_fixture relaunch-ages
  echo "$((epoch + 1000))" >"$CASE/now"
  printf '101 1-02:03:04 %s\n102 02:03:04 %s\n103 08:09 %s\n104 bad %s\n' "$exe" "$exe" "$exe" "$exe" >"$CASE/processes"
  run
  status 0
  printf '%s\n' '-TERM 101' '-TERM 102' >"$CASE/expected-kill"
  cmp "$CASE/expected-kill" "$CASE/kill" || fail 'wrong elapsed-time parsing'
  lines open 1
  contains "$state/update.log" "relaunched Voice: it started before the install of $short"
}
relaunch_stubborn() {
  relaunch_fixture relaunch-stubborn
  : >"$CASE/stubborn"
  run
  status 0
  lines kill 1
  contains "$CASE/kill" '-TERM 123'
  lines open 0
  [ -f "$state/reopen-pending" ] || fail 'quit timeout lost pending reopen'
  contains "$state/update.log" 'Voice did not quit within 1 s; it reopens once it has quit'
  : >"$CASE/processes"
  echo 12 >"$CASE/hour"
  run
  status 0
  lines kill 1
  lines open 1
  [ "$(cat "$CASE/open")" = "$app" ] || fail 'reopened wrong app'
  contains "$state/update.log" 'reopened Voice after the 04:00 relaunch'
  [ ! -e "$state/reopen-pending" ] || fail 'reopen kept pending marker'
}
relaunch_open_failure() {
  relaunch_fixture relaunch-open-failure
  : >"$CASE/open-fail"
  run
  status 0
  lines kill 1
  contains "$CASE/kill" '-TERM 123'
  lines open 1
  contains "$state/update.log" 'could not reopen Voice after quitting it'
  [ -f "$state/reopen-pending" ] || fail 'failed open lost pending reopen'
  rm "$CASE/open-fail"
  echo 12 >"$CASE/hour"
  run
  status 0
  lines kill 1
  lines open 2
  [ "$(tail -n 1 "$CASE/open")" = "$app" ] || fail 'reopened wrong app'
  contains "$state/update.log" 'reopened Voice after the 04:00 relaunch'
  [ ! -e "$state/reopen-pending" ] || fail 'retry kept pending marker'
}
reopen_running() {
  relaunch_fixture reopen-running
  : >"$state/reopen-pending"
  echo 12 >"$CASE/hour"
  run
  no_relaunch
  lines ps-calls 1
  [ ! -e "$state/reopen-pending" ] || fail 'running Voice kept pending marker'
  [ ! -e "$state/update.log" ] || fail 'running Voice recovery logged work'
}
reopen_dry() {
  relaunch_fixture reopen-dry
  : >"$state/reopen-pending"
  : >"$CASE/processes"
  run --dry-run
  no_relaunch
  lines ps-calls 0
  [ -f "$state/reopen-pending" ] || fail 'dry run removed pending marker'
}
relaunch_ps_failure() {
  relaunch_fixture relaunch-ps-failure
  : >"$CASE/ps-fail"
  run
  no_relaunch
  lines ps-calls 1
  [ ! -e "$state/reopen-pending" ] || fail 'failed first scan wrote pending marker'
}
relaunch_executable_missing() {
  relaunch_fixture relaunch-executable-missing
  /usr/bin/plutil -remove CFBundleExecutable "$app/Contents/Info.plist"
  run
  no_relaunch
  lines ps-calls 0
  contains "$state/update.log" "could not read Voice's executable name; not relaunching"
}
relaunch_install() {
  relaunch_fixture relaunch-install
  # The process is newer than the prior install, but older than the install this run makes.
  touch -t 202001010000 "$state/installed-at"
  echo "$(( $(/bin/date +%s) + 10 ))" >"$CASE/now"
  land
  run
  relaunch_success
  installed
  lines build-cwd 1
}
relaunch_dry() {
  relaunch_fixture relaunch-dry
  run --dry-run
  no_relaunch
}
relaunch_locked() {
  relaunch_fixture relaunch-locked
  mkdir "$state/lock"
  run
  no_relaunch
  contains "$state/update.log" 'another update is running; skipping'
}
relaunch_no_marker() {
  relaunch_fixture relaunch-no-marker
  rm "$state/installed-at"
  run
  no_relaunch
}
fixups='atomic_copy off_main branch_twins green_reflog green_tag green_lookalike green_kept starter_agent starter_no_build starter_broken starter_kept read_only cleanup_error lock_owner lock_age leftover missing_registered private_state worktree_failure unpack_temp_failure unpack_failure build_contract build_output relaunch_current relaunch_hours relaunch_new relaunch_absent relaunch_lookalikes relaunch_args relaunch_ages relaunch_stubborn relaunch_open_failure relaunch_install relaunch_dry relaunch_locked relaunch_no_marker reopen_running reopen_dry relaunch_ps_failure relaunch_executable_missing'
if [ "$#" = 0 ]; then
  # The default list contains only the fixed function names above.
  # shellcheck disable=SC2086
  set -- $fixups original
fi
for test in "$@"; do
  [ "$test" != original ] || continue
  case " $fixups " in *" $test "*) ;; *) fail "unknown case: $test" ;; esac
  "$test"
  echo "voice_update_test: fix-up $test passed"
done
case " $* " in *' original '*) ;; *) exit 0 ;; esac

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
printf '%s\n' -C "$tmp/clone" -c core.logAllRefUpdates=always fetch --quiet --no-tags \
  --no-prune --refmap= origin '+refs/green/main*:refs/voice-updater/green/main*' +refs/heads/main:refs/voice-updater/main >"$CASE/expected-net"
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
git -C "$tmp/clone" update-ref -d refs/voice-updater/green/main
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
echo 'voice_update_test: all 12 original cases, 23 fix-up cases and 17 relaunch/reopen cases passed'
