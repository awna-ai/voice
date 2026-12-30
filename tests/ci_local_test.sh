#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
# Keep every gate run away from a real ai-personas checkout.
export AI_PERSONAS_DIR="$tmp/no-personas"
cleanup() {
  git -C "$repo" worktree remove --force "$tmp/wt" >/dev/null 2>&1 || true
  rm -rf "$tmp"
}
trap cleanup EXIT
real_cargo=$(command -v cargo || true)
git -C "$repo" worktree add --quiet --detach "$tmp/wt" HEAD
cp "$repo/scripts/ci-local.sh" "$tmp/wt/scripts/ci-local.sh"
cp "$repo/tests/voice_update_test.sh" "$tmp/wt/tests/voice_update_test.sh"
cp "$repo/tests/install_voice_updater_test.sh" "$tmp/wt/tests/install_voice_updater_test.sh"
cd "$tmp/wt"
commit() { git -c core.hooksPath=/dev/null -c commit.gpgsign=false -c user.name=t -c user.email=t@example.invalid commit --allow-empty -qm "$1"; }
# Stub every suite in the disposable checkout; scan the caller's real sources below.
for suite in tests/*_test.py tests/*_test.sh; do
  # The child stub, not this test, expands the marker variable.
  # shellcheck disable=SC2016
  case "$suite" in
    *.py) printf 'import os\nwith open(os.environ["CI_LOCAL_MARKER"], "a") as marker: marker.write("%s\\n")\n' "$suite" > "$suite" ;;
    *.sh) printf '#!/bin/bash\nprintf "%%s\\n" "%s" >> "$CI_LOCAL_MARKER"\n' "$suite" > "$suite" ;;
  esac
done
git add scripts/ci-local.sh tests
commit base
mkdir "$tmp/bin"
export CI_LOCAL_MARKER="$tmp/marker" CI_LOCAL_REAL_CARGO="$real_cargo"
for tool in shellcheck pnpm; do
  cat > "$tmp/bin/$tool" <<'STUB'
#!/bin/bash
printf '%s\n' "${0##*/}" >> "$CI_LOCAL_MARKER"
STUB
  chmod +x "$tmp/bin/$tool"
done
if [ -n "$real_cargo" ]; then
  cat > "$tmp/bin/cargo" <<'STUB'
#!/bin/bash
if [ "${1:-}" = metadata ]; then exec "$CI_LOCAL_REAL_CARGO" "$@"; fi
printf 'cargo %s\n' "$*" >> "$CI_LOCAL_MARKER"
if [ "${1:-}" = tree ]; then
  case " $* " in
    *' --features claude-subscription '*) echo 'voice-agent feature "claude-subscription"' ;;
    *' features,normal,build,dev '*) echo 'voice-agent feature "test-stubs"' ;;
  esac
fi
STUB
  chmod +x "$tmp/bin/cargo"
else
  echo 'ci_local_test: cargo missing, skipping cargo stub; checking Rust skip notes'
fi
export PATH="$tmp/bin:$PATH"
fail() { echo "ci_local_test: $*" >&2; exit 1; }
run_list() {
  : > "$CI_LOCAL_MARKER"
  status=0
  "${test_bash:-bash}" scripts/ci-local.sh "$@" > "$tmp/out" 2> "$tmp/err" || status=$?
  [ ! -s "$CI_LOCAL_MARKER" ] || fail '--list executed a step'
}
list() {
  run_list "$@"
  [ "$status" = 0 ] || { cat "$tmp/err" >&2; fail "--list exited $status"; }
  if [ -z "$real_cargo" ]; then
    grep -Fx 'ci-local: cargo not found, skipping the Rust checks (install Rust from https://rustup.rs)' "$tmp/err" >/dev/null || fail 'missing cargo skip note'
  fi
}
has() { grep -Fx -- "$1" "$tmp/out" >/dev/null || fail "missing step: $1"; }
no_tests() { if grep -F 'cargo test ' "$tmp/out"; then fail 'unexpected cargo test'; fi; }
change() {
  mkdir -p "$(dirname "$1")"
  printf '\n%s ci-local test\n' "${2:-//}" >> "$1"
  git add -- "$1"
  commit change
}
reset() { git reset -q --hard HEAD~1; }
touched() { list --tier touched --base HEAD~1 --list; }
usage='Usage: scripts/ci-local.sh [--tier full|touched] [--base <rev>] [--list]'
# Start with usage so the old script fails before any Rust work can run.
for args in '--tier bogus' '--base x' '--unknown' '--tier' '--tier touched --base'; do
  # The arguments here are fixed test literals, never paths.
  # shellcheck disable=SC2086
  run_list $args --list
  [ "$status" = 2 ] || { cat "$tmp/err" >&2; fail "usage: expected exit 2, got $status"; }
  grep -Fx "$usage" "$tmp/err" >/dev/null || fail 'missing usage'
done
echo 'ci_local_test: usage passed'

