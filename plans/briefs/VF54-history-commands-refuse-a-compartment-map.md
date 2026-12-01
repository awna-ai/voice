# VF54: `voice mine`, `folders`, `merge` and `similar` refuse a member with a compartment map

Card: VF54. Small. Branch `lane-v1/VF54`, off `origin/main` `8c1b4d4`.

## Why

A member can have a compartment map: a `compartments` key in its `member.json`, or in the `private.json` laid over
it. VF53 made the Rust `voice record` refuse such a member. No other Rust command reads the map, so for such a
member they work as if no folder were fenced. Python's `scripts/crew_decisions.py` uses the map in these commands:

- `mine`: never opens a fenced folder's transcripts, and applies `compartments.<name>.filters`.
- `folders`: lists transcript folders without opening fenced ones.
- `merge`: drops fenced records and applies the compartment filters to records `mine` stamped `filtered_as`.
- `similar`: drops every record whose project is fenced now, and keeps only the current compartment's records.

The Rust `voice mine`, `voice folders`, `voice merge` and `voice similar` (`builder/cli/src/main.rs`) do none of
this.

**Decided at pickup: these four refuse, as `record` does.** Each has a Python command of the same name that
handles the map, and no script calls the Rust four for a member with a map. Porting Python's path rules is a large,
security-sensitive port; a refusal fails closed.

**Out of scope, on purpose:** `build`, `refresh`, `interview` and `keep` also read the history, and a member with a
map runs them through its growth loop, so a refusal there would stop that loop. They need the port instead, on
their own card. Do not touch them. `tally`, `split`, `score`, `chunk` and the rest match Python, whose versions do
not read the map either. The `claudeai` commands have no Python counterpart and no folders to fence.

## The behaviour

Add one function to `builder/cli/src/main.rs`, next to `checked_member`:

```rust
/// Stops a history command for a member with a compartment map: it can't keep the map's fences yet.
fn refuse_compartment_map(
    member: &voice_core::member::Member,
    member_dir: &std::path::Path,
    command: &str,
) -> Result<()> {
    if member.extra.contains_key("compartments") {
        return Err(Error::Invalid(format!(
            "{name} keeps history by compartment, and voice {command} can't do that yet, so it stopped before \
             reading your history. From your copy of Voice, run python3 scripts/crew_decisions.py --member {path} \
             {command} instead; add --help to see its options.",
            name = member.name,
            path = member_dir.join("member.json").display(),
        )));
    }
    Ok(())
}
```

Call it in exactly these four places, and nowhere else:

1. `fn mine`: right after `let member = checked_member(&member_dir, &home)?;`, as
   `refuse_compartment_map(&member, &member_dir, "mine")?;`. It must come before `projects_path`,
   `Filters::compile` and the history lock, so a refused run creates no state folder, also with `--dry-run`.
2. `fn folders`: right after `let member = read_member(&member_dir.join("member.json"))?;`, with `"folders"`.
3. `fn merge`: right after `let member = checked_member(&member_dir, &home)?;`, with `"merge"`, before the lock.
4. `fn similar`: right after `let (member, home) = member_and_home(&member_dir)?;`, with `"similar"`, before
   `corpus_at`. The `--stdin` read stays where it is (it reads only the query).

- The key's presence is the test, whatever its value (a path, an object, `null`, anything), exactly as in
  `record.rs`. `voice_core::member::read_member` already lays `private.json` over `member.json` into
  `Member::extra`, so this one check covers both files. Do not change `voice-core`.
- Keep the sentence exactly as written: `main` prints it as `voice: <message>` and exits 1.
- Do not change `builder/cli/src/record.rs` or its tests; its sentence stays its own.

## Steps (test first)

