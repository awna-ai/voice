# FC2.1 fix-up 2 brief: three small findings from the repeat review

Work on top of `HEAD`. Same rules as `plans/briefs/FC2.1-fixup-1.md`: leave changes uncommitted, scratch only
under a fresh `mktemp -d`, at most 2 heavy processes. Change only `scripts/voice-update.sh` and
`tests/voice_update_test.sh`. Keep the whole change under 50 added lines.

1. **The on-main comment reads backwards.** Replace it with: `# A commit that green points at but main does not
   hold has had no review: never build or run it.`
2. **The stale-lock reap re-checks what it moved.** After `mv "$lock" "$stale"` succeeds, reap it only when
   `find "$stale" -maxdepth 0 -mmin +180` still prints it (a rename keeps the folder's own date). Otherwise
   another run made a fresh lock in between: `mv "$stale" "$lock" 2>/dev/null || true`, log
   `another update is running; skipping`, and exit 0. Case: not practical to interleave; instead assert, with a
   mutation in your report, that dropping the re-check is caught only by reading. Say so plainly; add no test
   for it.
3. **The unzip folder lives in the state folder.** `unpacked=$(mktemp -d "$state/unpack.XXXXXX")` (the state
   folder is private; macOS `mktemp -d` without a template ignores `TMPDIR`, so the existing
   `cleanup_error` case never matched it). Fix that case's `rm` stub pattern to match `$state/unpack.*` so it
   really drives the unzip folder's cleanup, and assert no `unpack.*` folder is left after a success and after a
   failure. Mutation that must now go red: make the unzip folder's `chmod`/`rm` in `cleanup` fatal.

Run `shellcheck` on both files and `bash tests/voice_update_test.sh`; report the mutation results.