python_suites='crew_decisions crew_filters crew_facets crew_sources crew_extra_sources crew_labels crew_hardening crew_documents crew_rounds slack_mine slack_select crew_personas growth_loop_spec claude_sandbox_probe read_fence_probe third_party_notices'
shellcheck_line='shellcheck scripts/ci-local.sh bootstrap/install.sh tests/crew_install_test.sh scripts/build-mac-app.sh builder/install/install.sh tests/mac_install_test.sh scripts/fetch-radio.sh tests/fetch_radio_test.sh tests/build_mac_app_test.sh scripts/voice-update.sh tests/voice_update_test.sh scripts/install-voice-updater.sh tests/install_voice_updater_test.sh tests/ci_local_test.sh scripts/verify-main.sh scripts/release-check.sh tests/verify_main_test.sh scripts/logger-check.sh tests/logger_check_test.sh'
prefix='VOICE_REQUIRE_PARITY=1 '
if [ "$(uname -s)" = Darwin ]; then prefix+='VOICE_REQUIRE_SANDBOX=1 '; fi
cat > "$tmp/trees" <<'GOLDEN'
cargo tree --locked --target all -p voice-cli -e features,normal,build,dev -i voice-agent
cargo tree --locked --target all -p voice-cli -e features,normal,build -i voice-agent
cargo tree --locked --target all -p voice-app -e features,normal,build -i voice-agent
cargo tree --locked --target all -p voice-cli -e features,normal,build -i voice-agent
cargo tree --locked --target all -p voice-app -e features,normal,build -i voice-agent
cargo tree --locked --target all -p voice-app --features claude-subscription -e features,normal,build -i voice-agent
GOLDEN
{
  for suite in $python_suites; do echo "python3 tests/${suite}_test.py"; done
  echo 'bash tests/crew_install_test.sh'
  echo 'bash tests/mac_install_test.sh'
  echo 'bash tests/fetch_radio_test.sh'
  echo 'bash tests/build_mac_app_test.sh'
  echo 'bash tests/voice_update_test.sh'
  echo 'bash tests/install_voice_updater_test.sh'
  echo 'bash tests/ci_local_test.sh'
  echo 'bash tests/verify_main_test.sh'
  echo 'bash tests/logger_check_test.sh'
  echo "$shellcheck_line"
  echo 'bash scripts/logger-check.sh'
} > "$tmp/prefix"
cp "$tmp/prefix" "$tmp/golden"
if [ -n "$real_cargo" ]; then
  {
    echo 'cargo fmt --check'
    echo 'cargo clippy --all-targets --locked -- -D warnings'
    echo "${prefix}cargo test --locked -p voice-agent -p voice-api -p voice-cli --features claude-subscription"
    echo "${prefix}cargo test --locked"
    cat "$tmp/trees"
    echo 'cargo clippy --locked -p voice-agent -p voice-api -p voice-cli -p voice-app --all-targets --features claude-subscription -- -D warnings'
    echo 'cargo clippy --locked -p voice-cli -p voice-app -- -D warnings'
    echo 'git diff --exit-code -- builder/ui/src/types/generated'
    for target in x86_64-pc-windows-msvc x86_64-unknown-linux-gnu; do
      if rustup target list --installed 2>/dev/null | grep -qx "$target"; then
        echo "cargo check --locked -p awna-keystore --lib --target $target"
      fi
    done
  } >> "$tmp/golden"
fi
for step in 'install --frozen-lockfile' typecheck test build; do echo "pnpm -C builder/ui $step"; done >> "$tmp/golden"
list --list
cp "$tmp/out" "$tmp/full"
list --tier full --list
grep -Fx 'bash tests/build_mac_app_test.sh' "$tmp/out" >/dev/null || fail 'RED full gate: missing bash tests/build_mac_app_test.sh'
cmp "$tmp/full" "$tmp/out" || fail 'explicit full differs'
if [ "$(uname -s)" = Darwin ] && [ -n "$real_cargo" ]; then
  diff -u "$tmp/golden" "$tmp/out" || fail 'full gate order changed'
else
  head -n "$(wc -l < "$tmp/prefix")" "$tmp/out" > "$tmp/actual-prefix"
  cmp "$tmp/prefix" "$tmp/actual-prefix" || fail 'full gate prefix changed'
fi
echo 'ci_local_test: full golden list passed'

# Scan real suites, not the disposable stubs. Every host term needs review,
# even when the host guard and the skipped checks are on different lines.
mac_only_suites=$(sed -n "s/^mac_only_suites='\(.*\)'$/\1/p" "$repo/scripts/ci-local.sh")
host_terms_reviewed=(
  claude_sandbox_probe # It only asserts the sandbox-exec command string; it does not run or skip it.
  crew_hardening # Its skipIf checks the Python version, not the host.
)
host_regressions=0
host_terms=(uname Darwin darwin sys.platform platform.system sandbox_usable sandbox-exec
  /usr/bin/python3 'islink("/tmp")' "islink('/tmp')" skipTest SkipTest skipUnless skipIf)
for suite in "$repo"/tests/*_test.py "$repo"/tests/*_test.sh; do
  [ "$suite" != "$repo/tests/ci_local_test.sh" ] || continue # its own patterns would match
  if printf '%s\n' "${host_terms[@]}" | grep -Fq -f - "$suite"; then
    name=${suite##*/}; name=${name%_test.*}
    if [[ " $mac_only_suites " != *" $name "* ]] &&
       [[ " ${host_terms_reviewed[*]} " != *" $name "* ]]; then
      echo "ci_local_test: RED host-dependent suite missing from mac_only_suites or host_terms_reviewed: $name" >&2
      host_regressions=$((host_regressions + 1))
    fi
  fi
done

# Off a Mac, cargo tests and Mac-only suites refuse with 75 before any step runs.
# A Mac, or a gate without either kind of test, runs its steps.
mkdir "$tmp/os"
# The stub answers pnpm --version without marking, because building the step list asks for it
# before any step runs.
cat > "$tmp/os/pnpm" <<'STUB'
#!/bin/bash
if [ "${1:-}" = --version ]; then
  echo 11.0.0
else
  printf '%s\n' pnpm >> "$CI_LOCAL_MARKER"
