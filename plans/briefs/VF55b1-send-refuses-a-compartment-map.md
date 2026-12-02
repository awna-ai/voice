# VF55b1: the app's send step refuses a member with a compartment map

Card: VF55b1. Small. Branch `lane-v1/VF55b1`, off `origin/main` `87f05b2`.

## Why

Only Python's `scripts/crew_decisions.py` keeps a compartment map's fences. VF52 made its `merge` leave out a stored
record that a later fence covers, so the merged `decisions.jsonl` that `voice build` reads is clean once it is merged
again. But the app's send step, `builder/api/src/sending.rs` `send_with` (the app's `radio_send_history` and the CLI's
`voice radio send` both reach it), sends the unmerged `decisions-claude-code.jsonl` to the fleet's build computer with
no map check. History mined before a map was added can still leave the machine that way, and no merge fix reaches
that file. The owner's ruling (V-Q34, 2026-12-02): the send step refuses a member with a map.

VF54's CLI refusals point the user to the Python command. They must also say that after a fenced folder is added,
the user runs Python's `merge` again before `voice build`, because a corpus merged earlier still holds that folder's
records (the owner accepted that stale window).

## The behaviour

1. **`builder/api/src/history.rs`.** Add, next to `no_compartment_map`:

   ```rust
   /// VF54's rule: a `compartments` key in the merged config, whatever its value.
   pub(crate) fn has_compartment_map(member: &Member) -> bool {
       member.extra.contains_key("compartments")
   }
   ```

   and make `no_compartment_map` use it (`if has_compartment_map(member) {`). Nothing else in `history.rs` changes.

2. **`builder/api/src/sending.rs`.** Add a constant beside `HISTORY_FAILED`:

   ```rust
   const COMPARTMENTS: &str = "This assistant keeps its history in compartments, which Voice can't send to another computer yet, so nothing left this computer.";
   ```

   In `send_with`, directly after `let (assistant, _, record) = pairing::assistant(home, slug)?;` and **before** the
   `is_member` check, add:

   ```rust
   if crate::history::has_compartment_map(&assistant) {
       return Err(failure(COMPARTMENTS));
   }
   ```

   So the refusal comes before the history file is read, the state lock is taken, a pending copy is written and the
   Radio is called. `history_status` and `take_with` do not change.

3. **`builder/cli/src/main.rs` `refuse_compartment_map`.** Append one sentence to the message, after
   `add --help to see its options.`:

   ` After you add a fenced folder, run that script's merge again before voice build, because history merged earlier still holds records from that folder.`

   (one space before `After`; the message still ends with a full stop and no newline of its own). Keep the rest
   exactly. Do not touch `builder/cli/src/record.rs`'s message.

## Steps (test first)

1. **Red.**
   - `builder/api/src/sending/tests.rs`, with its `assistant()` fixture ("Wren", principal "Robin") and invented
     values only. Add a helper that puts `"compartments": <value>` into the merged config, once in
     `.claude/crew/wren/member.json` (read, set, write back) and once in `.claude/crew/wren/private.json` (create or
     update it; find where the fixture's member files live first). Then:
     - `send_refuses_a_compartment_map_before_reading_locking_or_radio`: `assistant(&h.0, true)`, write a
       `decisions-claude-code.jsonl` (mode 0600, one `record(...)` line) in the state folder, put the map in
       `private.json` as `json!("compartments.json")`. Snapshot every file (path and bytes) under `h.0` first.
       `send_with(&h.0, "wren", &fake.radio())` with `FakeRadio::answering(&[])` returns `Err` whose `message` is
       the exact sentence above; `fake.requests()` is empty; no `pending-send.jsonl` and no `last-sent.json`
       exist; the snapshot is unchanged afterwards.
     - `send_refuses_a_compartment_map_whatever_its_value_and_wherever_it_is`: for `json!(null)`, `json!({})`,
       `json!(1)` in `private.json`, and `json!("compartments.json")` in `member.json`, each on a fresh `Scratch`:
       the same refusal and no Radio request.
     - `send_refusal_for_a_map_comes_before_the_builder_check`: `assistant(&h.0, false)` (this computer builds) with
       a map: the compartments sentence, not "This computer builds Wren…".
     - `other_send_steps_still_work_with_a_compartment_map`: `assistant(&h.0, true)` with a map in
       `private.json`: `history_status(&h.0, "wren")` is `Ok`.
   - `builder/cli/tests/compartment_refusal.rs` `assert_refused`: expect the new sentence appended.
   - Run `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2` and
     `cargo test --locked --jobs 2 -p voice-cli --test compartment_refusal -- --test-threads=2`. Write down which
     tests fail and on which assertion. The refusal tests must fail on the message, the Radio requests or the files,
     never on a fixture panic; `other_send_steps_still_work_with_a_compartment_map` may already pass (say so).
2. **Green.** The three changes above, nothing more.
3. **Mutation checks** (`cp` a backup, edit, run, restore with `cp`, confirm with `cmp`; never `git checkout --`):
   (a) move the new check in `send_with` to just after the `history` read: the first test must go red;
   (b) make `has_compartment_map` return `false`: the sending tests and `builder/api/tests/history.rs`'s refusal tests
   must go red. Report each result.
4. **Checks**, all green: `cargo fmt --check`;
   `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2`;
   `cargo test --locked --jobs 2 -p voice-api --test history -- --test-threads=2`;
   `cargo test --locked --jobs 2 -p voice-cli --test compartment_refusal --test radio -- --test-threads=2` (drop
   `--test radio` if that file doesn't exist and say so);
   `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (both sentences are
  user-facing; keep them as written).
- The repo is public: invented names only (Wren, Robin), no real person, member or folder. `AGENTS.md` holds.
- Do not edit `scripts/`, `voice-core`, `builder/ui`, `.ai/**` or any other brief. Do not run
  `scripts/ci-local.sh`.
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, the
  mutation results and the green runs.

## Fix-up 1 (the Verifier's wording should-fix)

"so nothing left this computer" is true only for this call: if a send succeeded before the map was added, a user can
read it as "nothing ever left". Change the sentence to exactly:

`This assistant keeps its history in compartments, which Voice can't send to another computer yet, so nothing was sent this time.`

1. **Red:** in `builder/api/src/sending/tests.rs`, replace the old sentence with the new one everywhere it is
   asserted (better: one test constant used by all the send-refusal tests). Run
   `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2` outside any sandbox that blocks Unix
   sockets if you can; if you can't, say so and stop after the edit.
2. **Green:** change `COMPARTMENTS` in `builder/api/src/sending.rs` to the new sentence. Nothing else.
3. **Checks:** `cargo fmt --check`; `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`.

Commit nothing. Same rules as above.
