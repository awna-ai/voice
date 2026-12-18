# PB8.7d1: the recorded answers become training answers, the engine

Brief for Codex (lane V, runner V9). Card `3ws4SLk8`. Spec: lane V's handoff § PB8.7d1 (split from PB8.7d).
Plan `2026-11-12-pb8-9-one-assistant-many-computers.md` step 2.4.

Read first, and follow them: this repo's `AGENTS.md`;
`~/.codex/skills/tdd-skill/SKILL.md`; `~/.codex/skills/security-and-hardening/SKILL.md`;
`~/.codex/skills/code-quality/SKILL.md`.

## What to build

A Rust port, in the `voice-ingest` crate (`builder/ingest`), of three Python functions in
`scripts/crew_decisions.py`: `mine_live` (line ~4016), `live_record` (~3968) and `history_questions` (~3956),
**for a member with no compartment map only**. Also one change to `corpus::discover`. No CLI command, no
app screen, no API route: those are PB8.7d2. Do not touch the Python.

Write the tests first and run them red (failing on their assertions, not on compile errors: add the
functions as `todo!()`-free stubs that return wrong values first if you need the tests to compile), then
make them green.

### 1. New module `builder/ingest/src/live.rs`, declared `pub mod live;` in `lib.rs` (keep the list sorted)

```rust
pub const MAX_LIVE_BYTES: u64 = 64 * 1024 * 1024; // u64: private.rs's readers take a u64 cap

#[derive(Debug, Default, PartialEq)]
pub struct LiveMined {
    pub records: Vec<serde_json::Map<String, serde_json::Value>>,
    pub no_answer: usize,   // Python's skipped['with no answer from you']
    pub known: usize,       // skipped['already in the history']
    pub unreadable: usize,  // skipped['unreadable lines']
    pub personal: usize,    // dropped['personal']
    pub secret: usize,      // dropped['secret']
}

pub fn asked(text: &str) -> String;
pub fn history_questions(files: &[(String, Vec<u8>)]) -> voice_core::Result<std::collections::HashSet<String>>;
pub fn mine_live(member: &Member, filters: &Filters, home: &Path, log: &[u8],
                 known: &HashSet<String>) -> LiveMined;
pub fn live_summary(name: &str, mined: &LiveMined) -> String;
pub fn mine_live_state(member: &Member, filters: &Filters, home: &Path, name: &str)
                       -> voice_core::Result<Option<LiveMined>>;
```

Use the crate's existing error type and paths exactly as `mine.rs` and `corpus.rs` import them; the
signatures above give the shape, match the crate's real import names.

**`asked(text)`** = Python `asked`: replace every run of whitespace (each char where
`crate::python::py_space` is true) with one space, trim `py_space` chars from both ends, then lowercase
with `str::to_lowercase`. Python uses `casefold()`; Rust has no casefold. Put a one-line comment saying the
two differ only for a few letters (for example `ß`), where a question is then not recognised as already
in the history. Do not add a dependency.

**`history_questions(files)`**: `files` is every `(name, bytes)` of a state-folder file whose name starts
`decisions-` and ends `.jsonl`, **except** exactly `decisions-live.jsonl` (skip it inside the function too, so
a caller passing it changes nothing). Decode each with `String::from_utf8_lossy`, split on `'\n'`, skip lines
that are empty after trimming `py_space`, parse each with `serde_json::from_str::<Value>`. A line that fails
to parse returns `Error::Invalid(format!("{name}: line {n} is not JSON"))` (1-based `n`). For each object
whose `"kind"` is the string `"question"` and whose `"question"` is a string, insert `asked(question)`.

**`live_record`** (private fn, returns `Result<Map<String, Value>, Skip>` where `Skip` is a private enum
`NoAnswer | Unreadable`). Port of Python `live_record` with `m.compartments is None`, so every
compartment/fence branch that needs `m.compartments` is gone. Step by step, for one parsed line `line: &Value`:

1. Not a JSON object → `Unreadable`.
2. For each key in `["fence_folder", "fence_folder_resolved"]`: if its value is a string that fully matches
   `^-[a-z0-9-]*$`, remember it. Otherwise ignore it (never skip the line for it).
3. `work`: if `line["work"]` is a non-empty string, `work_spelling = crate::mine::fence_folder(work, home, None)`
   (returns `None` for a relative path). Otherwise `None`.
4. `spelling` = the remembered `fence_folder` if any, else `work_spelling`.
5. `answer = line[member.answer_field()]`: not a string, or empty after trimming `py_space` → `NoAnswer`.
6. `question = line["question"]`, `pick = line[member.pick_field()]`: unless both are strings that are
   non-empty after trimming `py_space` → `Unreadable`.
7. `line["timestamp"]`: not a string → `Unreadable`; `crate::claudeai::utc(ts)` returning `None` →
   `Unreadable`; else `when` = its result.