fi
STUB
chmod +x "$tmp/os/pnpm"
gate_on() { # <what uname -s prints> <ci-local args...>
  printf '#!/bin/bash\necho %s\n' "$1" > "$tmp/os/uname"
  chmod +x "$tmp/os/uname"
  shift
  : > "$CI_LOCAL_MARKER"
  status=0
  PATH="$tmp/os:$PATH" bash scripts/ci-local.sh "$@" > "$tmp/out" 2> "$tmp/err" || status=$?
}
mkdir "$tmp/bin-nocargo"
cp "$tmp/bin/shellcheck" "$tmp/bin/pnpm" "$tmp/bin-nocargo/"
if PATH="$tmp/os:$tmp/bin-nocargo:/usr/bin:/bin" command -v cargo >/dev/null 2>&1; then
  echo 'ci_local_test: cargo found on the no-cargo PATH, skipping the off-Mac missing-cargo case'
else
  PATH="$tmp/os:$tmp/bin-nocargo:/usr/bin:/bin" gate_on Linux
  [ "$status" = 75 ] || fail "off-Mac full gate without cargo: expected exit 75, got $status"
  [ ! -s "$CI_LOCAL_MARKER" ] || fail 'off-Mac full gate without cargo executed a step'
  grep -Fx "ci-local: cargo is missing and this host is Linux, so the Rust checks can't run here and a Mac must run the gate; exiting 75 (this host can't run the gate) before any step" "$tmp/err" >/dev/null || fail 'off-Mac full gate without cargo missing refusal note'
  echo 'ci_local_test: off-Mac missing-cargo refusal passed'
