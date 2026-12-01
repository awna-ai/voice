# VF55a: the app's history readers refuse a member with a compartment map

Card: VF55a. Small. Branch `lane-v1/VF55a`, off `origin/main` `dabdde6`.

## Why

VF54 made the Rust `voice mine`, `folders` and `merge` refuse a member whose merged config (`member.json` with
`private.json` laid over it) has a `compartments` key, because only Python's `scripts/crew_decisions.py` keeps that
map's fences. The app's own twins of those three commands (`builder/api/src/history.rs`:
`claude_code_folders_in`, `read_claude_code_in` and `merge_histories_in`, also reached through the hidden
`voice reader claude-code-folders` and `read-claude-code` steps) call the same ingest code with no check, so for such
a member the app lists and reads fenced folders.

**Decided at pickup: refuse only in those three functions.** Not in the shared `readable()`: the app already lists a
member with a map, and its chat (`ask.rs`), building and review also go through `readable()` and must keep working.
The claude.ai steps have no folders to fence and stay as they are.

## The behaviour

In `builder/api/src/history.rs`, next to `ELSEWHERE`, add:

```rust
pub(crate) const COMPARTMENTS: &str = "This assistant keeps its history in compartments, which Voice can't read yet. Read it with crew_decisions.py from your copy of Voice instead.";
/// The app can't keep a compartment map's fences yet, so its history readers stop for a member with one.
fn no_compartment_map(member: &Member) -> Result<()> {
    if member.extra.contains_key("compartments") {
        return Err(failure(COMPARTMENTS));
    }
    Ok(())
}
```

Call `no_compartment_map(&member)?;` in exactly three places, and nowhere else:

1. `claude_code_folders_in`: right after `let member = readable(home, &request.slug)?;`, before `projects` is
   checked.
2. `read_claude_code_in`: right after `let (member, _lock) = locked(home, &request.slug)?;` (the lock is an `flock`
   and writes nothing), before `projects` is checked, so a dry run and a real run both refuse.
3. `merge_histories_in`: right after `let (member, _lock) = locked(home, &request.slug)?;`, before
   `list_private`.

- The key's presence is the test, whatever its value, exactly as VF54's `refuse_compartment_map`. Do not change
  `voice-core`, `readable()`, `locked()` or any other function.
- Keep the sentence exactly as written. It names no path, so it can't leak the home folder.

## Steps (test first)

1. **Red.** In `builder/api/tests/history.rs`, using its `Home` fixture (assistant "Ari", principal "Robin") and
   invented values only, add:
   - a helper `map_in_private(h: &Home, value: serde_json::Value)` that writes `.claude/crew/ari/private.json` as
     `{"filters":{"excluded_folders":"excluded"},"compartments": value}` (keeping the fixture's filter);
   - `history_readers_refuse_a_compartment_map_without_writing`: `Home::new(true)`, `code_history(&h, 1)`,
     `map_in_private(&h, json!("compartments.json"))`; take `h.files()`; then with `safe(...)` and the exact
     sentence: `claude_code_folders_in`, `read_claude_code_in` with `dry_run` true and false (progress callback
     `panic!`s), and `merge_histories_in`; `h.files()` unchanged afterwards. (Nothing is in the state folder yet, so a
     merge check placed after `discover` would answer the "nothing to put together" sentence instead and fail.)
   - `history_readers_refuse_a_compartment_map_whatever_its_value`: the same three readers refused for
     `json!(null)`, `json!({})` and `json!(1)`, each on a fresh `Home`.
   - `history_readers_refuse_a_compartment_map_in_member_json`: leave `private.json` as the fixture wrote it; add
     `"compartments": "compartments.json"` to `.claude/crew/ari/member.json` (read, set, write back); the three
     readers refused.
   - `other_app_steps_still_work_with_a_compartment_map`: with the map in `private.json`, `can_read_in` is `Ok`, and
     `claudeai_export_status_in` is `Ok`.
   Run `cargo test --locked --jobs 2 -p voice-api --test history -- --test-threads=2` and write down which tests
   fail and on which assertion; the refusal tests must fail on the message or the files, never on a fixture panic.
2. **Green.** Add the constant, the function and the three calls.
3. **Checks**, all green: `cargo fmt --check`;
   `cargo test --locked --jobs 2 -p voice-api --test history --test reader -- --test-threads=2` (drop `--test reader`
   if that file doesn't exist in `builder/api/tests`, and say so);
   `cargo test --locked --jobs 2 -p voice-cli --test reader --test reader_app -- --test-threads=2`;
   `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (the sentence is
  user-facing; keep it as written).
- The repo is public: invented names only (Ari, Robin), no real person, member or folder. `AGENTS.md` holds.
- Do not edit `scripts/`, `voice-core`, `.ai/**`, `builder/ui`, or any other brief. Do not run
  `scripts/ci-local.sh`.
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, and the
  green runs.

## Fix-up 1 (the Verifier's must-fix and should-fixes)

On a Mac the app doesn't call the `_in` functions for folders and reading: `builder/api/src/reader_client.rs`
`claude_code_folders` and `read_claude_code` run them in the sandboxed `voice reader` child, and the parent passes
through only the error sentences in `Judge::line`'s list. `history::COMPARTMENTS` isn't in it, so a Mac user sees
"couldn't look through / read … Close it and open it again" instead. And when `~/.claude/projects` is missing, both
client functions return an empty answer before the child (and its check) ever runs.

1. **Red**, in `builder/cli/tests/reader_app.rs`, using its `Home` fixture ("Pebble") and the `available()` skip like
   its other tests: `a_compartment_map_is_refused_before_the_reader_starts`. Write
   `.claude/crew/pebble/private.json` as `{"compartments": "compartments.json"}`. Then, first with no
   `.claude/projects` folder and again after `h.code_history()`: `reader_client::claude_code_folders` and
   `reader_client::read_claude_code` with `read(true)` and `read(false)` each return `Err` whose `message` equals the
   exact `COMPARTMENTS` sentence (copy it as a test constant); `h.no_runs()` after each pair; and
   `.claude/state/pebble/decisions-claude-code.jsonl` does not exist at the end. Run
   `cargo test --locked --jobs 2 -p voice-cli --test reader_app -- --test-threads=2` and record the red.
2. **Green**, in the library only:
   - `builder/api/src/history.rs`: make `no_compartment_map` `pub(crate)`. Nothing else changes there.
   - `builder/api/src/reader_client.rs`: in `claude_code_folders` and `read_claude_code`, replace
     `history::readable(home, &request.slug)?;` with
     `history::no_compartment_map(&history::readable(home, &request.slug)?)?;`, so the check runs before
     `projects` is looked at and before any run folder or child starts.
   - In `Judge::line`'s list, add `history::COMPARTMENTS,` right after `history::ELSEWHERE,`, so a refusal from the
     child (a map added after the parent's check) still reaches the user as written.
3. **Checks**, all green: `cargo fmt --check`;
   `cargo test --locked --jobs 2 -p voice-cli --test reader_app --test reader -- --test-threads=2`;
   `cargo test --locked --jobs 2 -p voice-api --test history -- --test-threads=2`;
   `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`. Also prove the list entry the one way a test can't
   reach it in time: say so in your summary rather than adding a racy test.
