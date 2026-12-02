# KT3V.3: Voice keeps its credentials with awna-keystore

Card: KT3V.3 (plan KT § Phase 3, 3V). Branch `lane-v1/KT3V.3`, off `origin/main` `32a34fb`. Kit tag
`awna-keystore-v0.1.0` (commit `20afd4ca7d0fb627af60ec39b4620530d3283998` on `https://github.com/awna-ai/kit`).

**V-Q33 is answered (2026-12-02): Voice pins Rust 1.99.0.** The kit declares `rust-version = "1.99.0"`, and
Mimi's `stable` is 1.98.0, which refuses to build it (measured: `cargo +stable check` exit 101; `cargo +1.99.0 check`
builds). This is the first lane V slice on the kit, so the pin lands here, as Step 0. The branch was rebased onto
`origin/main` `979936d` before dispatch.

## Why

Voice holds two credentials: the GitHub sign-in (`voice.github`) and the pasted Console key (`voice.claude-console`).
Today it has its own macOS path (`builder/save/src/keychain.rs`, through `/usr/bin/security`), its own Windows and
Linux path (`builder/keystore/`, through `keyring-core`), and its own `Secret`. The kit's `awna-keystore` holds the
same three pieces, reviewed and verified once for every app. This slice moves Voice onto it and deletes Voice's
copies. Voice keeps its own interface (`TokenStore`), its own 1,024-byte cap, and its own user-facing text.

## What changes on purpose (and nothing else)