8. `label = format!("{} (Recommended)", pick_trimmed)`. If `answer_trimmed == pick_trimmed`:
   `picks = [label]`, `own_words = ""`; else `picks = []`, `own_words = answer_trimmed`. ("trimmed" always
   means trimming `py_space` chars from both ends.)
9. Build the record, inserting keys in exactly this order (the map preserves order; the output must match
   Python's bytes):
   `id` = `record_id("question", "live", &when, question)` (the untrimmed question string), `kind` = `"question"`,
   `timestamp` = `when`, `project` = `"live"`, then `fence_folder` = `spelling` only if `Some`,
   then `fence_folder_resolved` only if it was remembered in step 2, then `compartment` = `line["compartment"]`
   only if it is a non-empty string, then `header` = `""`, `question` = the untrimmed question,
   `multiSelect` = `false`, `options` = `[{"label": label, "description": ""}]`, `recommended` = `label`,
   `picks`, `own_words`, `notes` = `""`, `outcome` = `crate::mine::outcome(&picks, &own_words, Some(&label))`,
   `split` = `"train"`, and last `member.pick_field()` = `label`.
   `record_id` is private in `mine.rs`: make it `pub(crate)` and reuse it; do not copy it.

**`mine_live(member, filters, home, log, known)`**: port of Python `mine_live`'s loop. Decode `log` with
`String::from_utf8_lossy` (Python uses `errors="replace"`), split on `'\n'`, skip lines empty after trimming
`py_space`. Parse each with `serde_json::from_str::<Value>`; a parse error counts `unreadable`. Then
`live_record`; `NoAnswer` → `no_answer += 1`, `Unreadable` → `unreadable += 1`. A record whose
`asked(question)` is in `known` → `known += 1` (checked after `live_record`, before privacy, as in Python).
Then `crate::privacy::privacy(filters, &Value::Object(record.clone()))`: `Ok(Some(Kind::Secret))` →
`secret += 1`, `Ok(Some(Kind::Personal))` → `personal += 1`, `Ok(None)` → keep, `Err(_)` → count as
`unreadable` (cannot happen for these records; do not panic). Sort kept records by
`(timestamp, id)` as strings. The size cap is not checked here; the caller checks it.

**`live_summary(name, m)`**: exactly the two lines Python prints, each ending in `\n`:
`"{name}: kept {kept} answers; skipped {no_answer} with no answer from you, {known} already in the history, {unreadable} unreadable lines\n{name}: dropped {personal} personal records, {secret} secret records\n"`
(Python's optional `, N in a fenced folder` part is never printed without compartments.)

**`mine_live_state(member, filters, home, name)`**:
1. If `member.extra.contains_key("compartments")` → `Err(Error::Invalid(...))` with the text
   `"{member.name} keeps history by compartment, and Voice can't read its recorded answers yet."`, before
   reading anything.
2. Read the state folder's `live.jsonl` (the folder `private.rs` addresses by `(home, &member.slug)`) with
   `private.rs`'s existing bounded optional reader: read the doc comments of `read_private_optional_at_max`
   and `read_private_owned_optional_at_max` and use the one that refuses a link or non-regular file and
   takes a byte cap. Pass a cap that lets you tell "over `MAX_LIVE_BYTES`" apart (for example
   `MAX_LIVE_BYTES + 1`, if the reader returns the bytes up to the cap; if instead it errors when over, map
   that error). A missing file → `Ok(None)`, and nothing is written.
3. Over `MAX_LIVE_BYTES` → `Err(Error::Invalid(format!("{name}: the log is over 64 MiB")))`, nothing written.
4. `known` = `history_questions` of every name from `list_private(home, &member.slug)` that starts
   `decisions-` and ends `.jsonl` (minus `decisions-live.jsonl`), each read with `read_private`.
5. `mine_live`, then `write_private(home, &member.slug, "decisions-live.jsonl", to_jsonl(&records).as_bytes())`
   (`crate::mine::to_jsonl`). Write it even when no record is kept (Python writes an empty file).
6. Return `Ok(Some(mined))`.

### 2. `corpus::discover` (`builder/ingest/src/corpus.rs`)

> Superseded by fix-up 1: only `decisions-live-from-*.jsonl` trains (`starts_with("decisions-live-from-")`), so a Mac
> named `live-<x>` keeps its history's holdout. Read `pb8.7d1-live-answers-engine-fixup-1.md` § 7.

Every `decisions-live-*.jsonl` (for example `decisions-live-from-demo.jsonl`, PB8.7d3 writes those) is
`Mode::Train`, as well as `decisions-live.jsonl`. Change only the `Mode::Train` condition: add
`|| s.starts_with("decisions-live-")`. Update the comment above it in the same words' style.

## Tests (write these first, red, then green)

Put rule tests in a new `builder/ingest/tests/live_rules.rs` and the parity test in
`builder/ingest/tests/live_parity.rs`, using `mod common;` and its `Scratch`, `repo`,
`parity_tools_available` exactly as `mine_parity.rs` does. Invented people and folders only (AGENTS.md:
no real person, no real path). Use a member built like `mine_parity.rs`'s `config(true)` (Ari / Robin), so
`answer_field()` is `robin_answer` and `pick_field()` is `ari_pick`.

Rule tests, one `#[test]` each:
1. An answer equal to the pick (after trimming) gives `picks == [label]`, `own_words == ""`,
   `outcome == "took_rec"`; the full record serialises (via `to_jsonl`) to one exact expected line you write
   out by hand, with every key in the order above.
2. An answer that differs gives `picks == []`, `own_words` the trimmed answer, `outcome == "own_words"`.
3. A missing, non-string or blank answer counts `no_answer`.
4. Each of: invalid JSON, a JSON array line, a missing question, a blank pick, a non-string timestamp, an
   unparseable timestamp → `unreadable`. Blank lines are not counted at all.
5. A question already in `decisions-history.jsonl` with different spacing and case is skipped as `known`;
   the same question only in `decisions-live.jsonl` is not.
6. A record matching the member's personal pattern counts `personal`; one matching the secret pattern
   counts `secret`; neither is kept.
7. `fence_folder` from the line is kept when it matches `^-[a-z0-9-]*$`; an invalid one is ignored and the
   `work` spelling is used; a relative `work` gives no `fence_folder`; `fence_folder_resolved` is copied
   only when valid; `compartment` is copied only when a non-empty string.
8. Kept records are sorted by timestamp, then id (two lines with the same timestamp, written out of order).
9. `mine_live_state`: no `live.jsonl` → `Ok(None)` and no `decisions-live.jsonl` exists afterwards.
10. `mine_live_state`: a log of `MAX_LIVE_BYTES + 1` bytes → the exact error text, and no
    `decisions-live.jsonl` is written. (Write that file with a sparse `set_len` or one big write in a
    scratch home; keep the test under a few seconds.)
11. `mine_live_state`: a member whose `extra` holds `compartments` → the exact refusal text, and a
    `live.jsonl` present is not read (put a `decisions-live.jsonl` there first and assert it is unchanged).
12. `mine_live_state` writes `decisions-live.jsonl` with mode `0o600`, also when every line was skipped
    (empty file).
13. `live_summary` returns the exact two lines.
14. `corpus::discover` gives `Mode::Train` for `decisions-live-from-demo.jsonl`, and still `Mode::History`
    for `decisions-lively.jsonl`. Extend the existing discover test in `tests/corpus_rules.rs` rather than
    starting a new one, if one lists names and modes.

The state folder for `mine_live_state` tests: build it the way existing `private_*` tests in
`builder/ingest/tests/` make a scratch home and member state folder (read one, for example
`private_write.rs`); never write under the real `~`.

Parity test (`live_parity.rs`), skipped when `parity_tools_available()` is false, like `mine_parity.rs`:
- One scratch home. Member `member.json` with `state_dir` set to that home's state folder for the member
  slug (the same folder `mine_live_state` uses), and a `private.json` beside it holding
  `{"sources":[{"name":"live","kind":"live","consent":"2026-01-01"}]}`.
- One invented `live.jsonl` in the state folder with at least: two kept lines (one took_rec, one own_words,
  same timestamp so the id order matters), one with no answer, one unreadable, one already in a
  `decisions-history.jsonl` you also write there, one personal, one secret, one with a valid `fence_folder`,
  one with only a `work` path.
- Run the Python with `HOME` set to the scratch home: `python3 -I scripts/crew_decisions.py --member
  <member.json> sources mine` (run `--help` for the `sources` subcommand first and use its real argv). Save
  its `decisions-live.jsonl` bytes and stdout, delete its `decisions-live.jsonl`, then run
  `mine_live_state(..., "live")`. Assert the Rust file's bytes equal the Python's, and
  `live_summary("live", &mined)` equals the Python stdout exactly.

## Done when

- `cargo fmt --check`, `cargo clippy -p voice-ingest --all-targets --locked -- -D warnings` and
  `cargo test --locked -p voice-ingest` pass (use `-j 2` and `--test-threads=2`: the machine is busy).
- Every test above was seen red before the code that turns it green.
- Commit on branch `lane-v9/pb8.7d1`, one commit, message from a file (`git commit -F`), first line
  `PB8.7d1: recorded answers become training answers (engine) (lane: V9)`, with this brief file in the same
  commit. Do not push.

## Never

- Never change `scripts/crew_decisions.py` or any Python test.
- Never add a dependency.
- Never read or write the real home directory, any real member folder, or real history.
- Never add a CLI command, API route or screen.
