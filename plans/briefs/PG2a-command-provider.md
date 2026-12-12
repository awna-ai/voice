# PG2a brief: your own command as a provider, on your own machines

Card `BIW7TXi2`. Plan PG § PG2 (approved 2026-12-08), split into PG2a to PG2d on 2026-12-11. This slice
adds the adapter only. Nothing chooses it yet (that is PG2b), and there is no CLI or app surface (PG2c,
PG2d). Branch `lane-v1/PG2a`, worktree `.claude/worktrees/lane-v1-PG2a`.

## Read first

- `AGENTS.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md` in this repo. This is a public repo: invented
  fixtures only, no real person, no fixed paths.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`.
- The pattern to follow, file by file: `builder/agent/src/self_hosted.rs` (settings saved 0600 in the
  assistant's state folder, `load`/`save`/`remove`, `with_stop`, `with_timeout`, the `Provider` impl, one
  ledger line per call, its unit tests at the bottom). The child runner to reuse:
  `builder/agent/src/claude.rs` `fn run` (awna-run with stdin bytes, captured stdout, stderr dropped, the
  group killed). awna-run's `Launch` already gives the child exactly the variables you set and nothing else.
- `builder/agent/src/provider.rs` (`Provider`, `Brief`, `Reply`, `Usage`, `Reach`, `check_brief`).

## What to build

A new module `builder/agent/src/command.rs`, declared in `builder/agent/src/lib.rs` beside `self_hosted`.
People-facing words go in `builder/agent/src/text.rs`, as every other adapter's do.

### Constants

- `AGENT_ID = "command"`, `AGENT_NAME = "Your own command"`, `SHORT_NAME = "your command"`,
  `REACH = Reach::OwnMachines`, `FILE = "command.json"`, `DEFAULT_TIMEOUT = 15 minutes`,
  `RESULT_MAX: u64 = 16 * 1024 * 1024` (the same bound as Claude Code's stdout), `MAX_SUMMARY = 16384`.

### The settings (`OwnCommand`, saved as `command.json`)

A struct `OwnCommand { argv: Vec<String>, env: Vec<String>, model: String }` with a private `Saved` that
also has `reach: String`, `#[serde(deny_unknown_fields)]`. `OwnCommand::new(argv, env, model, reach)`
validates and is the only constructor; `load` and `save` go through it, as `Server` does, and damaged settings
name their file (`text::command_damaged(&path)`, worded like `server_damaged`).

- `argv`: 1 to 64 items. The first is an absolute path: starts with `/`, at most 4096 bytes, no NUL, no
  control character, no empty, `.` or `..` component, no trailing `/`. Each later item is at most 4096 bytes
  with no NUL. All items together at most 65536 bytes. It is an argv, never a shell line: never pass it to
  `sh -c` or split it on spaces.
- `env`: 0 to 32 names, each matching `^[A-Z_][A-Z0-9_]{0,127}$`, no duplicates, none of the base names below.
- `model`: the same rule as `self_hosted::Server::new`'s model check. Move that check into one shared
  `pub(crate) fn valid_server_model(&str) -> bool` (or similar) used by both, so there is one rule.
