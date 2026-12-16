# VF68: Claude Code's spend no longer stops calls to the person's own machines

Card: VF68 (`QBk0JM4j`, board "Persona Builder"). Spec: `~/.flightdeck/projects/voice/handoffs/lane-v.md`
§ *Lane V slices*, VF68. Branch `lane-v1/VF68`, in its own worktree of the voice checkout (you are in it).

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`, and these skills:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.

## The problem

`Session::start` in `builder/agent/src/ledger.rs` refuses a call with `text::PLAN_STOPPED` when today's ledger
holds a plan stop, and with `text::cap_reached(..)` when today's spend reaches the daily limit. It does this for
every provider. Both checks are about Claude Code: the plan stop is Claude Code saying the person's Claude plan is
nearly used up, and the daily limit counts dollars "as Claude Code estimates it" (every limit text in `text.rs`
says so). A call to the person's own model server (`self_hosted.rs`) or to their own command on their own machines
(`command.rs` with reach `own-machines`) costs nothing and is recorded at `cost_usd: 0.0`, yet it is refused once
Claude Code has hit either stop. Since PG1a an assistant can run every step on the server, so a person who hits
Claude Code's stop and switches to their server is refused until tomorrow.

## The decision (settled; do not re-decide)

- A call whose provider's reach is `Reach::OwnMachines` **skips both checks**: the plan stop and the daily limit.
  It still goes on the ledger before it starts, as now, but its `started` line is at `cost_usd: 0.0` with
  `cost_from: "budget"` unchanged, and its `Started::budget()` is `None`.
- A call whose reach is `Reach::Anthropic` (Claude Code) or `Reach::ThirdParty` (a third-party command, and the
  coming hosted API) keeps **both** checks exactly as today. Do not change anything for them.
- A damaged ledger still stops every call, own machines included (the ledger must parse to be rewritten).
- No user-facing text changes.

## What you change

1. `builder/agent/src/ledger.rs`: `Session::start` takes the provider's reach as a new first parameter:
   `pub(crate) fn start(&self, reach: Reach, agent: &str, step: &str, model: &str) -> Result<Started>`
   (`use crate::provider::Reach`). When `reach == Reach::OwnMachines`, skip the plan-stop and budget checks and use
   a budget of `None`; otherwise behave exactly as today. Keep one code path: compute the budget (`None` for own
   machines, else today's checks), then the same line-writing code. Update the doc comment on `start` and the module
   doc (lines 1-7) in one sentence each to say a call on the person's own machines spends nothing and is never
   stopped by Claude Code's plan stop or the daily limit.
2. The three callers pass their reach: `claude.rs` (`REACH`), `self_hosted.rs` (`REACH`), and `command.rs`
   (`self.command.reach()`, the provider's own reach). Nothing else in their call paths changes.
3. `builder/agent/src/provider.rs`: the `Provider` trait's doc says "A call is tool-less, spends against the session's
   daily cap and leaves one ledger line". Make it: "A call is tool-less and leaves one ledger line; one that leaves the
   person's own machines spends against the session's daily cap and stops at Claude Code's plan stop."

## Tests first (red, then green)

Write each test, run it, and see it fail on its assertion before changing the code.

1. `builder/agent/tests/self_hosted.rs`: `listener_stop_and_daily_limit_prevent_requests` asserts the old
   behaviour. Split it: keep the stop half as `listener_stop_prevents_requests` (unchanged assertions), and replace
   the daily-limit half with a new test `listener_runs_past_claude_codes_daily_limit`: seed today's ledger with
   `spent_line(&local_day(fixed_time()), Cap::DEFAULT_DAILY_USD)`, call through
   `Guard::new(vec![&http.provider()], Ceilings::defaults()).call(&session, &call("records", &schema()))`; assert the
   call is `Ok`, the server got exactly one request (use the `HttpServer` helpers already in the file), and the
   ledger has 2 lines, the new one with `agent` `"self-hosted"`, `outcome` `"ok"`, `cost_usd` `0.0`.
2. Same file, `listener_runs_past_claude_codes_plan_stop`: seed today's ledger with a line that carries a plan stop
   (read `parse_line` in `ledger.rs` for which `plan` values stop the day, and copy the shape of `spent_line` in
   `tests/common/mod.rs` with that `plan` and `cost_usd: 0.0`); the server call is `Ok` and reaches the server.
3. Same file, `claude_code_is_still_refused_past_its_daily_limit`: only if no existing test already proves it after
   your change. Check `tests/cap.rs` (`a_call_that_could_pass_the_daily_cap_never_starts`) and `tests/plan.rs`
   (`a_warning_keeps_this_answer_and_stops_the_next_call`); if both still pass unchanged and go through Claude Code's
   `call`, name them in your report instead of adding a test.
4. `builder/agent/src/command.rs` `mod tests`: two tests using the existing `Folder` helper (seed `runs.jsonl` in
   `self.0` for slug `wren` the way the integration tests' `seed_ledger` does, or add a small `seed` method to
   `Folder`): an `own-machines` command runs past a ledger over the default daily limit (call `Ok`, 2 lines, the new
   one `agent` `"command"`); a `third-party` command (with a consent date, as the file's other third-party tests make
   one) is refused with `text::cap_reached(Cap::DEFAULT_DAILY_USD, Cap::DEFAULT_DAILY_USD)` and the ledger keeps only
   the seeded line. Use `Source`s whose default ceiling allows a third party with consent, as the file's existing
   third-party tests do.
5. `builder/agent/src/ledger.rs` has no unit test for `start`; add none there. The tests above cover it.

## Done means

- `cargo fmt --all --check`, `cargo clippy -p voice-agent --all-targets --locked -- -D warnings` and
  `cargo test -p voice-agent --locked` pass (use `--test-threads=2` with `cargo test`; the machine is loaded).
  If a crate other than `voice-agent` calls `Session::start` it fails to compile: fix it the same way and run its
  tests too (`grep -rn '\.start(' builder/*/src`).
- Commit once, message in a file (`git commit -F`), subject `VF68: a call on the person's own machines skips Claude
  Code's plan stop and daily limit`, body two or three plain sentences. Commit this brief with it. No AI trailer.
- Report: files changed, each test's name, the red you saw for each, and the final test counts.

## Never

- Never change behaviour for `Reach::Anthropic` or `Reach::ThirdParty`, or any user-facing text.
- Never add a real person's name, handle or data to any file; invented fixtures only.
- Never push, and never touch any branch but `lane-v1/VF68`.