fi
if [ -n "$real_cargo" ]; then
  gate_on Linux
  [ "$status" = 75 ] || fail "off-Mac full gate: expected exit 75, got $status"
  [ ! -s "$CI_LOCAL_MARKER" ] || fail 'off-Mac full gate executed a step'
  grep -Fx "ci-local: cargo test needs a Mac (the agent tests run Claude Code in the Mac's own sandbox) and this host is Linux; exiting 75 (this host can't run the gate) before any step" "$tmp/err" >/dev/null || fail 'off-Mac full gate missing refusal note'

  gate_on Linux --list
  [ "$status" = 0 ] || fail "off-Mac list: expected exit 0, got $status"
  grep -F 'cargo test --locked' "$tmp/out" >/dev/null || fail 'off-Mac list missing cargo test'

  gate_on Darwin
  [ "$status" = 0 ] || fail "Mac full gate: expected exit 0, got $status"
  has 'ci-local: all passed'
  [ -s "$CI_LOCAL_MARKER" ] || fail 'Mac full gate ran no steps'

  for path in builder/install/radio-release.txt scripts/slack_mine.py; do
    change "$path" '#'
    gate_on Linux --tier touched --base HEAD~1
    reset
    case "$path" in
      builder/install/*) label='bash tests/mac_install_test.sh' ;;
      scripts/*.py) label='python3 tests/crew_decisions_test.py' ;;
    esac
    note="ci-local: $label needs a Mac (it skips its checks on other hosts) and this host is Linux; exiting 75 (this host can't run the gate) before any step"
    if [ "$status" != 75 ] || [ -s "$CI_LOCAL_MARKER" ] || ! grep -Fx "$note" "$tmp/err" >/dev/null; then
      echo "ci_local_test: RED off-Mac touched $path: expected exit 75, no steps and refusal note; got $status" >&2
      host_regressions=$((host_regressions + 1))
    fi
  done

  change tests/verify_main_test.sh '#'
  gate_on Linux --tier touched --base HEAD~1
  reset
  [ "$status" = 0 ] || fail "off-Mac touched gate without crates: expected exit 0, got $status"
  has 'ci-local: all passed'
  [ -s "$CI_LOCAL_MARKER" ] || fail 'off-Mac touched gate without crates ran no steps'

  change builder/agent/src/egress.rs
  gate_on Linux --tier touched --base HEAD~1
  reset
  [ "$status" = 75 ] || fail "off-Mac touched gate with a crate: expected exit 75, got $status"
  [ ! -s "$CI_LOCAL_MARKER" ] || fail 'off-Mac touched gate with a crate executed a step'
  echo 'ci_local_test: off-Mac refusal passed'
else
  echo 'ci_local_test: cargo missing, skipping the off-Mac refusal'
fi

[ "$host_regressions" = 0 ] || fail "$host_regressions Mac-only assertions failed"
echo 'ci_local_test: Mac-only suite coverage and touched refusals passed'

# Another repo consumes the crew scripts; exercise it only with disposable stubs.
mkdir -p "$tmp/beside" "$tmp/beside/ai-personas/scripts" "$tmp/named/scripts"
git clone -q "$tmp/wt" "$tmp/beside/voice"
git -C "$tmp/beside/voice" worktree add --quiet --detach "$tmp/linked" HEAD
cat > "$tmp/beside/ai-personas/scripts/ci.sh" <<'STUB'
#!/bin/bash
printf 'personas beside %s\n' "$VOICE_DIR" >> "$CI_LOCAL_MARKER"
exit "${CI_PERSONAS_EXIT:-0}"
STUB
sed 's/personas beside/personas named/' "$tmp/beside/ai-personas/scripts/ci.sh" > "$tmp/named/scripts/ci.sh"
personas_label='ai-personas: bash scripts/ci.sh'
beside_voice=$(cd "$tmp/beside/voice" && pwd -P)
cd "$beside_voice"
unset AI_PERSONAS_DIR
gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 1: expected exit 0, got $status"
[ "$(grep -Fxc "personas beside $beside_voice" "$CI_LOCAL_MARKER")" = 1 ] || fail 'ai-personas case 1: sibling did not run exactly once with this checkout'
grep -Fx "$personas_label" "$tmp/out" >/dev/null || fail 'ai-personas case 1: missing label'
if grep -F 'ci-local: no ai-personas checkout' "$tmp/err"; then fail 'ai-personas case 1: unexpected skip note'; fi
grep -Fx 'ci-local: ai-personas at an unknown commit' "$tmp/out" >/dev/null || fail 'ai-personas case 1: missing unknown commit line'
if grep -F 'fatal:' "$tmp/err"; then fail 'ai-personas case 1: git error leaked'; fi

linked_voice=$(cd "$tmp/linked" && pwd -P)
cd "$linked_voice"
gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 2: expected exit 0, got $status"
[ "$(grep -Fxc "personas beside $linked_voice" "$CI_LOCAL_MARKER")" = 1 ] || fail 'ai-personas case 2: sibling did not run exactly once with the linked checkout'
grep -Fx "$personas_label" "$tmp/out" >/dev/null || fail 'ai-personas case 2: missing label'
if grep -F 'ci-local: no ai-personas checkout' "$tmp/err"; then fail 'ai-personas case 2: unexpected skip note'; fi

cd "$beside_voice"
CI_PERSONAS_EXIT=3 gate_on Darwin
[ "$status" = 3 ] || fail "ai-personas case 3: expected exit 3, got $status"
if grep -Fx 'ci-local: all passed' "$tmp/out"; then fail 'ai-personas case 3: failure reported as passed'; fi

git -C "$tmp/named" init -q
(
  cd "$tmp/named"
  git add scripts/ci.sh
  commit personas
)
personas_sha=$(git -C "$tmp/named" rev-parse --short HEAD)
AI_PERSONAS_DIR="$tmp/named" gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 4: expected exit 0, got $status"
[ "$(grep -Fxc "personas named $beside_voice" "$CI_LOCAL_MARKER")" = 1 ] || fail 'ai-personas case 4: named checkout did not run exactly once'
if grep -F 'personas beside ' "$CI_LOCAL_MARKER"; then fail 'ai-personas case 4: sibling ran despite override'; fi
grep -Fx "ci-local: ai-personas at $personas_sha" "$tmp/out" >/dev/null || fail 'ai-personas case 4: missing clean commit line'
printf 'untracked\n' > "$tmp/named/untracked.txt"
AI_PERSONAS_DIR="$tmp/named" gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 4 dirty: expected exit 0, got $status"
[ "$(grep -Fxc "personas named $beside_voice" "$CI_LOCAL_MARKER")" = 1 ] || fail 'ai-personas case 4 dirty: named checkout did not run exactly once'
grep -Fx "ci-local: ai-personas at $personas_sha, with uncommitted changes" "$tmp/out" >/dev/null || fail 'ai-personas case 4 dirty: missing uncommitted changes line'
printf 'broken\n' > "$tmp/named/.git/index"
AI_PERSONAS_DIR="$tmp/named" gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 4 broken index: expected exit 0, got $status"
[ "$(grep -Fxc "personas named $beside_voice" "$CI_LOCAL_MARKER")" = 1 ] || fail 'ai-personas case 4 broken index: named checkout did not run exactly once'
grep -Fx "ci-local: ai-personas at $personas_sha, changes unknown" "$tmp/out" >/dev/null || fail 'ai-personas case 4 broken index: missing changes unknown line'

AI_PERSONAS_DIR="$tmp/no-personas" gate_on Darwin
[ "$status" = 0 ] || fail "ai-personas case 5: expected exit 0, got $status"
grep -Fx 'ci-local: all passed' "$tmp/out" >/dev/null || fail 'ai-personas case 5: gate did not finish'
if grep -F 'personas ' "$CI_LOCAL_MARKER"; then fail 'ai-personas case 5: missing checkout ran'; fi
personas_skip="ci-local: no ai-personas checkout of yours at $tmp/no-personas, skipping its tests (set AI_PERSONAS_DIR to run them)"
[ "$(grep -Fxc "$personas_skip" "$tmp/err")" = 1 ] || fail 'ai-personas case 5: exact skip note not printed once'

gate_on Darwin --list
[ "$status" = 0 ] || fail "ai-personas case 6: expected exit 0, got $status"
grep -Fx "$personas_label" "$tmp/out" >/dev/null || fail 'ai-personas case 6: missing label'
[ ! -s "$CI_LOCAL_MARKER" ] || fail 'ai-personas case 6: list ran a step'

if [ -n "$real_cargo" ]; then
  last_cargo=$(grep -n 'cargo ' "$tmp/out" | tail -n 1 | cut -d: -f1)
  personas_line=$(grep -nFx "$personas_label" "$tmp/out" | cut -d: -f1)
  first_pnpm=$(grep -n '^pnpm ' "$tmp/out" | head -n 1 | cut -d: -f1)
  [ "$last_cargo" -lt "$personas_line" ] && [ "$personas_line" -lt "$first_pnpm" ] || fail 'ai-personas case 8: label must follow cargo and precede pnpm'
fi

# Case 9 covers only the script's owner; a folder another account owns needs root.
if [ "$(id -u)" = 0 ]; then
  echo 'ci_local_test: ai-personas case 9 skipped as root'
else
  mkdir -p "$tmp/not-owned/scripts"
  ln -s /bin/ls "$tmp/not-owned/scripts/ci.sh"
  AI_PERSONAS_DIR="$tmp/not-owned" gate_on Darwin
  [ "$status" = 0 ] || fail "ai-personas case 9: expected exit 0, got $status"
  if grep -Fx "$personas_label" "$tmp/out"; then fail 'ai-personas case 9: script owned by someone else ran'; fi
  if grep -F 'personas ' "$CI_LOCAL_MARKER"; then fail 'ai-personas case 9: checkout ran'; fi
  personas_unowned_skip="ci-local: no ai-personas checkout of yours at $tmp/not-owned, skipping its tests (set AI_PERSONAS_DIR to run them)"
  [ "$(grep -Fxc "$personas_unowned_skip" "$tmp/err")" = 1 ] || fail 'ai-personas case 9: exact skip note not printed once'
fi

for path in scripts/crew_decisions.py scripts/slack_mine.py tests/crew_decisions_test.py; do
  change "$path" '#'
  gate_on Darwin --tier touched --base HEAD~1 --list
  [ "$status" = 0 ] || fail "ai-personas case 7 ($path): expected exit 0, got $status"
  [ ! -s "$CI_LOCAL_MARKER" ] || fail "ai-personas case 7 ($path): list ran a step"
  case "$path" in
    scripts/crew_*.py)
      grep -Fx "$personas_label" "$tmp/out" >/dev/null || fail "ai-personas case 7 ($path): missing label" ;;
    *)
      if grep -Fx "$personas_label" "$tmp/out"; then fail "ai-personas case 7 ($path): unexpected label"; fi ;;
  esac
  if grep -F 'ci-local: no ai-personas checkout' "$tmp/err"; then fail "ai-personas case 7 ($path): unexpected skip note"; fi
  AI_PERSONAS_DIR="$tmp/no-personas" gate_on Darwin --tier touched --base HEAD~1 --list
  [ "$status" = 0 ] || fail "ai-personas case 7 missing ($path): expected exit 0, got $status"
  [ ! -s "$CI_LOCAL_MARKER" ] || fail "ai-personas case 7 missing ($path): list ran a step"
  if grep -Fx "$personas_label" "$tmp/out"; then fail "ai-personas case 7 missing ($path): unexpected label"; fi
  case "$path" in
    scripts/crew_*.py)
      [ "$(grep -Fxc "$personas_skip" "$tmp/err")" = 1 ] || fail "ai-personas case 7 missing ($path): exact skip note not printed once" ;;
    *)
      if grep -F 'ci-local: no ai-personas checkout' "$tmp/err"; then fail "ai-personas case 7 missing ($path): unexpected skip note"; fi ;;
  esac
  reset
done
echo 'ci_local_test: ai-personas run, failure and skip passed'
cd "$tmp/wt"
export AI_PERSONAS_DIR="$tmp/no-personas"

# Report every new regression before failing, so each missing mapping has a red.
regressions=0
expect_step() {
  if ! grep -Fx -- "$1" "$tmp/out" >/dev/null; then
    echo "ci_local_test: RED $case_name: missing $1" >&2
    regressions=$((regressions + 1))
  fi
}
reject_step() {
  if grep -Fx -- "$1" "$tmp/out" >/dev/null; then
    echo "ci_local_test: RED $case_name: unexpected $1" >&2
    regressions=$((regressions + 1))
  fi
}
expect_crate() {
  if [ -n "$real_cargo" ] && ! grep -E "cargo test .* -p $1( |$)" "$tmp/out" >/dev/null; then
    echo "ci_local_test: RED $case_name: missing crate $1" >&2
    regressions=$((regressions + 1))
  fi
}
for path in builder/agent/src/sandbox.rs builder/agent/sandbox/claude-code.sb bootstrap/install.sh builder/install/radio-release.txt builder/api/src/roles.rs; do
  case_name=$path
  change "$path"
  touched
  case "$path" in
    builder/agent/*)
      expect_step 'python3 tests/claude_sandbox_probe_test.py'
      expect_step 'python3 tests/read_fence_probe_test.py'
      expect_crate voice-agent ;;
    builder/api/src/roles.rs) expect_step 'pnpm -C builder/ui test'; expect_crate voice-api ;;
    bootstrap/*) expect_step 'bash tests/crew_install_test.sh'; expect_crate voice-core ;;
    builder/install/*) expect_step 'bash tests/mac_install_test.sh'; expect_step 'bash tests/fetch_radio_test.sh'; expect_step 'bash tests/build_mac_app_test.sh'; expect_step 'bash tests/voice_update_test.sh' ;;
  esac
  reset
done
for path in scripts/verify-main.sh scripts/release-check.sh tests/verify_main_test.sh scripts/slack_select.py scripts/fetch-radio.sh scripts/build-mac-app.sh tests/build_mac_app_test.sh scripts/voice-update.sh tests/voice_update_test.sh scripts/install-voice-updater.sh tests/install_voice_updater_test.sh tests/slack_mine_test.py docs/spec/growth-loop.md builder/grow/tests/golden/case.json docs/examples/codex-command scripts/logger-check.sh tests/logger_check_test.sh scripts/third_party_notices.py; do
  case_name=$path
  change "$path"
  touched
  if cmp -s "$tmp/full" "$tmp/out"; then
    echo "ci_local_test: RED $case_name: unexpected full gate" >&2
    regressions=$((regressions + 1))
  fi
  case "$path" in
    scripts/verify-main.sh|scripts/release-check.sh)
      expect_step 'bash tests/verify_main_test.sh'
      expect_step 'bash tests/crew_install_test.sh'
      no_tests ;;
    tests/verify_main_test.sh)
      expect_step 'bash tests/verify_main_test.sh'
      no_tests ;;
    scripts/voice-update.sh|scripts/install-voice-updater.sh)
      expect_step 'bash tests/voice_update_test.sh'
      expect_step 'bash tests/install_voice_updater_test.sh'
      expect_step 'bash tests/crew_install_test.sh'
      no_tests ;;
    tests/voice_update_test.sh)
      expect_step 'bash tests/voice_update_test.sh'
      no_tests ;;
    tests/install_voice_updater_test.sh)
      expect_step 'bash tests/install_voice_updater_test.sh'
      reject_step 'bash tests/voice_update_test.sh'
      no_tests ;;
    scripts/slack_select.py)
      expect_step 'bash tests/crew_install_test.sh'
      for suite in $python_suites; do expect_step "python3 tests/${suite}_test.py"; done ;;
    scripts/fetch-radio.sh)
      expect_step 'bash tests/fetch_radio_test.sh'
      expect_step 'bash tests/crew_install_test.sh'
      expect_step 'bash tests/build_mac_app_test.sh'
      reject_step 'bash tests/voice_update_test.sh' ;;
    scripts/build-mac-app.sh)
      expect_step 'bash tests/build_mac_app_test.sh'; expect_step 'bash tests/voice_update_test.sh' ;;
    tests/build_mac_app_test.sh)
      expect_step 'bash tests/build_mac_app_test.sh'
      reject_step 'bash tests/voice_update_test.sh' ;;
    tests/slack_mine_test.py)
      expect_step 'python3 tests/slack_mine_test.py'
      if grep -Fx 'bash tests/crew_install_test.sh' "$tmp/out" >/dev/null; then
        echo "ci_local_test: RED $case_name: unexpected crew installer test" >&2
        regressions=$((regressions + 1))
      fi ;;
    docs/spec/*|builder/grow/tests/golden/*) expect_step 'python3 tests/growth_loop_spec_test.py' ;;
    docs/examples/*) expect_crate voice-agent ;;
    scripts/logger-check.sh)
      expect_step 'bash tests/logger_check_test.sh'
      expect_step 'bash tests/crew_install_test.sh'
      no_tests ;;
    tests/logger_check_test.sh)
      expect_step 'bash tests/logger_check_test.sh'
      no_tests ;;
    scripts/third_party_notices.py)
      expect_step 'bash tests/build_mac_app_test.sh'
      expect_step 'bash tests/crew_install_test.sh'
      for suite in $python_suites; do expect_step "python3 tests/${suite}_test.py"; done ;;
  esac
  reset
done
case_name='clean tree'
list --tier touched --base HEAD --list
expect_step 'bash tests/ci_local_test.sh'
expect_step 'bash scripts/logger-check.sh'
short_base=$(git rev-parse --short HEAD)
if ! grep -Fx "ci-local: no changed paths since $short_base, running only the repo-wide scans" "$tmp/err" >/dev/null; then
  echo 'ci_local_test: RED clean tree: missing no-changed-paths note' >&2
  regressions=$((regressions + 1))
fi
[ "$regressions" = 0 ] || fail "$regressions fixup assertions failed"
echo 'ci_local_test: fixup mappings, always self-test and empty change set passed'

panel_test() {
  change builder/panel-runner/src/lib.rs
  touched
  if [ -n "$real_cargo" ]; then
    has "${prefix}cargo test --locked -p voice-api -p voice-app -p voice-cli -p voice-panel-runner"
    if grep -F -- '-p voice-core' "$tmp/out"; then fail 'picked unrelated voice-core'; fi
  fi
  reset
}
panel_test
change builder/app/build.rs
touched
if [ -n "$real_cargo" ]; then
  has "${prefix}cargo test --locked -p voice-app"
  has 'cargo clippy --locked -p voice-app -- -D warnings'
fi
reset
change builder/save/src/keychain.rs
touched
if [ -n "$real_cargo" ]; then
  for target in x86_64-pc-windows-msvc x86_64-unknown-linux-gnu; do
    line="cargo check --locked -p awna-keystore --lib --target $target"
    if ! grep -Fx "$line" "$tmp/out" >/dev/null; then
      grep -Fx "ci-local: the $target target is missing, skipping its check (rustup target add $target)" "$tmp/err" >/dev/null || fail 'missing target check or skip'
    fi
  done
fi
reset
change .ai/ci-local-test.md
touched
{
  echo "$shellcheck_line"
  echo 'bash scripts/logger-check.sh'
  echo 'bash tests/ci_local_test.sh'
  if [ -n "$real_cargo" ]; then
    echo 'cargo fmt --check'
    cat "$tmp/trees"
    echo 'git diff --exit-code -- builder/ui/src/types/generated'
  fi
} > "$tmp/always"
cmp "$tmp/always" "$tmp/out" || fail 'always scans differ'
reset
change builder/ui/src/App.vue
touched
for step in 'install --frozen-lockfile' typecheck test build; do has "pnpm -C builder/ui $step"; done
no_tests
reset
for path in newpart/x.txt Cargo.toml crew/_template/member.json scripts/ci-local.sh; do
  change "$path"
  touched
  cmp "$tmp/full" "$tmp/out" || fail "gap did not run full: $path"
  grep -F "$path" "$tmp/err" >/dev/null || fail 'fallback did not name path'
  if [ "$path" = scripts/ci-local.sh ]; then
    grep -F 'is the gate itself' "$tmp/err" >/dev/null || fail 'gate fallback reason'
  fi
  reset
done
# This file name deliberately contains literal shell syntax.
# shellcheck disable=SC2016
change 'builder/core/src/a b;$(touch PWNED).rs'
touched
if ! cmp -s "$tmp/full" "$tmp/out" && [ -n "$real_cargo" ]; then
  grep -E 'cargo test .* -p voice-core( |$)' "$tmp/out" >/dev/null || fail 'strange path lost core'
fi
[ -z "$(find . -name PWNED -print)" ] || fail 'path executed as shell code'
reset
for path in tests/slack_select_test.py scripts/crew_decisions.py; do
  change "$path"
  touched
  for suite in $python_suites; do has "python3 tests/${suite}_test.py"; done
  if [ "$path" = scripts/crew_decisions.py ]; then
    has 'bash tests/crew_install_test.sh'
    if [ -n "$real_cargo" ]; then
      grep -E 'cargo test .* -p voice-core( |$)' "$tmp/out" >/dev/null || fail 'crew parity lost core'
    fi
  else
    no_tests
  fi
  reset
done
printf '\n// uncommitted\n' >> builder/app/build.rs
list --tier touched --base HEAD --list
if [ -n "$real_cargo" ]; then has "${prefix}cargo test --locked -p voice-app"; fi
git restore builder/app/build.rs
printf '// untracked\n' > builder/app/src/new.rs
list --tier touched --base HEAD --list
if [ -n "$real_cargo" ]; then has "${prefix}cargo test --locked -p voice-app"; fi
rm builder/app/src/new.rs
if /bin/bash -c '[ "${BASH_VERSINFO[0]}" = 3 ]'; then
  test_bash=/bin/bash
  panel_test
  unset test_bash
  echo 'ci_local_test: Bash 3.2 passed'
fi
# A child started outside awna-run's lock can take another run's pipe on a Mac.
python3 -I - "$repo" <<'PY' || fail 'a crate can start a child outside the start lock (see above)'
import os
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
guard = '#![cfg_attr(not(test), deny(clippy::disallowed_methods))]'

def manifest_settings(text):
    table = ''
    inherits = False
    paths = []
    for line in text.splitlines():
        line = line.strip()
        header = re.fullmatch(r'(\[\[.*?\]\]|\[.*?\])\s*(?:#.*)?', line)
        if header:
            table = header[1]
        elif table == '[lints]' and re.fullmatch(r'workspace\s*=\s*true\s*(?:#.*)?', line):
            inherits = True
        elif table in ('[[bin]]', '[lib]'):
            path = re.fullmatch(r'''path\s*=\s*(["'])(.*?)\1\s*(?:#.*)?''', line)
            if path:
                paths.append(path[2])
    return inherits, paths

manifests = []
for folder, dirs, files in os.walk(root / 'builder'):
    dirs[:] = sorted(d for d in dirs if d not in ('target', 'node_modules'))
    if 'Cargo.toml' in files:
        manifests.append(pathlib.Path(folder) / 'Cargo.toml')
errors = {}
for manifest in sorted(manifests):
    inherits, paths = manifest_settings(manifest.read_text())
    if not inherits:
        errors[manifest] = 'must inherit workspace lints with [lints] and workspace = true'
    crate = manifest.parent
    roots = {p for p in (crate / 'src/lib.rs', crate / 'src/main.rs') if p.is_file()}
    roots.update((crate / 'src/bin').glob('*.rs'))
    roots.update((crate / 'src/bin').glob('*/main.rs'))
    roots.update(crate / path for path in paths)
    for source in sorted(roots):
        try:
            lines = source.read_text().splitlines()
        except OSError as error:
            errors[source] = f'cannot read crate root: {error.strerror}'
            continue
        if guard not in lines or any('allow(clippy::disallowed_methods)' in line for line in lines):
            errors[source] = 'must deny bare child starts and never allow clippy::disallowed_methods'
