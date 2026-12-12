# PG2a fix-up 4: the TMPDIR test fails when TMPDIR is missing

Found by Claude's mutation check on `101e6880`: removing `.env("TMPDIR", folder.0.as_os_str())` from
`CommandProvider::call` leaves `tests::tmpdir_is_the_working_folder` green. The child then has no `TMPDIR`, and
`cd ""` in `/bin/sh` stays in the current folder, so the two recorded paths still match.

## Change (test only, `builder/agent/src/command.rs`)

- Have the script record `$TMPDIR` itself (`printf '%s' "$TMPDIR" > "$1.tmpdir"`) and `$PWD` (`printf '%s' "$PWD"
  > "$1.cwd"`), with no `cd`. In Rust, assert the recorded `TMPDIR` is not empty, then compare
  `fs::canonicalize` of each recorded path (they must be equal).
- Prove it: with the `.env("TMPDIR", ..)` line removed by hand, the test must fail on its assertion; restore the
  line byte for byte (keep a copy of the file first and `cmp` it after; never `git checkout`).

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-agent --lib command::tests`, same environment as before. No gh or network command.
Leave it uncommitted if git's index lock is refused; report the diff, the red run and the outputs.
