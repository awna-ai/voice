# PG2a fix-up 6: check every folder the path passes through, links included

From the Opus delta Verifier on `31a5da3a` (2026-12-11). `builder/agent/src/command.rs` only. Tests first.

Today `call` checks the folders above the resolved path (b) and above the configured path (c). A program reached
through two or more links has a middle link in a folder on neither path, and that folder is never checked. Seen on
a Mac: `/opt/homebrew/bin/python3` → `../Cellar/python@3.15/3.15.2/bin/python3` → `../Frameworks/…/python3.15`;
`/opt/homebrew/Cellar/python@3.15/3.15.2/bin` goes unchecked.

## Change

Replace `fs::canonicalize` and both ancestor loops with one function, `resolve_program(configured: &Path) ->
Result<PathBuf>`, that resolves the path one part at a time, the way the kernel does, and checks every folder it
passes through:

- Keep a resolved prefix, starting at `/`, and a queue of the parts still to walk (from the configured path).
- Before stepping into a folder (the root included), read it with `fs::metadata` and refuse it unless
  `safe_program_folder` passes (`text::COMMAND_PROGRAM_UNSAFE`).
- For each part, `fs::symlink_metadata(prefix/part)`. A link: `fs::read_link`, then put the target's parts at the
  front of the queue (an absolute target resets the prefix to `/`; a relative one is read from the current prefix;
  `..` pops one part of the prefix, never above `/`; `.` is skipped). Count links; more than 40 is
  `COMMAND_NOT_FOUND`. A folder: check it and step in. The last part, once it is not a link: it is the program.
- A part that does not exist, or any read error, is `COMMAND_NOT_FOUND`, except a failed folder read, which is
  `COMMAND_PROGRAM_UNSAFE`, as now.
- Then `check_program(&fs::metadata(&resolved)?)` as now, and launch the configured `argv[0]` (unchanged).

So every folder that holds a link, and every folder of the final path, is checked. `safe_program_folder` and
`check_program` are unchanged.

## Tests

- `middle_link_folder_is_checked`: link A in a safe folder → link B in a folder made 0777 (not sticky) → the
  fake script in a safe folder. Refused, no task file, no ledger line. Red before the change.
- `link_into_an_unsafe_folder_is_refused`: a link in a safe folder pointing to a script in a 0777 folder. Refused.
- `relative_and_dotdot_links_resolve`: a relative link with `..` that reaches the fake script; it runs and returns
  the reply, and `$0` is the configured path.
- `link_loop_is_not_found`: two links pointing at each other; `COMMAND_NOT_FOUND`, no ledger line.
- Every existing test stays green and unchanged.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-agent --lib command::tests`, same environment as before. No gh or network command.
Leave it uncommitted if git's index lock is refused; report the diff, the red runs and the outputs.
