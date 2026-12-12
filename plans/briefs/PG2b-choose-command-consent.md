# PG2b brief: choosing your command, and consent for a third party

Card `h10ZpFXS`. Plan PG § PG2 (approved 2026-12-08), split into PG2a to PG2d on 2026-12-11. PG2a landed the
command adapter (`builder/agent/src/command.rs`), which nothing chooses yet. This slice lets an assistant's
`member.json` choose it, and lets the person declare a third-party reach with a dated consent that the privacy
guard reads. The CLI to set a command up is PG2c; the app card is PG2d. Branch `lane-v1/PG2b`, worktree
`.claude/worktrees/lane-v1-PG2b`.

## Read first

- `AGENTS.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md` in this repo. Public repo: invented fixtures only, no real
  person, no fixed paths.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`.
- `builder/agent/src/guard.rs` (`allows`, `Sealed::check`, `Guard::route`), `builder/agent/src/provider.rs`,
  `builder/agent/src/chosen.rs`, `builder/agent/src/command.rs` (`OwnCommand`, `Saved`, `CommandProvider`),
  `builder/core/src/member.rs` (`ProviderChoice`, `provider_choice`, `validate_config`),
  `builder/api/src/provider_setting.rs`, `builder/api/src/chosen.rs`, `builder/api/src/dto.rs` (`ProviderKind`),
  `builder/cli/src/provider.rs`, `builder/agent/src/text.rs`.

## Locked decisions (do not re-decide)

1. **The choice.** `ProviderChoice` in `builder/core/src/member.rs` gains `Command`, stored as `"command"`.
   `validate_config` accepts it; its refusal becomes `provider must be "claude-code", "self-hosted" or
   "command"` (update the existing test's expected text; nothing else in those tests changes).
2. **Where the consent lives.** In the command's own settings file, `command.json`, as an optional field
   `consented_on` (a `YYYY-MM-DD` calendar date). `Saved` gets `#[serde(default, skip_serializing_if =
   "Option::is_none")] consented_on: Option<String>` and keeps `deny_unknown_fields`. One file holds the command
   and its consent, so a later `set` (PG2c) that replaces the command replaces the consent with it: consent is
   for that one provider and never carries to another.
3. **`OwnCommand::new(argv, env, model, reach, consented_on: Option<&str>)`.** All PG2a checks stay as they are.
   Then:
   - `"own-machines"` with `consented_on` set: refused, `text::COMMAND_CONSENT_OWN_MACHINES`.
   - `"third-party"` with no `consented_on`: refused, `text::COMMAND_THIRD_PARTY_CONSENT`.
   - `"third-party"` with a `consented_on` that is not a real calendar date (`2026-02-30`, `2026-1-05`,
     `not a date`, year below 2000): refused, `text::COMMAND_CONSENT_DATE`.
   - Any other reach: refused, `text::COMMAND_REACH` (as today).
   - Remove `text::COMMAND_THIRD_PARTY_LATER` and every use of it.
   - `OwnCommand` stores `reach: Reach` and `consented_on: Option<String>`, with accessors `reach()` and
     `consented_on()`. `Debug` adds both (neither is secret). `save` writes the stored reach (`"own-machines"`
     or `"third-party"`) and consent; it no longer pins `"own-machines"`. `load` maps any refusal to the existing
     `text::command_damaged(&path)`, as today.
   - The date check: a private `fn valid_date(date: &str) -> bool` in `command.rs`, the same rule as
     `builder/api/src/assistants.rs` `valid_date` (exact `YYYY-MM-DD`, real month and day, leap years). Do not
     add a crate dependency.
   - Words (plain, no jargon), in `text.rs`:
     - `COMMAND_THIRD_PARTY_CONSENT`: "A command that sends your records to another company needs the date you
       agreed to that, so Voice knows you chose it."
     - `COMMAND_CONSENT_DATE`: "The date you agreed is a calendar date written like 2026-12-01."
     - `COMMAND_CONSENT_OWN_MACHINES`: "A command that stays on your own machines doesn't take an agreement
       date. Remove it, or say the command sends to another company."
4. **The provider tells the guard about consent.** `Provider` gains a default method
   `fn consented(&self) -> bool { false }`, documented: "Whether the person agreed, on a recorded date, to send
   records to this provider. Only a third-party provider's answer matters." `CommandProvider` overrides it with
   `self.command.consented_on().is_some()`, and its `reach()` returns `self.command.reach()` instead of the
   `REACH` constant. Delete the `REACH` constant from `command.rs` if nothing else needs it; `call` re-checks the
   seal with the command's own reach and consent.
5. **The guard reads it.** `guard::allows(ceiling: Ceiling, reach: Reach, consented: bool) -> bool`:
   `OwnMachines => true`, `Anthropic => ceiling >= Ceiling::Anthropic`,
   `ThirdParty => consented && ceiling >= Ceiling::AnyConsented`. Update its doc comment (third parties need the
   person's dated consent and an `any-consented` source). `Guard::route` passes `provider.consented()`.
   `Sealed::check(&self, provider: &str, reach: Reach, consented: bool)`; `claude.rs` and `self_hosted.rs` pass
   `false`; the test fakes in `builder/grow/tests/common/mod.rs` and `builder/build/tests/provider.rs` pass
   `self.consented()`. The route's refusal message path (`text::kept_home`) stays as it is.
6. **Choosing it.** `builder/agent/src/chosen.rs`:
   - `Chosen` gains `command: Option<CommandProvider>`.
   - When `provider_choice(member) == Some(ProviderChoice::Command)`: load `CommandProvider::load(home,
     &member.slug)`; an error is `Problem::Settings(error)`; none saved is a new `Problem::NoCommand`, which
     converts to `Error::Invalid(text::CHOSEN_NO_COMMAND.into())` with `CHOSEN_NO_COMMAND`: "This assistant is
     set to use your own command, and none is set up for it yet." Return a `Chosen` holding only the command:
     `find` (Claude Code) is never called and the model server is never loaded.
   - For every other choice the command file is never read. Claude Code and server behaviour is unchanged.
   - `providers()` order: Claude Code, server, command. `with_stop` and `with_timeout` apply to the command too.
   - New `pub fn choice(&self) -> ProviderChoice`: the first provider's kind (`ClaudeCode`, `SelfHosted` or
     `Command`). Update the module and struct doc comments.
7. **Every match on the choice.**
   - `builder/agent/src/text.rs` `provider_name`: `Command => "your own command"`.
   - `builder/cli/src/provider.rs` `show`: `in_use` is `found.choice()` (no `uses_claude` guess). The CLI's
     `set` value enum is unchanged (PG2c adds `command`).
   - `builder/api/src/dto.rs` `ProviderKind` gains `Command` (serialises `"command"`). Regenerate the TS export
     the way the repo does (`cargo test -p voice-api` writes `builder/ui/src/types/generated/`), and commit-ready
     the regenerated file.
   - `builder/api/src/provider_setting.rs`: `kind()` maps `Command`; `in_use` is `kind(found.choice())`;
     `set_after` with `ProviderKind::Command` requires `OwnCommand::load` to return `Some` (a load error is
     `failure(SAVE)`, none is `failure(SET_UP_COMMAND)` with `SET_UP_COMMAND`: "Set up your own command for this
     assistant first."), then sets `ProviderChoice::Command`.
   - `builder/api/src/chosen.rs` `problem`: `Problem::NoCommand => failure(voice_agent::text::CHOSEN_NO_COMMAND)`.
   - Anything that decides "Claude Code's subscription applies" by `!= Some(ProviderChoice::SelfHosted)` or
     `== Some(ProviderChoice::SelfHosted)` (at least `builder/api/src/building.rs` `spend_today_in` and
     `builder/cli/src/main.rs` `signed_in_with_subscription`; grep for the rest) must treat `Command` like
     `SelfHosted`: Claude Code is consulted only when the choice is `None` or `ClaudeCode`.
   - `builder/ui/src/screens/connect/ProviderChoice.vue` `name()`: `'command'` reads "your own command". No other
     UI change (PG2d builds the card).
8. **Out of scope:** the CLI `voice provider command …` and `voice provider set command` (PG2c), the app card
   (PG2d), any docs or `.ai/SECURITY.md` wording (PG2c), and the panel runner's and `closing_spend`'s server
   wording for a command (record it; do not change it).

## Tests first (red, then green)

Write these first, run them, and paste the failing output in your final message before you implement. Invented
fixtures only, in temporary folders.

- `guard.rs` unit tests: `allows` for every ceiling with `ThirdParty` consented and not (`AnyConsented` + consent
  is the only `true`); `OwnMachines` and `Anthropic` unchanged whatever `consented` is. `Guard::route` with a fake
  third-party provider: with consent it takes an `any-consented` source; without consent it is refused; an
  `anthropic`-ceiling or `local-only` source never reaches it even with consent; a mixed brief goes to the first
  provider every source allows. `Sealed::check` refuses a third-party reach when `consented` is `false`.
- `command.rs` unit tests: third-party with a valid date saves and loads back equal, `reach()` and
  `consented_on()` read back, and the provider's `reach()`/`consented()` follow; third-party without a date,
  with each bad date, and own-machines with a date are each refused with their plain message from `new`, and with
  `command_damaged` from `load`; the existing unknown-field and damaged-file tests still pass (update the
  `"reach":"third-party"` damaged-file case: without `consented_on` it is still damaged).
- `chosen.rs` unit tests: `"provider": "command"` with a saved command gives exactly one provider, the command,
  `choice() == Command`, and a `find` closure that panics is never called, even when a model server is also
  saved; with none saved it is `Problem::NoCommand` and its plain message; with a damaged file it is
  `Problem::Settings`. A member with no choice or `claude-code` never reads `command.json` (write a damaged one;
  the choice still succeeds).
- `member.rs`: `"command"` is accepted and preserved; the refusal text names all three.
- `builder/api/src/provider_setting_tests.rs`: show with `command` chosen and saved gives `chosen` and `in_use`
  `Command`; set `Command` with none saved fails with `SET_UP_COMMAND`; with one saved it succeeds.
- The Claude Code and server tests stay unchanged apart from the call-signature edits above.

## Checks before you finish

- `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `cargo test --locked -p voice-core -p voice-agent -p voice-api -p voice-cli` (plus `-p` for grow, build and
  panel-runner if their fakes changed; use the crate names in each `Cargo.toml`). `pnpm -C builder/ui test` if
  pnpm is installed. Then `bash scripts/ci-local.sh --tier touched`.
- Do not commit; leave the changes in the worktree. Report: the red output, the green summary, every file
  changed, and anything you could not run.
