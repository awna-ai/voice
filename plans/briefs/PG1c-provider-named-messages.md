# PG1c: the CLI's model default and every model-step message come from the provider

Card PG1c (plan PG, step PG1, split 2026-12-10; PG1a landed at `f52669b1`, PG1b at `016c5fd6`). Worktree: this repo,
branch `lane-v1/PG1c`, off `origin/main`. Read `AGENTS.md` first and follow it (no real people, invented fixtures
only, no fixed paths).

Skills to follow, read each before you start:
- `~/.codex/skills/tdd-skill/SKILL.md`: red first, on an assertion, then green.
- `~/.codex/skills/code-quality/SKILL.md`: match the surrounding code, keep the change minimal.
- `~/.codex/skills/plain-language/SKILL.md`: every message you touch is read by a non-technical person.
- `~/.codex/skills/project-config/SKILL.md`: how this repo builds and tests (`cargo test --locked -p <crate>`).

## What changes, in one paragraph

PG1a and PG1b made every model step run on the provider an assistant's `member.json` names
(`builder/agent/src/chosen.rs`): Claude Code, or the person's own model server. Two things still assume Claude Code.
(1) The CLI's `--model` flags default to `voice_agent::claude::DEFAULT_MODEL` ("sonnet"), and the app's model steps
pass that same constant, so a model-server user's build records "sonnet" for work their server did. (2) The messages a
person reads after a model step say "Claude" ("Claude's draft didn't fit twice…") even when the model server did the
work, and the spend line after a CLI step says "as Claude Code estimates it". After this change both come from the
provider. **Nothing a Claude Code user sees changes: every existing expected string in every existing test stays
byte for byte as it is.** That is the test of "unchanged"; never edit an expected string in an existing test (you may
change only how a test calls a function whose signature you changed).

## Decisions (settled; do not change them)

### D1. Two new required methods on `Provider` (`builder/agent/src/provider.rs`)

```rust
    /// The short name a message gives it as the one that did the work, written to sit mid-sentence:
    /// `Claude`, `your model server`. Use `text::sentence_start` at the start of a sentence.
    fn short_name(&self) -> &'static str;
    /// The model it runs when the person names none: Claude Code's default, or the model the
    /// server was set up with.
    fn default_model(&self) -> &str;
```

- `Claude` (`builder/agent/src/claude.rs`): `short_name` returns a new `pub const SHORT_NAME: &str = "Claude";`
  beside `AGENT_NAME`; `default_model` returns `DEFAULT_MODEL`.
- `SelfHosted` (`builder/agent/src/self_hosted.rs`): `short_name` returns a new
  `pub const SHORT_NAME: &str = "your model server";`; `default_model` returns its server's model
  (`self.server.model()`).
- Every other `impl Provider` (test fakes in `builder/**/tests/`, `builder/test-support`) gets both methods; a fake
  returns `"the test model"` and its existing model string.
- Add to `builder/agent/src/text.rs`: `pub fn sentence_start(words: &str) -> String`, which upper-cases the first
  character only (`"your model server"` → `"Your model server"`, `"Claude"` stays `"Claude"`), with a unit test.
- `Chosen` (`builder/agent/src/chosen.rs`) gains `pub fn default_model(&self) -> &str` and
  `pub fn short_name(&self) -> &'static str`, both from the first provider in `providers()` order (Claude Code when
  it is chosen, else the server). `Chosen` always holds at least one provider (`choose_with` never builds an empty
  one); keep that invariant and say it in a doc comment; no `Option`, no panic path reachable from input.

### D2. The model default

- `builder/cli/src/main.rs`: each `--model` flag that has `default_value = voice_agent::claude::DEFAULT_MODEL` (the
  `build`, interview draft, `refresh propose`, `refresh backtest` and `refresh apply` commands; find them all with
  `grep -n DEFAULT_MODEL builder/cli/src/main.rs`) becomes `model: Option<String>` with no default. Each command
  resolves it right after its `chosen::choose(...)` call:
  `let model = model.unwrap_or_else(|| chosen.default_model().to_owned());`. Thread the resolved `String` where the
  old one went; `refresh_draft`'s closure shape may change to receive it.
- Help text for those flags (doc comments), replacing "The Claude model to draft with." and the like, and giving the
  `build` and interview flags a doc comment where they have none:
  `/// The model to <verb> with. Default: the one your assistant's provider uses.`
  with `<verb>` = `build`, `draft`, `backtest`, `test`, `draft` (interview) as each command does today.
