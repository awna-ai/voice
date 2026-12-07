# VL1.3b brief: the password-and-key masks at launch (Linux)

Card `mEFK3rcN`. Plan VL § VL1.3, split from VL1.3; needs VL1.3a (landed at `61bee668`). Verifier: yes (sandbox).
Written by Claude, who also implements it: Codex is at her usage limit until 2026-12-10 (lane rule: Claude implements
directly at the same bar and says so).

## Goal

On Linux, Seatbelt's denied names (`voice_core::deny`'s built-in list, which `claude-code.sb` repeats) are matched on
every access; bubblewrap can't do that. Cover every denied name found inside the two writable folders (the profile
and the run folder) when the sandbox starts, as the VL1.1 spike measured (`docs/spikes/VL1-linux-sandbox.md`, rule 4
and *What the mask pass must do*).

## Decisions

1. **Where the scan runs.** In `Launch::new`, last, after the helper is written: every production launch is
   `Launch::new` then `command` on a fresh run folder (`builder/agent/src/claude.rs` `launch`), so this is the latest
   point that can still refuse. The masks are stored on `Launch` (Linux only) and `sandboxed()` passes them to
   `bwrap_arguments`. Skipped for the test-stubs `direct` path, as the bwrap check is.
2. **What matches.** `DenyList::builtin().denied_relative(&path)` on each entry's whole absolute path: lexical, no
   `canonicalize`, so nothing is followed; a sequence may begin in the folder's own path. Folders above an entry are
   known not to match (a matching folder is masked and not entered), so a match is the entry itself.
3. **How it is covered.** A folder: `--tmpfs <f> --remount-ro <f>`. Anything else: `--ro-bind /dev/null <f>`
   (`EACCES` on open, since bwrap mounts `/dev` `nodev`). Placed after the profile and run binds, before the program's
   read-only bind and `--remount-ro /`.
4. **The one exception.** The profile's own `.credentials.json`, only when it is a regular file (a folder of that name
   is masked), as `claude-code.sb` allows.
5. **Refusals, each a fixed sentence in `text.rs` that crosses the API boundary** (`claude_message`): a read error
   anywhere in the scan (`MASKS_FAILED`); a link with a denied name (`DENIED_LINK`: bwrap can't mount on a link);
   a profile or run folder whose own path the list names (`DENIED_FOLDER`). None of them names a path.
6. **Never followed:** links with ordinary names are neither entered nor masked; inside the sandbox they resolve in
   its own mount tree.
7. **The certificate case.** Measured on the Debian 13 build server with Claude Code 2.1.292 and a made-up key,
   network shared, three variants: the certificate folders bound (`Invalid API key`), every `/etc/ssl/certs/*.pem`
   masked (bwrap fails: `Can't mount on symlink destination`, they are links), and no `/etc/ssl` at all
   (`Invalid API key`, so TLS to the API completed). Ruling: drop `/etc/ssl/certs` and `/etc/ca-certificates` from
   `SETTINGS` (twelve entries become ten), closer to Seatbelt, which denies `*.pem` everywhere. Recorded in
   `.ai/SECURITY.md`.

## Tests (invented decoys only)

- `sandbox/linux.rs` unit tests: every name and sequence found and pruned, in a stable order; the profile's login
  kept, a folder of that name masked; a sequence beginning in the folder's own path; a denied link refused and an
  ordinary one not followed; an unreadable or missing folder refused; masks between the writable binds and the
  program bind.
- `tests/launch.rs`: `real_bwrap_masks_password_and_key_names_in_the_writable_folders` (a compiled opener reports
  each `open`'s errno inside real bwrap: the profile's login and a plain file read, a run-folder `.credentials.json`
  and `*.pem` give `EACCES`, files under masked folders `ENOENT`, writing into a masked folder `EROFS`; then the
  three refusals); `command_runs_bwrap_with_exact_arguments_directory_and_environment` now carries a decoy, so the
  scan's masks must reach the command.
- Run on the build server with `VOICE_REQUIRE_SANDBOX=1` (`cargo test --locked -p voice-agent`) and on the Mac; clippy
  on both; mutations through `mutate-check.sh` on the server.
