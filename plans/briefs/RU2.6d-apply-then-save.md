# RU2.6d: an approved change is applied in Voice and saved only when the assistant has a save

V1 wrote this brief on 2026-12-03 from the card, the plan's RU2.6 step and the owner's ruling on how an approved change
lands (Voice applies and measures; it saves only an assistant that has its own Voice save). It is decision-complete:
build exactly this, nothing more. It covers the Voice repo only. The card's other two parts (a script in the member's
private repo and a job note) are tracked outside this repo; nothing here depends on them.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`. Skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md` (every user-facing sentence), `~/.codex/skills/frontend/SKILL.md` (the page),
`~/.codex/skills/security-and-hardening/SKILL.md`.

## Where things stand on `main` (read 2026-12-03, `origin/main` `6aa18631`)

- An answer only records the decision. `answer_waiting_change_in` (`builder/api/src/waiting.rs`) writes Approve or
  Decline into the waiting file and returns the closed view. Nothing applies the change afterwards.
- `apply_refresh_in` (`builder/api/src/review.rs`) applies and measures an approved change (finds Claude Code, checks
  consent, needs `refresh::waiting` to give the change with `approved == true`, runs `apply::measure`, then
  `apply::finish`, keep or revert). It calls no save. Its `Session` holds the assistant's state lock for the whole
  apply, so two applies of one change can't both run; the second gets `CHANGE_GONE`.
- An answer another app writes into the waiting file (`voice_grow::waiting::FILE` in the assistant's state folder, an
  entry in its `answers` list) becomes an approval only when Voice settles the file (`voice_grow::waiting::settle`,
  which takes the state lock itself). Only the Assistants page's read settles today.
- The weekly loop (`builder/api/src/weekly.rs`) calls `run_due` every 300 seconds (`start_on_launch`). `run_due_in`
  drafts only for an assistant whose settings name this computer for weekly learning, under a non-blocking `flock` on
  the `~/.claude/voice` folder (`voice_folder`).
- Saving: `save_push_in` (`builder/api/src/save.rs`) saves through `Saver::save_now_from`; `save_push` is its real-world
  wrapper (`with_github`, `Git::system()`, `Keychain::github()`). `voice_save::record::read_record(state_dir)` gives
  `None`, `Local`, `Existing` or `Github`; `voice_save::flow::MemberPaths::load` gives `state_dir`.

## What to build

### 1. `save.rs`: save only an assistant that has a save

Add, next to `save_push_in` and `save_push`:

```rust
/// Saves when the assistant is kept in a repo (Existing or Github); Ok(None) when it has no save or only Local.
pub fn save_if_set_up_in(home: &Path, request: dto::SlugRequest, git: &Git, github: Option<&Github<'_>>,
    tokens: &dyn TokenStore) -> Result<Option<dto::Said>>
pub fn save_if_set_up(request: dto::SlugRequest) -> Result<Option<dto::Said>>   // wrapped like save_push
```

- Load `member(home, &request.slug, SAVE)?`, then `record::read_record(&member.state_dir)`. An `Err` maps to
  `failure(SAVE)`. `Ok(None)` or `Ok(Some(SaveRecord::Local))` returns `Ok(None)` and runs no git at all.
  `Existing` or `Github` returns `save_push_in(home, request, git, github, tokens).map(Some)`.
- No new strings. Not a Tauri command: the app never calls it; only the weekly loop does.

### 2. `weekly.rs`: the tick applies an approved change, then saves

Add a public function beside `run_due_in`. Leave `run_due_in`'s signature and behaviour unchanged.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterApply { Saved, NoSave, SaveFailed, Reverted, Failed }
pub struct Applied { pub slug: String, pub change: String, pub after: AfterApply }