- The app's model steps (`builder/api/src/review.rs` four calls, `builder/api/src/ask.rs`,
  `builder/api/src/building.rs` three uses, `builder/panel-runner/src/turns.rs`) pass the chosen provider's
  `default_model()` in place of `claude::DEFAULT_MODEL`, from the `Chosen` each of them already builds (in panels,
  each seat's own). For a Claude Code user the value is the same "sonnet", so nothing changes for them.
- After this, `claude::DEFAULT_MODEL` is used only inside `claude.rs` (its `default_model`) and in tests. Do not
  remove the constant.

### D3. Messages name the provider that did the work

The provider that did the work is the one the step's guard routes to: `guard.route(sources)` with the step's own
sources (`Guard::route` in `builder/agent/src/guard.rs` is deterministic for a given guard and sources). Where a
message is built with no guard in reach but a `Chosen` is, use `chosen.short_name()`.

Change exactly these, and nothing else that names Claude:

| Where | Today | After (Claude Code user sees the same words) |
|---|---|---|
| `builder/build/src/build.rs` `Asker` | `misfit: fn(&str, &str, usize) -> String` | `misfit: fn(who: &str, what: &str, problem: &str, times: usize) -> String`; `Asker` passes `guard.route(sources)?.short_name()` (route once where the misfit is built; a route error there is returned as it is today) |
| `builder/build/src/text.rs` `misfit`, `MISFIT_PROBLEM`, `MISFIT_AGAIN_END` | "…: Claude's answer didn't fit twice…", "…and Claude's answers that didn't fit are saved privately…" | the same sentences with `{who}` in place of `Claude` |
| `builder/build/src/text.rs` `is_misfit` | matches fixed suffixes | still matches only the build's fixed sentences: accept `MISFIT_END`, or the "again" ending built with `claude::SHORT_NAME` or `self_hosted::SHORT_NAME`, and nothing else. Keep its `!control` check. It is an allowlist for what reaches the app, so never loosen it to a pattern |
| `builder/build/src/text.rs` `draft_failed` | "Claude drafted interview questions that didn't fit the form twice … try another model with --model." | takes `who`: `"{Who} drafted interview questions…"` with `sentence_start`. Its last sentence names the fix that works for that provider: for Claude Code, today's words; for the model server, "Try again; if it keeps happening, set your model server up with another model (voice self-hosted set)." (a model server ignores `--model`). Pick by comparing `who` with the two `SHORT_NAME`s; any other name gets "Try again." only |
| `builder/build/src/interview.rs` | calls `draft_failed(&problem)` | passes the short name its guard routes the interview's sources to |
| `builder/grow/src/text.rs` `refresh_misfit`, `apply_misfit`, `backtest_misfit` | "{what}: Claude's draft / answers didn't fit twice…" | take `who` first (the new `Asker` signature) and write `{who}` in place of `Claude` |
| `builder/grow/src/text.rs` `BACKTEST_LONG` | "…and nothing was sent to Claude." | becomes `pub fn backtest_long(who: &str) -> String` with `{who}` there; its caller has the guard |
| `builder/api/src/review.rs` `REFRESH_FAILED`, `PRACTICE_FAILED` | "Claude's draft…", "Claude's practice questions…" | functions of `who` (`{Who}` at the sentence start via `sentence_start`), the caller passing the `Chosen` short name it already has |
| `builder/api/src/building.rs` the interview-draft failure ("Claude drafted questions that didn't fit, twice…") | constant | a function of `who`, same way |
| `builder/cli/src/main.rs` `closing_spend` | `text::spend(...)` "…as Claude Code estimates it." when not on a subscription | when the chosen provider is not Claude Code (`!chosen.uses_claude()`), print a new `voice_agent::text::SPEND_OWN_SERVER`: `"Your model server runs on your own machines, so this step cost nothing in fees."` Pass what it needs from each caller; Claude Code users keep today's two lines |
| `--model` help | "The Claude model to …" | D2's text |

Leave these as they are (they are about Claude Code itself, about where history comes from, or are PG1d's, PG5's or
PG6's): every message in `builder/agent/src/text.rs` other than the new ones (install, sign-in, sandbox, plan and
subscription, the spending limit "as Claude Code estimates it", which only Claude Code spends against); `ask/text.rs`
`said`, which already names each provider; `build/src/draft.rs`'s measurements entries, which already do;
`REPORT_STRENGTHEN_TIME`; everything about Claude Code history, the claude.ai export, turning an assistant on in
Claude Code, the `Connect Claude` page name, the CLI's `about` line; and the whole UI (`builder/ui`), which is PG1d's.
If you find another message, printed after a model step, that says Claude where the model server could have done the
work, list it in your report with file and line; do not change it.

## Tests first (red on an assertion, then green)

Add, before the code, and run each red:
1. `builder/agent`: `SelfHosted`'s `short_name` is `"your model server"` and `default_model` is the model it was set
   up with; `Claude`'s are `"Claude"` and `"sonnet"`; `Chosen::default_model` and `short_name` with the server
   chosen give the server's, and with Claude Code chosen give Claude Code's (use `choose_with` and a `find` closure,
   as the existing chosen tests do); `sentence_start`.
2. `builder/build/src/text.rs` unit tests: `misfit` with `self_hosted::SHORT_NAME` says "your model server's answer"
   and never "Claude"; `is_misfit` accepts the once and again forms for both short names, and refuses the again
   form built with any other name (for example `"someone else"`) and every message it refuses today;
   `draft_failed` for the server says "Your model server drafted" and "voice self-hosted set", never "--model".
3. `builder/grow`: one test per misfit function with the server's short name (no "Claude" in the message), and one
   end-to-end test where a model-server-only guard (the fake model server pattern already in `builder/api/tests`
   or `builder/grow/tests`, with no `claude` on `PATH`) returns a reply that doesn't fit twice to `refresh propose`,
   and the error says "your model server's draft didn't fit twice".
4. `builder/api/tests`: the review refresh failure for a model-server assistant says "Your model server's draft";
   for a model-server assistant, `review.rs`'s draft records the server's model, not "sonnet", wherever the stored
   draft or ledger line records a model (find where with `grep -rn model builder/grow/src/store.rs
   builder/agent/src/ledger.rs`; if nothing a test can read records the model passed in, say so in your report and
   test D2 through `Chosen::default_model` only).
5. `builder/cli/tests` (or the CLI's own test module, matching what exists): `voice refresh propose --help` shows
   "Default: the one your assistant's provider uses" and not "Claude model"; parsing `refresh propose <dir>` with
   no `--model` gives `None`.
6. Every existing test passes with its expected strings untouched.

Then a mutation check per claim: for D2, make `Chosen::default_model` return `claude::DEFAULT_MODEL` always and show a
test goes red; for D3, make `Asker` pass `"Claude"` always and show a test goes red; restore each by hand. Note each
in your report.

## Verify, then report

Run, from the repo root, and paste the summary lines: `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked -p voice-agent -p voice-build -p
voice-grow -p voice-api -p voice-panel-runner -p voice-cli` (read the real package names from each `Cargo.toml`).
Tests that bind a socket may fail inside your sandbox: say which, and I run them outside.

Commit in two commits with `git commit -F <file>`: first the tests
(`tests: PG1c, the model default and model-step messages come from the provider (written by Codex) (lane: V1)`),
then the code (`cli, api: PG1c, the model default and model-step messages come from the provider (written by Codex)
(lane: V1)`). No AI trailer. If the sandbox refuses the commit, leave the changes staged and say so.

Your report: the files changed, each decision's tests (name, red output line, green), the mutation results, any
message you listed under D3's last paragraph, and anything you could not do.

## Fix-up 1 (the Verifier's must-fixes and should-fixes, and the security review's low)

The first pass found that the app names the first chosen provider, not the one the step was routed to. With Claude
Code chosen, a model server also set up, and the step's sources kept to the person's own machines (`voice ceilings
set … local-only`), `Guard::route` sends the step to the server, but `Chosen::short_name()` says "Claude". D3 was
wrong to allow `Chosen::short_name()` here; every message names the routed provider. Do all of these, tests first
(red on an assertion, then green), and keep every existing expected string as it is:

1. **Must-fix.** `builder/api/src/review.rs` (`draft_refresh_in`, `backtest_refresh_in`: sources
   `voice_build::build::SOURCES`; `practice_draft_in`: `voice_build::interview::SOURCES`) and
   `builder/api/src/building.rs` (`draft_interview_in`: `interview::SOURCES`) take `who` from
   `guard.route(<that step's sources>)` on the guard each already builds, not from `chosen.short_name()`. If the route
   itself fails there, return the route's own error through the same `call_failure` path the step's call would have
   taken (it is the same error the call returns). Then remove `Chosen::short_name()` from both `voice_agent::chosen`
   and `builder/api/src/chosen.rs` if nothing else uses it (grep first; keep it if something does).
2. **The mixed case, tested.** One test in `builder/build` (interview draft) and one in `builder/grow` (backtest's
   too-long message, `backtest_long`) with a guard of two fake providers: the first with `Reach::Anthropic` and
   `short_name` `"Claude"`, the second with `Reach::OwnMachines` and `short_name` `"your model server"`, and ceilings
   that keep the step's sources local only, so the step routes to the second. Each message must name
   "your model server" / "Your model server", never Claude. Use the existing fake-provider patterns in those crates'
   tests. For `builder/api`, add one test for `draft_interview_in` or `draft_refresh_in` in the same mixed setup only
   if the api tests already have a way to put a stub `claude` on `PATH` (PG1b's spend test does); otherwise say so.
3. **A misleading test.** `builder/api/tests/review.rs` `model_server_refresh_records_its_configured_model` stays
   green whatever the default model is (the ledger records `provider.model(asked)`). Delete it.
4. **The CLI's `--model` resolution, tested.** Pull the five `model.unwrap_or_else(|| chosen.default_model().to_owned())`
   lines into one `fn model_or_default(model: Option<String>, chosen: &voice_agent::chosen::Chosen) -> String` in
   `builder/cli/src/main.rs`, and unit-test it in the CLI's own test module: an explicit model wins; with none, a
   server-only `Chosen` (from `voice_agent::chosen::choose_with` with a saved self-hosted setting and a `find` closure
   returning `NOT_INSTALLED`, as `builder/agent/tests/chosen.rs` does) gives the server's model.
5. **`generated_by` in decisions.md** (`builder/build/src/draft.rs`, the `generated_by: ` line). When `built.by` is
   empty or names only `claude-code`, keep today's line byte for byte. Otherwise write
   `generated_by: voice build (counts) and distillation by <who> over labelled records (paraphrase only)`, where
   `<who>` joins with " and ", in `built.by`'s order and without repeats: `claude-code` → `Claude Code`,
   `self-hosted` → `a model server on the person's own machines`, any other id as it is. Test: a server-only build
   and a mixed one; the existing Claude Code expectations stay.
6. **A panel turn on a server seat.** `builder/panel-runner/src/turns.rs` maps any unrecognised error to
   `agent_text::FAILED` ("Claude Code couldn't finish this step…"). When the seat's `Chosen` has no Claude Code
   (`!uses_claude()`), map it to a new `voice_agent::text::SERVER_FAILED`:
   `"Your model server couldn't finish this step. Check it's running and answers, then try again."`, and let
   `turn_error` pass that constant through as it passes `FAILED`. Test it with a server-only seat whose fake server
   returns an error the runner doesn't recognise.

Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and the tests of the crates you touched.
Commit as one commit, `git commit -F <file>`, subject
`api, build, cli: PG1c fix-up 1, every message names the routed provider (written by Codex) (lane: V1)`, with a body
listing the six items. If the sandbox refuses the commit, leave the changes in the working tree and say so. Report as
before: files, each item's test (red line, green), anything you could not do.

## Fix-up 2 (the repeat Verifier's should-fixes)

1. **Route only on failure.** In `builder/api/src/review.rs` (`draft_refresh_in`, `backtest_refresh_in`,
   `practice_draft_in`) and `builder/api/src/building.rs` (`draft_interview_in`), fix-up 1 calls `guard.route(...)`
   before the step runs, so a route failure is now reported up front: a Claude-only assistant with crew-folder kept
   local and no new cases used to get `Ok(change: None)` and now gets the kept-home error. Move the route into the
   failure path: the `who` is worked out only when a failure message is built, as
   `guard.route(<same sources>).map_or(voice_agent::claude::SHORT_NAME, |p| p.short_name())` (when the route fails,
   the step's own error is that route error, which `call_failure` passes through, so the fallback name is never
   shown). In `practice_draft_in`, make `failed` a small closure used at its three sites. Test: the case above (a
   Claude Code assistant whose step sources are kept local, and nothing new to draft) returns what it returned at
   `af430b39`, if the api tests can set that up (a stub `claude` on `PATH`, as PG1b's spend test does); otherwise
   say so.
2. **Panel turns name the routed provider.** In `builder/panel-runner/src/turns.rs`, choose `SERVER_TURN_FAILED`
   when the guard routes the turn (`SOURCES`) to a provider that is not Claude Code (`id() != claude::AGENT_ID`),
   not by `uses_claude()`. Add a test with a guard of a fake Claude-Code-id provider (reach Anthropic) whose unknown
   error must still read `agent_text::FAILED`, and keep the server-seat test.
3. **Coverage for the other three api sites:** if item 1's stub-`claude` setup exists, add one mixed test each for
   `backtest_refresh_in`, `practice_draft_in` and `draft_interview_in` (Claude Code chosen, model server set up, the
   step's sources local only, the reply doesn't fit twice: the message names "Your model server"). If it does not
   exist, skip this and say so.

Same checks as before (`cargo fmt --check`, clippy `-D warnings`, the touched crates' tests). One commit, subject
`api, panel-runner: PG1c fix-up 2, route only on failure and name a panel turn's routed provider (written by Codex)
(lane: V1)`. If the sandbox refuses the commit, leave the changes in the working tree and say so.
