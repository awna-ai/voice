# PB8.7d1 fix-up 2: two tests the mutation checks asked for

Brief for Codex (lane V, runner V9). Follows `pb8.7d1-live-answers-engine.md` and its fix-up 1; their rules all
hold. Change **only** `builder/ingest/tests/live_rules.rs`. No source change.

Two mutants survived the tests:

1. `MAX_LIVE_BYTES` changed from `64 * 1024 * 1024` to `128 * 1024 * 1024`: the tests passed, because
   `exact_limit` and `oversized` size their files from the constant. Fix: in both tests, use a local
   `const LIMIT: u64 = 64 * 1024 * 1024;` (the literal, not the crate's constant) for the file sizes, and in
   `exact_limit` also `assert_eq!(MAX_LIVE_BYTES, LIMIT);`.
2. In `live_record`'s `fence_folder` check, `b.is_ascii_lowercase()` changed to `b.is_ascii()`: the tests
   passed, because no test gives a spelling that starts with `-` and holds an uppercase letter or another
   character outside `[a-z0-9-]`. Fix: in the test around line 133, add a line with
   `"work":"/Kit","fence_folder":"-Demo","fence_folder_resolved":"-x_y"` and assert its record's
   `fence_folder` is `"-kit"` (the `work` spelling) and it has no `fence_folder_resolved`.

Done when `cargo fmt --check`, `cargo clippy -p voice-ingest --all-targets --locked -- -D warnings` and
`cargo test --locked -j 2 -p voice-ingest --test live_rules -- --test-threads=2` pass. Leave the change
uncommitted (your sandbox cannot write the git index). No scratch files in the worktree.
