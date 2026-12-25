# KT3V.4: on a Mac, a saved credential stays in its own pipe

Lane V. One dispatch: it writes the failing tests. The reviewer runs them, moves the pin, writes the documents and
commits. Do not commit. Work only in this worktree. Never print an environment value. No network: change no
`Cargo.toml` and no `Cargo.lock`. Use `cargo … --locked --offline`.

## Why

On a Mac, Voice keeps a sign-in in the Keychain through Apple's `/usr/bin/security`, which `awna-keystore` runs.
Version 0.1.0 starts it with a bare `Command`, outside the start lock every other child of Voice's takes. So:

- another child started at the same moment can take the pipe the credential passes through, and hold it;
- `security` can take a pipe or a connection Voice opened at that moment, and hold it until it ends. It has no time
  limit, so a locked keychain can keep it waiting on its password prompt.

`awna-keystore` 0.2.2 starts it through `awna-run` 0.4.0: under the lock, holding only its own stdin, stdout and
stderr. After this dispatch the reviewer moves the pin in `builder/save/Cargo.toml` from `awna-keystore-v0.1.0` to
`awna-keystore-v0.2.2`. No product code changes: Voice's own limit (`keychain::MAX_TOKEN`, 1,024 bytes) is well under
both the old macOS limit and the new one.

## The seams

`voice_save::keychain::Keychain` over `awna_keystore::SecurityCli::with_program(<stand-in>, Some(<scratch folder>))`:
Voice's own store on the real macOS backend, with a stand-in for `/usr/bin/security`. The real Keychain is never
touched. What Voice opens beside it comes from `voice_save::git::Git::check_version` (a pipe) and
`voice_save::github::UreqHttp` (a connection).

## The files

### 1. `builder/test-support/socket_window.rs` (new), moved out of `builder/agent/tests/socket_inheritance.rs`

Move the `Hook` type, the `thread_local!` `HOOK` and the `socket` override there **unchanged**, and add one function:

```rust
pub fn on_first_socket<T>(hook: impl FnOnce() + 'static, call: impl FnOnce() -> T) -> T
```

It sets the hook, makes the call, and clears the hook afterwards even when the call panics (a `Drop` guard, as
`on_each_pipe` in `builder/test-support/pipe_window.rs` does). `socket_inheritance.rs` then includes it with
`#[path = "../../test-support/socket_window.rs"] mod socket_window;` and calls `on_first_socket` around its first
question. Nothing else in that test changes: same assertions, same messages, same order.

### 2. `builder/save/tests/keychain_inheritance.rs` (new), `#![cfg(target_os = "macos")]`

It includes `mod common;` (with the `#[allow(dead_code)]` line `pipe_inheritance.rs` has), `pipe_window.rs` and
`socket_window.rs`, both by `#[path]`.

**One at a time.** A `static ONE_AT_A_TIME: Mutex<()>`, taken first in every test
(`lock().unwrap_or_else(PoisonError::into_inner)`), with a one-sentence comment: the neighbour in one test passes on
whatever it inherited, so it could take the connection another test holds open.

**The stand-in.** A function that writes an executable `security` into a `Scratch` folder and returns a `Keychain`
for `voice.test` over `SecurityCli::with_program(program, Some(<the scratch folder>))`. The script (its `HOME` is the
scratch folder):

```sh
#!/bin/sh
: > "$HOME/started"
remaining=200
while [ -f "$HOME/hold" ] && [ "$remaining" -gt 0 ]; do
    /bin/sleep 0.1
    remaining=$((remaining - 1))
done
case "$1" in
    -i) /bin/cat > /dev/null ;;
    find-generic-password) printf 'invented-token\n' ;;
esac
```

**Four tests:**

1. `a_saved_token_loads_while_a_child_started_beside_it_still_runs`: `pipe_window::beside_a_long_child(|| store.load())`
   gives `invented-token`.
2. `a_token_saves_while_a_child_started_beside_it_still_runs`: the same around
   `store.save(&Secret::new("invented-token".into()))`, which is `Ok`.
3. `git_answers_while_the_keychain_program_started_beside_it_still_runs`: create `hold`. Inside
   `pipe_window::on_each_pipe`, the hook, on its **first** call only, starts a thread that calls `store.forget()` and
   then waits up to 500 ms for `started` to appear (it cannot appear while the pipe is made under the start lock, so
   the wait must end by itself). The call is `Git::at(stub).check_version()`, with the stub `git` of
   `pipe_inheritance.rs`.
4. `a_server_sees_voice_hang_up_while_the_keychain_program_started_beside_it_still_runs`: create `hold`. A thread
   accepts one connection on `127.0.0.1:0` (bound on the test's thread before the hook is set), reads the request up
   to its blank line, answers `HTTP/1.1 200 OK` with `Content-Length: 2` and `ok`, sets a read timeout of 5 seconds, and
   returns what one more one-byte `read` gave. `Ok(0)` means it saw Voice hang up. Inside
   `socket_window::on_first_socket`, the hook starts the thread that calls `store.forget()` and waits up to 5 seconds
   for `started`. The call sends a GET through a new `UreqHttp` and drops the client before it returns the response.

Tests 3 and 4 share one helper for the `forget` neighbour. Once the call has answered (in test 4, once the server's
read has returned too), and before any assertion: wait up to 5 seconds for `started`, note whether the `forget` thread
is still running (`!is_finished()`), remove `hold`, and join it. Then assert in this order, each with a message: the
stand-in started; it was still running when the call had answered; the answer itself; `forget` was `Ok`. No test may
leave a `hold` file or a thread behind when it fails.

No retry, no new dependency, no product code, and no clippy `allow` beyond what the neighbouring tests use.

## What to expect

On today's pin it compiles, and all four new tests FAIL: 1 and 2 on `the call must answer while every child beside it
is still running`, after about 30 seconds each; 3 because `check_version` answers only when the stand-in has ended;
4 because the server's read times out. **Do not make them pass.** `socket_inheritance` in `voice-agent` still passes.

## Check

```
cargo fmt --check
cargo clippy --all-targets --locked --offline -p voice-agent -p voice-save -- -D warnings
cargo test --locked --offline -p voice-agent --test socket_inheritance
cargo test --locked --offline -p voice-save --test keychain_inheritance --test pipe_inheritance
```

Your sandbox may refuse to listen on a port: then `socket_inheritance` and test 4 fail with `Operation not permitted`.
Say so; do not work around it. At most two test threads and `CARGO_BUILD_JOBS=4`: the machine is busy.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.
