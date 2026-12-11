# PG1d brief: the app and the CLI show and change an assistant's provider

Card PG1d (plan PG § PG1, split from PG1). Worktree: this one, branch `lane-v1/PG1d`, off voice `main` `6c7abbeb`.
Read `AGENTS.md`, `.ai/PROJECT.md` and `.ai/SECURITY.md` first. Skills to follow (read each before you start):
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/frontend/SKILL.md`,
`~/.codex/skills/design-guide/SKILL.md`, `~/.codex/skills/tabler-ui/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md`.

## What exists (PG1a to PG1c, landed)

- `member.json` may hold `"provider": "claude-code"` or `"self-hosted"`. `voice_core::member::provider_choice`
  reads it; `Member::from_value` refuses any other value; `private.json` may not set it.
- `voice_agent::chosen::choose` picks the provider by that field: `self-hosted` means the model server only;
  `claude-code` means Claude Code (then the server, when set up); no field means Claude Code when found, else the
  server when set up, else Claude Code's "not installed" error.
- The model server is set up per assistant with `voice self-hosted show|set|off <member_dir>`
  (`builder/cli/src/main.rs`, `self_hosted()`), stored by `voice_agent::self_hosted::Server::{load,save,remove}`.
- Nothing writes the `provider` field yet. That is this card.

## The decisions (all settled; do not re-decide)

1. **One writer, in `voice_core`.** New module `builder/core/src/provider_setting.rs` (`pub mod provider_setting;`
   in `lib.rs`), with `pub fn set_provider(member_dir: &Path, choice: ProviderChoice) -> Result<()>`:
   - Reads `member_dir/member.json` **as raw JSON**, never through `read_member`: `read_member` merges
     `private.json` into the member, and writing that back would copy private values into `member.json`, which is
     the file people save to a repo. This is the security point of the card; a test pins it (below).
   - Refuses a `member.json` that is a symlink or not a plain file, or larger than 1 MiB, or whose top level is not a
     JSON object, with a plain `Error::Invalid` message.
   - Sets the one key `"provider"` to `"claude-code"` or `"self-hosted"`; every other key and its order stay as they
     were (`serde_json` has `preserve_order`). Add `ProviderChoice::as_str()` in `member.rs` for the two words,
     and use it in `provider_choice`'s match too so the words live in one place.
   - Before writing, checks the new object with `Member::from_value(value, "member.json")` and refuses if that fails,
     so it never writes a file `read_member` would refuse.
   - Writes with `voice_core::json::to_python_json` through the existing `install_fs::atomic_write` (make it
     `pub(crate)`), keeping the file's current permission bits (`mode & 0o777`), `record = false`.
2. **Show = what is chosen, and what the next step would use.** "In use" is `voice_agent::chosen::find`'s answer
   (the API's `crate::chosen::find`): the first provider of the choice, Claude Code or the server; none when the
   choice can't be made (no Claude Code and no server, or the server's settings are damaged). Never run
   `claude.check` or a sign-in for this: finding only.
3. **Choosing the model server needs a server set up.** `set` with `self-hosted` when `Server::load` gives `None`
   is refused, nothing written. CLI words: reuse `voice_agent::text::CHOSEN_NO_SERVER`'s idea in a new constant
   `text::SET_UP_SERVER_FIRST` = "No model server is set up for this assistant yet. Set one up with `voice
   self-hosted set`, then choose it." The app's words: "Set up a model server for this assistant first. For now
   that is done in the terminal, with voice self-hosted set." Choosing `claude-code` is always allowed, even when
   Claude Code is not installed (the steps then say so, as today).
4. **The lock and consent, as the spending limit does.** The app's `set` follows `set_spending_limit_after`
   (`builder/api/src/building.rs`): `readable(home, slug)`, then `private::lock_existing_state` (busy →
   `failure(BUSY)`, not found → `failure(PERMISSION)`, else the new save failure), then the consent re-check, then
   the write. The CLI's `set` takes the same lock with the same error mapping `self_hosted()` uses.
5. **API** (`builder/api/src/provider_setting.rs`, new; exported the way `spending_limit` is):
   - DTOs in `dto.rs`, ts-rs exported like the others:
     - `ProviderKind`: enum, serde `rename_all = "kebab-case"` → `"claude-code"` | `"self-hosted"`.
     - `ProviderSetting { chosen: Option<ProviderKind>, in_use: Option<ProviderKind>, server: Option<ServerSummary> }`
       (camelCase).
     - `ServerSummary { address: String, model: String, network: bool }` from `Server::url()`, `model()`,
       `network()`.
     - `ProviderRequest { slug: String, provider: ProviderKind }` (`deny_unknown_fields`).
   - `assistant_provider_in(home, SlugRequest) -> Result<ProviderSetting>` and
     `set_assistant_provider_in(home, ProviderRequest) -> Result<ProviderSetting>`, plus the `home(FIND)` wrappers
     `assistant_provider` and `set_assistant_provider`. The member folder is `assistants::find(...).dir` (see
     `assistants.rs` `listed`). Damaged server settings in `show` give `server: None` and `in_use` per decision 2,
     never an error. PATH and fallbacks: pass what the other API callers pass to `chosen::find` (read `review.rs`).
   - Parity rows in `parity.rs`, after `set_spending_limit`: `assistant_provider` → `["provider","show"]`,
     `set_assistant_provider` → `["provider","set"]`.
6. **The app shell** (`builder/app`): add both commands to `commands.rs`, `main.rs`'s handler list,
   `command_names.rs` (same position as the parity rows), the capability/manifest files that list commands, and
   `tests/lockdown.rs`, exactly as `spending_limit` / `set_spending_limit` are.
7. **CLI**: `voice provider show <member_dir>` and `voice provider set <member_dir> <claude-code|self-hosted>`
   (a clap `ValueEnum`), in a new file `builder/cli/src/provider.rs` (SRP; `main.rs` only routes to it, as it does
   for `calendar`). Output lines (new constants or fns in `voice_agent::text`, beside the server ones):
   - show, chosen: "This assistant uses {name}, as you chose." ; no field: "You haven't chosen, so this assistant
     uses {name}: Claude Code when it's on this computer, else your model server." ; none usable:
     "You haven't chosen, and this assistant has neither Claude Code nor a model server to use." Then, when a server
     is set up, the existing `text::server(&server)` line. `{name}` is "Claude Code" or "your model server".
   - set: "Saved. This assistant now uses {name}." (claude-code adds nothing; self-hosted adds the
     `text::server` line).
8. **The screen.** New component `builder/ui/src/screens/connect/ProviderChoice.vue` (SRP), shown at the top of
   `ConnectClaude.vue`, above the "Connect Claude" card. Backend: `assistantProvider` / `setAssistantProvider` in
   `backend.ts`, `app/tauri-backend.ts` (+ its test table), and `test-support.ts`'s fake.
   - A Tabler card, heading "Which AI it uses". Two radio options (`form-selectgroup` or plain `form-check`, as
     the other screens do):
     - "Claude Code": "Your own Claude Code, signed in below."
     - "Your model server": "{model} at {address}, on this computer." or "…, on your own network." Nothing goes to
       an AI company. Disabled when `server` is null, with the app's words from decision 3 under it.
   - Pre-selects `chosen`, else `inUse`. With no `chosen`, a line: "You haven't chosen yet, so Voice uses {name}
     for now." A "Use this" button (disabled while loading, saving, or when the pick equals `chosen`) calls
     `setAssistantProvider`, then shows `role="status"` "Saved. {Assistant name} now uses {name}." and emits
     `changed` with the new `ProviderSetting`. Errors show in an `alert-danger` with `failureMessage(failure,
     "Voice couldn't save the choice. Try again.")`; a load failure with "Voice couldn't read which AI this
     assistant uses. Close it and open it again."
   - `ConnectClaude.vue` keeps the setting it gets (load once through the component's `changed`/`loaded` emits;
     emit `loaded` after the first read). When `inUse === 'self-hosted'`: hide the "Connect Claude" card and the
     "How much it may use" card, and show one small card instead: "Your model server runs on your own machines, so
     there's nothing to sign in to and nothing to pay." with the "Next: your history" button. Otherwise the screen
     is exactly as today (its tests stay green), except: delete the sentence "Claude is the only choice for now.
     Other AI providers come later." from both footnotes (it is no longer true).
9. **Words that named Claude where any provider can stand** (PG1c left these to this card): the fallback in
   `screens/review/Refresh.vue` line ~42 becomes "The draft didn't fit, twice, so nothing was saved. Try again.";
   the fallback in `screens/build/Interview.vue` line ~51 becomes "The drafted questions didn't fit, twice, so
   none were saved. Try again." Leave every sentence about a Claude plan or Claude Code sign-in as it is.

## Tests first (red before green; commit the red tests first)

- `builder/core` (`provider_setting.rs` tests, `test_support` fixtures): sets each choice and reads it back with
  `read_member`; keeps every other key and the key order; **with a `private.json` beside it that sets a filter,
  the written `member.json` holds no private value** (compare against the original raw object plus `provider`
  only); refuses a symlinked `member.json`, a non-object, an oversize file, and leaves the file unchanged on each
  refusal; keeps the file's mode (0644 stays 0644, 0600 stays 0600).
- `builder/api/tests/provider_setting.rs` (new): show with no field / each field / a server set up / damaged
  server settings; set `self-hosted` with no server is refused and writes nothing; set each choice round-trips
  through show; set while the state lock is held gives the BUSY message; set without consent gives PERMISSION.
  Use the fake-server and PATH-without-`claude` patterns in `builder/api/tests/ask.rs` and `tests/review.rs`.
- `builder/cli/tests/provider.rs` (new): `show` and `set` lines as in decision 7; `set self-hosted` without a
  server exits non-zero with `SET_UP_SERVER_FIRST`; `app_parity.rs` passes (it runs `--help` on each row).
- `builder/ui`: `screens/connect/ProviderChoice.test.ts` (pre-selection, disabled server option and its words,
  save calls the backend with `{ slug, provider }` once, the saved line, both error lines); `ConnectClaude.test.ts`
  gains: self-hosted in use hides the Claude and limit cards and shows Next; claude-code keeps today's cards; the
  removed sentence is gone. `app/tauri-backend.test.ts` table rows for both commands. Update the
  Refresh/Interview tests that assert the old fallback words.
- `cargo test` regenerates `builder/ui/src/types/generated/*.ts`: commit the new generated files.

## Never

- Never read and write back a merged `Member` (decision 1). Never touch `private.json`.
- Never run `claude.check`, a sign-in or a network call to show the setting.
- No provider gets tools; nothing else in the `Provider` trait changes.
- No real person's name or data in any fixture; invented names only (`AGENTS.md`).
- Don't change what a Claude Code user sees on ConnectClaude beyond the provider card and the one deleted sentence.

## Done when

`bash scripts/ci-local.sh --tier touched` is green, then `pnpm -C builder/ui test` and
`pnpm -C builder/ui run typecheck` are green. Commit in this order with messages ending `(written by Codex)
(lane: V1)`: (1) the red tests, (2) the implementation with the generated types. Do not push. Report: the commits,
each test count, and anything you could not do.
