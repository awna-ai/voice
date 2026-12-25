# VF86: a child Voice starts on a Mac can't keep one of Voice's connections open

Lane V. Three dispatches: **A** writes the failing test, **B** repairs the pipe tests' neighbour, **C** writes the
documents. The reviewer commits, and moves the pin between A and B. Do not commit. Work only in this worktree. Never print an environment
value. No network: change no `Cargo.toml` and no `Cargo.lock`. Use `cargo … --locked --offline`.

## Why

macOS opens a socket and marks it close-on-exec in two steps. A child another thread starts between the two inherits
the socket and holds it for as long as it lives, whatever Voice does with its own copy. Measured on 2026-12-25
(`.ai/handoffs/persona-builder.md`, § VF86): a person's own model server that serves one kept-open connection at a time
answered the next question only when the unrelated child had ended.

`awna-run` 0.4.0 fixes it in one place: on a Mac, each child it starts marks every descriptor above its own three
close-on-exec before it becomes the new program. The reviewer moves the pin from `awna-run-v0.3.0` to `awna-run-v0.4.0` in the four
manifests that name it (`builder/agent`, `builder/api`, `builder/ingest`, `builder/save`). No product code changes.

## The seam

`voice_agent::self_hosted::SelfHosted::check`, the public call that asks a person's own model server. It goes through
`ureq`, so the test holds Voice's real connection, not one the test made.

## Dispatch A: the failing test (one new file; nothing else)

`builder/agent/tests/socket_inheritance.rs`, `#![cfg(target_os = "macos")]`, one test,
`a_model_server_answers_the_next_question_while_a_child_started_beside_the_first_still_runs`.

1. **The gap.** In the same file, define `#[unsafe(no_mangle)] extern "C" fn socket(domain, kind, protocol)`, which finds
   the real one with `dlsym(RTLD_NEXT, …)` exactly as `pipe` does in `builder/test-support/pipe_window.rs`, calls it, and
   then, when it returned a descriptor and this thread's hook is set, takes the hook out and runs it once before
   returning the descriptor. The hook is a `thread_local!` `RefCell<Option<Box<dyn FnOnce()>>>`. Nothing touches
   thread-local state or `errno` after a failed call.
2. **The server.** A thread that accepts connections one after another and serves one until its client closes it: read
   to the blank line (`check` sends a GET with no body), answer `HTTP/1.1 200 OK` with a `Content-Length` and the body
   `{"data":[{"id":"m"}]}`, keep the connection, read again; on end of file or an error, accept the next. Bind it to
   `127.0.0.1:0` on the test's thread before the hook is set, so the hook sees only Voice's socket. The thread may be left
   running when the test ends: do not join it.
3. **The child.** The hook starts `/bin/sleep 60` with null stdin, stdout and stderr through `awna_run::spawn`, on the
   calling thread, and keeps the `Child` where the test can reach it.
4. **The test.** Ask twice, each time with a new
   `SelfHosted::new(Server::new(&url, "m", false).unwrap()).with_timeout(Duration::from_secs(15))` and `.check()`, dropping
   the client after each. Set the hook only for the first. Then, before any assertion about the answers, see whether the
   child still runs (`try_wait`), and kill and reap it. Assert in this order, each with a message:
   - the hook ran and its child started: `no child was started beside the first question`;
   - the first answer is `Ok`;
   - the child was still running after the second call;
   - the second answer is `Ok`: `the next question must not wait for a child started beside the first`.

Expected on today's pin: it compiles, and FAILS after about 15 seconds on the last assertion and no other. Do not make it
pass. No retry, no sleep, no helper file, no new dependency.

## Dispatch B: the pipe tests' neighbour (after the pin has moved; `builder/test-support/pipe_window.rs` only)

`beside_a_long_child` starts its neighbour with `awna_run::spawn`. From 0.4.0 that neighbour drops the pipe itself, so
the tests of VF78b and VF85 pass even when Voice makes a pipe outside the lock: they test nothing. Make the neighbour a
stand-in for a copy of the crate older than 0.4.0: it takes the shared start lock and starts the child with the standard
library's own `Command::spawn`, so it passes on whatever it inherited.

- The lock is the word every copy of `awna-run` in one binary shares, an `os_unfair_lock` the linker merges. Declare it
  as `awna-run`'s `src/start_lock.rs` does: `#[link_name = "awna_run_start_lock_v1"] static mut START: libc::os_unfair_lock;`
  in an `unsafe extern "C"` block. Its name and layout are a contract between released versions, so a comment of one
  sentence says so. Lock it with `os_unfair_lock_lock`, spawn, unlock with `os_unfair_lock_unlock`, on one thread, with
  no `?` or panic between the two.
- One small function, `spawn_as_an_older_copy(command: &mut Command) -> io::Result<Child>`, with one comment that says why
  the neighbour is not `awna_run::spawn`. Keep the rest of the file as it is.
- If a file that includes `pipe_window.rs` now warns or fails to link, stop and say so.

## Dispatch C: the documents (written by the reviewer)

## Check

```
cargo fmt --check
cargo clippy --all-targets --locked --offline -p voice-agent -p voice-save -p voice-ingest -- -D warnings
cargo test --locked --offline -p voice-agent --test socket_inheritance --test pipe_inheritance --test reader_spawn
cargo test --locked --offline -p voice-save -p voice-ingest --test pipe_inheritance
```

Tests that run Claude Code's sandbox fail inside your sandbox; name them, do not work around them. At most two test
threads and `CARGO_BUILD_JOBS=4`: the machine is busy.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.