if len(manifests) < 11:
    errors[root / 'builder'] = f'checked only {len(manifests)} manifests; expected at least eleven'
for path, error in sorted(errors.items()):
    print(f'ci_local_test: {path.relative_to(root)}: {error}', file=sys.stderr)
if errors:
    sys.exit(1)
print('ci_local_test: every crate refuses a bare start')
PY

# Scan the caller's sources: the disposable checkout contains inert test stubs.
python3 -I - "$repo" <<'PY' > "$tmp/reads" || fail 'drift guard: unresolved reads (see above)'
import pathlib
import re
import subprocess
import sys
root = pathlib.Path(sys.argv[1]).resolve()
tracked = subprocess.check_output(['git', '-C', str(root), 'ls-files', '-z']).decode().split('\0')
reads = set()
unresolved = set()
ALLOWED_UNRESOLVED = {
    # Scratch folders in core's install tests, not repo files.
    ('rust', 'voice-core', 'crew/ari'),
    ('rust', 'voice-core', 'crew/mo-lee'),
    ('rust', 'voice-core', 'crew/panels'),
    # PROFILE.parent.parent resolves this to the sandbox helper, covered by its own case.
    ('python', 'claude_sandbox_probe_test', 'src/sandbox.rs'),
}

def add(base, target, kind, reader):
    path = (base / target.split('{', 1)[0]).resolve()
    if path == root:
        return
    if root not in path.parents:
        unresolved.add((kind, reader, target))
        return
    own = {'rust': crate_dirs.get(reader), 'screens': ui}.get(kind)
    if own and (path == own or own in path.parents):
        return
    if not path.exists():
        unresolved.add((kind, reader, target))
        return
    if path.is_dir():
        prefix = str(path.relative_to(root)) + '/'
        # Python folder reads import or run .py files; without tracked Python, they read data.
        files = [p for p in tracked if p.startswith(prefix) and (root / p).is_file()
                 and not (root / p).is_symlink()]
        if kind == 'python':
            python_files = [p for p in files if p.endswith('.py')]
            if python_files:
                files = python_files
        if not files:
            unresolved.add((kind, reader, target))
        for file in files:
            reads.add((file, kind, reader))
        return
    reads.add((str(path.relative_to(root)), kind, reader))

