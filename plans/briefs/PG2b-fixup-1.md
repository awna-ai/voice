# PG2b fix-up 1: the Verifier's should-fixes

Branch `lane-v1/PG2b`, after commit `7d20ab8c` (read `plans/briefs/PG2b-choose-command-consent.md` for the slice).
The Verifier passed it with four should-fixes. Fix exactly these; nothing else. Skills as in the slice brief
(`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md`). Tests first: write each test, run it and see it fail (or, for a test
that pins existing correct behaviour, mutate the line it guards, see it fail, restore it), then fix.

1. **The command's own seal re-check is untested.** In `builder/agent/src/command.rs` tests, add a test that a
   third-party `CommandProvider` (consent date set) refuses a `Sealed` whose ceilings include a source below
   `any-consented`, and refuses before the program runs (use a program that would write a marker file, and assert
   the marker is absent). `Sealed` is built only in `guard.rs`: if the test needs one, add a `#[cfg(test)]
   pub(crate) fn for_test(...)` constructor in `guard.rs`, never a public one. The test must fail if
   `CommandProvider::call` passes `Reach::OwnMachines, false` to `sealed.check`.
2. **The subscription checks for a command are untested.** Add one test each that an assistant whose
   `member.json` says `"provider": "command"` never consults Claude Code in
   `builder/api/src/building.rs` `spend_today_in` (subscription is false even when a fake `claude` that reports a
   subscription is found; follow the existing tests of `spend_today_in`) and in `builder/cli/src/main.rs`
   `signed_in_with_subscription` (follow its existing tests or the CLI's test pattern). Each must fail if the check
   reverts to `!= Some(ProviderChoice::SelfHosted)` / `== Some(ProviderChoice::SelfHosted)`.
3. **A command is told "your model server runs on your own machines".** `builder/cli/src/main.rs`
   `closing_spend(session, subscription, uses_claude: bool)` becomes
   `closing_spend(session, subscription, choice: ProviderChoice)` and every caller passes `chosen.choice()`.
   `ClaudeCode` keeps today's two branches; `SelfHosted` keeps `text::SPEND_OWN_SERVER`; `Command` returns a new
   `text::SPEND_OWN_COMMAND` in `builder/agent/src/text.rs`: "Your own command ran this step, so Voice counted no
   fees for it." (no claim about where the records went). Test each of the three.
4. **The app's connect screen treats a command like Claude Code.** In `builder/ui/src/screens/ConnectClaude.vue`,
   `providerReady` starts the Claude check and spending limit only when `chosen` is neither `'self-hosted'` nor
   `'command'`. The card shown instead of the Claude cards appears for both; its sentence stays as it is for
   `'self-hosted'`, and for `'command'` reads "Your own command does this assistant's model steps, so there's
   nothing to sign in to here." Add a test in the screen's existing test file (`ConnectClaude.test.ts`) that a
   `command` choice never calls the Claude check or the spending limit and shows that sentence.

Out of scope, recorded for PG2c and PG2d (do not change): the panel runner's server wording for a command
(`builder/panel-runner/src/turns.rs` `problem`, `turn_error`), the guard's `SELF_HOSTED_HINT` when a command is the
only provider, `builder/build/src/draft.rs`'s raw `command` id, the radio buttons for a command choice, and a
consent date in the future.

## Checks before you finish

`cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked -p voice-agent -p
voice-api -p voice-cli`, `pnpm -C builder/ui test` and its typecheck. Do not commit. Report the red output for each
new test, the green summary and every file changed.
