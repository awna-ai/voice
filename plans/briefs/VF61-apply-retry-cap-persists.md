# VF61: a failed apply's retry cap holds across launches of Voice

Lane V, runner V1, 2026-12-06. Card `0NNBKoB6`. Written by Claude for Codex.

## Why

Voice's weekly tick (`builder/api/src/weekly.rs` `apply_approved_in`) applies an approved change with
nobody watching. When the apply fails it waits an hour and tries again, three tries at most, then prints
`APPLY_STOPPED` once and stops. The count lives only in memory (the `FAILED_APPLY` static), so each
launch of Voice gives a change that keeps failing three more tries, without end. RU2.6d1's security
review found this (low).

## The decision (settled at pickup; do not reopen)

Keep the count in the assistant's private growth state, beside the change records, so the cap holds
across launches for that change and that approval. Fail closed when the count can't be read.

- **The file:** `~/.claude/state/<slug>/growth/apply-retry.json`, one JSON object, mode 0600, written
  atomically through `voice_ingest::private::write_private_at(home, slug, Some("growth"), "apply-retry.json", bytes)`
  (it writes a temporary file and renames it, never following a link) and read through
  `read_private_optional_at_max(home, slug, Some("growth"), "apply-retry.json", 4096)`. Never in the
  member's repo folder.
- **Its shape** (a new struct in `builder/grow/src/store.rs`, or a small new module in `voice-grow` if
  that reads better; `#[serde(deny_unknown_fields)]`):
  ```json
  {"schema": "voice.apply-retry.v1", "proposal": "prop-…", "approval": "appr-…", "failures": 2, "at": 1772445600}
  ```
  `at` is whole seconds since the Unix epoch of the last counted failure; `failures` is 1 to 3. Validate on
  read: the schema string matches exactly, `failures` is 1 to 3, and `proposal` and `approval` match the
  existing id patterns for those prefixes (reuse whatever `store.rs` already uses to check ids). Anything
  else is damaged.
- **One record per assistant.** Only one approved change waits at a time. The record counts only when both
  `proposal` and `approval` equal the waiting change's proposal id and its approval's id; otherwise it is
  treated as no failures yet. That is "until it is approved again": a different approval starts at zero.
  Get the approval id with `store.approvals()` and the one whose `proposal` is the waiting proposal's id.
  If none is found, print `LOG` and skip that assistant.
- **Two `Store` methods** (take `self.lock()` as `append_schedule_line` does):
  `pub fn apply_retry(&self) -> Result<Option<ApplyRetry>>` (missing file is `Ok(None)`, a damaged one is
  an `Err`) and `pub fn save_apply_retry(&self, r: &ApplyRetry) -> Result<()>` (validate, then replace).
- **In `apply_approved_in`:**
  - Before applying: read the record. A read error (damaged, a link, unreadable) blocks the change: print
    `LOG` and `continue`, never apply. A matching record blocks when `failures >= 3`, or when less than an
    hour has passed since `at`. Keep the existing in-memory `FAILED_APPLY` check too, as a floor for this
    process (blocked when either says blocked).
  - After a counted failure (the existing `count_failure` branch): the new count is one more than the
    larger of the file's matching count and the memory's (capped at 3), `at` is `now`. Update the memory
    map and write the file. If the write fails, set the memory entry to 3 failures (this process stops
    trying) and print, instead of `APPLY_FAILED`/`APPLY_STOPPED`, one new sentence:
    `const APPLY_UNCOUNTED: &str = "Voice couldn't keep count of a failed approved change, so it stopped trying. Open the assistant's Review page to test it.";`
    Otherwise print `APPLY_STOPPED` when the count reached 3, else `APPLY_FAILED`, exactly as today.
  - The "unfinished" branch (the change is no longer waiting) keeps removing the memory entry. It leaves
    the file alone: a record for a change that no longer waits never matches again.
  - A tick that finds the change stopped stays silent, as today, so `APPLY_STOPPED` is said once, also
    across launches.
