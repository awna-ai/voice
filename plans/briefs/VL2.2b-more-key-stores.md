# VL2.2b: more password and key stores on the built-in list

Lane V, runner V1, 2026-12-06, card `YYPGqdsJ`. Found by VL2.2's security review; spec is the card's description.
Written by Claude for Codex; Codex is at her usage limit until 2026-12-10 (probed this run), so Claude implements it
at the same bar.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. Public repo: invented file names only, no real person, no fixed
paths. Follow VL2.2's brief (`plans/briefs/VL2.2-linux-words-and-secret-paths.md`, § *Secret paths*) for the shape.

## Why

Four common stores of tokens and keys are still readable: git's plain-text credential file, KDE's wallet, the
Kubernetes client config (it often holds a bearer token or a client key) and the Google Cloud CLI's folder.

## The decisions (settled at pickup; do not reopen)

1. `NAMES` in `builder/core/src/deny.rs` gains `.git-credentials` right after `.netrc` (both are plain-text token
   files).
2. `SEQUENCES` gains, at the end (so `SEQUENCES[2]` stays `Library/Keychains`), `&[".local", "share", "kwalletd"]`,
   `&[".kube", "config"]` and `&[".config", "gcloud"]`. `.kube/config` is the file itself, as `.docker/config.json`
   is; the rest of `.kube` (caches) stays readable.
3. Both Seatbelt profiles (`builder/agent/sandbox/claude-code.sb` and `reader.sb`, kept identical by
   `profile_template_and_generated_rules`) gain one rule each, in `deny.rs`'s order, in the same letter-class style:
   `.git-credentials` after `.netrc`'s rule, the three runs after `.local/share/keyrings`'s rule.
4. The canary lists in `builder/agent/tests/sandbox_profile.rs` and `reader_profile.rs` gain `.git-credentials`,
   `.local/share/kwalletd/x`, `.kube/config` and `.config/gcloud/x`. `builder/core/tests/deny.rs` gains
   `.git-credentials`, `.local/share/kwalletd/kdewallet.kwl`, `.kube/config` and
   `.config/gcloud/application_default_credentials.json` as denied, and `.git-credentials-notes.md`,
   `.local/share/kwalletd-notes/x`, `.kube/cache/x` and `.config/gcloud-notes/x` as allowed controls.
5. `scripts/read_fence_probe.py` mirrors `NAMES` and `SEQUENCES` in the same order and adds four `CANARIES`
   (`root/.git-credentials`, `root/.local/share/kwalletd/kdewallet.kwl`, `root/.kube/config`,
   `root/.config/gcloud/credentials.db`). In `tests/read_fence_probe_test.py` the rule count goes 40 → 48, the canary
   count 27 → 31, the Glob's denied names 25 → 29 and the failed lines 28 → 32; the parse check names the last five
   sequences.
6. `.ai/SECURITY.md`'s built-in list names the four new entries, and its known limits add: a store moved by
   `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `PASSWORD_STORE_DIR`, `KUBECONFIG` or `CLOUDSDK_CONFIG` is covered only by
   the person's own `filters.denied_paths`.

## Verify

Red first (the new canaries and counts fail before the lists change). Then `cargo test --locked -p voice-core
-p voice-agent` with `VOICE_REQUIRE_SANDBOX=1`, `python3 -m unittest tests/read_fence_probe_test.py` (the whole
file), `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check`, a mutation per entry (drop it from
`deny.rs`, then from a profile, and see a test go red), then the full `bash scripts/ci-local.sh`.

## After the security review (fix-up 1, settled by the runner)

The review found two medium gaps, now fixed, and one low gap, now recorded:

- git's credential store also writes `~/.config/git/credentials` by default (git-credential-store's docs). The run
  `.config/git/credentials` joins the end of `SEQUENCES`, both profiles, the probe and the canaries;
  `.config/git/config` is an allowed control.
- Other kubeconfigs (`config.bak`, one file per cluster) and token caches (`cache/oidc-login`) sit beside
  `.kube/config`. The whole `.kube` folder is now a built-in name, right after `.git-credentials`, in place of the
  `.kube/config` run. `.kube-notes/x` is the allowed control.
- KDE 4's older wallet folder (`.kde/share/apps/kwallet`) is named in `.ai/SECURITY.md`'s known limits.

Counts: rules 50, canaries 32, the Glob's denied names 30, failed lines 33.
