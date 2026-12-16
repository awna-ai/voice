#!/usr/bin/env bash
# bash scripts/logger-check.sh [<repo dir>]
# Fails when anything in the workspace installs a logger. ureq-proto writes each request head at
# trace level, and the hosted API provider's head carries its key, so no logger may read those lines.
set -euo pipefail

if [ "$#" -gt 1 ]; then
  echo 'Usage: scripts/logger-check.sh [<repo dir>]' >&2
  exit 2
fi
dir=${1:-$(cd "$(dirname "$0")/.." && pwd)}

# Crates that install a log logger or a tracing subscriber, or bridge log records into one.
crates='env_logger pretty_env_logger simple_logger simplelog fern flexi_logger log4rs stderrlog
syslog oslog android_logger systemd-journal-logger femme fast_log spdlog-rs logforth structured-logger
sentry-log tauri-plugin-log tracing-subscriber tracing-log tracing-oslog tracing-journald tracing-tree
tracing-forest tracing-bunyan-formatter console-subscriber opentelemetry-appender-log'
# Calls that install one, matched as whole words.
calls='set_logger set_boxed_logger set_global_default subscriber::set_default subscriber::with_default
dispatcher::set_default dispatcher::with_default'

if [ ! -f "$dir/Cargo.lock" ]; then
  echo "logger-check: no Cargo.lock in $dir"
  exit 1
fi
hits=0
for crate in $crates; do
  if grep -Fxq "name = \"$crate\"" "$dir/Cargo.lock"; then
    echo "logger-check: $crate in Cargo.lock installs a logger"
    hits=$((hits + 1))
  fi
done
sources=$(mktemp)
trap 'rm -f "$sources"' EXIT
git -C "$dir" ls-files -z --cached --others --exclude-standard -- '*.rs' > "$sources"
while IFS= read -r -d '' path; do
  [ -f "$dir/$path" ] || continue
  for call in $calls; do
    # Print only the line number: a source line is never echoed.
    while IFS=: read -r line _; do
      echo "logger-check: $path:$line calls $call, which installs a logger"
      hits=$((hits + 1))
    done < <(grep -nE "(^|[^A-Za-z0-9_])${call}([^A-Za-z0-9_]|$)" "$dir/$path" || true)
  done
done < "$sources"

if [ "$hits" -gt 0 ]; then
  echo 'logger-check: ureq-proto writes each request head, the hosted API key included, at trace level; a logger would write the key to its output (PG3a.s1)'
  exit 1
fi
echo 'logger-check: no logger installed'
