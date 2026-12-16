# PG3b brief: choosing the hosted API

Card `B2hpZJqu`. Plan PG § PG3 (approved 2026-12-08), split into PG3a to PG3d on 2026-12-15. PG3a landed the
hosted API provider (`builder/agent/src/hosted.rs`: `Hosted`, `HostedProvider`, the key store), which nothing
chooses yet. This slice lets an assistant's `member.json` choose it. The CLI to set it up is PG3c; the app card is
PG3d. Branch `lane-v9/pg3b`, worktree `.claude/worktrees/lane-v9-pg3b`. The template is PG2b, which did the same
for the own command: read `plans/briefs/PG2b-choose-command-consent.md` and `git show 7d20ab8` first, and follow
its shape wherever this brief does not say otherwise.

## Read first

- `AGENTS.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md` in this repo. Public repo: invented fixtures only, no real
  person, no fixed paths.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`.
- `builder/agent/src/hosted.rs`, `builder/agent/src/chosen.rs`, `builder/agent/src/guard.rs` (`allows`,
  `Sealed::check`, `Guard::route` and its tests), `builder/agent/src/provider.rs`, `builder/agent/src/text.rs`,
  `builder/core/src/member.rs` (`ProviderChoice`, `provider_choice`, `validate_config`),
  `builder/api/src/chosen.rs`, `builder/api/src/provider_setting.rs`, `builder/api/src/provider_setting_tests.rs`,
  `builder/api/src/dto.rs` (`ProviderKind`), `builder/cli/src/provider.rs`, `builder/cli/src/main.rs`
  (`closing_spend`), `builder/panel-runner/src/turns.rs`, `builder/panel-runner/src/text.rs`,
  `builder/ui/src/screens/connect/ProviderChoice.vue`, `builder/ui/src/screens/ConnectClaude.vue`.

## Locked decisions (do not re-decide)

1. **The choice.** `ProviderChoice` in `builder/core/src/member.rs` gains `Hosted`, stored as `"hosted"`.
   `provider_choice` reads it. `validate_config` accepts it; its refusal becomes
   `provider must be "claude-code", "self-hosted", "command" or "hosted"` (update the existing test's expected
   text; nothing else in those tests changes).
2. **Is a key saved?** Add to `builder/agent/src/hosted.rs`:
   `pub fn has_key(home: &Path, slug: &str) -> Result<bool>`, which is `load_key(home, slug).map(|key| key.is_some())`
   and drops the key at once. Do **not** make `load_key` public. The key is never logged, printed, returned, put in
   an error or kept by `chosen.rs`; `HostedProvider` keeps reading it per request as PG3a built it.
3. **Choosing it.** `builder/agent/src/chosen.rs`:
   - `Chosen` gains `hosted: Option<HostedProvider>`.
   - When `provider_choice(member) == Some(ProviderChoice::Hosted)`: `HostedProvider::load(home, &member.slug)`; an
     error is `Problem::Settings(error)`; none saved is a new `Problem::NoHosted`. Then `hosted::has_key(home,
     &member.slug)`: an error is `Problem::Settings(error)`; `false` is a new `Problem::NoHostedKey`. Return a
     `Chosen` holding only the hosted provider: `find` (Claude Code) is never called, and the model server's and the
     command's settings are never read.
   - For every other choice, `hosted.json` and the key are never read. Claude Code, server and command behaviour is
     unchanged.
   - `Problem::NoHosted` converts to `Error::Invalid(text::CHOSEN_NO_HOSTED.into())`; `Problem::NoHostedKey` to
     `Error::Invalid(text::HOSTED_NO_KEY.into())` (that constant exists already; do not change its words).
     New in `text.rs`: `CHOSEN_NO_HOSTED`: "This assistant is set to use a hosted AI service, and none is set up for
     it yet. Set one up with `voice provider hosted set`, then try again."
   - `providers()` order: Claude Code, server, command, hosted. `with_stop` and `with_timeout` apply to the hosted
     provider too. `choice()` returns `Hosted` when the hosted provider is the first. Update the module, struct and
     `providers()` doc comments to name the hosted API.
4. **Only `any-consented` sources go to it.** No guard change: `HostedProvider` already has reach `ThirdParty` and
   `consented()` true, and `guard::allows` gives a consented third party only `any-consented` sources. Pin it with
   tests (below); if a test shows otherwise, stop and say so instead of changing `guard.rs`.
5. **Every match on the choice.**
   - `builder/agent/src/text.rs` `provider_name`: `Hosted => "your hosted AI service"`.
   - `builder/cli/src/main.rs` `closing_spend`: `Hosted => Ok(text::SPEND_HOSTED.into())`, with `SPEND_HOSTED` in
     `builder/agent/src/text.rs`: "Your hosted AI service ran this step. It bills you under its own terms, so Voice
     counted no fees for it." `signed_in_with_subscription` and `builder/api/src/building.rs` `spend_today_in`
     already consult Claude Code only for `None | ClaudeCode`; leave them.
   - `builder/cli/src/provider.rs` `set`: the CLI's `ProviderKind` value enum and `From<ProviderKind>` stay as they
     are (PG3c adds `hosted`), but the `match choice` needs an arm: `ProviderChoice::Hosted` requires
     `Hosted::load` to return `Some` (none is `Error::Invalid(text::SET_UP_HOSTED_FIRST.into())`) and
     `hosted::has_key` to return `true` (false is `Error::Invalid(text::HOSTED_NO_KEY.into())`), with no details
     line (`None`). `missing` stays `NO_STATE_FOR_SERVER` for it. New `SET_UP_HOSTED_FIRST` in
     `builder/agent/src/text.rs`: "No hosted AI service is set up for this assistant yet. Set one up with
     `voice provider hosted set`, then choose it."
   - `builder/api/src/dto.rs` `ProviderKind` gains `Hosted` (serialises `"hosted"`). Regenerate the TS export the
     way the repo does (`cargo test -p voice-api` writes `builder/ui/src/types/generated/`).
   - `builder/api/src/provider_setting.rs`: `kind()` maps `Hosted`; `set_after` with `ProviderKind::Hosted`
     requires `Hosted::load` to return `Some` and `hosted::has_key` to return `true` (a load or key error is
     `failure(SAVE)`; none, or no key, is `failure(SET_UP_HOSTED)` with `SET_UP_HOSTED`: "Set up a hosted AI service
     for this assistant first."), then sets `ProviderChoice::Hosted`. `ProviderSetting` gains no hosted summary
     (PG3d).
   - `builder/api/src/chosen.rs` `problem`: `NoHosted => failure(voice_agent::text::CHOSEN_NO_HOSTED)`,
     `NoHostedKey => failure(voice_agent::text::HOSTED_NO_KEY)`.
   - `builder/panel-runner/src/turns.rs`: the `problem` closure gains the two arms with
     `crate::text::assistant_problem(seat, …)` of the same two constants; `settings_problem` returns a new
     `crate::text::BAD_HOSTED` ("its hosted AI service settings can't be read") when the choice is `Hosted`.
   - `builder/ui/src/screens/connect/ProviderChoice.vue` `name()`: `'hosted'` reads "your hosted AI service".
     `builder/ui/src/screens/ConnectClaude.vue`: wherever `chosen` is compared with `'self-hosted'` and
     `'command'` to skip Claude Code's sign-in, `'hosted'` is skipped too, with a line
     `<p v-if="provider?.chosen === 'hosted'">Your hosted AI service does this assistant's model steps, so there's
     nothing to sign in to here.</p>` beside the command's. No other UI change (PG3d builds the card).
6. **Out of scope:** `voice provider hosted …` and `voice provider set hosted` (PG3c), the app card and its summary
   (PG3d), any docs or `.ai/SECURITY.md` wording (PG3c), and the api callers' `settings` message for a damaged
   hosted file (record it; do not change it).

## Tests first (red, then green)

Write these first, run them, and paste the failing output in your final message before you implement. Invented
fixtures only, in temporary folders. Save settings with `Hosted::new(…).save(…)` and the key with
`hosted::save_key` (the `test-stubs` file store, as `hosted.rs`'s own tests do); use `http://127.0.0.1:1` as the
URL and an invented model such as `invented:hosted`.

