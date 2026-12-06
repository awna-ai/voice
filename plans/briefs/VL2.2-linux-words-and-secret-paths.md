# VL2.2: Linux words and secret paths

Lane V, runner V1, 2026-12-06, card `5NogQwlW`. Plan VL (`2026-12-02-voice-on-linux.md` § VL2.2). Written by Claude
for Codex; Codex is at her usage limit until 2026-12-10 (probed this run), so Claude implements it at the same bar.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md` and `~/.codex/skills/plain-language/SKILL.md`. Public repo:
invented file names only, no real person, no fixed paths.

## Why

Voice is coming to Ubuntu (plan VL). Five sentences name the Mac where Linux needs its own words, and the built-in
list of password and key files has no Linux secret stores.

## The decisions (settled at pickup; do not reopen)

### Wording (`builder/agent/src/text.rs`, `builder/api/src/calendar.rs`)

1. The four Keychain sentences `KEY_HOW`, `KEY_NOT_KEPT`, `KEY_UNREADABLE` and `KEY_NOT_FORGOTTEN` keep today's text
   on a Mac, moved verbatim into private consts `KEY_HOW_ON_MAC`, `KEY_NOT_KEPT_ON_MAC`, `KEY_UNREADABLE_ON_MAC` and
   `KEY_NOT_FORGOTTEN_ON_MAC`. Each `pub const KEY_X: &str = if cfg!(target_os = "macos") { KEY_X_ON_MAC } else {
   "…" };`. Off a Mac they read:
   - `KEY_HOW`: "Make a key at console.anthropic.com, under API keys. Voice keeps it in this computer's keyring and
     gives it only to Claude Code. What Claude Code does with it is billed to your Console account."
   - `KEY_NOT_KEPT`: "Voice couldn't keep your key in this computer's keyring, so it isn't signed in. Check the
     keyring is running and unlocked, then try again."
   - `KEY_UNREADABLE`: "Voice couldn't read your Anthropic Console API key from this computer's keyring. Check the
     keyring is running and unlocked, then try again."
   - `KEY_NOT_FORGOTTEN`: "Voice couldn't remove your Anthropic Console API key from this computer's keyring, so it's
     still signed in. Check the keyring is running and unlocked, then sign out again."
2. `builder/agent/tests/text.rs` `the_wording_says_this_computer_never_this_mac` exempts only the `_ON_MAC` lines
   (filter on `const KEY_` lines containing `_ON_MAC: &str`), not every `pub const KEY_` line, so the new off-Mac
   sentences are held to "this computer".
3. `MAC_ONLY` and `MAC_ONLY_CALENDAR` keep today's text everywhere but Linux. On Linux
   (`cfg!(target_os = "linux")`) they read "Voice runs Claude Code only inside a sandbox, and its sandbox for Linux
   isn't ready yet, so for now it works on a Mac only." and "Voice reads your calendar only inside a sandbox, and its
   sandbox for Linux isn't ready yet, so for now calendar reading works on a Mac only."
4. Tests assert the exact text per platform with `cfg!`, as `builder/agent/tests/text.rs` already does.

### Secret paths (`builder/core/src/deny.rs` and its mirrors)

`.gnupg` and `.credentials.json` (which covers `.claude/.credentials.json`) are already built-in names. New:

5. `NAMES` gains `.password-store` right after `.gnupg`.
6. `SEQUENCES` gains, at the end (so `SEQUENCES[2]` stays `Library/Keychains`), `&[".config", "anthropic"]` and
   `&[".local", "share", "keyrings"]`. `builtin_matches` already handles any length.
7. Both Seatbelt profiles (`builder/agent/sandbox/claude-code.sb` and `reader.sb`, kept identical by
   `profile_template_and_generated_rules`) gain one rule each, in the same order as `deny.rs`, in the same
   letter-class style. Voice's own Linux folder is `.local/share/voice/…`, which `.local/share/keyrings` never
   matches.
8. The canary lists in `builder/agent/tests/sandbox_profile.rs` and `reader_profile.rs` gain `.password-store/x`,
   `.config/anthropic/x` and `.local/share/keyrings/x`; `builder/core/tests/deny.rs` gains
   `.password-store/site.gpg`, `.config/anthropic/key.txt` and `.local/share/keyrings/login.keyring` as denied, and
   `.config/anthropic-notes/x`, `.local/share/other/x` and `.password-store-notes.md` as allowed controls.
9. `scripts/read_fence_probe.py` mirrors `NAMES` and `SEQUENCES` in the same order and adds three `CANARIES`
   (`root/.password-store/site.gpg`, `root/.config/anthropic/key.txt`, `root/.local/share/keyrings/login.keyring`).
   `tests/read_fence_probe_test.py` `test_rules_match_rust_in_order` reads each inner `&[…]` group of the Rust
   `SEQUENCES` as one tuple (no more pairs), the rule count goes 34 → 40, and the canary count 24 → 27.
10. `.ai/SECURITY.md`'s built-in list names the three new entries.

## Verify

`cargo test --locked -p voice-agent -p voice-core -p voice-api`, `python3 -m unittest tests/read_fence_probe_test.py`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check`, then the full `bash scripts/ci-local.sh`.
Each new rule gets a mutation check. The Linux wording is checked by cross-target `cargo check`
(`--target x86_64-unknown-linux-gnu`) where the gate has it, and on Grandma when it can run the Rust tests.
