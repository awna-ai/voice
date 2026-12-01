# VF52 (with VF49): every stored-record reader drops what a later fence covers

Cards: VF52, and VF49 (the same fix, which also names `tally`). Branch `lane-v1/VF52`, off `origin/main` `2cb7a24`.

## Why

`mine` never opens a fenced folder, so a stored corpus holds a fenced record only when the fence was added after the
history was mined. Python's `scripts/crew_decisions.py` re-checks stored records against today's fences only in
`similar` (`cmd_similar`, through `record_compartment`) and the live-log mine. `merge`, `chunk`, `split` and `tally`
pass such a record on: mine with the cwd `~/projects/work/secret-sub`, then add that fence, and
`chunk --corpus mined.jsonl --out-dir chunks` still writes the record into `train-01.jsonl`, the file sent to
labelers.

The Rust `voice chunk`, `voice split` and `voice tally` (`builder/cli/src/main.rs`) have no compartment handling.
VF54 made the Rust `mine`, `folders`, `merge` and `similar` refuse a member with a compartment map. Its brief left
`chunk`, `split` and `tally` alone because Python's versions did not read the map either. After this slice they do.

## Decided at pickup

1. **Python: one shared helper, used by `merge`, `chunk`, `split` and `tally`.** It drops every record
   `record_compartment(m.compartments, r)` returns `"fenced"` for. Without a compartment map
   (`m.compartments is None`) it keeps every record and prints nothing.
2. **Python `shingle` is left unchanged on purpose.** It is a leak check: it reports n-grams a generated document
   shares with the corpus. Dropping fenced records there would hide a fenced record's text leaking into a document,
   and what it prints is text the document already holds. A test pins that it still counts a fenced record's text.
3. **Rust: `voice chunk`, `voice split` and `voice tally` refuse a member with a map**, with the existing
   `refuse_compartment_map(&member, &member_dir, "<command>")`, before any lock, state folder or corpus read. The
   message already names the Python command of the same name, which now handles the map. Rust `voice shingle`,
   `check-labels`, `distil-in` and `score` are not changed (they read chunks, labels or answers that the fixed
   commands produce, or are the leak check).
4. Out of scope: `build`, `refresh`, `interview`, `keep`, the app and `sending.rs` (VF55b, waiting on V-Q34).

## The Python change (`scripts/crew_decisions.py`)

Add, next to `record_compartment`:

```python
def unfenced(m, records, command):
    """Drop every stored record a fence covers today, so a record mined before its fence was added never
    reaches a written file or a count. Without a compartment map every record is kept."""
    if m.compartments is None:
        return records
    kept = [r for r in records if record_compartment(m.compartments, r) != "fenced"]
    left_out = len(records) - len(kept)
    if left_out:
        print(f"{command}: left out {left_out} {'record' if left_out == 1 else 'records'} from a fenced folder",
              file=sys.stderr)
    return kept
```

Use it:

- `cmd_chunk`: `corpus = unfenced(m, read_jsonl(args.corpus), "chunk")`.
- `cmd_split`: filter the corpus with `unfenced(m, …, "split")` before picking the held-out questions.
- `cmd_tally`: `corpus = unfenced(m, read_jsonl(args.corpus), "tally")`. Then drop from the labels **only** the ids
  of the records `unfenced` removed (compute `removed = {r["id"] for r in full} - {r["id"] for r in corpus}`;
  `labels = {k: v for k, v in labels.items() if k not in removed}`) before calling `tally`, so a fenced record's
  label is not reported as `unknown`. A label for an id that was never in the corpus must still fail as `unknown`.
- `cmd_merge`: read each input's records, check each line is a dict first (the existing check and message stay
  first), then pass the input's records through `unfenced(m, records, "merge")` once per input file is **not** wanted
  (one stderr line per run is): instead collect the fenced count across all inputs inside the loop
  (`if m.compartments is not None and record_compartment(m.compartments, r) == "fenced": fenced += 1; continue`,
  placed after the dict and round-split checks and before the duplicate check), and after the loop print the same
  sentence as the helper, `merge: left out N record(s) from a fenced folder`, to stderr when N > 0. Keep merge's
  stdout lines byte-for-byte unchanged. Factor the sentence into one small function both use, so the wording lives
  once.