- `member.rs`: `"hosted"` is accepted and preserved and `provider_choice` reads it; the refusal text names all four.
- `chosen.rs` unit tests:
  - `"provider": "hosted"` with settings and a key gives exactly one provider, id `"hosted"`, `choice() == Hosted`,
    `default_model()` the saved model, `short_name()` "your hosted AI service", and a `find` closure that panics is
    never called, even when a model server and a command are also saved;
  - it never reads the server's or the command's settings (write damaged `self-hosted.json` and `command.json`; the
    choice still succeeds);
  - no settings: `Problem::NoHosted` and its exact sentence through `Error::from`;
  - settings but no key: `Problem::NoHostedKey` and `HOSTED_NO_KEY`'s sentence;
  - damaged `hosted.json`: `Problem::Settings`;
  - a member with no choice, `claude-code`, `self-hosted` or `command` never reads `hosted.json` (write a damaged
    one, with each choice's own setup, and the choice still succeeds with its usual provider).
- Routing with the consent (in `chosen.rs` or `guard.rs` tests, through `Guard::route` with the chosen providers):
  the chosen hosted provider takes an `any-consented` source; an `anthropic`-ceiling or `local-only` source never
  reaches it.
- `builder/api/src/provider_setting_tests.rs`: show with `hosted` chosen, settings and a key gives `chosen` and
  `in_use` `Hosted`; set `Hosted` with nothing saved, and with settings but no key, fails with `SET_UP_HOSTED`; with
  both it succeeds and `member.json` reads `"hosted"`.
- The Claude Code, server and command tests stay unchanged apart from the new enum arm.

## Checks before you finish

- `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `cargo test --locked -p voice-core -p voice-agent -p voice-api -p voice-cli -p voice-panel-runner` with
  `--test-threads=2` (the machine is loaded). `pnpm -C builder/ui test` if pnpm is installed.
- Do not commit; leave the changes in the worktree. Report: the red output, the green summary, every file
  changed, and anything you could not run.
