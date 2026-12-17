# PB8.7d1 fix-up 1: the reviews' findings

Brief for Codex (lane V, runner V9). Follows `plans/briefs/pb8.7d1-live-answers-engine.md` (read it first; its
rules all still hold) and commit `e2ef586`, which built it. The security review and the Verifier found no
must-fix; these are their should-fixes, lows and nits, all decided. Make exactly these changes.

Read first: this repo's `AGENTS.md`; `~/.codex/skills/tdd-skill/SKILL.md`; `~/.codex/skills/code-quality/SKILL.md`.
Tests first: write or change each test below, run it red (failing on its assertion), then change the code.

## Changes in `builder/ingest/src/live.rs`

1. **Stop copying `compartment` into the record.** Remove the `if let Some(s) = string("compartment") { … }`
   insert. Reason (put it in a one-line comment where the insert was): a member with a compartment map is
   refused before reading, and the field is text no filter scans, so it would reach training unscanned. This
   is a deliberate difference from the Python, which copies it.
   Test (in `tests/live_rules.rs`): a line with `"compartment":"Hidden 1234"` is kept and its record has no
   `compartment` key.
2. **No clone for the privacy check.** In `mine_live`, build `let value = Value::Object(r);`, call
   `privacy(filters, &value)`, and on keep push the map back out (`let Value::Object(r) = value else { unreachable!() }`
   is not allowed; use `if let Value::Object(r) = value { m.records.push(r) }`). Same counts as today.
3. **Known before privacy stays pinned.** Test: a line whose question is both already in the history and
   matches the personal pattern (`"my doctor said"`, with the same text in a `decisions-history.jsonl`) counts
   `known == 1`, `personal == 0`.
4. **`history_questions` reads lines as Python's `read_text()` does (universal newlines).** Before splitting,
   replace `"\r\n"` with `"\n"`, then every remaining `'\r'` with `'\n'`; then split on `'\n'` as today. Test:
   a history file `{"kind":"question","question":"A?"}\r{"kind":"question","question":"B?"}` gives both
   questions; the same with `\r\n` gives both.
5. **One `use` block at the top** of the file (the crate's style, see `mine.rs`), then a blank line, then
   `MAX_LIVE_BYTES`, a blank line, then `LiveMined`.
6. **A `///` doc comment on every public item**: `MAX_LIVE_BYTES`, `LiveMined` (one line per count field is not
   needed; one sentence for the struct), `asked`, `history_questions`, `mine_live`, `live_summary`,
   `mine_live_state`. `mine_live_state`'s comment must say, in plain words: it reads only the state folder's
   `live.jsonl`; it checks no consent, takes no state lock and never deletes `decisions-live.jsonl`, so its
   caller must check the live source's consent, hold the state lock, and remove `decisions-live.jsonl` when
   consent is withdrawn (as the Python's `withdraw` does); it refuses a member with a compartment map. Keep
   each comment short.

## Change in `builder/ingest/src/corpus.rs`

7. **Only `decisions-live-from-*.jsonl` (the peers' copies) is new training data**, not every
   `decisions-live-*.jsonl`: `bootstrap/install.sh` names a Mac's history `decisions-<host>.jsonl`, so a Mac
   called `live-studio` would otherwise have its whole history pinned to training. Change the condition to
   `s.starts_with("decisions-live-from-")`. Replace the comment above it with:
   `// The interview, the assistant's live log and the live logs other computers send always train.`
   Tests in `tests/corpus_rules.rs`: change `decisions-live-from-teo.jsonl` to `decisions-live-from-demo.jsonl`
   (invented names only) and add `decisions-live-studio.jsonl` expecting `Mode::History`.

## Tests to add (`tests/live_rules.rs` unless named)

8. `unreadable`: add a line with a blank question (`"question":" "`), one with a non-string question
   (`"question":3`) and one with no pick (remove `ari_pick`); update the expected count.
9. `mine_live_state` with a history file that is not JSON (`decisions-history.jsonl` = `not json\n`) returns
   the error `decisions-history.jsonl: line 1 is not JSON`, and `decisions-live.jsonl` does not exist afterwards.
10. A `live.jsonl` of exactly `MAX_LIVE_BYTES` bytes is read (returns `Ok(Some(_))`). Make it one valid
    answered line padded with trailing spaces to the exact size, and write it with one `write_private` call.
11. `tests/live_parity.rs`: add these lines to the parity log (each must stay byte-identical with the Python):
    one with a valid `fence_folder_resolved` (`"-demo-real"`), one with a non-ASCII question and answer
    (`"Café ready?"`, answer `"Oui, déjà"`), one with `"work":"~/Kit/../Notes"`, one with timestamp
    `"2026-01-02T03:04:05.678+02:00"`, and one line of invalid UTF-8 bytes (`b"\xff\xfe"` written as raw
    bytes into the log, so build the log as `Vec<u8>`). Do not add a `compartment` line (the port now drops it on
    purpose, the Python keeps it).

## Done when

- `cargo fmt --check`, `cargo clippy -p voice-ingest --all-targets --locked -- -D warnings` and
  `cargo test --locked -j 2 -p voice-ingest --test live_rules --test live_parity --test corpus_rules -- --test-threads=2`
  pass. Do **not** run the whole crate's suite (it takes over an hour here; the land gate runs it).
- Your sandbox cannot write this worktree's git index: leave the changes uncommitted and say which files you
  changed. Write no scratch files in the worktree (use `$TMPDIR` for logs).

## Never

- Never change `scripts/crew_decisions.py`, any Python test or `bootstrap/install.sh`.
- Never add a dependency. Never read or write the real home directory or any real member folder.
