# PG2a fix-up 5: the repeat Verifier's should-fixes

From the Opus repeat Verifier on `fcf88e35` (2026-12-11). `builder/agent/src/command.rs` only. Tests first.

1. **Run the program by the path the person gave, not its resolved path.** Fix-up 2 made `call` pass
   `fs::canonicalize(argv[0])` to `awna_run::Launch::new`, so the program's own argv[0] became the resolved
   path. That changes what programs do that read their argv[0]: a virtualenv's `bin/python` is a link to the base
   interpreter and finds the venv from argv[0] (measured on this Mac: the venv's packages are gone when run by its
   realpath), and so do multi-call binaries and scripts that find their siblings with `dirname "$0"`.
   - Launch the configured `argv[0]` again (`Launch::new(&self.command.argv[0])`), as before fix-up 2.
   - Keep every check, and widen the folder checks so a link can't point the run somewhere the checks didn't
     look: check (a) the resolved file as now (a regular file with an execute bit, owned by the person or root,
     no others-write bit), (b) every folder above the resolved path, and (c) every folder above the configured
     path, read with `fs::metadata` (which follows links), so the folders a link lives in are checked too.
   - Test: a symlink `<folder>/link` to the fake script, configured as argv[0]; the script records `$0`, which
     must be the link's path, not the script's.
2. **Every folder above must be owned by the person or root.** In checks (b) and (c), refuse with
   `text::COMMAND_PROGRAM_UNSAFE` a folder not owned by `libc::getuid()` or root, as well as a folder writable by
   others that is not sticky (fix-up 3's rule stays). Put the rule for "a folder is safe" in one small function used
   by both loops, and the rule for the file in another; don't repeat them inline.
3. **A test for the root-owned case.** Configure argv as `["/bin/sh", "<path of the fake script>", "<task path>"]`
   (`/bin/sh` is owned by root on macOS and Linux) and check it runs and returns the reply. Adjust the `Folder`
   helper if it assumes argv[0] is the script.
4. **The test folder doesn't depend on the umask.** `tests::Folder::new` makes its folder with `fs::create_dir`;
   make it with `DirBuilder::new().mode(0o700)` so a umask of 000 can't make every script test refused.

Not changed, on purpose (recorded for PG2c's docs): the checks and the run are separate steps (closing that window
needs `fexecve`), and group-writable folders are allowed (Homebrew's often are).

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-agent --lib command::tests`, same environment as before. No gh or network command.
Leave it uncommitted if git's index lock is refused; report the diff, the red runs and the outputs.
