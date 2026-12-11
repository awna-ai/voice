# PG1d fix-up 1: the security review's and the Verifier's findings

Branch `lane-v1/PG1d`, on top of `0b9325ad`. The base brief is `plans/briefs/PG1d-provider-setting.md`; its
skills and its Never list still hold. Tests first: write each new test, see it fail, then fix.

## 1. The model-server card follows the person's choice, not the automatic fallback (security review, low)

`ConnectClaude.vue` shows the "Your model server runs on your own machines…" card and its Next button when
`inUse === 'self-hosted'`. With no `chosen`, that lets a person pass the Claude step on the fallback, never having
chosen; if they install Claude Code later, the next step goes to Claude Code, which they never picked.

- Show that card only when `provider.chosen === 'self-hosted'`. In every other case (no choice, or `claude-code`)
  show today's Claude cards. A person with no Claude Code picks "Your model server" in the provider card and
  presses "Use this" to get the model-server card.
- Tests in `ConnectClaude.test.ts`: `chosen: null, inUse: 'self-hosted'` shows the Claude cards and not the
  model-server card; `chosen: 'self-hosted'` shows the model-server card (update the existing test's fixture).

## 2. No Claude Code check for an assistant set to its model server (Verifier, should-fix)

`onMounted(check)` and `onMounted(loadLimit)` (lines 184 and 185) run `claude_check` and `spending_limit` even when
the assistant is set to its model server. PG1a's rule: when the server is chosen, Claude Code is never found,
checked or run.

- Remove both `onMounted` calls. Run `check()` and `loadLimit()` once, the first time the Claude cards are about to
  show: when the provider card first reports a setting whose `chosen` is not `'self-hosted'`, or when a later
  `changed` moves the choice away from `'self-hosted'` and they have not run yet. Keep a `claudeStarted` flag so
  they run at most once per mount.
- While the provider setting has not loaded yet, show neither the Claude cards nor the model-server card (this
  also ends the flash of the Claude cards the Verifier saw). If the provider card fails to load, the Claude cards
  show as today: add an emit `unavailable: []` to `ProviderChoice.vue`, fired in its load `catch`, and treat it in
  `ConnectClaude.vue` like a setting with no choice (start the Claude check).
- While a Claude sign-in is pending (`signingIn`), the provider card's radios and button are disabled: pass a
  `busy` prop from `ConnectClaude.vue` into `ProviderChoice.vue` and add it to the fieldset's `:disabled` and to
  `cannotSave`.
- Tests: with `chosen: 'self-hosted'`, `backend.claudeCheck` and `backend.spendingLimit` are never called; with
  `chosen: 'claude-code'` or `null`, each is called exactly once; switching from `'self-hosted'` to
  `'claude-code'` through `changed` calls each once; with the provider load rejected, the Claude cards show and
  `claudeCheck` is called once; before the provider load resolves, neither section is in the DOM; while signing
  in, the provider card's radios are disabled. Existing ConnectClaude tests stay green (their fake backend must
  resolve `assistantProvider`; `test-support.ts` already does).

## 3. The member.json write gets its own temporary name, synced (both reviewers, low)

`set_provider` reuses `install_fs::atomic_write(record = false)`, whose temporary file is `.CLAUDE.md.voice-<pid>`
in the assistant's folder, never swept, and not synced.

- In `builder/core/src/provider_setting.rs`, stop calling `atomic_write` (revert its visibility to private in
  `install_fs.rs`). Write a private helper in `provider_setting.rs`: temporary name
  `.member.json.voice-<pid>-<nanos>-<counter>` (a `static AtomicU64` counter) in the same folder, so the sweep in
  `builder/build/src/draft.rs` (`.{MEMBER}{STAGED}` = `.member.json.voice-`) removes one a crash leaves;
  `OpenOptions` with `create_new(true)`, `.mode(0o600)` and `custom_flags(libc::O_NOFOLLOW)`; write the bytes;
  `set_permissions` to the kept mode; `sync_all`; `fs::rename` onto `member.json`; then open the folder and
  `sync_all` it (ignore an error from the folder sync only). On any error before the rename, remove the temporary
  file. Errors map through `install_fs::io` as today.
- Tests: after `set_provider`, no file starting with `.member.json.voice-` or `.CLAUDE.md.voice-` is left in the
  folder; the temporary name starts with `.member.json.voice-` (test the name function directly); an existing
  `.CLAUDE.md.voice-<pid>` file in the folder does not stop `set_provider`.

## Not in this fix-up

Leave as they are (recorded as accepted): the raw-file `Member::from_value` check (brief decision 1); the
re-serialization through `to_python_json`; `chosen::find`'s profile-folder side effects (every caller has them);
the disabled server radio's words when server settings are damaged; the CLI's `NO_STATE_FOR_SERVER` words.

## Done when

`cargo test --locked -p voice-core`, `cargo test --locked -p voice-build`, `cargo clippy -p voice-core
--all-targets --locked -- -D warnings`, `cargo fmt --check`, `pnpm -C builder/ui test` and
`pnpm -C builder/ui run typecheck` are green. If git lets you, commit the red tests, then the fix, with messages
ending `(written by Codex) (lane: V1)`; otherwise leave the changes unstaged. Do not push. Report the test counts.