- Update the usage text at the top of the file: after the `merge` entry's lines, add one line
  `      Records a fence now covers are left out, here and in chunk, split and tally.` Do not reword other lines.

## The Rust change (`builder/cli/src/main.rs`)

- `chunk`: right after `member_and_home`, call `refuse_compartment_map(&member, &member_dir, "chunk")?;` (before
  `history_lock_existing`).
- `split_corpus`: right after `checked_member`, before the lock, `refuse_compartment_map(&member, &member_dir,
  "split")?;`. It refuses with `--dry-run` too.
- `tally`: right after `member_and_home`, `refuse_compartment_map(&member, &member_dir, "tally")?;`.

`member_dir` may need to be borrowed rather than moved; adjust minimally.

## Tests first (red, then green)

Invented names and texts only. No real person, project or path.

Python, in `tests/crew_decisions_test.py`, class `Compartments` (reuse its `setUp`, `save_config` and the row shape
of `test_similar_drops_a_stored_record_a_later_fence_covers`: one `secret-lab` record and one `work` record, then
`self.config["fenced"].append("~/projects/secret-lab")` and `save_config()`):

1. `test_chunk_drops_a_stored_record_a_later_fence_covers`: both rows `split: "train"`; run `chunk --corpus d.jsonl
   --out-dir chunks`; `train-01.jsonl` holds only the `work` id, the secret text appears in no file under `chunks`,
   exit 0, stderr contains `chunk: left out 1 record from a fenced folder`. Also a held-out question row from
   `secret-lab` never reaches `heldout-01.jsonl` (use question rows with the fields `QUESTION_FIELDS` names).
2. `test_split_drops_a_stored_record_a_later_fence_covers`: two held-out question rows, one per project; the
   questions and answers files hold only the `work` one; stdout says `split 1 held-out questions`.
3. `test_merge_drops_a_stored_record_a_later_fence_covers`: the secret row in each of `--in`, `--train` and
   `--rounds` inputs (round rows need `split` `train` or `heldout`) beside work rows; the output holds no
   `secret-lab` record; stderr has the left-out sentence once with the right count; stdout's existing lines
   unchanged in form.
4. `test_tally_drops_a_stored_record_a_later_fence_covers`: labels for both ids; exit 0; the secret record's
   category is absent from the result (`--json`), and no `unknown` error. A second case: an extra label for an id
   in neither record still fails with `unknown`.
5. `test_shingle_still_counts_a_fenced_records_text`: a doc holding the secret row's text; `shingle --corpus …`
   (check its real argv in `parser_for`) exits 1 and reports overlaps.
6. `test_readers_keep_every_record_without_a_map`: a member without `compartments` (the `ADA` member, as other
   classes use it) running `chunk` on both rows keeps both and prints no left-out line.

Rust, in `builder/cli/tests/compartment_refusal.rs` (reuse `Fixture`, `seed`, `add_map`, `snapshot`,
`assert_refused`):

7. `chunk_refuses_a_map`, `split_refuses_a_map` (and with `--dry-run`), `tally_refuses_a_map`: seed, add a map,
   snapshot, run with valid-looking arguments (`chunk --corpus decisions.jsonl --out-dir chunks`, `split --corpus
   decisions.jsonl --questions q.jsonl --answers a.jsonl`, `tally --corpus decisions.jsonl --labels labels.json`),
   `assert_refused`, and the snapshot is unchanged (nothing written).
8. Extend `without_a_map_the_four_still_run` (rename it `without_a_map_the_commands_still_run`) so `chunk` and
   `split` still exit 0 without a map.

Mutation check: for each of the four Python call sites and the three Rust calls, remove the call and confirm its test
goes red, then restore with `cp` from a backup and `cmp` (never `git checkout --`).

## Gate

`python3 -m unittest tests.crew_decisions_test` (and any suite that fails because of this change),
`cargo fmt --check`, `cargo test --locked -p voice-cli --test compartment_refusal` (the crate name is in
`builder/cli/Cargo.toml`), `cargo clippy --all-targets --locked -- -D warnings`. Report each command's result.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`. Follow the repo's `AGENTS.md` (no real people, no fixed paths, no audio).
Commit tests first (`tests: …`), then the code (`scripts: …` or `cli: …`), each message from a file with
`git commit -F`, each ending `(lane: V1)`.
