# KT-F1 fix-up 1 brief: a test drives `entry()` and sees each service's label reach the store

Card: KT-F1. Lane V, runner V1. You are Codex; work in the worktree you were started in, on top of `HEAD`
(`abf30a5`, which already has the KT-F1 fix and its tests). Read `AGENTS.md` first. Skills:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`. Leave every change uncommitted
(your sandbox can't write git metadata); Claude commits. Scratch only under a fresh `mktemp -d`, removed when
done. At most 2 heavy processes at a time, `--test-threads=2`.

## Why

The Verifier's should-fix on `abf30a5`: the tests in `builder/keystore/src/lib.rs` call `System::modifiers`
directly, and no test drives `System::entry`. So a mutation where `entry` passes the wrong service to
`modifiers` (for example `self.modifiers("voice.github")`) survives. This fix-up adds that test. **Test only:
change no non-test code.**

## The test (decided; do exactly this)

In the existing `#[cfg(test)] mod tests` of `builder/keystore/src/lib.rs`, add:

1. A private recording store, following the `GarbledStore` pattern in `builder/save/tests/system_store.rs`
   (read it): a struct holding a `Mutex<Vec<(String, String, Vec<(String, String)>)>>` of every `build` call's
   service, user and modifiers (the modifiers sorted by key, so the assertion is order-free), and an inner
   `keyring_core::mock::Store` (`keyring_core::mock::Store::new().unwrap()`). It implements
   `keyring_core::api::CredentialStoreApi` with `vendor`, `id`, `as_any` as `GarbledStore` does, and `build`
   records the call, then returns the inner mock store's `build(service, user, None)` (the mock store refuses
   modifiers, so never pass them on). Check the trait's exact path and method set in
   `~/.cargo/registry/src/*/keyring-core-1.0.1/src/api.rs`; implement only the methods without a default.
   Keep it to what the test needs; no new dependency, no new file.
2. A test `entry_passes_each_services_label_to_the_store`: build a `System { store, modifiers: &[], labelled:
   true }` where `store` is an `Arc` of the recording store (keep a second `Arc` to read the calls back), call
   `system.entry("voice.github", "invented-user")` and `system.entry("voice.claude-console", "invented-user")`
   (both `.unwrap()`), then assert the recorded calls equal exactly:
   - `("voice.github", "invented-user", [("label", "Voice: GitHub sign-in")])`
   - `("voice.claude-console", "invented-user", [("label", "Voice: Claude Console key")])`
3. A test `over_passes_no_modifiers_to_the_store`: the same with `System::over(store)`: each recorded call's
   modifiers are empty, and `build` was called twice. (This pins what `over()` sends, beside the existing
   `modifiers()` test.)

If the `Arc<RecordingStore>` → `Arc<CredentialStore>` coercion needs an explicit type, write it as
`let store: Arc<CredentialStore> = recorder.clone();` (`CredentialStore` is already imported in the file).

## Red, then mutations

These tests should pass on `HEAD` (the fix is in). Prove they bite with mutations instead (scratch copy, `cp`
back, `cmp` to confirm the restore; never `git checkout --`). Each must turn the new `entry` test red:

1. `entry` calls `self.modifiers("voice.github")` instead of `self.modifiers(service)`.
2. `entry` passes `None` instead of `Some(&modifiers)` to `build`.
3. `entry` passes `"voice.github"` as the service to `build`.

Also confirm mutation 1 leaves every *other* existing test green (that is the gap this closes).

## Run

`cargo fmt --check`; `cargo test --locked -p voice-keystore -- --test-threads=2`;
`cargo clippy --locked -p voice-keystore --all-targets -- -D warnings`. End with a short report: the mutation
results, and the test totals.
