# VF61 fix-up 1: the retry count is read with the strict owner and mode check

Lane V, runner V1, 2026-12-06. Follows `plans/briefs/VF61-apply-retry-cap-persists.md`.

## Why

VF61's security review (low) found that `Store::apply_retry` in `builder/grow/src/store.rs` reads
`growth/apply-retry.json` with `read_private_optional_at_max`. That read refuses links, non-regular
files and files over 4 KiB, but it accepts a file another account can read or write, or one owned by
another user. Every sibling growth state file (`waiting.rs` `read`, `practice.rs`, `schedule.rs`)
reads with `read_private_strict_at_max`, which also refuses those. Make the retry count match.

## What to change

1. `builder/grow/src/store.rs`, `Store::apply_retry`: replace the `read_private_optional_at_max`
   call with `voice_ingest::private::read_private_strict_at_max(&self.home, &self.slug,
   Some("growth"), "apply-retry.json", 4096)` and match its `Strict` result, as `waiting.rs` `read`
   does:
   - `Strict::Missing` → `Ok(None)`;
   - `Strict::Bytes(bytes)` → parse and `check()` exactly as today;
   - every other variant (`Link`, `NotRegular`, `Mode(_)`, `Owner`, `TooBig`) →
     `Err(Error::Invalid(text::damaged("apply-retry.json", 1)))`, the same error a bad parse gives
     today, so the caller's existing fail-closed path and its fixed log sentence are unchanged.
   - Keep the lock line. Remove the `read_private_optional_at_max` import only if nothing else in the
     file uses it.
2. Add no new user-facing text, no new error variant and no new dependency.

## Test first (red, then green)

In `builder/api/tests/weekly.rs`, extend `apply_retry_damaged_record_fails_closed` so its loop also
covers a record written as a valid, matching record (as the `linked` case writes, `failures: 1`,
`at: 0`) with `write_private_at`, then `fs::set_permissions(retry_path(&h), 0o640)`. Turn the
`for linked in [false, true]` loop into a loop over three named cases (`"garbage"`, `"link"`,
`"group-readable"`) so each case is clear. The group-readable case must assert the same stderr
sentence the other two assert.

- Run it before the store change: the group-readable case must fail on its assertion (the record is
  accepted today, so the sentence is missing). Note that in your report.
- Make the store change; it goes green.
- Mutation check: temporarily map `Strict::Mode(_)` to `Ok(None)` (with a `cp` backup and `cmp` to
  restore, never `git checkout --`), see the test go red, restore.

## Checks to run

- `cargo fmt --all --check`
- `cargo test --locked -p voice-grow`
- `cargo test --locked -p voice-api --test weekly` (some of these tests open Unix sockets; if your
  sandbox refuses them, say so and which tests, and stop there: V1 runs them outside the sandbox)
- `cargo clippy --all-targets --locked -- -D warnings`

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`.
- The in-flight check is already done: this worktree's branch `lane-v1/VF61` is the only work on
  this item. Do not run `gh`.
- Public repo: no real person's name or data in any file. Invented fixtures only (the test home's
  member is `wren`).
- Change only `builder/grow/src/store.rs` and `builder/api/tests/weekly.rs`.
- Commit once, message from a file (`git commit -F`), subject:
  `grow: VF61 fix-up 1, the retry count is read with the strict owner and mode check, as the other growth state files are (security review, low; written by Codex; lane: V1)`.
  No AI attribution trailer. Do not push.
