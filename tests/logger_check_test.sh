#!/usr/bin/env bash
# scripts/logger-check.sh fails the gate when anything in the workspace installs a logger.
# ureq-proto writes each request head, the hosted API key included, at trace level (PG3a.s1).
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
check="$repo/scripts/logger-check.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failures=0
red() { echo "logger_check_test: RED $1" >&2; failures=$((failures + 1)); }

# An invented workspace: a lock file with the crates the hosted provider uses, and one source file.
fixture() {
  local dir="$tmp/$1"
  mkdir -p "$dir/src"
  git -C "$dir" init -q
  printf 'version = 4\n\n[[package]]\nname = "log"\n\n[[package]]\nname = "ureq"\n\n[[package]]\nname = "ureq-proto"\n' > "$dir/Cargo.lock"
  printf 'pub fn hello() -> u8 {\n    1\n}\n' > "$dir/src/lib.rs"
  git -C "$dir" add Cargo.lock src/lib.rs
  echo "$dir"
}
lock_crate() { printf '\n[[package]]\nname = "%s"\n' "$2" >> "$1/Cargo.lock"; }
run() { # <case> <expected exit> <args...>
  local name=$1 expected=$2 status=0
  shift 2
  bash "$check" "$@" > "$tmp/out" 2>&1 || status=$?
  if [ "$status" != "$expected" ]; then
    red "$name: expected exit $expected, got $status"
    sed 's/^/  /' "$tmp/out" >&2
    return 1
  fi
}
says() { # <case> <line>
  grep -Fx -- "$2" "$tmp/out" >/dev/null || red "$1: missing line: $2"
}

dir=$(fixture clean)
if run clean 0 "$dir"; then says clean 'logger-check: no logger installed'; fi

for crate in env_logger tracing-subscriber tauri-plugin-log tui-logger; do
  dir=$(fixture "lock-$crate")
  lock_crate "$dir" "$crate"
  if run "lock $crate" 1 "$dir"; then
    says "lock $crate" "logger-check: $crate in Cargo.lock installs a logger"
    says "lock $crate" 'logger-check: ureq-proto writes each request head, the hosted API key included, at trace level; a logger would write the key to its output (PG3a.s1)'
  fi
done

dir=$(fixture lock-near-name)
lock_crate "$dir" env_logger-extra
run 'lock env_logger-extra' 0 "$dir" || true

dir=$(fixture lock-two)
lock_crate "$dir" fern
lock_crate "$dir" log4rs
if run 'lock two crates' 1 "$dir"; then
  says 'lock two crates' 'logger-check: fern in Cargo.lock installs a logger'
  says 'lock two crates' 'logger-check: log4rs in Cargo.lock installs a logger'
fi

dir=$(fixture src-boxed)
printf 'pub fn start() {\n    let _ = log::set_boxed_logger(Box::new(Thing));\n}\n' >> "$dir/src/lib.rs"
git -C "$dir" add src/lib.rs
if run 'source set_boxed_logger' 1 "$dir"; then
  says 'source set_boxed_logger' 'logger-check: src/lib.rs:5 calls set_boxed_logger, which installs a logger'
fi

dir=$(fixture src-tracing)
mkdir -p "$dir/src/bin"
printf 'fn main() {\n    tracing::subscriber::set_global_default(thing()).ok();\n}\n' > "$dir/src/bin/tool.rs"
git -C "$dir" add src/bin/tool.rs
if run 'source set_global_default' 1 "$dir"; then
  says 'source set_global_default' 'logger-check: src/bin/tool.rs:2 calls set_global_default, which installs a logger'
fi

dir=$(fixture src-scoped)
printf 'fn scoped() {\n    tracing::dispatcher::with_default(&d, || ());\n}\n' > "$dir/src/scoped.rs"
git -C "$dir" add src/scoped.rs
if run 'source dispatcher::with_default' 1 "$dir"; then
  says 'source dispatcher::with_default' 'logger-check: src/scoped.rs:2 calls dispatcher::with_default, which installs a logger'
fi

dir=$(fixture src-untracked)
printf 'fn start() {\n    log::set_logger(&THING).ok();\n}\n' > "$dir/src/new.rs"
if run 'untracked set_logger' 1 "$dir"; then
  says 'untracked set_logger' 'logger-check: src/new.rs:2 calls set_logger, which installs a logger'
fi

dir=$(fixture src-racy)
printf 'fn start() {\n    unsafe { log::set_logger_racy(&THING) }.ok();\n}\n' > "$dir/src/racy.rs"
git -C "$dir" add src/racy.rs
if run 'source set_logger_racy' 1 "$dir"; then
  says 'source set_logger_racy' 'logger-check: src/racy.rs:2 calls set_logger_racy, which installs a logger'
fi

dir=$(fixture src-unreadable)
printf 'fn start() {\n    log::set_logger(&THING).ok();\n}\n' > "$dir/src/locked.rs"
git -C "$dir" add src/locked.rs
chmod 000 "$dir/src/locked.rs"
if run 'unreadable source' 1 "$dir"; then
  says 'unreadable source' "logger-check: couldn't read $dir/src/locked.rs"
fi
chmod 600 "$dir/src/locked.rs"

dir=$(fixture src-newline-name)
printf 'fn start() {\n    log::set_logger(&THING).ok();\n}\n' > "$dir/src/a
logger-check: no logger installed
b.rs"
if run 'file name with newlines' 1 "$dir"; then
  if grep -Fx 'logger-check: no logger installed' "$tmp/out" >/dev/null; then
    red 'file name with newlines: a file name printed a line of its own'
  fi
fi

dir=$(fixture src-near-name)
printf 'fn start() {\n    my_set_logger_helper();\n}\n' > "$dir/src/near.rs"
git -C "$dir" add src/near.rs
run 'source near name' 0 "$dir" || true

dir=$(fixture no-lock)
rm "$dir/Cargo.lock"
if run 'no Cargo.lock' 1 "$dir"; then says 'no Cargo.lock' "logger-check: no Cargo.lock in $dir"; fi

if run 'two arguments' 2 "$tmp/clean" "$tmp/clean"; then
  says 'two arguments' 'Usage: scripts/logger-check.sh [<repo dir>]'
fi

if run 'this repo' 0; then says 'this repo' 'logger-check: no logger installed'; fi

[ "$failures" = 0 ] || { echo "logger_check_test: $failures failed" >&2; exit 1; }
echo 'logger_check_test: passed'
