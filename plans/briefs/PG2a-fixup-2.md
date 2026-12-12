# PG2a fix-up 2: the security review's and the Verifier's findings

From the security review and the Fable Verifier of `ea2240af` (2026-12-11). Everything here is in
`builder/agent/src/command.rs` and `builder/agent/src/text.rs`. Tests first where a test is named: write it, see
it fail on its assertion, then change the code.

1. **The working folder is the command's TMPDIR.** Take `TMPDIR` out of the variables read from Voice's
   environment and set the child's `TMPDIR` to the working folder's path instead, so what the command writes to
   temporary files is removed with the folder. `TMPDIR` stays a name the person can't list (keep
   `COMMAND_ENV_BASE`, reworded so it stays true: Voice passes `HOME`, `PATH`, `USER`, `LOGNAME` and `LANG` when
   they are set, and sets `TMPDIR` itself). Test: the script records `$TMPDIR`; it equals its own working
   folder (`$PWD`, resolved the same way).
2. **A program another account could swap is refused.** Before running, resolve argv[0] with
   `fs::canonicalize`. Refuse it with a new `text::COMMAND_PROGRAM_UNSAFE` ("Voice won't run your command from a
   place other people on this computer can change; move it somewhere only you can write to.") when the resolved
   file is not owned by the current user (`libc::getuid()`) or root, or when the file or any folder above it is
   writable by others (mode `0o002`). Group-writable is allowed (Homebrew's folders are often group-writable).
   No ledger line, as for a missing program. Use `std::os::unix::fs::MetadataExt` (`uid`, `mode`). Tests: a
   program in a folder you make world-writable (mode 0o777, not sticky) is refused; a world-writable program file
   is refused; the existing fake script still runs.
3. **`OwnCommand`'s `Debug` shows no argument.** Replace the derived `Debug` with one that prints the program
   path, the argument count, the variable names and the model, never an argument's text (someone may put a key
   in an argument). Test: `format!("{:?}", ..)` of a command with an invented argument does not contain it.
4. **The working-folder test is portable.** `tests::working_folder_is_private_fresh_and_removed_on_success_and_failure`
   runs `/usr/bin/stat -f '%Lp' .`, which is BSD only (GNU `stat -f` means file-system status). Have the script
   print `$PWD` into its record instead and read the mode in Rust with `fs::metadata(..).permissions().mode() &
   0o777` while the script waits (or check it from the recorded path before removal, whichever the test already
   does); no `stat` command.
5. **Words before the tests module.** In `text.rs`, the new `COMMAND_*` constants and `command_damaged` sit
   after `#[cfg(test)] mod sentence_tests`. Move them above that module, beside the other adapters' words.
   No wording change except 1. and the new constant in 2.

Not changed, on purpose (recorded, for PG2c's docs): the command runs with the person's own rights and `HOME`;
its reach is the person's declaration; listed values go through awna-run's plain `env` (its `secret_env` takes
only `&'static str` names); a removal that fails is silent.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
`cargo test --locked -p voice-agent --lib command::tests`, with `CARGO_BUILD_JOBS=4`, `RUST_TEST_THREADS=2`,
`CARGO_TARGET_DIR` this worktree's `target`, `CARGO_NET_OFFLINE=true`. No gh or network command. Leave the
change uncommitted if git's index lock is refused; report the diff, each test and the outputs.
