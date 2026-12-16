# VF68 fix-up 2: the hosted API provider passes its reach to `Session::start`

## Why

VF68 (`b05561d4`, `e27c520b` on this branch) changed `Session::start` in `builder/agent/src/ledger.rs` to take a
`Reach` first: a call on the person's own machines (`Reach::OwnMachines`) skips Claude Code's plan stop and daily
limit, while Claude Code (`Reach::Anthropic`) and third-party providers (`Reach::ThirdParty`) keep both. PG3a then
landed on `main` (`b4dcf8f3`) with a new hosted API provider, `builder/agent/src/hosted.rs`, written against the old
three-argument `start`. After rebasing VF68 onto it, `cargo check --locked -p voice-agent` fails:

```
error[E0061]: this method takes 4 arguments but 3 arguments were supplied
   --> builder/agent/src/hosted.rs:349:31
```

## What to change (decided; do not re-decide)

1. **Test first** (`~/.codex/skills/tdd-skill/SKILL.md`). In `builder/agent/tests/hosted.rs`, add one test,
   `hosted_call_is_refused_past_claude_codes_daily_limit`: seed today's ledger at `Cap::DEFAULT_DAILY_USD` the way
   `listener_runs_past_claude_codes_daily_limit` in `builder/agent/tests/self_hosted.rs` does (`seed_ledger`,
   `spent_line`, `local_day(fixed_time())`; reuse the shared helpers in `builder/agent/tests/common/mod.rs`, adding
   one there only if the hosted tests can't reach it), then call the hosted provider through the same path the other
   hosted tests use. Assert: the call errors with `text::cap_reached(Cap::DEFAULT_DAILY_USD, Cap::DEFAULT_DAILY_USD)`
   (or the exact string the self-hosted/command tests compare against for a refused third-party call), the HTTP
   server received **no** request, and the ledger still holds only the one seeded line. Until step 2 the crate does not
   compile; that compile failure is the red.
2. **The fix:** `hosted.rs` line 349 becomes `session.start(REACH, AGENT_ID, brief.step, &self.hosted.model)?;`,
   using the file's own `pub const REACH: Reach = Reach::ThirdParty;` (line 26), exactly as `self_hosted.rs:466` and
   `claude.rs:812` pass theirs. Nothing else in `hosted.rs` changes.
3. **Mutation check:** temporarily change `hosted.rs`'s `REACH` use in that call to `Reach::OwnMachines`; the new test
   must fail. Restore it. (Back the file up and `cmp` it after restoring; never `git checkout --`.)

## Checks to run (the machine is loaded: two jobs, two test threads)

- `cargo fmt --check`
- `CARGO_BUILD_JOBS=2 cargo test --locked -p voice-agent --test hosted -- --test-threads=2`
- `CARGO_BUILD_JOBS=2 cargo test --locked -p voice-agent --test self_hosted -- --test-threads=2`
- `CARGO_BUILD_JOBS=2 cargo clippy --locked -p voice-agent --all-targets -- -D warnings`

## Rules

- Public repo: invented fixtures only, no real names, no fixed paths. Follow the repo's `AGENTS.md`.
- Never give a provider tools. Change no other file than `builder/agent/src/hosted.rs`,
  `builder/agent/tests/hosted.rs` and, only if needed, `builder/agent/tests/common/mod.rs`.
- Commit once, with the message `VF68 fix-up 2: the hosted API provider passes its reach to Session::start`
  written to a file and committed with `git commit -F`. Include this brief in the commit. Do not push.
- Report the red output, the green output, the mutation result and each check's result.
