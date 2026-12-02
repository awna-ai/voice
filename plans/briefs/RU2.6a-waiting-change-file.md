# Brief: RU2.6a, a drafted change waits in a private file that Voice and one outside answerer can settle

You are Codex. Worktree: the voice repo checkout you were started in (`-C`). Branch `lane-v1/RU2.6a`, already
checked out off `origin/main`. **Write the code and tests only; leave everything uncommitted.** Claude reviews,
splits the commits and lands.

Skills to read first: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (every sentence a person reads).
Repo rules: `AGENTS.md` (no real people, invented names only, no fixed paths, no audio), `CONTRIBUTING.md`.

## Why

Voice already drafts a change to an assistant's decisions (`refresh::propose`, `refresh::save_draft`) and records the
subject's answer (`refresh::answer_locked`, an `Approval` with `role: GivenBy::Subject`). What it lacks is one place
where a drafted change waits for an answer that **another app on the same computer** can also give. This slice adds
that file, the checks Voice runs before it acts on an answer in it, and two commands: `voice growth show` and
`voice growth answer`. Scheduling (RU2.6b), the Assistants page buttons (RU2.6c) and applying an approved change
(RU2.6d) are later slices: do not build them.

**Public repo wording:** no code, test, doc or message names any outside product. Say "another app" or "an outside
answerer".

## The file

Path: the member's private state folder, sub-folder `growth`, name `waiting-change.json`
(`~/.claude/state/<slug>/growth/waiting-change.json`). Always written with `voice_ingest::private::write_private_at`
(atomic, 0600, refuses links). Shape, `serde(deny_unknown_fields)` on every struct:

```json
{
  "schema": "voice.waiting-change/v1",
  "change": "<the Proposal id>",
  "member": "<the member slug>",
  "drafted": "<the Proposal's created>",
  "summary": "<the Proposal's summary>",
  "proposal": "<absolute path of the proposal file: <state>/growth/<id>.json>",
  "base": "<the Proposal's base>",
  "answers": [],
  "closed": null
}
```

- An answer: `{"answer": "approve" | "decline", "via": "voice" | "command", "at": "<UTC like store::utc_now>",
  "note": "<optional>"}`. `via` is where the person answered: `voice` (the app, used by RU2.6c) or `command`
  (`voice growth answer`, the path another app uses). There is no value for the assistant: she never answers her own
  change. Any other value fails to parse.
- `closed`: `null` while it waits; once settled, `{"as": "approved" | "declined" | "superseded", "at": "<UTC>"}`.
  A closed file is never acted on again.
- `answers` is a list so that a file holding two answers (written by hand or by a broken app) is representable and
  refused; Voice itself never writes a second one.

## Code

### 1. `builder/ingest/src/private.rs`: a strict read

Add `pub fn read_private_strict_at_max(home, slug, folder: Option<&str>, name, max: u64) -> Result<Strict>` and
`pub enum Strict { Missing, Link, NotRegular, Mode(u32), Owner, TooBig, Bytes(Vec<u8>) }`.

- Open with the existing `open_private_read` (it uses `O_NOFOLLOW`): `ELOOP` (its "is a link" error) → `Link`;
  `NotFound` → `Missing`. Map the link case from the `ELOOP` errno, not from the message text: refactor
  `open_private_read` minimally (for example an inner function returning the raw `io::Error`) so the caller can tell.
- `fstat` the **opened** file (no second path lookup): not a regular file → `NotRegular`; `mode & 0o7777 != 0o600`
  → `Mode(mode & 0o7777)`; owner uid != `libc::geteuid()` → `Owner`; size > max → `TooBig`; else read at most `max`
  bytes with the existing bounded reader → `Bytes`.
- Put the metadata decision in a small pure function `pub fn classify(regular: bool, mode: u32, uid: u32, me: u32,
  size: u64, max: u64) -> Option<Strict>` (None = passes) so a test can cover "another user's file" without root.
- The state folder and `growth` folder checks stay whatever `place_directory` already does.

### 2. `builder/grow/src/waiting.rs` (new; `pub mod waiting;` in `lib.rs`)

Structs `WaitingChange`, `Answer`, `Closed`, enums `Choice { Approve, Decline }`, `Via { Voice, Command }`,
`ClosedAs { Approved, Declined, Superseded }` (serde lowercase), const `WAITING_V1 = "voice.waiting-change/v1"`,
`FILE = "waiting-change.json"`, max read size 64 KiB.

