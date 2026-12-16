# PG3a fix-up 2: the Verifier's should-fixes and the security review's key-shape note

Branch `lane-v2/pg3a`, worktree `.claude/worktrees/lane-v2-pg3a`, on top of `e79eea00`. The first brief is
`plans/briefs/PG3a-hosted-api-provider.md`; read it for context. Skills as there:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`. Change only what is listed. Keep every existing assertion.

## Tests that must pin what the code already does (each must go red on the named mutant)

1. `builder/agent/tests/hosted.rs` `oversized_body_is_refused`: the body over the cap is not JSON today, so
   removing `.limit(BODY_CAP)` still passes. Send a **valid** chat-completions JSON reply padded past 16 MiB
   (for example a long string in a field `judge` ignores, such as `"id"`) and assert `HOSTED_FAILED`; and
   send the same shape just under the cap and assert it succeeds. Mutant: `.limit(BODY_CAP)` →
   `.limit(u64::MAX)` in `hosted.rs` `send` must fail this test.
2. The same for `MODELS_CAP` in `check` (`transport_and_models_limits_have_fixed_errors`, or a new test):
   a valid `{"data":[...]}` models list padded past 1 MiB that lists the model is refused with
   `HOSTED_FAILED`; just under is accepted. Mutant: `.limit(MODELS_CAP)` → `.limit(u64::MAX)`.
3. A unit test in `hosted.rs`'s `mod tests` that calls `HostedProvider::call` **directly** (not through
   `Guard::route`, which refuses first) with a `Sealed` the provider must refuse: one sealed for another
   provider's id, and one whose source ceiling is below `any-consented`. Read `guard.rs` for how a `Sealed`
   is made inside the crate. Point the provider at a loopback `TcpListener` and assert it receives no
   connection and the ledger has no line. Mutant: ignoring `sealed.check`'s result in `call`.
4. Resolver tests in `self_hosted.rs`'s `mod tests`, in the shape of `resolver_honours_network_opt_in`:
   `NetworkScope::Hosted { https: false }` refuses a non-loopback literal (`http://10.0.0.1:9/`,
   `http://8.8.8.8:9/`) with `NotOwnNetwork` and accepts `http://127.0.0.1:9/`;
   `NetworkScope::Hosted { https: true }` accepts `https://8.8.8.8:9/`. And a unit test in `hosted.rs`
   that `transport_error(ureq::Error::Other(Box::new(NotOwnNetwork)), ..)` is outcome `refused` with
   `HOSTED_NOT_HTTPS`. Mutant: the `Hosted { https: false }` arm returning `true`.

## Code changes

5. **One request shape, one model-list check.** `hosted.rs` and `self_hosted.rs` build the same tool-less
   chat body and the same "the models list names this model" check. Move both into `self_hosted.rs` as
   `pub(crate) fn chat_body(model: &str, brief: &Brief) -> Value` and
   `pub(crate) fn lists_model(bytes: &[u8], model: &str, failed: &str) -> Result<()>` (returning
   `failed` for a bad shape and the provider's own no-model message is the caller's: return a distinct
   result, for example `Result<bool>`, so each caller keeps its own `no_model` words). Both providers use
   them. `self_hosted`'s behaviour and tests stay unchanged.
6. **The key shape matches the Keychain's.** `valid_key` in `hosted.rs` accepts any visible ASCII, but the
   production store (`voice_save::keychain::storable`, awna-keystore) accepts fewer characters, so a key with
   `!` passes the shape check and then fails as "couldn't keep". Make `valid_key` use
   `voice_save::keychain::storable` (it takes a `&Secret`), and reword `HOSTED_KEY_SHAPE` to say which
   characters a key may have (read `storable`'s rule in the awna-keystore source under `~/.cargo/git` to
   name them exactly). Update the key tests: a key with `!` is now refused with `HOSTED_KEY_SHAPE`; the
   allowed punctuation is accepted.
7. **The bearer header is wiped.** Build the `Authorization` value in a `zeroize::Zeroizing<String>` (the
   crate already depends on `zeroize`) in both `check` and `send`.
8. Nits: remove the `#[cfg(test)] OwnNetworkOnly` shim in `self_hosted.rs` and have its tests use
   `NetworkScope::Own { network }` directly; give `HostedProvider` one `scope()` helper used by `new` too
   (`NetworkScope::Hosted { https: … }` is written once); move the hosted words in `text.rs` above the
   `#[cfg(test)]` modules, beside the other providers' words.

## Done means

- `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
  `cargo test -j 2 --locked -p voice-agent -- --test-threads=2`. Your sandbox cannot bind sockets or write
  git's index: run what you can, and say which tests could not run.
- Run `~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh` for the four mutants in items 1 to 4 where
  your sandbox allows (the socket ones will not run there; say so).
- Do not commit. Reply with the files changed, each command's result line and what could not run.
