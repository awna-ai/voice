# VL1.3a: the Linux launch (the bwrap command, and the program and folder checks)

Card: VL1.3a (`KYEUe7r4`, board "Persona Builder"). Spec: `~/.flightdeck/projects/voice/handoffs/lane-v.md`
§ *Plan VL slices*, VL1.3a. Plan: `~/.flightdeck/projects/voice/plans/pending/2026-12-02-voice-on-linux.md` § VL1.3.
Branch `lane-v1/VL1.3a`, in its own worktree of the voice checkout. VL1.3 was split: the password-and-key masks
(VL1.3b), the execute limit and system-call filter (VL1.3c), the AppArmor message (VL1.3d), the egress bridge (VL1.4)
and sign-in's callback (VL1.5) are **not** in this item. Do not build any of them.

## What you build

Today `Launch::new` returns `text::MAC_ONLY` on every non-macOS system (`builder/agent/src/sandbox.rs`:176–186), so no
`claude` can run on Linux. After this item, on Linux, `Launch::new` does everything the macOS one does and
`Launch::command` runs the program inside **bubblewrap** (`/usr/bin/bwrap`) with the argument list the VL1.1 spike
measured (`docs/spikes/VL1-linux-sandbox.md` § *The argument list (claude-code.sb)*), narrowed as that spike asks.
macOS behaviour must not change at all. Other systems (neither macOS nor Linux) keep returning `MAC_ONLY`.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md`, `CONTRIBUTING.md`, `docs/spikes/VL1-linux-sandbox.md`
(all of it), `builder/agent/sandbox/claude-code.sb`, and these skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md`.

## Files

- New `builder/agent/src/sandbox/linux.rs` (a child module of `sandbox`, declared `#[cfg(target_os = "linux")] mod
  linux;` in `sandbox.rs`): the bwrap argument list and the Linux-only helpers. Put Linux code here, not in long
  `cfg` blocks inside `sandbox.rs`.
- `builder/agent/src/sandbox.rs`: the shared parts widen from `cfg(target_os = "macos")` to
  `cfg(any(target_os = "macos", target_os = "linux"))` where the code is plain POSIX (see below).
- `builder/agent/src/text.rs`: one new sentence.
- `builder/agent/tests/launch.rs`: the tests.
- Nothing else, unless a test in another file of `voice-agent` fails on Linux only because of this change; then fix
  that test's setup and say so in your summary.

## 1. `resolve_program` (sandbox.rs)

- On macOS: unchanged (Mach-O and universal magic only).
- On Linux: accept only a **64-bit little-endian ELF for this computer's machine**. Read the first 20 bytes; require
  bytes 0–3 `7f 45 4c 46`, byte 4 (`EI_CLASS`) `2`, byte 5 (`EI_DATA`) `1`, byte 6 (`EI_VERSION`) `1`, `e_type`
  (bytes 16–17, little-endian u16) `2` (`ET_EXEC`) or `3` (`ET_DYN`), and `e_machine` (bytes 18–19, little-endian u16)
  `62` (`EM_X86_64`) when `cfg!(target_arch = "x86_64")` or `183` (`EM_AARCH64`) when `cfg!(target_arch =
  "aarch64")`; any other arch accepts nothing. Anything else, a short file and Mach-O included, is `NOT_NATIVE`.
  Missing, not a file, or not executable stays `DOES_NOT_RUN`, checked in the same order as today.
- Other systems: unchanged.

## 2. `login_name`, `private_folder`, `fresh_folder`, `fresh_folder_in` (sandbox.rs)

Widen their existing macOS bodies to `cfg(any(target_os = "macos", target_os = "linux"))` (they are POSIX:
`getpwuid_r`, `geteuid`, modes, `DirBuilder`). The non-macOS `login_name` stub becomes
`cfg(not(any(macos, linux)))`. Widen the `use` lines the same way. Do not change their behaviour on macOS.

## 3. `has_acl` on Linux (sandbox/linux.rs, re-exported as `sandbox::has_acl`)

`pub fn has_acl(path: &Path) -> std::io::Result<bool>`, never following a final link: `libc::lgetxattr(path,
"system.posix_acl_access", null, 0)`, and the same for `"system.posix_acl_default"`. Either attribute present (the
call returns `>= 0`) → `Ok(true)`. `ENODATA` → that attribute is absent. `ENOTSUP` (a file system with no ACL
support) → absent. `ENOENT` → `Ok(false)` (as the macOS version does). Any other error → `Err`. Linux stores no
`system.posix_acl_access` attribute for an ACL that only repeats the mode bits, so presence means an extended
ACL: any extended ACL is refused, exactly as macOS refuses any. `private_folder` calls it as on macOS. Use a `CString`
from `as_os_str().as_bytes()`, with a `// SAFETY:` comment in the house style.

