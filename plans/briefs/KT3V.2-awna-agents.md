# KT3V.2: Voice builds the print-mode argv and reads the reply stream with awna-agents

Card: KT3V.2 (plan KT § Phase 3, 3V). Branch `lane-v1/KT3V.2`, off `origin/main` `9c98a65` (KT3V.3 landed: Rust
1.99.0 is pinned and `awna-keystore` is already a git dependency of `builder/save`). Kit tag `awna-agents-v0.1.0`
(commit `e5aa120055892a0ba89fd5ea8497fbb018fe9fc6` on `https://github.com/awna-ai/kit`), already in Cargo's cache.

## Why

`builder/agent/src/claude.rs` builds the `claude -p` argument list by hand in `Claude::call` and reads the
`stream-json` output with its own parser in `judge`. The kit's `awna-agents` crate holds the same two pieces, reviewed
once for every app: `print::Flags::argv()` and `print::stream::summarize()`, which returns raw facts in a `Summary`.
This slice moves Voice onto them. Voice keeps its own policy: a reply is void when any non-blank line is not a JSON
object, its outcomes, its text, its ledger.

## What changes on purpose (and nothing else)

1. A token count above `awna_agents::TOKENS_MAX` (10^12) in the reply's `usage` now reads as 0 (the kit's bound).
2. A `total_cost_usd` above `awna_agents::COST_MAX` ($100,000) now reads as no reported cost, so the ledger counts
   the budget when one was set (`cost_from: "budget"`), as for a missing cost today.
3. An option value that starts with `-` (the system prompt is the only one Voice does not fix) is passed as one
   argument, `--system-prompt=<value>`, instead of two.
4. An argument holding a NUL character is refused before anything starts or spends, with `text::FAILED`. Today the
   spawn itself would fail on it.

Everything else is unchanged: the argv for every call `tests/call.rs` checks, the order, every outcome, plan value,
message, usage and cost the existing tests pin.

## Step 1: red

Add these tests to `builder/agent/tests/call.rs`, each with invented values only, using the file's existing stub
helpers (`reply_with`, `failing`, `refused`, the `Stub` and `Scratch` types; read the file first and follow its
style):

- `token_counts_past_the_kit_bound_count_as_zero`: a successful reply whose `usage.input_tokens` is
  `1_000_000_000_001` and `output_tokens` is `7`; the ledger line has `input_tokens` 0 and `output_tokens` 7.
- `a_cost_past_the_kit_bound_counts_the_budget`: a successful reply with `total_cost_usd: 100000.01` and a budget
  set; the ledger line's `cost_from` is `"budget"` and its cost is the budget.
- `a_system_prompt_that_starts_with_a_dash_is_one_argument`: a call whose system prompt is `-invented rules`; the
  stub's recorded argv holds `--system-prompt=-invented rules` and no separate `-invented rules` argument.
- `a_nul_in_the_system_prompt_is_refused_before_anything_runs`: a system prompt holding `\0`; the call fails with
  `text::FAILED`, the stub never ran, and the ledger has no line for it (follow `bad_calls_are_refused_before_anything_runs`).

If `check_brief` already refuses a NUL in the system prompt (read it), the fourth test is already green: keep it, say
so in your summary, and add the NUL to the JSON schema text instead if the schema is not checked, so the test covers
the new refusal. Run `cargo test --locked -p voice-agent --test call -- --test-threads=2` and record which tests
fail on the old code and why.

## Step 2: green

1. **Dependency.** `builder/agent/Cargo.toml`: add
   `awna-agents = { git = "https://github.com/awna-ai/kit", tag = "awna-agents-v0.1.0" }`. Then
   `cargo update --offline -p awna-agents`. `git diff Cargo.lock` must show only `awna-agents` added at commit
   `e5aa120` and `voice-agent`'s dependency list. `awna-keystore` stays at its own tag and commit `20afd4c`: if Cargo
   refuses two revisions of the same repository, or moves `awna-keystore`, stop and report; change nothing else.