pub fn apply_approved_in(
    home: &Path,
    now: SystemTime,
    this_computer: Option<&str>,
    apply: &mut dyn FnMut(&str, &str) -> Result<RefreshApplied, Failure>,   // (slug, change id)
    save: &mut dyn FnMut(&str) -> Result<Option<Said>, Failure>,           // (slug)
) -> Vec<Applied>
```

In order:

1. Return `vec![]` when `paused_in(home)`. List assistants with `assistants::list` (on error, print the line
   `run_due_in` prints and return `vec![]`). Return `vec![]` when no assistant names a weekly-learning computer.
2. Take the same non-blocking `flock` on `voice_folder(home, true)` that `run_due_in` takes; return `vec![]` when it
   is held, or print `LOG` and return when the folder can't be opened. Release it (drop the `File`) before returning,
   so `run_due_in` can take it next.
3. For each listed assistant: stop the loop when `paused_in(home)` becomes true. Skip it unless
   `weekly_learning_computer(&member)` is `Some(computer)`, `voice_save::computer::valid_computer_name(computer)`
   holds, and `this_computer == Some(computer)`.
4. `Store::open`; on error print `LOG` and skip. Then `voice_grow::waiting::settle(&store, &listed.dir,
   &utc_stamp(now))`; ignore its `Outcome`; on `Err` print the new line `SETTLE` and skip.
5. `refresh::waiting(&store, &listed.dir)`: only `Ok(Some((proposal, true)))` goes on. `Err(Error::Invalid(m))` with
   `m == text::NOT_BUILT`, `Ok(None)` and `Ok(Some((_, false)))` skip silently; any other `Err` prints `LOG` and skips.
6. **Back-off for a failed apply.** A process-wide map like `UNSAVED`:
   `FAILED_APPLY: LazyLock<Mutex<HashMap<(PathBuf, String, String), SystemTime>>>`, keyed by `(home, slug, change id)`.
   Skip the change while its entry is less than one hour (`Duration::from_secs(3600)`) before `now`. A poisoned mutex
   counts as "skip".
7. Call `apply(slug, &proposal.id)`.
   - `Err(_)`: insert `now` into `FAILED_APPLY`, print `APPLY_FAILED`, push `AfterApply::Failed`. The approval stays as
     it is (a failed apply writes no measurement), so a later tick tries again.
   - `Ok(applied)` with `!applied.kept`: push `Reverted`; call no save.
   - `Ok(applied)` with `applied.kept`: call `save(slug)`. `Ok(Some(_))` → `Saved`; `Ok(None)` → `NoSave`;
     `Err(_)` → print `SAVE_FAILED`, push `SaveFailed`. Never retry a save from the tick.
8. Write nothing new to the waiting file, the schedule log or any other file: the waiting file's structs are
   `deny_unknown_fields` and another app reads it, and an older Voice reads the same schedule log. Print no slug,
   path, change id or model text in any line.

New lines, plain language, each a full sentence:

```rust
const SETTLE: &str = "Voice couldn't read an answer to an assistant's waiting change, so it skipped that assistant.";
const APPLY_FAILED: &str = "Voice couldn't test an approved change, so it will try again in an hour.";
const SAVE_FAILED: &str = "Voice kept an approved change but couldn't save the assistant. Open its Save page to save it.";
```

Then change `run_due()` (the real-world wrapper) to call, after its paused and wall checks and before `run_due_in`:

```rust
apply_approved_in(&home, now, computer.as_deref(),
    &mut |slug, id| review::apply_refresh_in(&home, std::env::var_os("PATH").as_deref(), &claude::fallbacks(&home),
        RefreshApplyRequest { slug: slug.into(), id: id.into() }, &mut |_| {}),
    &mut |slug| crate::save::save_if_set_up(SlugRequest { slug: slug.into() }));
```

`run_due`'s return value stays `run_due_in`'s.

### 3. The page knows what happens after Approve

`builder/api/src/dto.rs`: add a field to `WaitingClosed` and a new exported enum (ts-rs, `camelCase`, like
`WaitingDecision`):

```rust
/// What happens next to an approved change; None unless the decision is Approved.
pub next: Option<ApprovedNext>,