ui = root / 'builder/ui'
crate_dirs = {}
for manifest in sorted((root / 'builder').glob('*/Cargo.toml')):
    match = re.search(r'\[package\]\s*name\s*=\s*"([^"]+)"', manifest.read_text())
    if match:
        crate_dirs[match[1]] = manifest.parent
for reader, crate in sorted(crate_dirs.items()):
    sources = list(crate.glob('build.rs'))
    for folder in ('src', 'tests'):
        sources += sorted((crate / folder).rglob('*.rs'))
    for source in sources:
        text = source.read_text()
        targets = [(source.parent, p) for p in re.findall(
            r'include_(?:str|bytes)!\(\s*"(\.\./[^"]+)"', text)]
        for include, module in re.findall(
                r'include!\(\s*"([^"]+)"|#\[path\s*=\s*"([^"]+)"', text):
            targets.append((source.parent, include or module))
        targets += [(crate, p) for p in re.findall(
            r'env!\("CARGO_MANIFEST_DIR"\)[\s\S]{0,100}?\.join\(\s*(?:format!\(\s*)?"(\.\./[^"]+)"', text)]
        targets += [(crate, p) for p in re.findall(
            r'\.join\(\s*format!\(\s*"(\.\./[^"]+)"', text)]
        if 'repo()' in text or re.search(r'\.join\(\s*"../.."\s*\)', text):
            targets += [(root, p) for p in re.findall(
                r'"((?:scripts|bootstrap|crew|docs|tests|builder)/[^"\n]*|\.gitignore)"', text)]
        for base, target in targets:
            add(base, target, 'rust', reader)
