# PG2a fix-up 3: a sticky shared folder above the program is safe

Found in Claude's review of fix-up 2: `CommandProvider::call` refuses the program when any folder above it has the
others-write bit (`0o002`). A folder that is world-writable *and sticky* (`0o1000`, as `/tmp` is on Linux and
`/private/tmp` on macOS) lets another account add entries but never rename or remove one it doesn't own, so it can't
swap the program or a folder under it. As written, every test that puts its fake script under Linux's `/tmp`
(`std::env::temp_dir()`) would be refused once plan VL runs `cargo test` on Linux.

## Change (`builder/agent/src/command.rs` only)

- In the ancestors loop, refuse a folder only when it is writable by others and not sticky:
  `meta.mode() & 0o002 != 0 && meta.mode() & 0o1000 == 0`. The program file itself keeps the plain rule (no
  others-write bit at all; sticky means nothing on a file).
- Add a one-line comment saying why sticky folders are allowed.
- Test first: `sticky_world_writable_program_folder_is_allowed`: make the test's folder mode `0o1777`, the fake
  script runs and returns its reply; restore `0o700` after. The two existing refusal tests stay as they are.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-agent --lib command::tests`, in the same environment as fix-up 2. No gh or network
command. Leave it uncommitted if git's index lock is refused; report the diff and outputs.