1. On macOS, a saved item now carries a label (the kit's store line passes `-l "<label>"`). `-U` updates an existing
   item, so a person's current sign-in keeps working and gains the label on its next save.
2. A loaded value Voice would not store (empty, over 1,024 bytes, or any byte outside `A-Z a-z 0-9 . _ ~ : + / = -`)
   is refused on every OS. Before, only the Windows and Linux path checked; macOS took any text.
3. The in-memory store refuses what the real store refuses.
4. `Secret`'s debug text is the kit's `Secret(<redacted>)`.
5. `keyring-core` moves from 1.0.1 to 1.1.0, the version the kit was tested and verified at.
6. No kit error text reaches a person: the kit's `Error::NoStore` maps to `text::NO_SAFE_STORE`, and every other kit
   error maps to `text::KEYCHAIN_FAILED`, as today.

## Step 0: the toolchain

Do this first, before Step 1. Mimi already has 1.99.0 with `rustfmt`, `clippy` and both cross targets installed;
the sandbox has no network, so nothing may need a download.

1. Add `rust-toolchain.toml` at the repo root, exactly:

   ```toml
   # Pinned: the kit's crates need Rust 1.99.0, and rustfmt's and clippy's rules change only when this
   # file does. rustup installs this toolchain, with these components and targets, on first use.
   [toolchain]
   channel = "1.99.0"
   components = ["rustfmt", "clippy"]
   targets = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]
   profile = "minimal"
   ```

2. Docs, one phrase each, nothing else in those paragraphs. In each, the words "stable Rust" become
   "Rust 1.99 (rustup reads `rust-toolchain.toml`)":
   - `AGENTS.md` line 9 (the comma after it stays);
   - `CONTRIBUTING.md` line 17 (the rustup link after it stays);
   - `.ai/PROJECT.md` line 39.
   Re-wrap only if a line goes past 120 characters.
3. With the file in place, plain `cargo` is 1.99.0 (check: `cargo --version` prints `cargo 1.99.0`). On the code as
   it stands, before any Step 1 change, run `cargo fmt --check` and
   `cargo clippy --all-targets --locked -- -D warnings`. If 1.99's rustfmt or clippy flags existing code, fix each
   finding in the smallest way that keeps behaviour; no `#[allow(...)]` unless the only fix would change behaviour,
   and then name it with the reason. List every file you touched for this step separately in your summary, since
   the reviewer commits Step 0 on its own.

## Step 1: red

Rewrite `builder/save/tests/keychain.rs` to test Voice's adapter over a fake store. In the test file, write a
`RecordingStore` that implements `awna_keystore::CredentialStore`: it records each call (`find`, `exists`, `store`,
`delete`) with the item's service, account and label, holds values in a `Mutex<HashMap>`, and can be set to answer one
chosen `awna_keystore::Error` for every call. Use only invented values (`invented-token`, never anything real).
Tests, each asserting exact values:

- `Keychain::github()` files under service `voice.github`, account `voice`, label `Voice: GitHub sign-in`.
- `Keychain::with_service("voice.claude-console")` uses the label `Voice: Claude Console key`; any other valid service
  `s` uses `Voice: s`.
- `with_service` refuses, with `text::KEYCHAIN_FAILED`: an empty service, `Voice.github` (upper case), `voice github`
  (a space), and a 64-byte service whose label would be over 64 bytes. A 57-byte service is accepted (label exactly 64).
- `save` refuses, without calling the store at all: an empty token, `invented token` (a space), and a 1,025-byte
  token. A 1,024-byte token is stored.
- `load` returns `Ok(None)` for a missing item, the value for a stored storable one, and `Err` with
  `text::KEYCHAIN_FAILED` for a stored value of 1,025 bytes or one holding a space (put it in the fake directly).
- `forget` calls `delete` once for the right item; a missing item is `Ok(())`.
- Error mapping: the fake answering `Error::NoStore` gives `text::NO_SAFE_STORE` from `load`, `save` and `forget`;
  `ReadBack`, `Unreadable` and `Failed` each give `text::KEYCHAIN_FAILED`. The error's `Display` and `Debug` never
  contain the token.
- `MemoryStore::new()` round-trips a storable token, then `forget` empties it, and refuses `invented token`.
- Keep the live round trip test (`#[ignore]`, macOS only), moved onto the new code: it saves, loads and forgets an
  invented token under an invented service such as `voice.test-live`, and leaves no item behind.

Run `cargo test --locked -p voice-save --test keychain` and record that it fails (it will not compile until
`Keychain::over` exists: that is the expected red for a new seam). Then, for one behaviour that already exists
(`save` refusing a 1,025-byte token), confirm the test passes against the old code before you replace it, so you know
the test checks something real.

## Step 2: green

1. **Dependencies.**
   - `builder/save/Cargo.toml`: remove `voice-keystore`; add
     `awna-keystore = { git = "https://github.com/awna-ai/kit", tag = "awna-keystore-v0.1.0" }`. Keep `zeroize` only
     if something in `voice-save` still uses it after this slice (grep the crate); otherwise remove it.
   - Root `Cargo.toml`: remove `builder/keystore` from `members`.
   - Delete `builder/keystore/` entirely (its `Cargo.toml`, `src/lib.rs`, `tests/system.rs`).
   - Lock: `cargo update --offline -p awna-keystore`, then `cargo update --offline -p keyring-core --precise 1.1.0`.
     The sandbox has no network; the reviewer already fetched the tag and `keyring-core` 1.1.0 into Cargo's cache.
     `git diff Cargo.lock` must show only: `voice-keystore` gone, `awna-keystore` added, `keyring-core` 1.0.1 → 1.1.0,
     and any package those three bring or drop. List each package that moved in your summary, one line each.
2. **`builder/save/src/secret.rs`**: replace the whole file with `pub use awna_keystore::Secret;`. Every existing
   `voice_save::secret::Secret` user keeps compiling (same `new` and `expose`). If a test asserts the old debug text
   `Secret(hidden)`, change it to `Secret(<redacted>)`.
3. **`builder/save/src/keychain.rs`**, rewritten. Keep these public names and their meaning: `TokenStore` (unchanged:
   `load`, `save`, `forget`), `ACCOUNT` (`"voice"`), `Keychain`, `MemoryStore`, `storable`. Add `MAX_TOKEN: usize =
   1024`. Delete `SystemStore`, `store_line`, `valid_service`, `store_failed` and the `#[cfg(target_os = "macos")]`
   code: there is no OS-specific code left in this file.
   - `pub fn storable(token: &Secret) -> bool { awna_keystore::storable(token, MAX_TOKEN) }`.
   - `fn label(service: &str) -> String`: `voice.github` → `Voice: GitHub sign-in`, `voice.claude-console` →
     `Voice: Claude Console key`, anything else → `format!("Voice: {service}")`.
   - `pub struct Keychain { item: Item, store: Option<Box<dyn CredentialStore>> }`. `None` means the computer's own
     store, opened with `awna_keystore::system()` on each call (as today off a Mac; on a Mac it is only a struct).
   - `Keychain::github() -> Self` (infallible: its item is known valid; `expect` with a message saying so).
   - `Keychain::with_service(service: &str) -> Result<Self>`: `Item::new(service, ACCOUNT, &label(service))`, any
     error → `text::KEYCHAIN_FAILED`.
   - `Keychain::over(service: &str, store: Box<dyn CredentialStore>) -> Result<Self>`: the same item rule, over the
     given store. Public, so other crates' tests can use it.
   - `TokenStore for Keychain`: `load` → `find`, then refuse a value `storable` rejects; `save` → refuse a value
     `storable` rejects before opening any store, then `store` (the kit reads it back); `forget` → `delete`. One
     private `fn mapped(error: awna_keystore::Error) -> Error` does the mapping in *What changes*, point 6.
   - `pub struct MemoryStore(Keychain)` over `awna_keystore::MemoryStore` for `voice.github`, with `new()`,
     `Default`, and `TokenStore` delegating to the inner `Keychain`. No `Drop` (the kit wipes its values).
4. **Callers.** `builder/agent/src/console_key.rs`, `builder/cli/src/main.rs` and `builder/api/src/save.rs` should
   need no change. If one does, keep it to the import.
5. **Tests that tested the deleted code.** Delete `builder/save/tests/system_store.rs` (it tested `SystemStore`,
   which is gone; the kit's own tests cover its keyring path). In `builder/save/tests/verifier_fixes.rs`, delete only
   the tests that call `store_line`, and keep the rest. Any other test that fails only because the memory store now
   refuses a value the real store refuses: change its invented token to a storable one and name it in your summary.
   Never weaken the adapter to make a test pass.
6. **`scripts/ci-local.sh`**, `keystore_steps`: the step becomes
   `cargo check --locked -p awna-keystore --lib --target $target` (same two targets, same skip note). Update
   `tests/ci_local_test.sh` wherever it expects `voice-keystore` in that step.
7. **Docs**: `.ai/PROJECT.md` and `.ai/SECURITY.md` rows that name `builder/keystore` or `voice-keystore` now name
   the `awna-keystore` pin in `builder/save` and say the keyring path is the kit's. Keep each edit to the row.

## Step 3: checks

Run, all green: `cargo fmt --check`; `cargo test --locked -p voice-save`; `cargo test --locked -p voice-agent`;
`cargo test --locked -p voice-api`; `cargo test --locked -p voice-cli`;
`cargo clippy --all-targets --locked -- -D warnings`; both `cargo check --locked -p awna-keystore --lib --target …`
lines; `bash tests/ci_local_test.sh`. Use at most 2 test threads (`-- --test-threads=2`).

Do not run `scripts/ci-local.sh` (the reviewer runs it), any installer, or the ignored live keychain test.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md` (secrets and a new dependency).
- The repo is public: no real person's name, handle or data, and no app, lane or card name in code or comments beyond
  what the files already say. `AGENTS.md` holds.
- Never print, log or put a credential value in an error, a test name or a panic message.
- Do not edit `.ai/handoffs/**` or any other brief. Commit nothing; leave the changes in the working tree.
- Summarise: files changed, the red result, the green runs, and the `Cargo.lock` diff one line per package.