for source in sorted((root / 'tests').glob('*.py')):
    reader = source.stem if source.name.endswith('_test.py') else '*'
    for target in re.findall(
            r'''(?:\bREPO\s*/|\bROOT\s*/|parents\[1\]\s*/|parent\.parent\s*/)\s*['"]([^'"]+)['"]''',
            source.read_text()):
        add(root, target, 'python', reader)
for source in sorted((root / 'tests').glob('*_test.sh')):
    for target in re.findall(r'"\$(?:here|repo)/([^"$]+)', source.read_text()):
        add(root, target, 'shell', source.stem)
screens = ui / 'src'
quoted = r'''(?:'[^'\n]*'|"[^"\n]*"|`[^`\n]*`)'''
for source in sorted([*ui.glob('*.ts'), *screens.rglob('*.ts'), *screens.rglob('*.vue')]):
    reader = str(source.relative_to(ui))
    text = source.read_text()
    # `source` is the screens' src folder, exported by src/test-support.ts.
    for parts in re.findall(r'\b(?:join|resolve)\(\s*source\s*((?:,\s*' + quoted + r'\s*)+)', text):
        target = '/'.join(p[1:-1] for p in re.findall(quoted, parts)).split('${', 1)[0]
        if not (screens / target).exists():
            unresolved.add(('screens', reader, target))
        else:
            add(screens, target, 'screens', reader)
    # An apostrophe in a comment must not pair with a path's quote, so match the path alone.
    for literal in re.findall(r'''['"`](\.\./[^'"`\n]*)['"`]''', text):
        target = literal.split('${', 1)[0]
        if not re.search(r'\w', target):
            continue
        add(source.parent, target, 'screens', reader)
        # The same words may be joined to src, or read from builder/ui, where the tests run.
        for base in (screens, ui):
            if (base / target).is_file():
                add(base, target, 'screens', reader)
