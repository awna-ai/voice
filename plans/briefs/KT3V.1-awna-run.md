# KT3V.1: Voice runs its child processes on awna-run

Card: KT3V.1 (plan KT § Phase 3, 3V). Branch `lane-v1/KT3V.1`, off `origin/main` `200374a` (KT3V.2 and KT3V.3
landed: Rust 1.99.0 is pinned, `awna-keystore` and `awna-agents` are git dependencies). Kit tag `awna-run-v0.1.0`
(commit `13e7944a9ca7dff4bfd8d59e48c131c58668ec45` on `https://github.com/awna-ai/kit`), already in Cargo's cache,
tag ref included, so `--offline` resolves it.

## Why

`builder/agent/src/child.rs` is Voice's own process supervisor: a process group of its own, the prompt on stdin, a
capped stdout, stderr dropped, a time limit, a stop flag, and the whole group killed (before the leader is reaped)
on every way out. The kit's `awna-run` crate is the same algorithm, reviewed once for every app. This slice moves
`claude.rs`'s four runs onto `awna_run::run` with Voice's settings and deletes `child.rs`. `spawn.rs` (the reader's
`posix_spawn` path) and `sandbox.rs` stay exactly as they are.

Read before you start: `builder/agent/src/child.rs`, `builder/agent/src/claude.rs`, `builder/agent/src/sandbox.rs`
(`Launch::command`, `environment`), and the kit's API at
`~/.cargo/git/checkouts/kit-7640bebbdd0a2699/13e7944/crates/awna-run/src/lib.rs`.

## Voice's settings (decided; do not change them)

`awna_run::run(&launch, stdin, Stdout::Capture { cap }, Stderr::Null, Kill::after(timeout), stop, None)`, where
`stdin` is `Stdin::Bytes(input.to_vec())` when there is input, else `Stdin::Null`. `Kill::after` is an immediate
SIGKILL to the group, no exit grace, and the group killed when the leader exits: the same as `child.rs` today.
Stderr is never read: it can echo what the child was sent.

The outcomes map as follows, everywhere a `Ran` is matched:

