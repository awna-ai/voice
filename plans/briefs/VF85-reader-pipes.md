# VF85: the history reader's pipes are made under the start lock

Lane V. Two dispatches: **A** writes the failing test, **B** makes it pass. Do not commit; the reviewer commits.
Work only in this worktree. Never print an environment value. No network: every `Cargo.toml` and `Cargo.lock` already
hold the new pin (`awna-run-v0.3.0`); change none of them. Use `cargo … --locked --offline`.

## Why

macOS cannot make a pipe and mark it close-on-exec in one step. A child that another thread starts between the two steps
inherits the pipe's ends and holds them for as long as it lives. VF78b put every child Voice starts under `awna-run`'s
one start lock, but the history reader (`builder/agent/src/spawn.rs`) makes its own two pipes with `libc::pipe`, outside
that lock. A Claude Code child started at that moment holds the reader's output open, Voice waits 5 seconds after the
reader's last line, and then says "Voice's reader stopped unexpectedly", though it had finished.

`awna-run` 0.3.0 adds `awna_run::pipe() -> io::Result<(std::io::PipeReader, std::io::PipeWriter)>`: the standard
library's pipe, both ends close-on-exec, made with the lock held.

## The seam

`voice_agent::spawn::spawn`, the public function that starts the reader. A test there catches a pipe end that leaks to a
child started beside it, on either pipe. It does not cover the sandbox or the protocol, which other tests hold.

## Dispatch A: the failing test (change no file under any `src/`)

1. `builder/agent/tests/pipe_inheritance.rs`, a second test,
   `the_history_reader_answers_while_a_child_started_beside_it_still_runs`: inside `pipe_window::beside_a_long_child`,
   start `/bin/cat` with `spawn::spawn(Path::new("/bin/cat"), &[], &[], &dir.0)` (as
   `a_spawned_child_reads_stdin_and_writes_stdout` in `reader_spawn.rs` does, with a `Scratch` folder), write `a line\n`
   to its stdin, drop the stdin, read its stdout to the end, wait for it, and return the text and the exit code. Expect
   `a line\n` and `Some(0)`. `cat` ends only when its stdin closes and the read ends only when its stdout closes, so the
   one test holds both pipes.
2. `builder/test-support/pipe_window.rs`: `beside_a_long_child` is used by every file that includes it now, so remove its
   `#[allow(dead_code)]` line and that line's comment. Nothing else changes there.

Expected: it compiles, and FAILS after about 30 seconds on `the call must answer while every child beside it is still
running`. Do not make it pass.

## Dispatch B: the change (A's test is the specification: do not edit it; if it looks wrong, stop and say so)

1. `builder/agent/src/spawn.rs`: make both pipes with `awna_run::pipe()` and delete the local `pipe` function. Convert
   the ends with `OwnedFd::from` / `.into()`; `child_end` stays as it is. The start itself stays exactly as it is:
   `POSIX_SPAWN_CLOEXEC_DEFAULT` gives the reader only its three descriptors, so it takes no lock. Put one short comment
   on the two `awna_run::pipe()` lines that says why they are made that way, in the words of the *Why* above.
2. `clippy.toml`: two more `disallowed-methods`, `std::io::pipe` and `libc::pipe`, each with the reason `make it with
   awna_run::pipe: a child started at the same moment can take a pipe made any other way on a Mac`.
3. `.ai/PROJECT.md`, the `builder/agent/` row: the pin is `awna-run-v0.3.0`; the history reader's pipes are made under the
   lock too, and clippy refuses a bare pipe as well as a bare start; only the keychain's `security` (KT3V.4) is still
   outside the lock. Keep it one clause.

No helper, no wrapper, no retry, no longer wait, no other change.

## Check

```
cargo fmt --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --locked --offline -p voice-agent --test pipe_inheritance --test reader_spawn
cargo test --locked --offline -p voice-save -p voice-ingest --test pipe_inheritance
```

Tests that run Claude Code's sandbox fail inside your sandbox; name them, do not work around them. At most two test
threads: the machine is busy.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.
