# VL1.3c brief: only the program may start, inherited descriptors closed, and the system-call filter ruling (Linux)

Card `IDgzbEsR`. Plan VL § VL1.3, split from VL1.3; needs VL1.3a (landed at `61bee668`). Verifier: yes (sandbox).
Written by Claude, who also implements it: Codex is at her usage limit until 2026-12-10 (lane rule: Claude implements
directly at the same bar and says so).

## Goal

Seatbelt (`claude-code.sb`) lets the child start only the program, plus the sign-in helper and `/bin/bash` while
signing in. bubblewrap lets it start anything it can see. Close that with Landlock's execute right, as the VL1.1 spike
recommends (`docs/spikes/VL1-linux-sandbox.md`, *What may start*). Also close the descriptors Voice holds without
close-on-exec, which VL1.3a's security review found reach the child, and decide whether to add a seccomp filter.

## What was measured at pickup (Debian 13 build server, kernel 6.12, bubblewrap 0.12.0, Landlock ABI 6)

1. A Landlock execute rule set before `bwrap` starts breaks bubblewrap: `bwrap: Failed to make / slave: Operation not
   permitted`. Landlock forbids mounting once a process has a file-system rule. So the spike's "a `pre_exec` hook" is
   out; the rule has to be set inside the sandbox, after bubblewrap's mounts.
2. A dynamic program won't start unless its loader (`PT_INTERP`, `ld-linux-x86-64.so.2`) is allowed too: the kernel
   opens the loader to start the program, and Landlock checks it (`EACCES` without it).
3. With the loader allowed, `ld-linux-x86-64.so.2 /usr/bin/env` runs `env`: the execute right checks `execve`, not a
   file mapped executable. This is a known gap, recorded below.
4. awna-run (`awna-run-v0.1.0`, `supervisor.rs`) builds its own `Command` from the program, arguments, environment
   and folder of Voice's, so a `pre_exec` hook on Voice's `Command` never runs, and awna-run closes no descriptors.
5. Inside bubblewrap, a key added to the person's user keyring outside isn't found (`ENOKEY`). The kernel refuses
   unprivileged `bpf` (`unprivileged_bpf_disabled=2`), `userfaultfd` (`0`) and `perf_event_open`
   (`perf_event_paranoid=3`); `io_uring` is on (`io_uring_disabled=0`).

## Decisions

1. **A starter program.** A new binary in `voice-agent`, `src/bin/voice-sandbox-start.rs`, named by
   `sandbox::STARTER` (`voice-sandbox-start`). bubblewrap runs it instead of the program:
   `bwrap <list> -- <starter> [--allow <run>/open-sign-in --allow /bin/bash] -- <program> <arguments>`
   (`sandbox::start_arguments`). Only paths go on the list. Its work is `sandbox::start`:
   1. parse the arguments (`--allow` takes an absolute path; then `--`; then an absolute program), refusing anything
      else before touching any descriptor;
   2. `close_range(3, u32::MAX, 0)`, so the child gets only 0, 1 and 2 (the starter is the first code inside, and
      bubblewrap is trusted, so this closes the leak wherever Voice's command was spawned);
   3. a Landlock ruleset that handles only `LANDLOCK_ACCESS_FS_EXECUTE`, one path-beneath rule per allowed file (the
      program, each `--allow`, and the loader each one names, read by `sandbox::interpreter` from its ELF header),
      `PR_SET_NO_NEW_PRIVS`, `landlock_restrict_self`;
   4. `execv` the program, keeping the environment bubblewrap passed on.
   Any failure returns the error; `main` prints it to standard error and exits 126 (Voice drops the child's standard
   error, so `Launch::new`'s checks are what the person sees).
2. **Where the starter is found.** `sandbox::start_program()`: beside this program (canonical `current_exe`), so
   beside the app and the `voice` command in a package (`/usr/lib/voice`, VL3.3 must ship it there) or a build folder;
   a `test-stubs` build also looks one folder up from a `deps` folder, where cargo puts integration tests. It must be
   a regular file someone may run (`runnable`, the old `bwrap_ready`).
3. **Bound read-only** at its own path right after the program's bind, so it stays read-only even inside a writable
   folder.
4. **Refusals in `Launch::new`** (Linux, not the test-stubs direct path), in this order after the bwrap check:
   `landlock_abi() < 1` gives `text::LANDLOCK_MISSING`; no starter gives `text::STARTER_MISSING`. Both are added to
   `voice-api`'s `claude_message` list and its test, so the sentence reaches the person. Never run looser.
5. **`/bin/bash`, not `/bin/sh`.** The card says "the helper and `/bin/sh`"; `claude-code.sb` allows the helper and
   `/bin/bash`, and the helper's own first line is `#!/bin/bash`. Parity wins: `/bin/bash` is allowed while signing
   in, `/bin/sh` never. VL1.5 measures a real sign-in.
6. **The seccomp ruling** (the card asks for one): at pickup, no filter, since measurement 5 showed the surfaces a
   filter usually closes already closed, and an allow-list for a Bun program breaks on Claude Code's own updates.
   **Changed by the reviews:** the security review found the session keyring carried into the sandbox (measured),
   so the starter joins a new one; the repeat Verifier then measured the person's keyrings still reachable by
   serial number (read, plant, unlink), the third pass read one through the kernel crypto socket, and the fourth
   made that socket through io_uring. So the starter's last step is a deny-list filter: `keyctl`, `add_key`,
   `request_key`, `socket(AF_ALG, …)` and the three io_uring calls give `EPERM`, as does any call through another
   system-call table. Nothing else is denied; the rest stays reachable, recorded as accepted in `.ai/SECURITY.md`.
7. **The spec's `close_range(3, ~0U, 0)` in a pre-exec step** moved into the starter (measurement 4).

## Tests (first)

- `builder/agent/tests/launch.rs`: `bwrap_arguments_mirror_the_spike_and_bind_only_what_exists` (the starter's bind),
  `the_starter_allows_the_helper_and_bash_only_while_signing_in`,
  `command_runs_bwrap_with_exact_arguments_directory_and_environment` (the starter and its arguments after `--`), and
  the live `real_bwrap_starts_only_the_program_and_closes_inherited_descriptors`: the test opens a folder without
  close-on-exec, then a compiled probe inside real bubblewrap lists `/proc/self/fd` (only 0, 1, 2), fails to start
  `/usr/bin/env` and `/bin/sh` (`EACCES`), and while signing in starts `/bin/bash`.
- `builder/agent/src/sandbox/linux.rs` units: `the_loader_is_read_from_the_programs_interpreter_header` (invented
  ELF headers, a script, short and malformed ones), `the_starter_takes_only_absolute_allows_then_the_program`.
- `builder/api/src/assistants.rs`: the two new sentences cross `claude_message`.

## Verification

On the build server, as `ai`, umask 022: `VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent`, clippy
`-D warnings`; mutations of each claim with `mutate-check.sh`. On the Mac: `cargo test --locked -p voice-agent`,
clippy, `voice-api`'s `message_tests`. Then the full `scripts/ci-local.sh` at the land.

## Never

No secret on bubblewrap's or the starter's argument list. Never run the program when Landlock or the starter is
missing. No global `sysctl`. Invented fixtures only.
