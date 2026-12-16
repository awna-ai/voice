# VF68 fix-up 1: the Verifier's two should-fixes

Branch `lane-v1/VF68` (you are in its worktree). VF68's commit `0eb35cef` lets a call on the person's own
machines (`Reach::OwnMachines`) run past Claude Code's plan stop and daily limit (`Session::start` in
`builder/agent/src/ledger.rs`). Read that commit (`git show 0eb35cef`) and `plans/briefs/VF68-own-machines-skip-claude-spend.md`
first, plus `~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/code-quality/SKILL.md`.

## Should-fix 1: `call_failure` hides the own-machines call's real error

`builder/api/src/building.rs` `call_failure` (about line 141) replaces any call error with `cap_reached(..)` whenever
the session's next budget is refused (`session.cap().budget_for(spent).is_err()`). Before VF68 that was true, since
every call was refused. Now a call to the person's model server or own command runs past the limit, and when it
fails for its own reason (server unreachable, stopped, a bad answer, a misfit, the command failed) the person is
told the spending limit is reached instead of what went wrong.

The decision (settled):

1. `Session` (`ledger.rs`) remembers the reach of the last call handed to a provider: a new private field
   `last_reach: Mutex<Option<Reach>>` (initially `None`), a `pub(crate) fn note_reach(&self, reach: Reach)` that
   sets it, and a `pub fn last_call_on_own_machines(&self) -> bool` that is true only when it is
   `Some(Reach::OwnMachines)`. Poisoned locks: recover with `into_inner()`, as `held()` does.
2. `Guard::call` (`builder/agent/src/guard.rs`, about line 157) calls `session.note_reach(provider.reach())` right
   after `route` picks the provider and before `provider.call`, so even an error raised before `Session::start`
   (a stopped server, a seal check) is attributed to the right reach. A routing refusal (`route` returns `Err`) notes
   nothing.
3. `call_failure` skips the cap substitution when `session.last_call_on_own_machines()`: that error then goes down
   the same path as when the limit is not reached (misfit passthrough, `claude_message`, fallback). Everything else
   in `call_failure` stays as it is, including the `Err(_) => failure(LEDGER)` arm.
4. Doc comments: one line on `last_reach`/`note_reach`, one line on `call_failure` saying why own-machines errors
   pass through.

## Should-fix 2: no test shows a damaged ledger stops an own-machines call

`a_damaged_ledger_stops_all_spending` (`builder/agent/tests/cap.rs:146`) goes through Claude Code only.

## Tests first (red, then green)

1. `builder/agent/tests/self_hosted.rs`: `listener_is_stopped_by_a_damaged_ledger`: seed today's `runs.jsonl` with
   one line that is not a ledger line (copy a bad line used in `cap.rs`'s damaged-ledger test), call through
   `Guard::new(vec![&http.provider()], Ceilings::defaults()).call(..)` as the file's other listener tests do; the
   error is `text::ledger_damaged(<the ledger path>)` (see how `cap.rs` builds the expected text) and
   `http.no_request()`. This one is expected to pass at once (the code already holds); say so in your report.
   Prove it can fail: in your report, name the line in `ledger.rs` whose removal would make it fail.
2. `builder/api/src/building.rs` `mod tests`: `call_failure_shows_an_own_machines_error_past_the_daily_limit`. Open a
   session with `Cap::new(20.0, 5.0)` and today's spend at 20.0 (as
   `call_failure_checks_the_next_budget_before_reporting_the_daily_limit` seeds it). Build a tiny fake provider in
   the test (implement `voice_agent::provider::Provider`: `reach()` returns `Reach::OwnMachines`, `call` returns
   `Err(Error::Invalid("Invented server problem.".into()))`, other methods trivial) and call it through
   `voice_agent::guard::Guard::new(vec![&fake], Ceilings::defaults()).call(&session, &brief)` with a brief whose
   sources the default ceilings allow (copy one from the api crate's tests). Then
   `call_failure(error, &session, BUILD_FAILED).message` must not be the `cap_reached` text; with the error above it is
   `BUILD_FAILED` (an unrecognised message falls back) — assert exactly that. Second half of the same test: the same
   fake with `reach()` returning `Reach::Anthropic` gives the `cap_reached` text (behaviour kept for Claude Code).
   If `Guard`, `Provider` or `Brief` are not reachable from `voice-api`'s tests, say so and stop; do not widen any
   visibility beyond what this brief names.
3. The existing `call_failure_checks_the_next_budget_before_reporting_the_daily_limit` and
   `call_failure_shows_only_recognized_build_misfits` stay unchanged and green (their sessions have no noted reach, so
   behaviour is as before).

## Done means

- `cargo fmt --all --check`; `cargo clippy --all-targets --locked -- -D warnings`;
  `cargo test -p voice-agent -p voice-api --locked -- --test-threads=2`. Tests that bind a socket may be denied in
  your sandbox: report which, and do not treat that as a failure of the code.
- Do not commit (your sandbox cannot write the git index). Leave the changes in the worktree, and report: files
  changed, each test's red/green as seen, and anything you could not run.

## Never

- Never change behaviour for Claude Code or third-party calls, or any user-facing text.
- Invented fixtures only; no real person's name or data.
- Never push or touch any other branch.
