# PG2a fix-up 1: a working-folder name that builds on Linux

Found in review (Claude, 2026-12-11): `builder/agent/src/command.rs` `WorkingFolder::new` calls
`libc::arc4random_buf`. libc 0.2.191 declares it only for the BSDs (macOS included), Android, Solaris and a few
others, never for Linux glibc (`src/unix/bsd/mod.rs:868`; nothing under `src/unix/linux_like/linux/`). Voice
builds and gates on Linux (the Grandma land gate), so this does not compile there.

## Change

- Replace the `unsafe { libc::arc4random_buf(..) }` block with 16 bytes read from `/dev/urandom`
  (`std::fs::File::open("/dev/urandom")` then `read_exact`), with no `unsafe` and no new dependency. If it can't
  be opened or read, return `Err(invalid(text::COMMAND_FAILED))`, as a failed create does now.
- Keep everything else in `WorkingFolder` as it is: the `voice-command-<32 hex>` name under
  `std::env::temp_dir()`, `DirBuilder::new().mode(0o700).create`, up to 16 tries on `AlreadyExists`, removal on
  drop. Update the comment to say why `/dev/urandom` (it exists on macOS and Linux alike).
- No other change.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
`cargo test --locked -p voice-agent --lib command::tests` pass (the same env as before: `CARGO_BUILD_JOBS=4`,
`RUST_TEST_THREADS=2`, `CARGO_TARGET_DIR` this worktree's `target`, `CARGO_NET_OFFLINE=true`). Also run
`cargo check --locked -p voice-agent --target x86_64-unknown-linux-gnu` only if that target is already
installed (`rustup target list --installed`); otherwise say it was not run. Leave the change uncommitted if git's
index lock is refused, and report the diff and the outputs.
