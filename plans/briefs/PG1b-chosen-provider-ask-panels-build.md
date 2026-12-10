# PG1b: ask, panels and the build run on the assistant's chosen provider

Card PG1b (plan PG, step PG1, split 2026-12-10; PG1a landed at `f52669b1`). Worktree: this repo, branch
`lane-v1/PG1b`, off `origin/main`. Read `AGENTS.md` first and follow it (no real people, invented fixtures only, no
fixed paths).

Skills to follow, read each before you start:
- `~/.codex/skills/tdd-skill/SKILL.md`: red first, on an assertion, then green.
- `~/.codex/skills/code-quality/SKILL.md`: match the surrounding code, keep the change minimal.
- `~/.codex/skills/security-and-hardening/SKILL.md`: this changes where an assistant's data is sent.
- `~/.codex/skills/project-config/SKILL.md`: how this repo builds and tests (`cargo test --locked -p <crate>`).

## What changes, in one paragraph

PG1a made the growth loop (`builder/api/src/review.rs`) run on the provider an assistant's `member.json` names, through
`builder/api/src/chosen.rs`. Every other model step still runs `claude::find_in` and `claude.check` first, so on a
computer with no Claude Code it fails with "Claude Code not found" even when the assistant is set to, or falls back
to, its model server. After this change the same rule drives: Ask (`builder/api/src/ask.rs`), panels
(`builder/panel-runner/src/turns.rs`, reached through `builder/api/src/panels.rs`), the build and the interview draft
(`builder/api/src/building.rs`: `build_assistant_in`, `draft_interview_in`, `spend_today_in`), and the four CLI
commands that build their own guard (`builder/cli/src/main.rs`: `build`, `interview_draft`, `refresh_draft`,
`refresh_apply`). Nothing changes for a Claude Code user.

## The rule (PG1a's, settled; do not change it)