2. **The argv, in `Claude::call`.** Build it with `awna_agents::print::Flags`, before `self.launch(...)` and before
   `session.start(...)`, so a refused argv spends nothing:

   ```rust
   let argv = Flags {
       system_prompt: Some(call.system.to_owned()),
       model: Some(call.model.to_owned()),
       safe_mode: true,
       no_session_persistence: true,
       tools: Some(String::new()),
       output: Output::StreamJson,
       json_schema: Some(call.schema.to_string()),
       strict_mcp_config: true,
       mcp_config: Some(r#"{"mcpServers":{}}"#.to_owned()),
       permission_mode: Some("dontAsk".to_owned()),
       max_budget_usd: budget,
       ..Flags::default()
   }
   .argv()
   .map_err(|_| invalid(text::FAILED))?;
   ```

   `budget` comes from `started.budget()` today, which needs `session.start` first. Reorder only as far as needed:
   build the `Flags` (and call `argv()`) once with `max_budget_usd: None` before launching and starting, to refuse
   a bad value early; after `session.start`, set `max_budget_usd` from the budget and call `argv()` again (it cannot
   fail then, since the budget is finite and non-negative; map an error to `text::FAILED` anyway and finish the
   session as `"error"`, never `expect`). The prompt stays on stdin (`prompt: None`). Pass the strings to
   `self.command(...)`: change its `args` parameter to `&[impl AsRef<OsStr>]` or collect `&str`s, whichever keeps
   every other caller unchanged. Delete the hand-written list and the separate `--max-budget-usd` push.
3. **The reply, in `judge`.** Keep `Ran::NotStarted`, `Stopped` and `CutOff` exactly as they are. For
   `Ran::Finished`, replace the line loop with `let summary = awna_agents::print::stream::summarize(&stdout);` and:
   - `plan`: `Some("rejected")` when `summary.rate_limit.rejected`, else `Some("allowed_warning")` when
     `summary.rate_limit.warned`, else `None`.
   - the reply: `summary.result` only when `summary.non_json_lines == 0`; otherwise there is no reply (Voice's own
     rule: any line that is not a JSON object voids it).
   - `usage`: from the reply's `spend` (`ResultLine::spend`, never `summary.spend`), its `usage` tokens mapped
     `input → input_tokens`, `output → output_tokens`, `cache_write → cache_creation_input_tokens`,
     `cache_read → cache_read_input_tokens`; zeros when there is no reply, spend or usage.
   - `cost`: the reply's `spend.cost_usd` (the kit already drops a non-finite, negative or over-bound cost).
   - the signed-out checks use `result.text` with `result.is_error == Some(true)`, exactly as today; the
     `!status.success() || is_error != Some(false)` rule and the `structured_output` object-or-array rule stay.
   Delete `count` and `usage_of` once nothing uses them. Keep `signed_out`, `valid_model`, `valid_version`,
   `opens_with_slash`.
4. Nothing else in `claude.rs` changes: the sign-in, status and version calls (`ask`) are not print-mode calls.
5. **Docs.** `.ai/PROJECT.md`'s `builder/agent/` row: add that the print-mode argv and the reply stream are read with
   `awna-agents` pinned at `awna-agents-v0.1.0`. One clause, nothing else.

## Step 3: checks

All green, at most 2 test threads: `cargo fmt --check`; `cargo test --locked -p voice-agent -- --test-threads=2`;
`cargo test --locked -p voice-agent --features claude-subscription -- --test-threads=2`;
`cargo clippy --all-targets --locked -- -D warnings`. Every existing test in `builder/agent/tests/call.rs` and
`plan.rs` must pass unchanged; if one fails, the port is wrong, never the test. Tests that need a local socket may
fail in your sandbox with `Operation not permitted`: name them, the reviewer runs them.

Do not run `scripts/ci-local.sh`, any installer, or the real `claude`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md` (process spawning and a new dependency).
- The repo is public: no real person's name, handle or data, and no app, lane or card name in code, comments or
  tests beyond what the files already say. `AGENTS.md` holds.
- Never put a prompt, a key or a reply's text in an error, a test name or a panic message.
- Do not edit `.ai/handoffs/**` or any brief. Commit nothing; leave the changes in the working tree.
- Summarise: files changed, the red result per test, the green runs, and the `Cargo.lock` diff one line per package.
