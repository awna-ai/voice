# PG3a.s1 — Keep the hosted key out of trace logs (a gate check)

Card: PG3a.s1 (a security-review follow-up from PG3a). Lane V, runner V9.

## Why

`ureq-proto` 0.6.5 (`util.rs:75`) hex-dumps each request head at `log::trace!` level, and for the hosted API
provider that head carries the `Authorization: Bearer` header. Nothing in the workspace installs a logger today, so
nothing reads those lines. A logger added later would start writing the key to its output.

## Decision (taken at pickup)

Option 2 of the card: **a gate check that fails when anything in the workspace installs a logger**, run by
`scripts/ci-local.sh` in both tiers. Option 1 (`log`'s `release_max_level_*` feature) was not taken: it needs a
new direct dependency (dependency intake), and it only covers release builds, while debug builds and tests would
still emit the trace lines to any logger.

## What to build

1. `scripts/logger-check.sh` (new, `#!/usr/bin/env bash`, `set -euo pipefail`, shellcheck-clean).
   - Usage: `bash scripts/logger-check.sh [<repo dir>]`; the default dir is the repo holding the script
     (`$(dirname "$0")/..`). Any other argument count prints `Usage: scripts/logger-check.sh [<repo dir>]` to
     stderr and exits 2.
   - **Check 1, the lock file.** `<dir>/Cargo.lock` must exist (else print
     `logger-check: no Cargo.lock in <dir>` and exit 1). Every line that is exactly `name = "<crate>"` for a crate in
     this list is a hit: `env_logger pretty_env_logger simple_logger simplelog fern flexi_logger log4rs stderrlog
     syslog oslog android_logger systemd-journal-logger femme fast_log spdlog-rs logforth structured-logger
     sentry-log tauri-plugin-log tracing-subscriber tracing-log tracing-oslog tracing-journald tracing-tree
     tracing-forest tracing-bunyan-formatter console-subscriber opentelemetry-appender-log`. Exact match only
     (`name = "env_logger-extra"` is not a hit).
   - **Check 2, the sources.** Every `.rs` file git lists in `<dir>` (`git -C <dir> ls-files -z --cached --others
     --exclude-standard -- '*.rs'`) is searched for these calls: `set_logger`, `set_boxed_logger`,
     `set_global_default`, and `subscriber::set_default`, `subscriber::with_default`, `dispatcher::set_default`,
     `dispatcher::with_default`, each as a whole word (`grep -nwE` / `grep -nE` with `\b`). A hit prints the
     `path:line` and the call name, never the line's text.
   - Output on any hit: one line per hit, `logger-check: <crate> in Cargo.lock installs a logger` or
     `logger-check: <path>:<line> calls <name>, which installs a logger`, then one closing line:
     `logger-check: ureq-proto writes each request head, the hosted API key included, at trace level; a logger
     would write the key to its output (PG3a.s1)`. Exit 1. Report every hit before exiting.
   - On no hit print `logger-check: no logger installed` and exit 0.
2. `tests/logger_check_test.sh` (new). Builds invented fixture repos under `mktemp -d` (`git init -q`, a
   `Cargo.lock` with `name = "log"`, `name = "ureq"`, `name = "ureq-proto"`, and a `src/lib.rs`), runs the script
   with the fixture dir, and asserts exit codes and messages. Cases, each its own assertion with a `RED <case>` line
   on failure and a non-zero exit at the end:
   - clean fixture → 0 and `logger-check: no logger installed`;
   - each of `env_logger`, `tracing-subscriber`, `tauri-plugin-log` added to the lock → 1, names the crate;
   - `name = "env_logger-extra"` → 0;
   - a tracked `src/lib.rs` calling `log::set_boxed_logger(` → 1, names `src/lib.rs:<line>` and `set_boxed_logger`;
   - a tracked file calling `tracing::subscriber::set_global_default(` → 1;
   - an untracked (not added) `.rs` file calling `log::set_logger(` → 1;
   - a lock with two denied crates → both named in the output;
   - no `Cargo.lock` → 1;
   - two arguments → 2;
   - the real repo (`bash scripts/logger-check.sh` with no argument) → 0.
   No host terms (`uname`, `Darwin`, `skip…`) in the test: it runs on every host.
3. `scripts/ci-local.sh`:
   - add `logger_check` to the end of `shell_suites`;
   - add `scripts/logger-check.sh tests/logger_check_test.sh` to the end of `shellcheck_line`;
   - add the step `add 'bash scripts/logger-check.sh'` right after `add "$shellcheck_line"` in **both** tiers (it is
     a repo-wide scan, so it always runs, like the shellcheck line);
   - in `map_path`, before the `scripts/*.py` case: `scripts/logger-check.sh) shell_picked+='logger_check crew_install ' ;;`
     (the crew installer test copies `scripts/`) and `tests/logger_check_test.sh) shell_picked+='logger_check ' ;;`.
4. `tests/ci_local_test.sh`:
   - the same `shellcheck_line` value as `ci-local.sh`;
   - in the golden prefix: `echo 'bash tests/logger_check_test.sh'` after `verify_main`'s line, and
     `echo 'bash scripts/logger-check.sh'` after the shellcheck line;
   - in the `clean tree` case: `expect_step 'bash scripts/logger-check.sh'`;
   - add `scripts/logger-check.sh tests/logger_check_test.sh` to the second mapping loop's path list, with cases:
     `scripts/logger-check.sh` expects `bash tests/logger_check_test.sh` and `bash tests/crew_install_test.sh`, then
     `no_tests`; `tests/logger_check_test.sh` expects `bash tests/logger_check_test.sh`, then `no_tests`.

## Test first

Write `tests/logger_check_test.sh` and the `ci_local_test.sh` changes first, run them red (the script missing, the
golden list without the new steps), then build. Green is: `bash tests/logger_check_test.sh`,
`bash tests/ci_local_test.sh`, `shellcheck` on the new and changed shell files, `bash scripts/logger-check.sh`.

## Never

No real person, path or data in any file; invented fixtures only. No new dependency. Do not touch any Rust source.