- `reach`: the string `"own-machines"` is accepted. `"third-party"` is refused with
  `text::COMMAND_THIRD_PARTY_LATER` ("Voice can't send to a third party through your command yet. Set it to
  run on your own machines."). Any other value is refused as a bad setting.
- Each refusal is `Error::Invalid` with a plain sentence from `text.rs` (one per rule; say what to fix, never
  echo the value back).

### One call (`impl Provider for CommandProvider`)

`pub struct CommandProvider { command: OwnCommand, timeout: Duration, stop: Option<Arc<AtomicBool>> }`, built by
`CommandProvider::load(home, slug) -> Result<Option<CommandProvider>>` and `CommandProvider::new(OwnCommand)`, with `with_stop` and
`with_timeout` as `SelfHosted` has. `id`, `name`, `short_name`, `reach` return the constants;
`default_model` and `model(_asked)` return the saved model (as the server does).

`call(&self, session, sealed)`, in this order:

1. `sealed.check(AGENT_ID, REACH)?`, then `check_brief(brief)?`, then the stop flag (`text::COMMAND_STOPPED`,
   worded like `SERVER_STOPPED`).
2. The first argv item must be a regular file with an execute bit (`symlink_metadata` is not required: follow
   links, but it must resolve to a regular file). Otherwise `text::COMMAND_NOT_FOUND` and no ledger line.
3. The task, serialized with `serde_json` from a struct (never string formatting), exactly:
   `{"version": 1, "step", "model", "system", "prompt", "schema", "limits": {"minutes", "result_max_bytes"}}`.
   `minutes` is the timeout in whole minutes, rounded up, at least 1. `result_max_bytes` is `RESULT_MAX`.
4. A new working folder, mode 0700, under `std::env::temp_dir()`, with a random name made from
   `getrandom`-quality bytes or `libc::arc4random_buf` (this crate already depends on `libc`; do not add a
   dependency). Created with `DirBuilder::new().mode(0o700)`, never reused, removed (recursively) on every
   way out, including errors, with a drop guard.
5. `session.start(AGENT_ID, brief.step, model)?`.
6. The environment: `HOME`, `PATH`, `USER`, `LOGNAME`, `LANG`, `TMPDIR` from Voice's own environment, then
   each listed name, each only when set and valid UTF-8; a name that is not set is left out. Read them with
   `std::env::var_os`. Never put a value in an error, a log, the ledger or `Debug` output (`OwnCommand`'s
   `Debug` shows names, never values; `CommandProvider` holds no values at all: read them at call time only).
7. Run through awna-run exactly as `claude.rs` `run` does: `Stdin::Bytes(task)`,
   `Stdout::Capture { cap: RESULT_MAX + 1 }`, `Stderr::Null`, `Kill::after(self.timeout)`, the stop flag,
   `cwd` the working folder. Factor `claude.rs`'s `fn run` into a shared `pub(crate)` helper if you can
   without changing its behavior; otherwise call `awna_run::run` the same way.
8. Judge it:
   - `NotStarted` → `session.discard(started)?`, `text::COMMAND_DOES_NOT_RUN`.
   - `TimedOut` → ledger outcome `"timeout"`, `text::COMMAND_TIMEOUT`. `Stopped` → `"stopped"`,
     `text::COMMAND_STOPPED`. `Unfinished` → `"error"`, `text::COMMAND_FAILED`.
   - `Finished` with more than `RESULT_MAX` bytes or `stdout_truncated` → `"error"`,
     `text::COMMAND_TOO_LONG`.
   - Exit code 2 → `"refused"`, `text::COMMAND_REFUSED`, whatever it printed. Exit 0 → parse the result.
     Exit 3, any other code, or a signal → `"error"`, `text::COMMAND_FAILED`.
   - The result (exit 0 only), parsed with `serde` into a struct with `deny_unknown_fields` at every level:
     `version` must be 1; `status` is `done`, `refused` or `failed`; `summary` is a string of at most
     `MAX_SUMMARY` bytes; `output` is required when `done` and must be a JSON object, and must be absent
     otherwise; `usage` is optional, with only `input_tokens` and `output_tokens` (u64). Exit 0 with
     `refused` → as exit 2; exit 0 with `failed` → as exit 3. Invalid UTF-8, invalid JSON or any broken rule
     → `"error"`, `text::COMMAND_BAD_REPLY`. Never put the command's summary or output in an error.
   - `done` → `"ok"`, `Reply { output, usage (from the result or default), cost_usd: 0.0 }`.
9. `session.finish(started, &Line { agent: AGENT_ID, step, model, outcome, plan: None, seconds, usage,
   cost_usd: 0.0, cost_from: "command" })?` for every outcome after step 5 except `NotStarted`.

The reply's `output` is untrusted, as every provider's is: the caller checks it. Do not check it against
the schema here; the callers already do.

### Words (`text.rs`)

Plain, friendly, one sentence each, saying what happened and what to do, and never naming Claude:
`COMMAND_NOT_FOUND`, `COMMAND_DOES_NOT_RUN`, `COMMAND_STOPPED`, `COMMAND_TIMEOUT`, `COMMAND_TOO_LONG`,
`COMMAND_REFUSED`, `COMMAND_FAILED`, `COMMAND_BAD_REPLY`, `COMMAND_THIRD_PARTY_LATER`, one per settings rule,
and `command_damaged(path)`.

## Tests first (red, then green)

Put them in `command.rs`'s `#[cfg(test)] mod tests`, as `self_hosted.rs` does, using its `Guard`, `Cap`,
`Session` setup. Write every red test first, run `cargo test --locked -p voice-agent command` and confirm each
fails on its assertion (not on a compile error: add the types with `todo!()` bodies first), then implement.

The fake command is an invented `#!/bin/sh` script written into a `tempfile`-free temporary folder you make
in the test (the crate has no `tempfile`; reuse whatever temp-folder helper `self_hosted.rs`'s or the
crate's other tests use), made 0755. Each script copies its stdin to a file whose path is its first argument,
then prints a canned result and exits with a chosen code. Cover:

1. A `done` reply: the `Reply`'s output and usage match; one ledger line with `agent` `command`, outcome
   `ok`, `cost_usd` 0; the task the script saw is exactly the shape above (parse it and compare every field,
   and check there is no other field).
2. Exit 2 with a `done` body → refused. Exit 0 with `refused` → refused. Exit 3 → failed. Exit 1 → failed.
   A script that kills itself with a signal → failed.
3. More than `RESULT_MAX` bytes → too long (use a smaller cap through a `#[cfg(test)]` seam if 16 MiB is too
   slow; say so in a comment).
4. An unknown field at the top, in `usage`; `version` 2; `done` with no `output`; `failed` with an `output`;
   a summary over the cap; not JSON; invalid UTF-8 → bad reply each.
5. A script that sleeps past a 1-second timeout → timeout, and it is gone (its process group is killed: have
   it write its pid, then check `kill(pid, 0)` fails).
6. A variable that is set in the test's environment but not listed never reaches the script; a listed one
   does; a listed one that is not set is left out. Use invented names (`VOICE_TEST_LISTED_…`), set with a
   lock if other tests read the environment.
7. The working folder is 0700 while the script runs (the script writes `stat` of `$PWD`, or the test reads
   it through a path the script prints into its stdin copy) and is gone afterwards, also after a failure.
8. A seal for a source whose ceiling does not allow `OwnMachines` never runs the script (the script writes a
   marker file; check it is absent).
9. Settings: each `new` rule refused with its own message; `third-party` refused with
   `COMMAND_THIRD_PARTY_LATER`; `save` then `load` round-trips with mode 0600; a damaged file names its path;
   `Debug` of `OwnCommand` contains no variable values.
10. A missing or non-executable first argv item → not found, and no ledger line.

The existing Claude Code and self-hosted tests must stay unchanged and green.

## Done means

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo test --locked -p voice-agent` and `cargo test --locked -p voice-agent --features claude-subscription`
  all pass.
- Commit in two commits with `git commit -F <file>`: first the red tests plus this brief
  (`PG2a: the brief, and the red tests for your own command as a provider (written by Codex) (lane: V1)`),
  then the code (`PG2a: your own command as a provider, on your own machines (written by Codex) (lane: V1)`).
  If git's index lock is refused by your sandbox, leave the changes uncommitted and say so; Claude commits.
- No new dependency. No change outside `builder/agent/src/` and this brief.
- Report: files changed, each test's name and what it proves, the command outputs, anything you could not do.