| `awna_run::Ran` | Voice treats it as (today's `child::Ran`) |
|---|---|
| `Finished { status, stdout, .. }` | `Finished { status, stdout }` (the other fields are ignored) |
| `TimedOut` | `CutOff` |
| `Unfinished` | `CutOff` (its output could not be collected, as `CutOff`'s doc says today) |
| `Stopped` | `Stopped` |
| `NotStarted(_)` | `NotStarted` (the `io::Error` is dropped, never shown or logged: it can name a path) |

## What changes on purpose (and nothing else)

1. The Console key (`ANTHROPIC_API_KEY`) reaches the child through `awna_run::Launch::secret_env`, held in a
   `Zeroizing<String>`, instead of as a plain variable on a `std::process::Command`. `Claude::command` returns an
   `awna_run::Launch`, and its `Debug` shows the key's name with `<redacted>`, never its value.
2. A stop flag already set when a run begins starts nothing (`awna-run`'s rule); today the child is started and
   killed at once. The outcome (`Stopped`) is the same.

Everything else is unchanged: the argv, the environment, the working folder, every outcome, message, ledger line and
time limit the existing tests pin.

## Step 1: red

Add to `builder/agent/src/claude.rs`'s `review_fixup_tests` module (it already holds
`commands_reload_the_key_instead_of_reusing_a_snapshot`; follow its scratch-folder and `test-stubs` setup, gated the
same way, `#[cfg(all(target_os = "macos", feature = "test-stubs"))]`):

- `the_console_key_reaches_the_child_as_a_secret`: with an invented key saved (the existing test's
  `sk-ant-api03-aaaa…` shape), `format!("{:?}", claude.command(home, &launch, &["-p"]))` contains
  `("ANTHROPIC_API_KEY", "<redacted>")` and does not contain the key's value.

It fails on today's code (today `command` returns a `std::process::Command`, whose `Debug` prints the variable's
value; if it does not compile against the old signature, that counts as the red: say so).

Then change `commands_reload_the_key_instead_of_reusing_a_snapshot`'s `has_key` closure, and only that closure, to
read the same `Debug` text: `format!("{:?}", claude.command(home, &launch, &["-p"])).contains("\"ANTHROPIC_API_KEY\"")`.
Its three assertions stay as they are.

Run `cargo test --locked -p voice-agent --features test-stubs --lib -- --test-threads=2` and record the result.

## Step 2: green

1. **Dependencies.** `builder/agent/Cargo.toml` `[dependencies]`: add
   `awna-run = { git = "https://github.com/awna-ai/kit", tag = "awna-run-v0.1.0" }` (next to `awna-agents`) and
   `zeroize = "=1.9.1"` (the pin `builder/api` and `builder/cli` already use). Then
   `cargo update --offline -p awna-run`. `git diff Cargo.lock` must show only `awna-run` added at commit `13e7944`
   (its dependencies `libc` and `zeroize`, both already in the lock at `0.2.191` and `1.9.1`) and `voice-agent`'s
   dependency list gaining `awna-run` and `zeroize`. `awna-agents` (`e5aa120`) and `awna-keystore` (`20afd4c`) stay
   where they are; if Cargo moves either, or adds a second `libc` or `zeroize`, stop and report.
2. **The adapter, in `claude.rs`** (private, near `Claude::command`):

   ```rust
   /// awna-run's description of a command `sandbox::Launch::command` built. That command clears its
   /// environment, so the variables it sets are the child's whole environment.
   fn launch_of(command: &Command) -> awna_run::Launch {
       let launch = awna_run::Launch::new(command.get_program())
           .args(command.get_args())
           .envs(command.get_envs().filter_map(|(name, value)| value.map(|value| (name, value))));
       match command.get_current_dir() {
           Some(dir) => launch.cwd(dir),
           None => launch,
       }
   }

   /// One child under awna-run with Voice's settings: `input` on stdin, then closed; at most `cap` bytes of
   /// stdout kept; stderr dropped, since it can echo what the child was sent; the whole group killed at once on
   /// every way out.
   fn run(
       launch: &awna_run::Launch,
       input: Option<&[u8]>,
       timeout: Duration,
       cap: u64,
       stop: Option<&AtomicBool>,
   ) -> Ran {
       awna_run::run(
           launch,
           input.map_or(Stdin::Null, |input| Stdin::Bytes(input.to_vec())),
           Stdout::Capture { cap },
           Stderr::Null,
           Kill::after(timeout),
           stop,
           None,
       )
   }
   ```

   Import `awna_run::{Kill, Ran, Stderr, Stdin, Stdout}`; the name `run` must not clash with anything already in the
   file (if it does, call it `supervise`).
3. **`Claude::command`** returns `awna_run::Launch`: `launch_of(&launch.command(args))`, then, on macOS with a key
   loaded, `.secret_env("ANTHROPIC_API_KEY", Zeroizing::new(key.expose().to_owned()))`. The key is no longer set
   on any `Command`.
4. **The four runs** (`sign_in_with`, `logout`, `ask`, `call`): replace each `child::run(&mut command, …)` with
   `run(&launch_of(&command), …)` (or `run(&self.command(…), …)` where `command` was already used), keeping the same
   input, time limit, cap and stop flag. Then match the outcomes by the table above:
   - `judge`: `Ran::NotStarted(_) => return None`; `Ran::TimedOut | Ran::Unfinished =>` today's `CutOff` arm;
     `Ran::Finished { status, stdout, .. }`.
   - `sign_in_with`: `Ran::TimedOut | Ran::Unfinished => Err(invalid(text::SIGN_IN_TIMED_OUT))`;
     `Ran::NotStarted(_) => Err(invalid(text::DOES_NOT_RUN))`; the other arms as today.
   - `logout` and `ask` keep their `matches!`/`match` on `Finished { status, .. } if status.success()`.
   - The three unit tests that build `Ran::Finished` for `judge` (`invalid_api_key_reply_is_signed_out`,
     `own_login_invalid_api_key_reply_is_signed_out`, `login_reply_is_signed_out`) add
     `stdout_truncated: false, stderr: Vec::new(), skipped_lines: 0`. Nothing else in them changes.
5. **Delete** `builder/agent/src/child.rs` and `mod child;` in `lib.rs`. Remove any import left unused
   (`process::Stdio` or others) only where the compiler or clippy says so.
6. **Docs.** `.ai/PROJECT.md`'s `builder/agent/` row: after "read with `awna-agents` pinned at
   `awna-agents-v0.1.0`", add "its `claude` children run under `awna-run` pinned at `awna-run-v0.1.0`". One clause,
   nothing else.

## Step 3: checks

All green, at most 2 test threads: `cargo fmt --check`; `cargo test --locked -p voice-agent -- --test-threads=2`;
`cargo test --locked -p voice-agent --features claude-subscription -- --test-threads=2`;
`cargo clippy --all-targets --locked -- -D warnings`. Every existing test in `builder/agent/tests/` (above all
`call.rs`, `stop.rs`, `launch.rs`, `env.rs`, `plan.rs`) must pass unchanged; if one fails, the port is wrong, never
the test. Tests that need a local socket or `sandbox-exec` may fail in your sandbox with `Operation not permitted`:
name them, the reviewer runs them.

Do not run `scripts/ci-local.sh`, any installer, or the real `claude`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md` (process spawning, a secret, a new dependency).
- The repo is public: no real person's name, handle or data, and no app, lane or card name in code, comments or
  tests beyond what the files already say. `AGENTS.md` holds.
- Never put a prompt, a key or a reply's text in an error, a test name or a panic message.
- Do not edit `.ai/handoffs/**` or any brief. Commit nothing; leave the changes in the working tree.
- Summarise: files changed, the red result, the green runs, and the `Cargo.lock` diff one line per package.

## Fix-up 1 (review): two settings no test pins

The reviewer's mutation checks found two of Voice's settings that no test catches: `Stderr::Null` changed to
`Stderr::SameAsStdout`, and `Stdout::Capture { cap }` changed to `Stdout::Capture { cap: u64::MAX }`, both leave
every test green (`child.rs` had the same gap). Add two tests to `builder/agent/tests/call.rs`, next to
`output_past_the_cap_is_unreadable`, using the file's existing helpers (`Scratch`, `Stub::new`, `common::session`,
`schema`, `call`, `Guard`, `Ceilings`, `ledger_lines`, `common::ok_reply`). Change no code outside that file, and no
existing test.

- `stderr_never_reaches_the_reply`: a stub whose body first writes the invented line `invented noise` to stderr
  (`echo 'invented noise' >&2`), then prints a successful reply on stdout: `common::ok_reply(&json!({"labels": []}))`,
  written to a file beside the stub (`stub.program().with_file_name("reply")`) and printed with
  `cat "$here/reply"` (the stub's prelude sets `here`). The call succeeds, and the ledger's one line has
  `outcome` `"ok"` (read the outcome the successful-call tests expect and use the same). With
  `Stderr::SameAsStdout` the noise line would join stdout and void the reply.
- `a_whole_reply_past_the_cap_is_unreadable`: a stub that prints one complete, otherwise valid result line whose
  `structured_output` holds a string of 17,000,000 `a` characters:
  `printf '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":{"a":"'`, then
  `head -c 17000000 /dev/zero | tr '\0' a`, then `printf '"}}\n'` (escape it for a Rust string as the neighbouring
  test does). The call fails with `text::FAILED` and the ledger line's `outcome` is `"unreadable"`. Without the cap
  the whole line would parse as a successful reply.

Checks: `cargo fmt --check`; `cargo test --locked -p voice-agent --test call -- --test-threads=2`;
`cargo clippy --all-targets --locked -- -D warnings`. Socket failures in your sandbox: name them, the reviewer runs
them. Commit nothing.
