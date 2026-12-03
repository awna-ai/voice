# RU2.6d1 fix-up 2: a failed re-read counts as a failure, and the messages are pinned

From the repeat Verifier (Opus, PASS-WITH-SHOULD-FIX) and the security review (low) on `lane-v1/RU2.6d-r2` at
`e210524c` (2026-12-03). Build exactly this on top of that commit; fix-up 1 is `plans/briefs/RU2.6d1-fixup-1.md`.
Skills: `~/.codex/skills/tdd-skill/SKILL.md`. Tests first. Leave everything uncommitted; write a proposed message for
the tests and one for the code to `/tmp/ru26d1-fixup2-tests.txt` and `/tmp/ru26d1-fixup2-code.txt`, each ending
`(written by Codex; lane: V1)`.

## 1. The re-read after a failed apply (should-fix)

In `builder/api/src/weekly.rs` `apply_approved_in`, after an apply `Err` or panic, the code re-reads
`refresh::waiting(&store, &listed.dir)`. Today an `Err` from that read goes to the "unfinished" branch: it prints
`APPLY_UNFINISHED` (false when the apply failed before measuring) and removes the key from `FAILED_APPLY`, which
resets the count and the hour's back-off, so the cap can be skipped. Change the match to three cases:

- `Ok(Some((waiting, true)))` with `waiting.id == proposal.id`: the change is still waiting; count a failure exactly
  as today (back-off, count, `APPLY_STOPPED` on the third, else `APPLY_FAILED`).
- `Err(_)`: also count a failure exactly as the case above, with the same messages. Never remove the key.
- Any other `Ok(..)` (`Ok(None)`, or a different or unapproved change): the unfinished branch as today
  (`APPLY_UNFINISHED`, remove the key).

Keep it one counting path (a helper or a single `if`), not two copies.

## 2. Tests

In `builder/api/tests/weekly.rs`:

- A failed apply whose waiting file can't be read right after it: the injected `apply` makes the waiting file
  unreadable (for example writes invalid content over it, or changes its mode so the strict reader refuses it), then
  returns `Err`; the test restores the file right after that tick. A tick at +10 minutes makes no call (the back-off
  holds), and a tick at +61 minutes makes the second call. Stderr of that first tick holds `APPLY_FAILED`'s text once
  and never `APPLY_UNFINISHED`'s.
- Pin the messages of the cap: on the three failures of `failed_apply_retries_after_one_hour_and_preserves_approval`,
  stderr holds "so it will try again in an hour" exactly twice and `APPLY_STOPPED`'s text exactly once. Check stderr
  the way `measured_change_is_not_retried_when_finishing_fails` already does (re-run the test binary as a child with
  an env var and read its stderr); reuse that pattern, don't add a new mechanism.
- Mutation check: send `Err` back to the unfinished branch and confirm the new test fails; restore from a `cp`
  backup and `cmp`.

Run at most 2 test threads. Done means `cargo fmt --check`, `cargo clippy -p voice-api --all-targets --locked -- -D
warnings` and `cargo test --locked -p voice-api --test weekly --test waiting -- --test-threads=2` pass.

## Not in this fix-up (recorded)

- The failure count lives in memory, so each Voice launch gives a still-failing change three more tries. This is the
  fix-up 1 design ("in this process"); the Guard ceilings and the daily session cap bound the spend. A lifetime cap
  would keep the count in the assistant's private growth state: a follow-up, not this slice.
