# PG2d brief: the app shows and changes your command provider

Card PG2d (plan PG § PG2, split from PG2). Worktree: this one, branch `lane-v1/PG2d`, off voice `main` `3833b8a1`.
Read `AGENTS.md`, `.ai/PROJECT.md` and `.ai/SECURITY.md` first, then the PG2a, PG2b and PG2c records at the top of
`.ai/handoffs/persona-builder.md`. Skills to follow (read each before you start):
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/frontend/SKILL.md`, `~/.codex/skills/tabler-ui/SKILL.md`,
`~/.codex/skills/design-guide/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`.

This is a public repo: invented fixtures only, no real person, no fixed home paths in tests.

## What exists (landed)

- `member.json`'s `provider` may be `"command"`; `builder/api/src/provider_setting.rs` `set_after` already accepts
  `ProviderKind::Command` and refuses it with `SET_UP_COMMAND` when no `command.json` is saved. Writing the field
  needs no change.
- `voice_agent::command::OwnCommand::{load, argv, model, reach, consented_on}` read the saved command without
  running it. `reach()` returns `voice_agent::provider::Reach` (`OwnMachines`, `ThirdParty`; `Anthropic` never comes
  from a command).
- The app's card is `builder/ui/src/screens/connect/ProviderChoice.vue` with tests in `ProviderChoice.test.ts`. It
  has two radios (Claude Code, Your model server). A chosen `command` today selects neither radio (PG2b's nit). The
  API's `ProviderSetting` (`builder/api/src/dto.rs`) carries `chosen`, `inUse` and `server` only.
- The CLI sets a command up: `voice provider command set <member_dir> --model <name> --reach
  <own-machines|third-party> [--env <NAME>]... [--agree] -- <program> [<argument>...]`.

## The decisions (all settled; do not re-decide)

1. **DTO** (`builder/api/src/dto.rs`), next to `ServerSummary`, same derives and `#[ts(export)]`:
   ```rust
   pub enum CommandReach { OwnMachines, ThirdParty }   // serde/ts: "own-machines" | "third-party" (kebab-case, like ProviderKind)
   pub struct CommandSummary {
       pub program: String,              // argv[0] only, the absolute program path. NEVER the arguments, never env names.
       pub model: String,
       pub reach: CommandReach,
       pub consented_on: Option<String>, // camelCase consentedOn; Some only for third-party
   }
   ```
   `ProviderSetting` gains `pub command: Option<CommandSummary>` after `server`. Regenerate the TS types by running
   `cargo test` (ts-rs writes `builder/ui/src/types/generated/*.ts`) and commit the generated files.
2. **API** (`provider_setting.rs` `show_in`): load `OwnCommand::load(home, &request.slug).ok().flatten()` exactly the
   way `Server::load` is loaded (a damaged file reads as none set up, as a damaged server does), and map it to
   `CommandSummary`. Reach mapping: `Reach::OwnMachines => CommandReach::OwnMachines`, every other value
   `=> CommandReach::ThirdParty` (the conservative wording; no `unreachable!`, no panic). Nothing runs the program;
   no ledger line is written.
3. **The card** (`ProviderChoice.vue`). A third radio after "Your model server", same markup pattern:
   - `value="command"`, label **Your own command**, `:disabled="!setting?.command"`,
     `aria-describedby="provider-command-help"`.
   - With no command set up, the description (id `provider-command-help`) reads exactly:
     `Set up your own command for this assistant first. For now that is done in the terminal, with voice provider command set.`
   - With one set up, the description (id `provider-command-help`) reads exactly, for own-machines:
     `{program}, running {model}. You said it runs on your own computers. Voice can't check that.`
     and for third-party:
     `{program}, running {model}. It sends what it reads to an AI company, which you agreed to on {consentedOn}.`
     (If `consentedOn` is null on a third-party summary, which the backend never sends, drop the clause after
     "company" and end with a full stop: `… It sends what it reads to an AI company.`)
   - Then, only when a command is set up, a second description line in the same label:
     `<span class="form-check-description"><strong>Voice can't make your command tool-less.</strong> It runs as you, with your files, so if it starts an AI agent that can use tools, what a step's records say could lead that agent to read or change your files. Use a command that only answers, or one that keeps its agent to a read-only sandbox.</span>`
     That is `COMMAND_NOT_TOOL_LESS` from `builder/agent/src/text.rs`, word for word. Put it inside the same
     `aria-describedby` target (wrap both description lines in the one element with id `provider-command-help`, or
     give the warning its own id and list both ids in `aria-describedby`). No new colours, no alert box, no icon.
   - `cannotSave` also blocks `pick === 'command' && !setting.command`.
   - `name('command')` stays `your own command`, so saving shows `Saved. {name} now uses your own command.` and the
     "haven't chosen yet" line names it.
   - A chosen `command` now selects the command radio (fixes PG2b's nit).
4. **No other screen changes.** `ConnectClaude.vue` already skips the Claude panel for a chosen command. Update
   every test fixture that builds a `ProviderSetting` (`test-support.ts`, `ConnectClaude.test.ts`,
   `ProviderChoice.test.ts`, any other) to carry `command: null` or a summary, so `vue-tsc` passes.

## Tests first (red, then green)

Write these first, run them, and confirm each fails on its assertion (or on the missing field for the Rust DTO, a
compile red, which is acceptable for the DTO only). Then implement.

- Rust, `builder/api/src/provider_setting_tests.rs`:
  - an own-machines command (invented argv `["/invented/command", "--secret-looking-arg"]`, model
    `invented:small`) shows `command: Some(CommandSummary { program: "/invented/command", model, reach: OwnMachines,
    consented_on: None })`, and the serialised JSON contains neither `--secret-looking-arg` nor any env name;
  - a third-party command with `"consented_on":"2026-01-02"` shows `ThirdParty` and `Some("2026-01-02")`;
  - no `command.json` gives `command: None`; a damaged `command.json` (invalid JSON) gives `command: None` and the
    call still succeeds;
  - none of these writes `runs.jsonl` (as `command_choice_is_shown_without_running_it` checks).
- UI, `ProviderChoice.test.ts` (use the file's existing helpers, invented values):
  - no command: the command radio is disabled and the set-up sentence shows;
  - own-machines and third-party: the exact description sentences above, and the tool-less sentence shows;
    the tool-less sentence does not show with no command;
  - the arguments never render (the fixture summary has none, so assert the description is exactly the sentence);
  - chosen `command` preselects the command radio; `inUse: 'command'` with `chosen: null` shows
    `You haven't chosen yet, so Voice uses your own command for now.`;
  - choosing command and clicking Use this calls `setAssistantProvider` with `{ slug, provider: 'command' }` once and
    announces `Saved. {name} now uses your own command.`;
  - with no command, picking is impossible and Use this stays disabled.

## Checks before you stop

Run and report, with counts:
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked -p voice-api` (it regenerates the TS types; `git status` must then show them changed and
  nothing else unexpected)
- `pnpm -C builder/ui test` and `pnpm -C builder/ui run typecheck`

Do not run `scripts/ci-local.sh` (Claude runs it at the land). Commit if your sandbox allows it, as two commits:
`PG2d red tests: …` then `PG2d: the app shows and chooses your own command (written by Codex) (lane: V1)`, with
messages in a file (`git commit -F`). If git's index lock is refused, leave the changes uncommitted and say so.
Never push. Report: the files changed, the red you saw for each test (the failing assertion), the green counts.
