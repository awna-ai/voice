# VF58b: a compartment map's presence travels with the save, so every member computer refuses to send

Card: VF58b (`ERKnMbAc`). Branch `lane-v1/VF58b`, off `origin/main`. Verifier: yes.

## Why

A member computer sends its Claude Code history to the computer that builds the assistant (`send_with`,
`builder/api/src/sending.rs`). VF55b1 made `send_with` refuse when the merged config (`member.json` with
`private.json` laid over it) has a `compartments` key, whatever its value (`has_compartment_map`,
`builder/api/src/history.rs`). VF58 made the build computer's take step refuse too. But a map is usually set in the
build computer's `private.json`, and `private.json` never travels with a save (`list` in `builder/save/src/git.rs`
skips it), so the member computers have no key and keep sending.

The owner's ruling (V-Q36, answer A): the map's **presence** travels with the save; the fence paths and the map file
stay private. Only the build computer saves (`text::member_computer`); member computers take each new version.

## The design (decided; do not change it)

1. **The marker is `"compartments": true` in `member.json`.** On the build computer, `private.json`'s
   `"compartments": "<path to the map>"` replaces it in the merged config (both readers already lay every
   `private.json` key except `filters` over `member.json`), so the build computer reads its real map as today. On a
   member computer, which has no map in its `private.json`, the merged value is `true`: Rust's existing
   `contains_key("compartments")` rule already refuses every send, take, history read and CLI step there. **No Rust
   reader changes.**
2. **Python reads `true` as a plain refusal.** Today `read_compartments(True, …)` fails with
   `compartments: expected a file path`. After this change, the value `True` (exactly the JSON `true`; not `1`, not
   `"true"`) raises `CompartmentConfigError` with this exact text:

   `compartments: this assistant's compartment map is on the computer that builds it, not this one, so nothing here reads its history. Run this command on that computer.`

   Put it in a module constant `MAP_ELSEWHERE`. Check it at the top of `read_compartments` (covers both paths in
   `read_member`) and in `load_member` before its `isinstance(value, str)` branch. The command-line handler already
   prints a `CompartmentConfigError` as `<prog>: <message>` and exits 2; keep that.
