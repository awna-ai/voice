# VL2.1: Linux install places and permission checks

Lane V, runner V1, 2026-12-06, card `kMLfcdbh`. Plan VL (`2026-12-02-voice-on-linux.md` § VL2.1). Written by Claude
for Codex; Codex is at her usage limit until 2026-12-10, so Claude implements it at the same bar.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. Public repo: invented names only, no real person, no fixed paths
except the system folders named below.

## Why

A release build of Voice writes its own `voice` command into each assistant's skills and hands it to Radio as the
handler, so it refuses to run from a place that doesn't last (`CLI_PLACE`). Today the only lasting places are a Mac's
`~/Applications` and `/Applications`, and a folder above the command may be group-writable when its group is wheel
(0) or admin (80). On Linux the testers' `.deb` (VL3.3) puts the app, `voice` and `radio` in the root-owned
`/usr/lib/voice/`, and gid 80 is an ordinary group (Radio fixed the same thing in CN1.5 step 3b). Four tests that
need a temp folder only others can't write are gated to macOS because Linux's `/tmp` is world-writable.

## The decisions (settled at pickup; do not reopen)

### `builder/core/src/cli_command.rs`

1. A new private `fn lasting_roots(home: &Path) -> Vec<PathBuf>`: on `cfg!(target_vendor = "apple")` it returns
   `[home/Applications, /Applications]` (today's list, in that order); everywhere else it returns
   `[/usr/lib/voice]` only. Doc comment says which is which and that VL3.3's `.deb` installs there.
2. `lasting` takes `roots: &[P]` with `P: AsRef<Path>` so both `&[&Path]` (tests) and `&[PathBuf]` work; its body is
   unchanged apart from `root.as_ref()`.
3. `lasting_at_home(path, home)` becomes `lasting(path, &lasting_roots(home))`.
4. `word_from(path, home, roots: Option<&[PathBuf]>)` replaces the `lasting_only: bool` flag: `Some(roots)` runs the
   place rule against those roots, `None` skips it. `shipped_cli_word` passes
   `(!cfg!(debug_assertions)).then(|| lasting_roots(home))` (as `.as_deref()`). This lets the place tests name their
   own root on every platform instead of depending on the Mac's home roots.
5. `folder_safe`'s group test becomes `group == 0 || (cfg!(target_vendor = "apple") && group == 80)`, exactly
   Radio's form. Its doc comment says admin (80) counts on a Mac only.
6. `on_a_passing_disk` and the two sentences are unchanged (Linux wording for `CLI_PLACE` belongs with the package,
   VL3.3, which writes the Linux install steps).

### Tests in the same file

7. A new test helper `lasting_scratch()` in the test module makes a `Scratch` under the test binary's own folder
   (`std::env::current_exe()`'s parent, which is inside `target/`), mode 0755, so no world-writable `/tmp` sits above
   it on Linux. `command_at` sets each folder it made, from the command's parent up to the scratch root, to 0755 and
   the command to 0644, so the result never depends on the umask.
8. The four macOS-gated tests (`the_command_is_a_plain_file_not_a_link_or_a_folder`,
   `the_lasting_path_is_the_canonical_one_checked`, `a_root_folder_owned_by_the_person_is_lasting`, and the roots
   half of `only_the_applications_folder_in_home_is_lasting`) lose their `target_os = "macos"` gate (keep `unix`
   where they use unix APIs) and use `lasting_scratch()`. The canonical-path test makes its own link (`alias` →
   `real`) instead of relying on macOS's `/var` → `/private/var`. Tests that went through `word_from(.., true)` with
   the home roots pass `Some(&[root])` instead.
9. `only_the_applications_folder_in_home_is_lasting` stays Apple-only (it is about the Mac's roots); a new
   `the_lasting_roots_are_the_platforms_install_places` asserts `lasting_roots(home)` exactly per platform with
   `cfg!`, and that on Linux a command in `home/Applications` is refused by `lasting_at_home`.
10. `a_folder_is_group_writable_only_for_wheel_or_admin` and
    `the_command_gets_the_command_rule_and_folders_the_folder_rule` expect gid 80 group-writable folders to pass only
    when `cfg!(target_vendor = "apple")`; gid 0 passes everywhere.

### `builder/api/src/radio.rs`

11. `shipped_radio`'s doc comment says the copy is beside the `voice` command in `Voice.app` on a Mac or in
    `/usr/lib/voice/` on Linux. No code change: `radio_beside` already takes the folder `voice` is in.

## Verification

- Red first: the new tests fail before the code changes (on Mimi for the roots test's Apple half and the canonical
  test's link; on Grandma for the gid and Linux roots halves).
- `cargo test --locked -p voice-core` and `cargo clippy -p voice-core --all-targets --locked -- -D warnings` on Mimi,
  and on Grandma as `ai` (umask 022) in a scratch copy under `~ai`.
- Mutation checks with `~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh`: drop the `cfg!` from the gid rule;
  swap the Linux root; make `word_from` ignore its roots.
- The Verifier (installer path) and the security review before the land; `bash scripts/ci-local.sh` through the land.