1. **Red.** Add a new test file `builder/cli/tests/compartment_refusal.rs`. Build its fixture the way
   `builder/cli/tests/mine.rs` does (a temp `HOME`, `new_member` from `crew/_template` named "Wren" for principal
   "Robin", one transcript at `.claude/projects/projects-demo/session.jsonl` holding the message
   `"Use the small patch."`, and a `run(command, args)` that runs the built `voice` with `env_clear`, `HOME`, `PATH`
   and the member folder as the first argument after the command). Add two helpers:
   - `seed(&self)`: runs `voice mine` and then `voice merge --in decisions-claude-code.jsonl` on the member
     *before* any map is added, asserting each exits 0, so `~/.claude/state/<slug>/decisions.jsonl` exists.
   - `add_map(&self, value: serde_json::Value)`: reads `member.json`, sets `"compartments"` to `value`, and writes it
     back (as `record.rs`'s tests edit it).
   - `snapshot(&self)`: every file under `.claude/state` (path and bytes, sorted), or empty when the folder is
     missing.
   - `assert_refused(&self, out: &Output, command: &str)`: exit code 1; stdout empty; stderr equals
     `voice: <the sentence>\n` with `Wren`, `command` and `self.member.join("member.json")`; stderr does not contain
     the transcript message.

   The tests, invented values only:
   - `mine_refuses_a_map_in_member_json`: no seed; `add_map(json!("compartments.json"))`; `mine` refused; and
     `.claude/state` does not exist afterwards.
   - `mine_refuses_a_map_in_private_json`: no seed; leave `member.json` alone and write `private.json` beside it
     holding `{"compartments": "compartments.json"}`; `mine` refused; no `.claude/state`.
   - `mine_dry_run_refuses_a_map`: no seed; map in `member.json`; `mine --dry-run` refused; stdout empty.
   - `mine_refuses_a_map_whatever_its_value`: for each of `json!(null)`, `json!({})` and `json!(1)`, on a fresh
     fixture, `mine` refused and no `.claude/state`.
   - `folders_refuses_a_map`: map in `member.json`; `folders` refused; stdout does not contain `projects-demo`.
   - `merge_refuses_a_map`: `seed()`, then the map; take `snapshot()`; `merge --in decisions-claude-code.jsonl`
     refused; `snapshot()` unchanged.
   - `similar_refuses_a_map`: `seed()`, then the map; `similar --query "small patch"` refused; stdout empty.
   - `similar_stdin_refuses_a_map`: `seed()`, then the map; `similar --stdin` with stdin
     `{"query": "small patch"}` refused.
   - `without_a_map_the_four_still_run`: `seed()` with no map; `folders` exits 0 and lists `projects-demo`;
     `similar --query "small patch"` exits 0. (This guards against a check that refuses everyone.)

   Run `cargo test --locked -p voice-cli --test compartment_refusal -- --test-threads=2` and write down which tests
   fail and on which assertion. The refusal tests must fail on the exit code, stderr or a written file, never on a
   panic in the fixture or `seed()`. `without_a_map_the_four_still_run` must already pass.
2. **Green.** Add `refuse_compartment_map` and the four calls. Nothing else in `main.rs` changes.
3. **Checks**, all green: `cargo fmt --check`;
   `cargo test --locked -p voice-cli --test compartment_refusal --test mine --test merge --test similar_stdin --test record -- --test-threads=2`;
   `cargo clippy --all-targets --locked -- -D warnings`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (the sentence is
  user-facing; keep it as written).
- The repo is public: invented names only (Wren, Robin), no real person, member or folder. `AGENTS.md` holds.
- Do not edit `scripts/crew_decisions.py`, `voice-core`, `record.rs`, `.ai/**`, or any other brief. Do not run
  `scripts/ci-local.sh` (the reviewer runs it).
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, and the
  green runs.

## Fix-up 1 (the Verifier's should-fix and one nit; tests only)

The Verifier moved `merge`'s check after the history lock, and `similar`'s after `corpus_at`, and both mutations
stayed green: every `merge` and `similar` test seeds the state first, so the lock file and corpus already exist and
nothing tells a refusal before the read from one after it. Add two tests to
`builder/cli/tests/compartment_refusal.rs`, with no `seed()`, so a check placed late meets the missing-state error
first:

- `merge_refuses_a_map_before_the_state_folder_exists`: map in `member.json` (`json!("compartments.json")`), no
  seed; `merge --in decisions-claude-code.jsonl` gets `assert_refused` (the compartment sentence, not the
  "isn't there yet" one), and `.claude/state` does not exist afterwards.
- `similar_refuses_a_map_before_the_corpus_is_read`: the same, with `similar --query "small patch"`.

Prove each new test is load-bearing: back up `builder/cli/src/main.rs` with `cp`, move the `merge` call to just
after the `let _lock = …;` statement, run the new merge test and record it red; restore with `cp` and check with
`cmp`. Then the same for `similar` (the call moved to after `let records = corpus_at(...)?;`). Never use
`git checkout --`. Then run the checks in step 3 again. Change nothing else; commit nothing.