for path, kind, reader in sorted(reads):
    print(path + '\t' + kind + '\t' + reader)
for kind, reader, target in sorted(unresolved):
    print(f'ci_local_test: unresolved {kind} {reader} {target}', file=sys.stderr)
stale = ALLOWED_UNRESOLVED - unresolved
for kind, reader, target in sorted(stale):
    print(f'ci_local_test: stale allowed unresolved {kind} {reader} {target}', file=sys.stderr)
if unresolved - ALLOWED_UNRESOLVED or stale:
    sys.exit(1)
print(f'ci_local_test: unresolved reads: {len(unresolved)}, all allowed', file=sys.stderr)
PY
rust_count=0 python_count=0 shell_count=0 screens_count=0 full_count=0
last_path=
while IFS=$'\t' read -r path kind reader; do
  # One listing per target, even when several readers consume it.
  if [ "$path" != "$last_path" ]; then
    change "$path"
    touched
    reset
    last_path=$path
  fi
  result=picked
  if cmp -s "$tmp/full" "$tmp/out"; then
    result=full
    full_count=$((full_count + 1))
  else
    case "$kind" in
      rust)
        if [ -n "$real_cargo" ]; then
          grep -E "cargo test .* -p $reader( |$)" "$tmp/out" >/dev/null || fail "cross-crate read lost $reader: $path"
        else
          result=cargo-missing
        fi ;;
      python)
        if [ "$reader" = '*' ]; then
          grep -E '^python3 tests/.*_test.py$' "$tmp/out" >/dev/null || fail "Python helper lost all suites: $path"
        else
          has "python3 tests/$reader.py"
        fi ;;
      shell) has "bash tests/$reader.sh" ;;
      screens)
        grep -Fx 'pnpm -C builder/ui test' "$tmp/out" >/dev/null || fail "cross-crate read lost the screens: $path ($reader)" ;;
    esac
  fi
  case "$kind" in
    rust) rust_count=$((rust_count + 1)) ;;
    python) python_count=$((python_count + 1)) ;;
    shell) shell_count=$((shell_count + 1)) ;;
    screens) screens_count=$((screens_count + 1)) ;;
  esac
  echo "ci_local_test: read $kind $reader <- $path: $result"
done < "$tmp/reads"
[ "$screens_count" -gt 0 ] || fail 'drift guard: found no read by the screens (their reads moved, or the finder broke)'
echo "ci_local_test: cross-crate reads checked: rust=$rust_count python=$python_count shell=$shell_count screens=$screens_count full=$full_count"
echo 'ci_local_test: all passed'
