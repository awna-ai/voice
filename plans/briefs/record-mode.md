# Brief: record mode (card QWEieziJ, lane V)

Read first: `AGENTS.md` at this repo's root, then these skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/project-config/SKILL.md`.

## Goal

`record` gains one optional field, `mode`, whose value is `tactical` or `linear`. It names how the
assistant refined her answer. Add it to **both** implementations and keep them byte-identical:

- Python: `scripts/crew_decisions.py`, in `cmd_record` and the `record` argparse block near line 4410.
- Rust: `builder/cli/src/record.rs` (`RecordInput`, `record_command`, the row it builds).

It is expand-only. A call without `--mode` must write exactly the bytes it writes today, and
every existing test must still pass unchanged.

## Exact behaviour

1. **Flag:** `--mode` takes one of `tactical` or `linear`, nothing else. It is optional, and in Rust
   it `conflicts_with("stdin")` like the other flags. In Python, use `choices=("tactical", "linear")`;
   in Rust, use `value_parser(["tactical", "linear"])`.
2. **Stdin:** with `--stdin`, the JSON object may carry an optional `"mode"` key: `"tactical"`,
   `"linear"` or `null`. Any other value is a usage error (exit 2, nothing written), with the
   message `mode must be tactical or linear` in both implementations, as `tier` is checked today.
   In Rust, `RecordInput` gains `mode: Option<String>`, keeps `#[serde(deny_unknown_fields)]`, and
   the value check goes beside the existing kind and tier checks. In Python, add `"mode"` to the
   optional keys passed to `stdin_object`, and include it in the "either stdin or flags" check.
3. **Row:** when a mode is given (and is not null), the `live.jsonl` row gains `"mode": "<value>"`
   as its **last key**: after `fence_folder` in Rust, and after `fence_folder_resolved` and
   `compartment` (when present) in Python. When no mode is given, the row has no `mode` key at all,
   not even `"mode": null`.
4. **Output line:** the printed `recorded a … decision …` line does not change.
5. **Docs:** add `[--mode tactical|linear]` to the `record` synopsis in the module docstring near
   line 73 of `crew_decisions.py`. Nothing else in the docs changes.
6. **Readers:** check every reader of `live.jsonl` or `decisions-live.jsonl` in `scripts/` and
   `builder/` (for example `mine_live`, the ingest miner in `builder/ingest/src/mine.rs`, and
   anything with `deny_unknown_fields` that parses these rows). Each must accept a row with a
   `mode` key. If one rejects it, fix that reader in this same change and add a test for it. If
   none does, say so in your final message and name each reader you checked.

## Tests first (red, then green)

- Rust, `builder/cli/tests/record.rs`: extend the byte-parity tests (`stdin_records_match_flags_and_python_bytes`
  and `records_match_python_bytes_with_and_without_optional_fields`) so that the same input goes
  through Python and Rust **with** `--mode linear` (flags) and `"mode": "tactical"` (stdin), and the
  rows compare byte-identical, timestamp aside, as they do today. Keep the existing no-mode cases.
- Rust: add `"mode": "strategic"` and `"mode": 3` to the stdin refusal cases in
  `stdin_record_refusals_are_usage_errors_and_do_not_write`. Expect exit 2 and nothing written.
  Add `"mode": null` to the null-optional-fields case and expect no `mode` key in the row.
- Python, in this repo's existing test file for `crew_decisions.py` record (find it under `tests/`):
  add cases for flag present, flag absent (no key), stdin null (no key), and an invalid value
  (exit 2, nothing written).
- Run each new test before writing the implementation, and confirm it fails for the right reason.

## Verification

- `cargo test -p voice-cli --test record` and the Python test file you changed.
- Then `scripts/ci-local.sh --tier touched`. The machine is under load: do not run the full tier.
- Pass `-j 2` to cargo, or set `CARGO_BUILD_JOBS=2`.

## Do not

- Do not touch any other `record` field, the output line, or the compartments refusal in `record.rs`.
- Do not add a mode to the member template, `SKILL.md` files, or anything outside the files above
  and their tests.
- Do not commit. Leave the changes in the working tree; Claude reviews and commits them.
