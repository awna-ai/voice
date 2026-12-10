# PG1a: the growth loop runs on the assistant's chosen provider

Card PG1a (plan PG, step PG1, split 2026-12-10). Worktree: this repo, branch `lane-v1/pg1a`, off `origin/main`.
Read `AGENTS.md` first and follow it (no real people, invented fixtures only, no fixed paths).

Skills to follow, read each before you start:
- `~/.codex/skills/tdd-skill/SKILL.md`: red first, on an assertion, then green.
- `~/.codex/skills/code-quality/SKILL.md`: match the surrounding code, keep the change minimal.
- `~/.codex/skills/plain-language/SKILL.md`: the one new message a person reads.
- `~/.codex/skills/security-and-hardening/SKILL.md`: this changes where an assistant's data is sent.

## What changes, in one paragraph

Today every growth step in `builder/api/src/review.rs` (`draft_refresh_in`, `backtest_refresh_in`,
`practice_draft_in`, `apply_refresh_in`) first runs `claude::find_in` and `claude.check`, so it fails with
"Claude Code not found" on a computer with no Claude Code even when the assistant has a model server set up. After
this change an assistant's `member.json` may name its provider, and the four steps find, check and run Claude Code
only when Claude Code is the chosen one. Nothing changes for a Claude Code user.

## The rule (settled; do not change it)

The field is `"provider"` in the assistant's `member.json`, value `"claude-code"` or `"self-hosted"`.

| `provider` | What the step does |
|---|---|
| `"claude-code"` | Exactly today: `claude::find_in`, `claude.check`, then `SelfHosted::load`; the guard's providers are Claude Code, then the server when one is set up; the session's subscription flag is `ready.subscription`. Claude Code not found gives today's message, even when a server is set up. |
| `"self-hosted"` | `SelfHosted::load` only. Claude Code is never found, checked or run. With a server: the guard's providers are the server alone, and the subscription flag is `false`. With no server: refuse with the new `NO_SERVER` message (below) and make no call. |
| absent | Run `claude::find_in`. If it returns `Err(Error::Invalid(m))` with `m == voice_agent::text::NOT_INSTALLED`, Claude Code was not found: load the server; with one, behave as `"self-hosted"`; with none, refuse with today's message for that error (`claude_message(error)`). Any other `find_in` result (found, or any other error) behaves exactly as `"claude-code"`. |

Any other value (another string, a number, null, an object) is refused when `member.json` is read.

## Code

### 1. `builder/core/src/member.rs` (crate `voice-core`)

- Add, beside `weekly_learning_computer`:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum ProviderChoice { ClaudeCode, SelfHosted }
  /// The provider this assistant's `member.json` names, if any. `read_member` has validated it.
  pub fn provider_choice(member: &Member) -> Option<ProviderChoice>
  ```
  It reads `member.extra["provider"]`: `"claude-code"` is `ClaudeCode`, `"self-hosted"` is `SelfHosted`, anything
  else (including absent) is `None`.
- In `validate_config`, after the `weekly_learning` check: when the object has `"provider"` and it is not the string
  `"claude-code"` or `"self-hosted"`, return
  `invalid(": provider must be \"claude-code\" or \"self-hosted\"")`. Use the same `invalid` closure, so the full
  message is `member config: <source>: provider must be "claude-code" or "self-hosted"`.
- In `read_member`, beside the `weekly_learning` refusal for `private.json`, add:
  `"member config: private.json: provider goes in member.json, not private.json"`.
- Tests in the file's `mod tests`, written first, mirroring the `weekly_learning` ones next to them:
  1. `provider_choice` reads each value and is `None` when absent;
  2. both accepted values are kept in `extra` and written back unchanged (as
     `weekly_learning_accepts_a_computer_setting_and_preserves_it` does);
  3. each of `"claude"`, `"openai"`, `""`, `1`, `null`, `{}` is refused with the exact message above;
  4. `provider` in `private.json` is refused with the exact message above.

### 2. New module `builder/api/src/chosen.rs` (crate `voice-api`), declared `pub(crate) mod chosen;` in `lib.rs`

One job: for one assistant, return the guard's providers and the session's subscription flag by the rule above.
Shape (names are settled):

```rust
//! The model provider an assistant's steps run on: Claude Code, or the person's own model server.
pub(crate) const NO_SERVER: &str = "This assistant is set to use a model server, but none is set up for it. Set one up with `voice self-hosted set`, then try again.";

