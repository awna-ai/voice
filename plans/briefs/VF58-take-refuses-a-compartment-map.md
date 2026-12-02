# VF58: the build computer's take step refuses deliveries while it has a compartment map

Card: VF58 (`Rv7jSvit`). Branch `lane-v1/VF58`, off `origin/main`. Verifier: yes.

## Why

A member computer sends its Claude Code history to the computer that builds the assistant (`send_with` in
`builder/api/src/sending.rs`). On the build computer, `take_with` folds every delivery into
`decisions-from-<key>.jsonl`, filtered only by the member's `filters`, never by compartment fences, and a build can
learn from that file. VF55b1 made `send_with` refuse an assistant whose merged config has a compartment map. The
owner's ruling for this card: the build side refuses too. While the build computer's merged config has a
`compartments` key, `take_with` refuses before it takes the state lock, compiles the filters, calls the Radio or
folds anything. The deliveries stay waiting in the Radio: the cursor in `deliveries-taken.json` does not move and
nothing is written. (A second card, VF58b, later makes the map's presence travel with the save. Not this card.)

The rule for "has a compartment map" already exists: `crate::history::has_compartment_map(&assistant)` in
`builder/api/src/history.rs` (the key's presence in the merged config, whatever its value). Reuse it; do not write a
second rule.

## The change

**`builder/api/src/sending.rs` only** (plus its tests).

1. Add a constant beside `COMPARTMENTS`:

   ```rust
   const TAKE_COMPARTMENTS: &str = "This assistant keeps its history in compartments, which Voice can't take from your other computers yet, so what they sent is still waiting.";
   ```

2. In `take_with`, directly after `let (assistant, _, record) = pairing::assistant(home, slug)?;` and **before** the
   `is_member` check (the same order as `send_with`), add:

   ```rust
   if crate::history::has_compartment_map(&assistant) {
       return Err(failure(TAKE_COMPARTMENTS));
   }
   ```

Nothing else changes: not `send_with`, not `history_status`, not `take_one`, not the CLI, not the UI.

## Steps (test first)

1. **Red.** In `builder/api/src/sending/tests.rs`, with its existing `assistant()` fixture and invented values only
   (the fixture's names, e.g. "Wren"). VF55b1 added a helper there that puts `"compartments": <value>` into
   `member.json` or `private.json`; reuse it. Add:
   - `take_refuses_a_compartment_map_before_locking_or_radio`: `assistant(&h.0, false)` (this computer builds),
     a `deliveries-taken.json` in the state folder with a non-zero `after` (write it the way the existing take tests
     do, mode 0600), the map in `private.json` as `json!("compartments.json")`. Use a fake Radio that would answer
     with at least one delivery (use the existing take tests' fake). Snapshot every file (path and bytes) under
     `h.0` first. `take_with(&h.0, "wren", &fake.radio())` returns `Err` whose `message` is exactly
     `TAKE_COMPARTMENTS`'s sentence; `fake.requests()` is empty; no `decisions-from-*.jsonl` exists; the snapshot
     is unchanged afterwards (so the cursor did not move and no lock file was made).
   - `take_refuses_a_compartment_map_whatever_its_value_and_wherever_it_is`: for `json!(null)`, `json!({})`,
     `json!(1)` in `private.json`, and `json!("compartments.json")` in `member.json`, each on a fresh scratch home:
     the same refusal and no Radio request.
   - `take_refusal_for_a_map_comes_before_the_member_check`: `assistant(&h.0, true)` (a member computer) with a
     map: the compartments sentence, not "This computer sends its history to the computer that builds …".
   - `other_steps_still_work_on_the_build_computer_with_a_map`: `assistant(&h.0, false)` with a map in
     `private.json`: `history_status(&h.0, "wren")` is `Ok`.
   Run `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2`. Write down which tests fail
   and on which assertion. The refusal tests must fail on the message, the Radio requests or the files, never on a
   fixture panic; the last test may already pass (say so). If your sandbox blocks Unix sockets and the tests can't
   run, say so plainly and continue; Claude runs them.
2. **Green.** The two changes above, nothing more.
3. **Mutation checks** (`cp` a backup, edit, run, restore with `cp`, confirm with `cmp`; never `git checkout --`):
   (a) move the new check in `take_with` to just after `pairing::register(home, radio)?;`: the first test must go
   red; (b) delete the new check: every refusal test must go red. Report each result.
4. **Checks**, all green: `cargo fmt --check`;
   `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2`;
   `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (the sentence is
  user-facing; keep it as written).
- The repo is public: invented names only, no real person, member or folder. `AGENTS.md` holds.
- Do not edit `scripts/`, `voice-core`, `builder/ui`, `builder/cli`, `.ai/**` or any other brief. Do not run
  `scripts/ci-local.sh`. The machine is loaded: keep `--jobs 2`.
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, the
  mutation results and the green runs.

## Fix-up 1 (the Verifier's should-fix: pin "before the lock and the filters")

Her mutation moved the check to just after `lock_state` and `Filters::compile` and the first test stayed green: the
lock is a `flock` (non-blocking, `LOCK_EX | LOCK_NB`, `builder/ingest/src/private.rs`), which the file snapshot can't
see, and the fixture's filters compile. Also, no file sits in `deliveries/`, so the "no `decisions-from-*`" assertion
could never fail. Tests only, in `builder/api/src/sending/tests.rs`; `sending.rs` does not change.

1. In `take_refuses_a_compartment_map_before_locking_or_radio`, put a real delivered file where the fold would read
   delivery 8 (`deliveries/history-8-1.jsonl` in the state folder, the way the existing take tests place one, with one
   invented record line, mode 0600) before the snapshot, so the fold assertion and the snapshot both cover it.
2. Add `take_refuses_a_compartment_map_while_the_state_is_locked`: `assistant(&h.0, false)`, a map in `private.json`,
   hold `private::lock_state(&h.0, "wren")` for the whole call (as `calendar/tests.rs` does with `let _lock = …`),
   `FakeRadio::answering(&[])`: the error message is the compartments sentence (not `TAKE_FAILED`), and no Radio request.
3. Add `take_refuses_a_compartment_map_whose_filters_do_not_compile`: `assistant(&h.0, false)`, a map in
   `private.json`, and the member's filters set to a pattern that `Filters::compile` rejects (find the field the
   fixture writes and how an invalid pattern fails compile; an unclosed group such as `(` is typical): the
   compartments sentence (not `TAKE_FAILED`), and no Radio request.
4. Use one test constant for the sentence across the take-refusal tests if that removes repetition; keep it minimal.
5. Run `cargo test --locked --jobs 2 -p voice-api --lib sending -- --test-threads=2` if your sandbox allows sockets;
   if not, say so. Then `cargo fmt --check` and `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`.

Commit nothing. Claude runs the mutation (the check moved after `Filters::compile`): both new tests must go red.
