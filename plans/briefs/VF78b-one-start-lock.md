# VF78b: every child Voice starts takes its turn

Lane V. Two dispatches: **A** writes the failing tests, **B** makes them pass. Do not commit; the reviewer commits.
Work only in this worktree. Never print an environment value. No network: `Cargo.toml` and `Cargo.lock` already hold
the new pin (`awna-run-v0.2.0`, also a dependency of `voice-save`, `voice-ingest` and `voice-api` now); change neither
file's `awna-run` lines. Use `cargo … --locked --offline`.

## Why

macOS cannot make a pipe and mark it close-on-exec in one step. A child that another thread starts between the two steps
inherits the pipe's write end and holds it for as long as it lives. A Claude Code run whose pipe is held ends
`Ran::Unfinished` one second after it finished, and Voice says "Claude Code is on this computer but didn't start", or
loses a finished reply. A `git` call whose pipe is held waits until the other child ends.

`awna-run` 0.2.0 holds one lock, for the whole program, around every start made with `awna_run::run` or
`awna_run::spawn(&mut std::process::Command) -> io::Result<Child>`. The lock only helps if every child is started that
way. Voice still starts some with a bare `Command`.

## Dispatch A: the failing tests (tests only, change no file under `src/`)

1. `builder/test-support/pipe_window.rs`, a module test files include with
   `#[path = "../../test-support/pipe_window.rs"] mod pipe_window;` (as `model_server.rs` is included). It holds:
   - A replacement for the C library's `pipe`, `#[unsafe(no_mangle)] extern "C" fn pipe(ends: *mut libc::c_int) ->
     libc::c_int`: it finds the real one with `libc::dlsym(libc::RTLD_NEXT, c"pipe".as_ptr())`, aborts if that is null,
     calls it, and when it succeeded runs this thread's hook, if there is one, before it returns. The statically linked
     standard library resolves the symbol here first, so the hook runs exactly inside the window. The working model is
     `~/projects/kit/crates/awna-run/tests/pipe_window/mod.rs` (read it with
     `git -C ~/projects/kit show awna-run-v0.2.0:crates/awna-run/tests/pipe_window/mod.rs`).
   - `pub fn on_each_pipe<T>(hook: impl FnMut() + 'static, call: impl FnOnce() -> T) -> T`: sets the hook in a
     `thread_local!`, runs `call` on this thread, clears the hook, returns the answer. The hook is taken out of its cell
     while it runs and put back after, so a pipe made inside it cannot recurse or panic on a double borrow.
   - `pub fn beside_a_long_child<T>(call: impl FnOnce() -> T) -> T`: `on_each_pipe` with a hook that starts
     `/bin/sleep 30` (stdin, stdout and stderr null) with `awna_run::spawn` on another thread, and waits at most 500 ms
     for that start to return: long enough for a start that takes no turn, and all a start that waits its turn can have.
     After `call`, it collects every sleep (joining those threads), and asserts that at least one was started and that
     **every one is still running**: that is the claim, "the call answered while the child beside it still ran". It kills
     and reaps them all before it asserts, on every path.
2. `builder/agent/tests/pipe_inheritance.rs`, `#![cfg(target_os = "macos")]`:
   `a_run_keeps_its_answer_when_a_new_profile_is_left_out_of_backups_beside_it`. A scratch home with a stub `claude`
   (copy the pattern of a neighbouring test file) and a stub `tmutil`, a script that touches a `started` file and then
   `exec /bin/sleep 20`. The call is `awna_run::run` of `/bin/echo hi` with captured stdout, `Kill::after` 30 s. The hook,
   once, starts a thread that calls `voice_agent::claude::find_in_with_tmutil` for that home, and waits at most 2 s, polling
   every 10 ms, for `started`. Expect `Ran::Finished` with `hi\n`, and, after the find thread is joined, that `started`
   exists (else the test proved nothing).
3. `builder/save/tests/pipe_inheritance.rs`, same `cfg`: `git_answers_while_a_child_started_beside_it_still_runs`:
   `beside_a_long_child(|| Git::at(stub).check_version())` is `Ok`, with a stub `git` that prints `git version 2.50.0`.
   A second test does the same for `find_repo` on a real throwaway repository with the system `git`.
4. `builder/ingest/tests/pipe_inheritance.rs`, same `cfg`:
   `listing_a_folder_answers_while_a_child_started_beside_it_still_runs`: `tracked_or_walked` on a plain folder that is not
   a repository and holds one file, so both of its `git` starts run; expect that file in the answer.

Expected: every new test compiles and FAILS on its own claim (`Unfinished`, or "still running"). Do not make them pass.

## Dispatch B: the change (the tests of A are the specification: do not edit them; if one looks wrong, stop and say so)

1. **`builder/agent/src/claude.rs` `exclude_from_backup`**: run `tmutil` with `awna_run::run`: `Launch::new(tmutil)
   .arg("addexclusion").arg(folder)`, stdin, stdout and stderr null, `Kill::after(Duration::from_secs(2))`, no stop flag, no
   tick; the result is ignored (`let _ =` only if the compiler asks). This drops the hand-written wait loop and its `unsafe`
   kill. `awna_run::Launch` starts with an empty environment and its own process group, as today.
2. **Every other child** the production code starts goes through `awna_run::spawn`, with the same program, arguments,
   environment, folder, process group and stdio as today:
   - `.spawn()` becomes `awna_run::spawn(&mut command)`; `.status()` becomes `awna_run::spawn(&mut command)?.wait()`;
     `.output()` becomes `awna_run::spawn(command.stdout(Stdio::piped()).stderr(…))?.wait_with_output()`. Where the old
     code captured stderr and never read it, use `Stdio::null()`. `.output()` gave the child an empty stdin unless one was
     set; `spawn` inherits it, so set `Stdio::null()` wherever none is set today.
   - `builder/agent/src/claude.rs` `open_in_browser`
   - `builder/save/src/git.rs`: `check_version` and `find_repo` call the file's own `output` helper, which starts the child
     with `awna_run::spawn`; their error texts stay what they are today
   - `builder/save/src/computer.rs` `name`
   - `builder/ingest/src/check.rs`: both starts
   - `builder/api/src/radio.rs` `run_copy`, `builder/api/src/radio/screen.rs` `radio_show_log`,
     `builder/api/src/services.rs` (both), and the four openers in `save.rs`, `assistants.rs`, `use_it.rs`, `roles.rs`
   - Not `builder/agent/src/spawn.rs` (the history reader): it makes its own pipes, which `awna-run` cannot cover yet; its
     child inherits nothing (`POSIX_SPAWN_CLOEXEC_DEFAULT`). It has its own card, VF85. Leave it alone.
3. **The guard**, so no bare start comes back:
   - `clippy.toml` at the root: `disallowed-methods` with `std::process::Command::spawn`, `::output` and `::status`, each
     with the reason `start it with awna_run::spawn or awna_run::run: a child started any other way can take another
     run's pipe on a Mac`.
   - root `Cargo.toml`: `[workspace.lints.clippy]` `disallowed_methods = "allow"` with a one-line comment (tests may start
     their own children), and `[lints] workspace = true` in all eleven members.
   - Every crate root under `builder/*/src/` (`lib.rs` and `main.rs`, and any `[[bin]]` root):
     `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`, after the crate's doc comment.
4. `.ai/PROJECT.md`, the `builder/agent/` row: `awna-run` is pinned at `awna-run-v0.2.0`, and every child Voice's code
   starts takes its turn through it (clippy refuses a bare start). One clause, no more.

No helper crate, no wrapper function, no retry, no longer wait, no other change.

## Check

```
cargo fmt --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo clippy --locked --offline -p voice-agent -p voice-api -p voice-cli -p voice-app --all-targets --features claude-subscription -- -D warnings
cargo test --locked --offline -p voice-agent -p voice-save -p voice-ingest --test pipe_inheritance
cargo test --locked --offline -p voice-save -p voice-ingest
```

Tests that open a socket or run Claude Code's sandbox fail inside your sandbox; name them, do not work around them.
At most two test threads: the machine is busy.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.

## Fix-up 1 (from the Verifier)

1. **The guard can't be left out of a new crate.** `builder/core/tests/start_guard.rs`, one test,
   `every_crate_root_refuses_a_bare_start`: from `CARGO_MANIFEST_DIR/..`, for every folder under `builder/` that holds a
   `Cargo.toml`, that manifest has `[lints]` followed by `workspace = true`, and every crate root there (`src/lib.rs`,
   `src/main.rs`, and each `src/bin/*.rs`, those that exist) has the line
   `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`. Each failure names the file. Assert that at least eleven
   folders were looked at, so an empty walk can't pass.
2. **`builder/agent/tests/pipe_inheritance.rs`: the witness survives a loaded machine.** `tmutil` is killed 2 s after it starts,
   and a busy Mac can take longer than that to reach the stub's first line. After the find thread is joined, while
   `started` does not exist, call `find_in_with_tmutil` again, at most five times; then assert as today. The comment says
   why: this only proves the stub is what Voice starts; the claim is the run's answer, which is never tried twice.

Change nothing else. Check: the two tests, `cargo fmt --check`, and clippy for `voice-core` and `voice-agent` with
`--all-targets -- -D warnings`.

## Fix-up 2 (from the delta Verifier)

The touched gate tier runs a changed crate and those that depend on it, so a test in `voice-core` never runs for the other
crates. `tests/ci_local_test.sh` runs in both tiers and already walks every crate, so the check moves there.

1. Delete `builder/core/tests/start_guard.rs`.
2. In `tests/ci_local_test.sh`, right before the comment `# Scan the caller's sources`, a separate `python3 -I - "$repo" <<'PY'`
   scan that ends `|| fail 'a crate can start a child outside the start lock (see above)'`. For every
   `builder/**/Cargo.toml` outside `target` and `node_modules` it reads the manifest with `tomllib` when Python has it; Python 3.9
   doesn't, so read it by lines instead, in one small function (no `tomllib` branch): the `[lints]` table holds
   `workspace = true`. Every crate root (`src/lib.rs`, `src/main.rs`, `src/bin/*.rs`, `src/bin/*/main.rs`, and each `path`
   under `[[bin]]` or `[lib]`) has the line `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]` and no line naming
   `allow(clippy::disallowed_methods)`. It prints one line per file that fails, on stderr, and exits 1; fewer than eleven
   manifests is a failure too. On success it prints `ci_local_test: every crate refuses a bare start`.
   A short comment says why: a child started outside awna-run's lock can take another run's pipe on a Mac.

Change nothing else. Check: `bash tests/ci_local_test.sh`, and shellcheck on it as `scripts/ci-local.sh` runs it. Then, in a copy
of the repository under your temp folder, show the scan red for: an attribute removed from `builder/app/src/main.rs`, a new
`builder/agent/src/bin/x.rs` without it, `[lints]` removed from `builder/grow/Cargo.toml`.
