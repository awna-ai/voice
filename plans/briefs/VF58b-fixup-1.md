# VF58b fix-up 1: the in-folder check reads both files, `~` paths it can't place are refused, clearer sentences

Card: VF58b (`ERKnMbAc`). Branch `lane-v1/VF58b`. From VF58b's security review (one medium) and Verifier (Fable,
PASS-WITH-SHOULD-FIX). Read `plans/briefs/VF58b-the-map-presence-travels-with-the-save.md` first; this changes it.

## The changes (decided)

1. **Rule (c) checks every string value, not only the merged one** (security medium). In
   `builder/save/src/compartments.rs`, run the in-folder test on `private.json`'s `compartments` string (if any) and
   then on `member.json`'s (if any), refusing on the first one whose map file is inside the folder. Case: `member.json`
   says `"maps/fences.json"` (inside), `private.json` overrides it with an outside path; today the save passes and
   uploads `maps/fences.json`.
2. **A `~` path the check can't place is refused** (Verifier should-fix; Python's `expanduser` also expands a bare `~`
   and `~name/…`, and falls back when `HOME` is unset). For a string value: a bare `~` or one starting `~/` uses the
   `HOME` environment variable; when `HOME` is unset or empty, or the value starts with `~` in any other way
   (`~name/…`), refuse with a new sentence instead of passing:

   `pub const COMPARTMENTS_PATH_UNCLEAR: &str = "Voice can't tell where this assistant's compartment map is, so it won't save this folder. Write the map's path in private.json starting with / or ~/, then save again.";`

   Add it to `is_said`'s constant list. To make this testable without touching the process environment, split the
   check: `pub fn check(folder: &Path) -> Result<()>` calls `pub fn check_with_home(folder: &Path, home: Option<&Path>)
   -> Result<()>` with `HOME` (unset or empty → `None`), and make the module public (`pub mod compartments;` in
   `lib.rs`). Tests call `voice_save::compartments::check_with_home`.
3. **The in-folder sentence also says to put the marker in member.json** (Verifier should-fix: following it when
   `member.json` held the path left a stale path there). The suffix of `COMPARTMENT_MAP_IN_FOLDER` becomes:

   `" is this assistant's compartment map, and saving it would put the names of its fenced folders in the saved copy, so Voice won't save this folder. Move it out of the assistant's folder, point private.json at it, put \"compartments\": true in member.json, then save again."`
4. **Python's sentence is true on every computer** (Verifier should-fix: on the building computer with the marker but
   no `private.json` key it said "not this one"). `MAP_ELSEWHERE` in `scripts/crew_decisions.py` becomes exactly:

   `compartments: member.json says this assistant has a compartment map, but this computer's private.json doesn't point at it, so nothing here reads its history. Run this command on the computer that has the map, or point private.json's "compartments" at it.`

   Update the docstring line added in VF58b to match ("…and anywhere else every command refuses (exit 2)" stays true).

## Tests (write them first, run them, and see them fail before changing code)

Update the expected text in the three Python tests that assert `MAP_ELSEWHERE` to the new sentence (this is the only
permitted change to existing assertions). Add:

- Rust, `builder/save/tests/compartments.rs`:
  - `checks_member_json_path_even_when_private_json_overrides`: `member.json` = `{"compartments":"maps/fences.json"}`
    with `<folder>/maps/fences.json` present, `private.json` = `{"compartments":"<outside abs path to an existing
    map>"}` → `compartment_map_in_folder("maps/fences.json")` via `folder_files`.
  - `resolves_home_and_dot_dot`: through `check_with_home(folder, Some(home))` where `home` is a scratch dir and the
    folder is `<home>/crew/wren` with `maps/fences.json` inside: `private.json` values `~/crew/wren/maps/fences.json`
    and `../wren/maps/fences.json` each → `compartment_map_in_folder("maps/fences.json")`; `~/elsewhere.json` (an
    existing file outside the folder) → `Ok`.
  - `refuses_a_home_path_it_cannot_place`: `check_with_home` with values `~`, `~wren/fences.json`, and
    `~/fences.json` with `home = None` → `COMPARTMENTS_PATH_UNCLEAR`. (A bare `~` with a home resolves to that home,
    which is outside the folder here, so with `Some(home)` it is `Ok`: assert that too.)
  - Extend `the_sentences_are_said` with `COMPARTMENTS_PATH_UNCLEAR`.
- Python, `tests/crew_decisions_test.py`: `test_marker_with_private_filters_only_refuses_plainly`: `member.json` with
  `"compartments": true` and a `private.json` holding only `{"filters": {"personal": "invented-topic"}}` →
  `read_member` raises `CompartmentConfigError` with the new sentence.

Then implement, and run: `cargo fmt --check`, `cargo test --locked -j 2 -p voice-save --test compartments`,
`cargo clippy --all-targets --locked -j 2 -- -D warnings`, `python3 tests/crew_decisions_test.py`. Report exit codes,
the red you saw before implementing, and every file changed. Do not commit.

## Not in this fix-up (recorded, not fixed)

- A map file inside the folder that no config names (a stale copy, another assistant's map, a hard link) is still
  saved: the save can't tell it is a map. Scope limit of the design (security review, medium).
- A saved copy made before VF58b with an inline map in `member.json` now fails to open on a member computer with the
  save's sentence ("won't save this folder"): a safe refusal with save wording.
- `~/` uses the process's `HOME`, not the home the save flow is given; they are the same in the app.