pub(crate) struct Chosen {
    claude: Option<Claude>,
    server: Option<SelfHosted>,
    pub(crate) subscription: bool,
}
impl Chosen {
    /// In the guard's order: Claude Code when it is chosen, then the model server when one is set up.
    pub(crate) fn providers(&self) -> Vec<&dyn Provider>
}
/// `settings` is the caller's message for a server setting that can't be read.
pub(crate) fn choose(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    member: &Member,
    settings: &str,
) -> Result<Chosen, Failure>
```

- Errors map as review.rs maps them today: `find_in` and `check` errors through
  `crate::assistants::claude_message` into `failure(...)`; a `SelfHosted::load` error into `failure(settings)`;
  no server under `"self-hosted"` into `failure(NO_SERVER)`. Use `crate::history::failure` (as review.rs does).
- On the Claude Code path keep today's order: find, check, then load the server.
- Keep the file small and readable top to bottom. No new dependencies.

### 3. `builder/api/src/review.rs`

In each of the four functions, replace the block from `let claude = claude::find_in(...)` through
`let guard = Guard::new(guard::providers(&claude, server.as_ref()), ...)` with:

```rust
let chosen = chosen::choose(home, path, fallbacks, &member, REVIEW_SETTINGS)?;
let guard = Guard::new(
    chosen.providers(),
    Ceilings::for_member(&member).map_err(|_| failure(REVIEW_SETTINGS))?,
);
```

and replace every `ready.subscription` with `chosen.subscription`. Keep every other line and its order (the
`Filters::compile` before it, the consent re-check after `open`, and so on). Keep `claude::DEFAULT_MODEL` as the
model argument (PG1c changes it; a model server already runs its own model, see `Provider::model`). Drop imports that
become unused. Do not change `weekly.rs`, `ask.rs`, `panels.rs`, `building.rs`, the CLI or `voice-agent`: those are
later cards (PG1b, PG1c).

## Tests in `builder/api/tests/review.rs`, written first and red on an assertion

Add a fake model server to the test file:

- `struct FakeServer`, started with a directory holding one stub script (copy `apply_stub.py`, `refresh_stub.py`,
  `practice_stub.py` or `backtest_stub.py` from `builder/grow/tests/fixtures/` into a new folder
  `<home>/server/`, never into `h.bin`). It binds `TcpListener::bind("127.0.0.1:0")`, non-blocking, and a thread
  accepts connections until the `FakeServer` is dropped (an `Arc<AtomicBool>` checked between accepts, 5 ms sleeps;
  `Drop` sets it and joins the thread).
- For each connection it reads the request as `tests/ask.rs` `model_server_gets_calendar_without_even_checking_claude`
  does (headers to `\r\n\r\n`, then `Content-Length` bytes), asserts the path is `POST /v1/chat/completions`, takes
  `messages[1].content` (the prompt), runs `python3 -I <stub>` with the prompt on stdin, parses the stub's stdout,
  and answers `HTTP/1.1 200 OK` with `Connection: close` and the body
  `{"choices":[{"message":{"content": <the stub's structured_output, serialized as a JSON string>},"finish_reason":"stop"}]}`.
  The stub writes `stdin<n>` beside itself, so `FakeServer::calls()` counts them the way `Home::calls` does.
- Save the server for the assistant with
  `voice_agent::self_hosted::Server::new(&format!("http://{addr}"), "qwen3:8b", false).unwrap().save(&h.path, "wren")`.
- A helper `Home::set_provider(Option<&str>)` reads `member.json` as JSON, sets or removes `"provider"`, and writes it
  back.
- "No `claude` on `PATH`": pass `Some(h.bin.as_os_str())` with no `claude` file in `h.bin`, and `&[]` fallbacks
  (as `Home::draft` already does).
- To prove Claude Code never runs, a Claude Code stub that touches a marker on any invocation:
  `h.stub(false, |s| s.replace("def main():\n", "def main():\n    open(os.path.join(HERE, 'ran'), 'w').close()\n"))`,
  then assert `!h.bin.join("ran").exists()`.

The tests (one `#[test]` each, each taking the `CASES` lock like its neighbours):

1. **The model server runs the whole loop with no Claude Code**, once with `provider` `"self-hosted"` and once with no
   field (two homes, or a loop): `built()`, `keep()`, the server on `refresh_stub.py`, `draft()` gives a change and
   `spend.usage` is `None`; `approve(id, true)`; a new server on `apply_stub.py`, `apply()` returns `kept == true`
   with `reason == text::KEEP_REASON` and `decisions.md` changed. Each server got at least one call.
2. **A practice round on the model server with no Claude Code**: `practice_tables()`, the server on
   `practice_stub.py`, `provider` absent, `practice()` returns `Some(round)` and the server got exactly 1 call.
3. **A backtest on the model server with no Claude Code**: keep 30 tests (`voice_build::build::MIN_HELD`) the way
   `builder/grow/tests/backtest.rs` `keep_tests` does (through `keep_answer_in` or `voice_grow::keep`, invented
   text), `built()`, the server on `backtest_stub.py`, `provider` `"self-hosted"`; `backtest_refresh_in(...)` is `Ok`
   and the server got at least one call.
4. **Chosen model server: Claude Code is never found or run**: `provider` `"self-hosted"`, the marker stub in
   `h.bin` (so `claude` IS on `PATH`), a server on `refresh_stub.py`: `draft()` succeeds, the server got calls,
   `h.bin/ran` does not exist and `h.calls() == 0`.
5. **No server for a chosen model server**: `provider` `"self-hosted"`, the marker stub in `h.bin`, no server saved:
   each of draft, backtest, practice and apply (apply after a change was drafted and approved under Claude Code, then
   the field set) is refused with exactly `NO_SERVER`'s text (copy it into the test as a `const`, as the file does
   for its other messages), with no call and no `ran` marker.
6. **Chosen Claude Code is not replaced by the server**: `provider` `"claude-code"`, no `claude` on `PATH`, a server
   saved: `draft()` is refused with the same message the existing tests get for Claude Code not found (read it from
   `voice_agent::text::NOT_INSTALLED` mapped the way the app maps it; if that is the text itself, assert it), and
   the server got 0 calls.
7. **No field, Claude Code found: Claude Code still drafts**, with a server saved: `draft()` succeeds, `h.calls() >= 1`
   and the server got 0 calls (Claude Code is first in the guard's order).
8. **An unknown provider is refused before any call**: `provider` `"openai"`, the marker stub on `PATH`, a server
   saved: `draft()` is refused with the file's `FIND` message, no server call, no `ran` marker.

Every existing test in the file stays unchanged and green.

## Checks before you stop

Run and make green, from the repo root:

```
cargo fmt --check
cargo test --locked -p voice-core member
cargo test --locked -p voice-api --test review
cargo test --locked -p voice-api --features claude-subscription --test review
cargo clippy --all-targets --locked -- -D warnings
```

If the sandbox stops a command (no network, a cache it can't write), say which one and what it printed; do not work
around it. Commit nothing; leave the changes in the worktree. Reply with: the files changed, the red you saw for each
new test before the code (the assertion line), and each command's result.

## Never

- Never give a provider tools, and never send a brief anywhere but through `Guard::call`.
- Never change what a Claude Code user sees or what Claude Code is sent.
- Never a real person's name or data in a test or message.