Read `builder/api/src/chosen.rs` and the `provider` rows in `docs/spec/growth-loop.md`. In short:
`"self-hosted"` loads the server only and never finds, checks or runs Claude Code (no server: refuse with
`chosen::NO_SERVER`'s text); `"claude-code"` is today's behaviour; absent finds Claude Code, and only when `find_in`
returns exactly `Error::Invalid(voice_agent::text::NOT_INSTALLED)` does it fall back to the server (none: today's
not-found message). Any other `find_in` result behaves as `"claude-code"`.

## Code

### 1. Move the rule into `voice_agent`, so the panel runner and the CLI can use it

`builder/panel-runner` and `builder/cli` cannot use `builder/api`'s private module, and the panel runner must not
depend on `voice_api`. Create `builder/agent/src/chosen.rs` (add `pub mod chosen;` to `builder/agent/src/lib.rs`):

```rust
//! The provider one assistant's model steps run on: Claude Code, or the person's own model server.
pub enum Problem {
    /// The model server's settings could not be read.
    Settings(Error),
    /// The assistant is set to its model server and none is set up.
    NoServer,
    /// Claude Code could not be found or checked; the error is `find_in`'s or `check`'s own.
    Claude(Error),
}
impl From<Problem> for Error { /* Settings(e) => e, NoServer => Error::Invalid(text::CHOSEN_NO_SERVER.into()), Claude(e) => e */ }

/// Found, never checked: `check` says whether a chosen Claude Code is ready.
pub struct Chosen { claude: Option<Claude>, server: Option<SelfHosted> }

pub fn choose(home: &Path, path: Option<&OsStr>, fallbacks: &[PathBuf], member: &Member) -> Result<Chosen, Problem>;
impl Chosen {
    /// In the guard's order: Claude Code when it is chosen, then the model server when one is set up.
    pub fn providers(&self) -> Vec<&dyn Provider>;
    /// Checks Claude Code when it is chosen, and returns its subscription flag; `false` when only the server is.
    pub fn check(&self, home: &Path) -> Result<bool, Problem>;
    pub fn uses_claude(&self) -> bool;
    pub fn with_stop(self, stop: Arc<AtomicBool>) -> Self;     // on both, as each provider's own with_stop
    pub fn with_timeout(self, timeout: Duration) -> Self;      // on both
}
```

`choose` is PG1a's `chosen::choose` minus the `claude.check` call (it moves to `Chosen::check`). Move PG1a's
`NO_SERVER` sentence, word for word, to `builder/agent/src/text.rs` as `pub const CHOSEN_NO_SERVER` (the existing
`text::NO_SERVER` is a different sentence: leave it). Keep the module small; do not add anything this brief does not
use.

Then make `builder/api/src/chosen.rs` a thin adapter over it, keeping PG1a's call sites in `review.rs` unchanged:
`choose(home, path, fallbacks, member, settings) -> Result<Chosen, Failure>` calls `voice_agent::chosen::choose` then
`check`, and keeps `providers()`, `subscription` and the `NO_SERVER` name (now `= voice_agent::text::CHOSEN_NO_SERVER`).
Add `find(home, path, fallbacks, member, settings) -> Result<voice_agent::chosen::Chosen, Failure>` (no check) and a
`problem(Problem, settings) -> Failure` mapper: `Settings(_) => failure(settings)`, `NoServer => failure(NO_SERVER)`,
`Claude(e) => failure(&claude_message(e))`. That is exactly PG1a's error mapping today; PG1a's tests in
`builder/api/tests/review.rs` must pass unchanged.

### 2. Ask (`builder/api/src/ask.rs`)

Ask must keep checking Claude Code only when the guard routes the question to it (the test
`model_server_gets_calendar_without_even_checking_claude` pins this). Replace the `find_in` + `SelfHosted::load` +
`guard::providers` lines with `chosen::find(home, path, fallbacks, &member, building::SETTINGS)?` and
`Guard::new(found.providers(), …)`; after `guard.route`, the subscription flag is
`found.check(home).map_err(…)?` when `provider.id() == claude::AGENT_ID`, else `false`, as today.

### 3. Panels (`builder/panel-runner/src/turns.rs`)

Each seat is an assistant with its own `member.json`, so each seat gets its own choice. In `ClaudeTurns::new`, for
each seat, in the loop that already reads the seat's `member.json` for its ceilings:
- `voice_agent::chosen::choose(home, path, fallbacks, &member)`; map `Problem::Settings` to
  `assistant_problem(seat, BAD_SERVER)`, `Problem::NoServer` to `assistant_problem(seat, voice_agent::text::CHOSEN_NO_SERVER)`,
  `Problem::Claude(e)` to `message(e)` (today's mapping for a Claude Code error, not seat-prefixed).
- Check Claude Code at most once per panel: keep an `Option<bool>` of the subscription flag, filled by the first seat
  whose choice `uses_claude()`; a seat that does not use Claude Code gets `false`. The seat's cap is
  `.for_sign_in(that seat's flag)`.
- Apply `with_timeout(Duration::from_secs(600))` to each seat's `Chosen` (today's timeout), and `with_stop` in
  `with_stop`.
- Replace the struct's `claude` and `servers` fields with one `BTreeMap<String, Chosen>`; `turn` builds
  `Guard::new(self.chosen[seat].providers(), self.ceilings.clone())`.
Keep the type's name `ClaudeTurns` (the API and CLI use it; PG1c changes words). Update its doc comments to say
"each seat's chosen provider". Read the member once per seat, not twice.

### 4. The build and the interview (`builder/api/src/building.rs`)

- `build_assistant_in`: `chosen::find(…, &member, SETTINGS)?.with_stop(Arc::clone(&running.stop))`, then
  `check` (mapped with `chosen::problem`) for the subscription flag; the guard takes `providers()`. Everything after
  is unchanged.
- `draft_interview_in`: `chosen::choose(…, &member, SETTINGS)?` as `review.rs` does.
- `spend_today_in`: when the member's `provider_choice` is `Some(ProviderChoice::SelfHosted)`, the flag is `false`
  and Claude Code is never looked for; otherwise unchanged.

### 5. The CLI (`builder/cli/src/main.rs`)

`build`, `interview_draft`, `refresh_draft` and `refresh_apply` each run `claude::find`, `claude.check` and
`SelfHosted::load`. Replace each with `voice_agent::chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)?`
then `.check(&home)?` for the subscription flag (both through `From<Problem> for Error`), and the guard takes
`providers()`. Keep everything else, including `cap_for`.

## Tests first (red on an assertion before the code)

Copy PG1a's fake model server pattern (`builder/api/tests/review.rs`, the `TcpListener` helper and `set_provider`;
note the accepted socket must be set blocking, as PG1a's fix-up found). Every new test runs with a `PATH` that has no
`claude` and no fallback that exists.
1. `builder/api/tests/ask.rs`: with `"provider": "self-hosted"` and with no field, a server answers Ask; with
   `"self-hosted"` and no server, Ask refuses with the `CHOSEN_NO_SERVER` text and the server gets no request.
2. `builder/api/tests/panels.rs` (or `builder/cli/tests/panel.rs`, whichever has the seat fixtures): a two-seat panel
   whose seats are set to `"self-hosted"`, each with its own server, runs a round with no Claude Code; one seat set to
   `"self-hosted"` with no server refuses naming that seat.
3. `builder/api/tests/building.rs`: `draft_interview_in` and `build_assistant_in` run on a server with
   `"self-hosted"`; `spend_today_in` with `"self-hosted"` and a stub Claude Code that reports a subscription reports no
   subscription usage and never runs the stub (use the existing stub helpers there).
4. `builder/cli/tests/interview.rs` or `refresh.rs`: one CLI command (interview draft is enough) runs on a server with
   `"self-hosted"` and no Claude Code.
5. `builder/agent`: unit tests for `Problem`'s `From` mapping and that `check` on a server-only `Chosen` is
   `Ok(false)` without running anything.
Every existing test stays unchanged and passes. Your sandbox may refuse to bind sockets: write the socket tests, run
what you can (`cargo test --locked -p voice-agent`, `cargo build --tests --locked` for the rest), and say plainly which
tests you could not run; I will run them.

## Before you finish

- `cargo fmt`, then `cargo clippy --all-targets --locked -- -D warnings` clean.
- Two commits, messages in files (`git commit -F`), each ending `(written by Codex) (lane: V1)`: first the tests
  (red), then the code (green). No AI trailer, no `Co-Authored-By`.
- Report: files changed, which tests went red first and on what assertion, which tests you ran and which you could
  not, and anything in this brief you could not follow and why.

## Fix-up 1: the Verifier's and the security review's should-fixes

Same worktree and branch (`lane-v1/PG1b`, head `ecfa13ff`). Same skills and rules as above. Tests first where a
behaviour changes. One commit, message in a file, ending `(written by Codex) (lane: V1)`. Do not touch
`docs/spec/growth-loop.md` (I am editing it) or `.ai/`.

1. **Find Claude Code once per panel, not once per seat** (`builder/panel-runner/src/turns.rs`). `claude::find_in`
   runs `ensure_profile`, the backup exclusion and the Keychain read each time; the old code ran it once per panel.
   - `builder/agent/src/claude.rs`: derive `Clone` on `Claude` (its fields are two `PathBuf`s, a `Duration` and an
     `Option<Arc<AtomicBool>>`).
   - `builder/agent/src/chosen.rs`: split `choose` into
     `pub fn choose_with(home: &Path, member: &Member, find: &mut dyn FnMut() -> Result<Claude, Error>) -> Result<Chosen, Problem>`,
     which holds today's body with `find()` in place of `claude::find_in(home, path, fallbacks)`, and `choose`, which
     calls it with `&mut || claude::find_in(home, path, fallbacks)`. `find` is called only when the choice is not
     `"self-hosted"`, exactly where `find_in` is called today.
   - `ClaudeTurns::new`: keep one `Option<Result<Claude, Error>>` for the whole panel; each seat calls `choose_with`
     with a closure that fills it on first use and otherwise returns a clone (`Ok(claude.clone())`, or for an error
     `Error::Invalid(message.clone())` when it is `Error::Invalid(message)`, else `Error::Invalid(voice_agent::text::FAILED.into())`,
     which is what `message()` turns any other error into today).
   - Test (in `builder/panel-runner`, or `builder/api/tests/panels.rs` with the stub `claude` there): a panel of two
     seats with no setting and a stub Claude Code finds it once. If counting finds is not observable from a test
     without new production hooks, say so and skip the test rather than add a hook.
2. **The panel refuses a seat whose `member.json` names another slug** (`ClaudeTurns::new`): after reading the
   member, `if member.slug != *seat` return `assistant_problem(seat, BAD_SETTINGS)`, before `choose_with`. A unit
   test in `turns.rs`'s test module or `builder/api/tests/panels.rs`, whichever can build a mismatched seat.
3. **A mixed panel** (`builder/api/tests/panels.rs`): one seat set to `"self-hosted"` with its own fake server, one
   seat with `"claude-code"` and the stub Claude Code the panel tests already use. Assert the server got only its own
   seat's turns and the stub got the other's. Also tighten `chosen_servers_run_each_panels_seat_without_claude`'s
   fake servers so each one asserts (or records and the test checks) that every prompt it receives belongs to its own
   seat (each seat's prompt names that assistant; read what the prompt holds before choosing the check). Do not
   weaken any existing assertion.
4. **The CLI's `spend`, `limit show` and `limit set` never look for Claude Code for a `"self-hosted"` assistant**
   (`builder/cli/src/main.rs`): change `signed_in_with_subscription(home)` to
   `signed_in_with_subscription(home, member: &Member)`, returning `false` without finding anything when
   `provider_choice(member) == Some(ProviderChoice::SelfHosted)` (add the `use` lines; no fully qualified paths in
   the function bodies). Each of its four callers passes its member; `refresh_draft` drops its own inline
   `provider_choice` check, since the helper now does it. One CLI test: `voice spend` for a `"self-hosted"`
   assistant with a stub `claude` that would report a subscription never runs it (follow the existing `spend` or
   `limit` tests' stubs; if they only run with `--features claude-subscription`, mark it the same way they are).

Run `cargo fmt`, `cargo clippy --all-targets --locked -- -D warnings`, and the tests you can. Report what you changed,
what went red first, and what you could not run.