3. **The save refuses three cases, before it lists or commits anything.** Add a new module
   `builder/save/src/compartments.rs` with `pub fn check(folder: &Path) -> Result<()>`, and call it as the first line of
   `folder_files` in `builder/save/src/git.rs` (both the privacy check in `builder/api/src/save.rs` and `commit_folder`
   go through `folder_files`). It reads only `<folder>/member.json` and `<folder>/private.json` (top level only):
   - A file that is missing, unreadable, not valid JSON or not a JSON object counts as **no key** (such a file breaks
     every reader, so no map is in effect anywhere; existing save tests write `private.json` as plain text and must
     stay green).
   - **(a) Set only here:** `private.json` has a `compartments` key (any value) and `member.json` has none → refuse with
     `text::COMPARTMENTS_ONLY_HERE`.
   - **(b) The map written inside `member.json`:** `member.json`'s `compartments` value is a JSON object → refuse with
     `text::COMPARTMENTS_IN_MEMBER`.
   - **(c) The map file inside the folder:** take the merged value (`private.json`'s if it has the key, else
     `member.json`'s). If it is a non-empty string, resolve it the way Python does: a leading `~/` joins the rest to
     the `HOME` environment variable (skip the check when `HOME` is unset or empty); an absolute path stays; anything
     else joins onto the folder. Then `fs::canonicalize` it and the folder; if both succeed and the map's canonical path
     starts with the folder's canonical path, refuse with `text::compartment_map_in_folder(rel)`, where `rel` is the
     map's canonical path relative to the folder's canonical path, shown with `/` separators. A path that does not
     exist is not refused (there is nothing to upload).
   - The order is (a), then (b), then (c). Anything else passes, including `member.json` holding `true` or a path to a
     map outside the folder.
4. **The sentences**, in `builder/save/src/text.rs`, written exactly:
   - `pub const COMPARTMENTS_ONLY_HERE: &str = "This assistant's compartment map is set only in private.json on this computer, so your other computers would still send their history. Add \"compartments\": true to member.json, then save again.";`
   - `pub const COMPARTMENTS_IN_MEMBER: &str = "member.json holds this assistant's compartment map itself, and saving it would put the names of its fenced folders in the saved copy, so Voice won't save this folder. Move the map into its own file outside the assistant's folder, point private.json at it, and put \"compartments\": true in member.json.";`
   - `const COMPARTMENT_MAP_IN_FOLDER: (&str, &str) = ("", " is this assistant's compartment map, and saving it would put the names of its fenced folders in the saved copy, so Voice won't save this folder. Move it out of the assistant's folder, point private.json at it, then save again.");` with `pub fn compartment_map_in_folder(rel: &str) -> String` built like `links_in_folder`.
   - Add the two constants to `is_said`'s constant list and the pair to its prefix/suffix list, so the app shows them
     (`builder/api/src/save.rs` shows only said messages).
5. **Docs.** In `crew/_template/README.md`, directly after the bullet that begins `**Your own specifics stay out of
   git.**`, add one bullet, written plainly:

   `- **A compartment map stays on the computer that builds the assistant.** Point private.json's "compartments" at a map file outside the assistant's folder, and put "compartments": true in member.json: the save carries only that line, so every other computer refuses to send its history once it has taken the new version. Until a computer takes it, that computer still sends; what it sent waits on the building computer and is never learned from. Voice won't save while the map is set only in private.json, written inside member.json, or kept inside the assistant's folder.`

   In the module docstring of `scripts/crew_decisions.py`, after the line that begins `A fenced folder that is itself a
   link`, add: `"compartments": true in member.json says the map is on the computer that builds the assistant; there
   private.json's "compartments" path replaces it, and anywhere else every command refuses (exit 2).`
6. **Deliveries already waiting** (VF58's Verifier asked): no change. They stay waiting, never folded in (VF58), as the
   owner accepted in V-Q36's answer; the README bullet says so. Nothing here deletes anything.

## Dispatch A: the tests only (they must fail)

Write ONLY the tests below. Do NOT create `compartments.rs`, do NOT add the constants or functions to `text.rs` or the
Python constant, and do NOT edit any non-test file. The tests are EXPECTED to fail (Rust: to not compile because
`text::COMPARTMENTS_ONLY_HERE` and friends don't exist yet; Python: on the assertion). Invented names only (`wren`,
`rowan-vale`, folders under a scratch dir); no real person.

**Rust, new file `builder/save/tests/compartments.rs`.** Copy the scratch-folder and git helpers from
`builder/save/tests/git.rs` (`who`, the bare-repo setup, `files`) instead of inventing new ones. Use the public seam
`voice_save::git::folder_files`, and `commit_folder` for the last test. Compare errors by `to_string()` against the
`text` items.
1. `refuses_a_map_set_only_in_private_json_whatever_its_value`: for each of `json!(null)`, `json!({})`, `json!(1)`,
   `json!("/nowhere/fences.json")` in `private.json` and `member.json` = `{"name":"Wren"}` → `COMPARTMENTS_ONLY_HERE`.
2. `saves_the_marker_and_keeps_the_map_private`: `member.json` = `{"name":"Wren","compartments":true}`, a map file in a
   separate scratch dir outside the folder, `private.json` = `{"compartments":"<that absolute path>"}` → `Ok`, the list
   contains `member.json` and not `private.json`.
3. `refuses_a_map_file_inside_the_folder`: `member.json` with `true`; the map at `<folder>/maps/fences.json`; three
   cases → `compartment_map_in_folder("maps/fences.json")`: `private.json` pointing at `maps/fences.json` (relative),
   at its absolute path, and at an absolute path outside the folder that is a symlink to that inside file. Also a
   fourth: no `private.json`, `member.json` = `{"compartments":"maps/fences.json"}` → the same sentence.
4. `refuses_a_map_written_inside_member_json`: `member.json` = `{"compartments":{"version":1,"compartments":{}}}` →
   `COMPARTMENTS_IN_MEMBER`.
5. `refuses_in_order`: `private.json` has the key, `member.json` has none, and `<folder>/fences.json` exists with
   `private.json` pointing at it → `COMPARTMENTS_ONLY_HERE` (case a wins over c).
6. `passes_what_holds_no_map`: no `private.json`; `private.json` holding the plain text `local private bytes\n`;
   `member.json` with `true` and no `private.json`; a `private.json` path to a file that does not exist inside the
   folder → each `Ok`.
7. `the_sentences_are_said`: `text::is_said` accepts `COMPARTMENTS_ONLY_HERE`, `COMPARTMENTS_IN_MEMBER` and
   `compartment_map_in_folder("maps/fences.json")`.
8. `a_commit_carries_the_marker_only`: test 2's folder committed with `commit_folder` → the tree has
   `crew/wren/member.json`, its blob's bytes equal the file's bytes (so `"compartments":true` is in it), and no path
   in the tree ends in `private.json` or `fences.json`. A second commit of a folder set as in test 1 returns the
   `COMPARTMENTS_ONLY_HERE` error and the branch does not move.

**Rust, `builder/api/src/sending/tests.rs`:** add `("member.json", json!(true))` to the table in
`send_refuses_a_compartment_map_whatever_its_value_and_wherever_it_is`. (It passes already; it pins the marker.)

**Python, `tests/crew_decisions_test.py`**, beside `test_load_member_compartments_path` and using the same fixtures:
1. `test_marker_true_refuses_plainly`: a member folder whose `member.json` is the usual test config plus
   `"compartments": true`, no `private.json` → `read_member` raises `CompartmentConfigError` whose text equals the
   sentence in design point 2; and running one command through the script's `main` (copy how neighbouring tests run a
   command with `--member`; any command that loads the member) exits 2 with stderr ending in that sentence.
2. `test_private_map_replaces_the_marker`: the same `member.json` plus a `private.json` whose `compartments` is the
   path of a valid map written the way `test_load_member_compartments_path` writes one → `read_member` returns a
   loaded map (as today, no error).
3. `test_load_member_marker_true_refuses_plainly`: `load_member` with the config holding `"compartments": True` →
   `CompartmentConfigError` with the same text.
4. `test_marker_other_values_keep_their_message`: `member.json` with `"compartments": 1` and no `private.json` →
   `read_member` raises `CompartmentConfigError` with today's text, `compartments: expected a file path`.

## Dispatch B: the implementation

The tests from dispatch A already exist and FAIL. They are the specification: do NOT edit them. If you believe one is
wrong, STOP and report which and why. Implement design points 2 to 5 exactly. Rust 2024, no new dependencies
(`serde_json` is already a dependency of `voice-save`). Then run, and report the exit codes:
`cargo fmt --check`, `cargo test --locked -p voice-save`, `cargo test --locked -p voice-api`,
`cargo clippy --all-targets --locked -- -D warnings`, `python3 tests/crew_decisions_test.py`.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md`. The repo's `AGENTS.md` (no real people, no fixed paths).