#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ApprovedNext {
    /// This computer learns for the assistant each week, so Voice tests the change here.
    TestsHere { saves: bool },
    /// Another computer learns for the assistant each week.
    TestsOn { computer: String },
    /// No computer learns for it each week, so the person tests it on Review.
    TestOnReview,
}
```

In `builder/api/src/waiting.rs`, `waiting_change_in` and `answer_waiting_change_in` gain a last parameter
`this_computer: Option<&str>`; `waiting_change` and `answer_waiting_change` pass
`voice_save::computer::name().as_deref()`. One private helper fills `next` for every `WaitingClosed` whose decision is
`Approved` (both functions), and `None` otherwise:

- the member's `weekly_learning_computer` is `Some(c)` with `valid_computer_name(c)`: when `this_computer == Some(c)`,
  `TestsHere { saves }` where `saves` is true only when `read_record(state_dir)` gives `Existing` or `Github` (an `Err`
  or a failed `MemberPaths::load` counts as false); otherwise `TestsOn { computer: c }`;
- anything else: `TestOnReview`.

The state dir comes from `MemberPaths::load(&dir.join("member.json"), home)`. Regenerate the ts-rs exports in
`builder/ui/src/types/generated/` the way the repo already does.

`builder/ui/src/screens/Assistants.vue`, `decisionLine`: the `approved` case takes the closed view's `next` and returns
one of these lines (class unchanged, `alert alert-success`; `{name}` is the assistant's name):

- `testsHere`, `saves: true`: `Approved. Within five minutes Voice tests the change on all your answers, keeps it only if nothing gets worse, and saves {name}.`
- `testsHere`, `saves: false`: `Approved. Within five minutes Voice tests the change on all your answers and keeps it only if nothing gets worse. {name} isn't saved anywhere yet, so a kept change stays in {name}'s folder on this computer.`
- `testsOn`: `Approved. Voice on {computer} tests the change on all your answers and keeps it only if nothing gets worse.`
- `testOnReview` or `null`: today's line, unchanged.

The "answered elsewhere" line and the declined and superseded lines stay as they are.

## Tests first (red, then green)

Run with at most 2 test threads (`cargo test --locked -p voice-api -- --test-threads=2`; the machine is throttled).

`builder/api/tests/weekly.rs`, reusing its `Home` helper, with a fake `apply` and a fake `save` that count calls:

1. An approval written straight into the waiting file the way another app writes it (append an `Answer` with
   `via: command` to the file's `answers`, no settle): `apply_approved_in` settles it and calls `apply` once with that
   change id.
2. Kept and `save` gives `Some` → `Saved`; kept and `None` → `NoSave`; kept and `Err` → `SaveFailed`; not kept →
   `Reverted`, and `save` is never called.
3. `apply` fails → `Failed`; a call 10 minutes later doesn't call `apply`; one 61 minutes later does. After the
   failure `refresh::waiting` still gives `(proposal, true)`.
4. `apply` is not called when: paused; no weekly computer; another computer; `this_computer` is `None`; an invalid
   computer name; the change is waiting but not approved; it was declined; the folder lock is held by another open
   file description.
5. `run_due_in`'s existing tests pass unchanged.

`builder/api/tests/save.rs`: `save_if_set_up_in` with no record and with a `Local` record returns `Ok(None)` and runs
no git (a `Git` pointed at a program that fails proves it); with an `Existing` record it returns the same as
`save_push_in`.

`builder/api/tests/waiting.rs`: update every call to pass `this_computer`; add one test per `ApprovedNext` variant,
checking `next` on both the read and the answer path, and `None` for declined and superseded.

`builder/ui/src/screens/Assistants.test.ts`: one test per approved line above, plus `next: null`.

Mutation check: flip `this_computer == Some(computer)` to `!=`, and flip the back-off comparison; confirm a test fails
each time; restore from a `cp` backup and check with `cmp` (never `git checkout --`).

## Never

- Never save an assistant whose record is `None` or `Local`, never run a script from the member's folder, and never
  write the waiting file beyond what `waiting::settle` writes.
- Never put a real person's name, handle or data in a fixture; use the invented names already in the tests (Wren,
  Robin, Studio).
- No new dependency. No change to `ScheduleLine` or the waiting file's structs.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked -p voice-api` and the
UI tests (`builder/ui`, the repo's pnpm script) pass. Commit the tests first, then the code, each with its message in
a file (`git commit -F`), ending `(written by Codex; lane: V1)`.

## Gates

- Verifier: yes (it changes who applies an approved change to an assistant).
- Security review sub-task before the land.
- Walk owed (attended): the first weekly run on the named computer, answered once in Voice and once elsewhere.