```rust
pub enum Outcome {
    NoFile,                         // no waiting-change file
    Open { change: String },        // it waits, no answer yet
    Waits { reason: String },       // a check failed; nothing was changed; reason is one plain sentence
    Settled { change: String, decision: Decision },
    Superseded { change: String },
    AlreadyClosed { change: String, closed: ClosedAs },
}
pub fn draft_locked(store: &Store, proposal: &Proposal) -> Result<()>;   // caller holds the state lock
pub fn settle(store: &Store, member_dir: &Path, now: &str) -> Result<Outcome>;          // takes the lock
pub fn settle_locked(store: &Store, member_dir: &Path, now: &str) -> Result<Outcome>;
pub fn show(store: &Store, member_dir: &Path, now: &str) -> Result<(Outcome, Option<WaitingChange>)>;
pub fn answer(store: &Store, member_dir: &Path, change: &str, choice: Choice, via: Via,
              note: Option<&str>, now: &str) -> Result<Outcome>;
```

`Store` needs a crate-visible way to get its home and the proposal file path; add `pub(crate)` accessors, nothing
public beyond what the CLI needs.

**`draft_locked`**: write a fresh file for `proposal` (answers empty, closed null), replacing whatever file is there.
Call it at the end of `refresh::save_draft`, right after `store.save_proposal_unlocked` succeeds (the one place a
drafted change is saved; both `propose` and the backtest's draft go through it). If writing the file fails, return
the error.

**`settle_locked`**, in this order; any failed check returns `Waits` and **changes nothing**:
1. `read_private_strict_at_max(.., Some("growth"), FILE, 64 KiB)`: `Missing` → `NoFile`; `Link`, `NotRegular`,
   `Mode`, `Owner`, `TooBig` → `Waits` with its own sentence (§ Wording).
2. UTF-8, starts with `{` after leading whitespace, parses as `WaitingChange`, `schema == WAITING_V1` → else `Waits`
   (unreadable).
3. `member == store.slug()` → else `Waits` (another assistant's file).
4. `closed` is set → `AlreadyClosed`.
5. `answers.len()`: 0 → `Open`; more than 1 → `Waits` (more than one answer).
6. The note, when present: trimmed non-empty, at most 2,000 characters, no control character except `\n` and `\t`
   → else `Waits`.
7. `store.proposal(&change)`: none → `Waits` (names a change Voice doesn't have). Its `base` must equal the file's
   `base`, and the file's `proposal` must equal the path Voice would write for it → else `Waits` (doesn't match).
8. The store already holds an approval for this proposal (answered another way, e.g. `voice refresh approve`):
   close the file as that decision (`approved`/`declined`), record nothing new, return `Settled`.
9. The decisions moved: `version(decisions(member_dir))` differs from the proposal's base → close as `superseded`,
   return `Superseded`. Nothing else is recorded, so the kept answers the change was drafted from stay for the next
   change.
10. `refresh::waiting(store, member_dir)` must be `Some((p, false))` with `p.id == change` → else `Waits` (it names
    change X, but the change waiting is Y, or none).
11. Record it: `refresh::answer_locked(store, member_dir, &change, Approved|Rejected, note, now)`. If that fails
    because the base moved, close as superseded; on any other error return `Waits` with a plain sentence and change
    nothing.
12. Close the file `{as: approved|declined, at: now}` and return `Settled`.

**`show`**: under the lock, run `settle_locked`; then if `refresh::waiting` has a change waiting with no answer
(`Some((p, false))`) and the file does not hold that change open (no file, a closed one, or one for another change
that step 9 or 8 just closed), `draft_locked` it. Never overwrite a file that step 1–7 refused: then return its `Waits`
and leave the file alone. Return the outcome and the file as it now stands.

**`answer`**: under the lock: strict read and parse as in steps 1–4 (a failed check is an error carrying the same
sentence; nothing written); the file's `change` must equal `change` (else error, mismatched id); it must not be
closed (error naming how it closed) and must have no answer yet (error: already answered); check the note as in
step 6; push the answer with `at: now`; write the file; then return `settle_locked`.

### 3. `builder/grow/src/text.rs`: wording

Every sentence a person reads, plain and short (plain-language skill), in the style of the existing constants. Each
`Waits` reason names the check that failed and that nothing changed, for example: "The waiting change file is a
link, so Voice left the change waiting and changed nothing." Cover: link, not a regular file, mode not 0600 (say
"only you may read or change it: mode 0600"), another user's file, too big, unreadable, another assistant's, no
answer yet, more than one answer, note shape, unknown change, file doesn't match the change, names X but Y waits,
already answered, already closed, and the outcomes (approved, declined, superseded: "your decisions changed since
this change was drafted, so it no longer applies; your kept answers stay for the next change"). After an approval,
say the change still has to be tested (`voice refresh apply <member> <change>`).

### 4. `builder/cli/src/main.rs`: `voice growth`

A new top-level `Growth { #[command(subcommand)] command: GrowthCommand }`:

- `voice growth show <MEMBER_DIR>`: prints the outcome sentence if any, then, when a change waits, its id, when it was
  drafted, the summary, the proposal path and the two answer commands. Exit 0.
- `voice growth answer <MEMBER_DIR> <CHANGE> <approve|decline> [--note-file <FILE>]`: `via: command`. `--note-file`
  takes the same value as `refresh approve --note` (a JSON file in the assistant's private folder, `NAME` or
  `FOLDER/NAME`, holding `{"note": "..."}`): move the note-reading code out of `refresh_answer` into one helper both
  use, unchanged in behaviour. Prints the outcome sentence. Exit codes: 0 settled; 3 superseded; 1 anything else
  (refused before writing, or written but waiting), the sentence on stderr.

Doc comments on every arg in the house style. Add the command to whatever lists commands (`--help` text, docs).

### 5. Docs: `docs/spec/growth-loop.md`

A short section "A change waiting for an answer": the path, the JSON shape above, what each field means, the checks
Voice runs before acting, the exit codes, and that **another app may show this question and write the answer through
`voice growth answer`**; it must never write the file itself. Name no product.

## Tests first (red, then green)

Invented member and names only (copy the fixture style of `builder/grow/tests/refresh.rs` and
`builder/cli/tests/refresh.rs`, which already draft a change without a model). Write them first, run them, confirm each
fails on its assertion (not a compile error from a missing symbol: stub the new API with `todo!()` if needed), then
implement.

`builder/ingest` (unit or test file): `classify` refuses another uid, mode 0644, 0400, 0700, a non-regular file and
oversize; passes 0600 with the same uid. `read_private_strict_at_max` returns `Link` for a symlink to a valid 0600
file, `Mode(0o644)` for a 0644 file, `Missing`, and `Bytes` for a 0600 file.

`builder/grow/tests/waiting.rs`:
1. drafting a change writes the file: 0600, schema, change id, member, base, summary, proposal path, empty answers,
   closed null.
2. a clean approve via `answer` settles: an `Approval` (Approved, Subject) is in the store, the file is closed as
   approved, `refresh::waiting` reports it approved.
3. a clean decline settles as Rejected and closes as declined.
4. each of these **waits and changes nothing** (file bytes and the store's approvals identical before and after):
   the file is a symlink to a valid answered file; the file is 0644 with a valid answer; two answers; a mismatched
   change id written into the file; an unknown change id; another member's slug; a note with a control character.
   (Another user's file is covered by `classify`.)
5. stale base: answer written, then the member's decisions change → `Superseded`, file closed as superseded, no
   approval recorded, the case ids the proposal used are still unused (a new `propose` input still sees them, or
   assert through the store whatever existing test proves "kept answers stay").
6. answered elsewhere: `refresh::answer` approves directly; `settle` closes the file as approved without a second
   approval.
7. `answer` refuses a second answer and a closed file, writing nothing.
8. `show` re-creates the file for a waiting change when it is missing, and leaves a refused (0644) file untouched.

`builder/cli/tests/growth.rs`: `voice growth show` on a drafted change prints its id; `voice growth answer … approve`
exits 0 and the store has the approval; on a stale base exits 3; on a 0644 file exits 1 with the mode sentence; no
output names an outside product.

## Gates you run before you stop

`cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked -p voice-ingest -p
voice-grow -p voice-cli` (check the real package names in each `Cargo.toml`). Report what you ran and the results.
Do not run `scripts/ci-local.sh` (Claude runs the full gate). Do not commit.