## 4. `Launch::new` on Linux

The same function body as macOS (the `test-stubs` `#!` direct path, `private_folder` checks of the profile and the
run folder, `Fresh` and `Given`, the sign-in helper and link handling), with three additions on the **sandboxed**
path only (`direct == false`; a `test-stubs` script that runs directly is not sandboxed and gets none of them):

1. **bubblewrap must be there.** If `/usr/bin/bwrap` is not a regular file with an execute bit (`fs::metadata`,
   following links), return `Error::Invalid(text::BWRAP_MISSING)` **before** creating any run folder or helper.
2. **The profile's parent must be private.** After the profile is canonicalized and checked, also require
   `private_folder(profile.parent())`; failure is `text::PROFILE_FAILED`. Why (spike § *Differences*, "the folders'
   own mode"): inside bwrap the child owns the bound folders and can `chmod` them, which Seatbelt forbade; a 0700
   parent that is never bound into the sandbox means a changed mode exposes nothing, and the next launch's
   `private_folder` check refuses the changed folder. (In production the parent is Voice's app folder, which
   `claude.rs` `ensure_profile` already makes 0700, and fresh run folders live in `runs` beside the profile.)
3. **A given run folder's parent must be private too**, for the same reason; failure is `text::RUN_FOLDER_FAILED`.

Order of checks must stay as today, with the `bwrap` check after `resolve_program` and before the profile checks.
Refactor so the macOS and Linux `Launch::new` share one body (e.g. one function under
`cfg(any(macos, linux))` with a small `#[cfg(target_os = "linux")]` block for the three additions), rather than
copying the body.

## 5. `Launch::command` on Linux

When `direct` is false, build `Command::new("/usr/bin/bwrap")` (add `pub const BWRAP: &str = "/usr/bin/bwrap";` next to
`SANDBOX_EXEC`) with exactly these arguments, in this order, produced by one pure function in `linux.rs` that the tests
call (for example `pub fn bwrap_arguments(program, profile, run, sign_in, exists: impl Fn(&Path) -> bool) ->
Vec<OsString>`, where `exists` is `Path::exists` in production and a fake in tests), followed by `--`, the program, and
the usual `--setting-sources project,local` and the caller's args:

```
--unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL
for each D in /usr/bin /usr/lib /usr/libexec /usr/sbin /usr/share /usr/lib64 that exists:  --ro-bind D D
--symlink usr/bin /bin   --symlink usr/lib /lib   --symlink usr/sbin /sbin
--symlink usr/lib64 /lib64          (only when /usr/lib64 exists)
for each E in /etc/ld.so.cache /etc/ld.so.conf /etc/ld.so.conf.d /etc/passwd /etc/group /etc/nsswitch.conf
              /etc/hosts /etc/localtime /etc/ssl/certs /etc/ssl/openssl.cnf /etc/ca-certificates
              /etc/alternatives that exists:  --ro-bind E E
--dev /dev --proc /proc
--ro-bind PROGRAM PROGRAM
--bind PROFILE PROFILE --bind RUN RUN
(sign-in only) --ro-bind RUN/open-sign-in RUN/open-sign-in
--remount-ro /dev --remount-ro / --chdir RUN
```

Rules for that list (each is a security decision; keep every one):

- Never bind `/usr` whole, `/etc` whole, `/usr/local`, `/etc/ssl/private`, the home folder, `/tmp`, `/run` or
  `/var`. The `/etc` list above is closed: do not add entries.
- `--ro-bind`, never `--ro-bind-try`: the `exists` check decides, so the list the tests see is the list that runs.
- The sign-in helper bound read-only over itself is how Linux matches `claude-code.sb`'s "the helper can't be
  changed": the child can still write `sign-in-link` in the run folder but can't rewrite or remove `open-sign-in`.
- Nothing secret on the list (it is readable inside at `/proc/1/cmdline`): only paths and flags.
- Each path argument is an `OsString` from the canonical `Path` (no lossy UTF-8 conversion; a path need not be
  UTF-8).
- No network flags beyond `--unshare-all`: the sandbox has only `lo` and so can't reach Voice's proxy yet. That is
  expected until VL1.4; do not add a bridge or a socket.

The environment (`fn environment`) and `current_dir` are the same as on macOS; bwrap passes the cleared environment
to the child unchanged.

## 6. Text (text.rs)

`pub const BWRAP_MISSING: &str = "Voice runs Claude Code inside a sandbox, and the program it uses for that on Linux, bubblewrap, isn't installed on this computer. Install it (on Ubuntu, run: sudo apt install bubblewrap), then try again.";`
Leave `MAC_ONLY` as it is (the reader still uses it on Linux until VL5.1).

## 7. Tests first (builder/agent/tests/launch.rs)

Red first: write the tests, run them, see them fail on their assertion, then implement. Use invented paths and
names only.

- The `mac` module's tests that are not about Seatbelt or macOS-only folders should run on Linux too. Move them into a
  module gated `cfg(any(macos, linux))` (or re-gate each), keeping macOS-only ones (Seatbelt arguments,
  `/private/var/audit`, `chmod +a` ACL tests, `SANDBOX_EXEC`, the `cc` + Seatbelt live test) under `macos`. Where a
  shared test checks the program name, expect `SANDBOX_EXEC` on macOS and `BWRAP` on Linux.
- On Linux the test `Scratch::new` folder must be 0700 (set it after creating), so the parent rule holds for test
  profiles.
- `unsupported_platform_does_nothing_even_for_invalid_inputs` becomes `cfg(not(any(macos, linux)))`.
- `resolves_only_native_regular_programs`: per platform. On Linux, a minimal 20-byte ELF header for this machine
  resolves; the same header with the other machine's `e_machine`, a 32-bit class, big-endian data, `e_type` 1
  (`ET_REL`), a bare `\x7fELF`, a script, and Mach-O magic are each `NOT_NATIVE`.
- New Linux tests:
  - the exact bwrap argument list from `bwrap_arguments`, with a fake `exists` (once with every optional path present,
    once with `/usr/libexec`, `/usr/lib64` and some `/etc` entries absent: no bind and no `/lib64` link for them),
    sign-in on and off;
  - `Launch::command` on Linux: program `BWRAP`, arguments end with `-- PROGRAM --setting-sources project,local <args>`,
    current dir the run folder, the same environment as `expected_environment`;
  - `has_acl`: a folder with no ACL is `false`; a missing path is `false`; if `setfacl` is installed and the file
    system takes ACLs, a folder given `setfacl -m u:<own uid>:rwx` is `true`, and a folder given a default ACL
    (`setfacl -d -m u:<own uid>:rwx`) is `true`; otherwise print a skip line and return;
  - `Launch::new` refuses a profile whose parent is not 0700 (`PROFILE_FAILED`) and a given run whose parent is not
    0700 (`RUN_FOLDER_FAILED`), on the sandboxed path, creating nothing;
  - the missing-`bwrap` refusal: make the check testable through a crate-private seam (for example a
    `pub(crate) fn bwrap_ready(path: &Path) -> bool` unit-tested in `linux.rs` against a missing path, a directory,
    and a 0644 file), since a test can't remove `/usr/bin/bwrap`;
  - **one live test** (Linux only), mirroring the macOS `real_sandbox_keeps_the_environment_and_hands_over_only_the_sign_in_link`:
    skip with a printed line when `/usr/bin/bwrap` is missing, when a trivial bwrap run (`bwrap --unshare-all
    --unshare-user --disable-userns --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64
    --dev /dev --proc /proc -- /usr/bin/true`) fails (user namespaces refused), or when `cc` is missing; assert (fail,
    not skip) when `VOICE_REQUIRE_SANDBOX=1`, as the macOS helper does. Compile a small C child like the macOS test's
    and run it through `Launch` for sign-in on and off; assert its argv and exact environment, that it can write in the
    run and profile folders, that it **can't** read a file in the scratch folder outside them (open fails), can't
    write `HOME/outside` or the scratch folder (fails), can't open `/etc/shadow`-like unlisted `/etc` entries (use
    `/etc/hostname`: must fail), sees no network but `lo` (a TCP connect to `1.1.1.1:443` fails), and, with sign-in,
    that the helper writes the link and that writing to `RUN/open-sign-in` from the child fails while the link is
    handed out once by `sign_in_link`. Have the child report each result to its `seen` file; assert on those lines.

Every existing test must still pass on macOS unchanged in meaning.

## 8. Done means

Run, in this order, and paste the summary lines in your final message:

1. `cargo fmt --all --check`
2. `cargo clippy --locked -p voice-agent --all-targets -- -D warnings` (macOS)
3. `cargo test --locked -p voice-agent` (macOS; use `-- --test-threads=2`, the machine is loaded)
4. Cross-check the Linux code compiles: `cargo check --locked -p voice-agent --all-targets --target x86_64-unknown-linux-gnu`
   **only if** that target and a linker are present; otherwise say it was not run. The Linux run itself (on the build
   server) is the reviewer's step, not yours.

Do not commit secrets, real names or audio; invented fixtures only. Commit your work on the branch in small coherent
commits with messages in a file (`git commit -F`), each message ending `(lane: V1)`. Do not push. Do not edit
anything under `~/.flightdeck`, `.ai/` or `plans/`.