- Do not touch the drafting retry (`failures_wait_an_hour_and_stop_after_three`), the save, or the
  Review page's own apply.

Before writing, grep the crates for anything that lists or checks every file in a `growth` folder (for
example a check, an export or a save that walks it) and would trip on the new file name. Report what you
found. If something would, tell me in your report rather than working around it.

## Tests first (red, then green)

Write these before the change, run them, and see each fail on its assertion (not a compile error).

In `builder/api/tests/weekly.rs`, with the existing `Home` helper and `approved_change`:

1. **A fourth try after a restart is refused** (the card's test). Use the child-process pattern of
   `failed_apply_retries_after_one_hour_and_preserves_approval` so each launch is a real new process with
   an empty `FAILED_APPLY`: the parent makes one `Home`, approves a change, and passes the home path to two
   children through an env var.
   - Child 1 fails three times (minutes 0, 61, 122 after `slot()`), as the existing test does.
   - Child 2 (a fresh process, so memory is empty) runs at minute 300 and at minute 600: the apply closure
     is never called, `ran` is empty both times.
   - Across both children's stderr: `APPLY_STOPPED`'s text appears exactly once, and child 2's stderr has
     no `try again in an hour` and no `stopped trying`.
   - The record file exists, is a regular file with mode 0600, and its `failures` is 3.
2. **The hour holds across a restart.** Child 1 fails once at minute 0. Child 2 at minute 10: no call.
   Child 3 at minute 61: one call.
3. **A new approval starts the count again.** Write a record with 3 failures for a different approval id
   (or a different proposal id), then tick: the apply is called.
4. **A damaged record fails closed.** Write `not json` to the record file, tick: no call, `ran` empty,
   stderr has `LOG`'s text. Same for a symlink in place of the file (pointing at a valid record elsewhere):
   no call.
5. **A record that can't be written stops this process.** Make the write fail (for example, create a
   directory named `apply-retry.json` in the growth folder before the first failure; if the read refuses
   the directory first, that is test 4's path, so pick another way, such as making the growth folder
   read-only after the change is approved, and restore it before the test ends). The first failure prints
   `APPLY_UNCOUNTED` once; a tick two hours later in the same process makes no call.

Keep every existing test in `builder/api/tests/weekly.rs` and `builder/grow/tests/` passing without
loosening any assertion (`failed_apply_retries_after_one_hour_and_preserves_approval`,
`failed_apply_with_unreadable_waiting_file_preserves_backoff`,
`panicking_apply_counts_toward_the_retry_cap_and_returns_normally`,
`measured_change_is_not_retried_when_finishing_fails` included). Note: in those tests every tick in one
process now also writes the file, so check they still hold.

Do one mutation check on the persistence: make the read return `Ok(None)` always (back the file up with
`cp`, restore with `cp`, compare with `cmp`; never `git checkout --`) and show test 1 goes red. Report it.

## Rules

- Invented data only. No real person's name, handle or words in any file (this repo is public: read
  `AGENTS.md`). No fixed paths.
- Match the surrounding style: doc comments in full sentences, no new dependencies, no `unwrap` in
  non-test code, every new user-facing sentence plain and whole.
- Skills: read `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
  `~/.codex/skills/security-and-hardening/SKILL.md` first.
- Claude already ran the in-flight check (no open PR, no other branch or commit for VF61): skip `gh` and
  any network call.
- Your sandbox may not be able to run the weekly tests (they start stub processes) or write the git index.
  If a test command is refused by the sandbox, say so, finish the code anyway, and leave the run to
  Claude, who runs the tests and commits.
  Otherwise run, with `-j 2` on every cargo command (the machine is under load), and report the exact
  result lines of:
  - `cargo fmt --check`
  - `cargo test --locked -j 2 -p voice-api --test weekly`
  - `cargo test --locked -j 2 -p voice-grow`
  - `cargo clippy --all-targets --locked -j 2 -- -D warnings`

  If a package name differs, read it from the crate's `Cargo.toml`.
- Do not commit or push. Leave the changes in the working tree and report the files changed.
