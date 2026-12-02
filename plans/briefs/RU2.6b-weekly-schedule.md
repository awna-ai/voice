# Brief: RU2.6b, Voice runs each assistant's weekly learning on its own schedule, on the one computer her settings name

You are Codex. Worktree: the voice repo checkout you were started in (`-C`). Branch `lane-v1/RU2.6b`, already
checked out off `origin/main`. **Write the code and tests only; leave everything uncommitted.** Claude reviews,
splits the commits and lands.

Skills to read first: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (every sentence a person reads).
Repo rules: `AGENTS.md` (no real people, invented names only, no fixed paths, no audio), `CONTRIBUTING.md`.

**Public repo wording:** no code, test, doc or message names any outside product or a real computer. Test computer
names are invented (`Studio`, `Attic`).

## Why

RU2.6a (landed) gave Voice a private waiting file: `refresh::save_draft` writes
`~/.claude/state/<slug>/growth/waiting-change.json` whenever a change is drafted, and `voice growth show|answer`
settle it. Drafting still only happens when someone clicks or runs `voice refresh propose`. This slice makes Voice
draft on its own once a week, while it runs (RU2.1 keeps the app running after its window closes on macOS), on the
one computer the assistant's `member.json` names, and adds `voice growth pause|resume` for this computer.

Do **not** build: the Assistants page buttons (RU2.6c), applying an approved change (RU2.6d), practice rounds or the
backtest (RU2.6f), the services manifest (RU2.5), anything launchd. Drafting is the existing
`review::draft_refresh_in`; do not write a second drafting path.

## The rules (all decided; do not re-decide)

1. **Enabled** means the assistant's `member.json` has `"weekly_learning": {"computer": "<name>"}`. An assistant
   without it is skipped silently: no log line, no draft.
2. **The slot** is Monday 09:30:00 local time. The week runs from one slot to the next. Voice drafts at most once
   per week per assistant: at the slot if it is running then, otherwise at its first check after the slot that week.
3. **Only on the named computer.** This computer's name is `voice_save::computer::name()`. The named value must
   pass `voice_save::computer::valid_computer_name` and equal this computer's name exactly (case-sensitive). On any
   other computer, or when this computer's name can't be read, Voice drafts nothing and writes one `other_computer`
   line for that week (that is "says so in its log").
4. **Paused** (per computer, all assistants): Voice reads nothing, drafts nothing and writes no line. Resuming later
   in the same week lets that week's run happen at the next check.
5. **A change already waits** (`refresh::waiting(&store, &member_dir)?` is `Some`, which covers both an unanswered
   change and an approved one not yet tested): draft nothing; one `waiting` line naming the change id.
6. **Too few cases:** count the cases in `store.cases()?` (the `CaseBook` keeps each case's latest line) whose
   `status == Status::New`. Fewer than `MIN_NEW_CASES = 20` → draft nothing; one `too_few` line with the count.
7. **Otherwise draft** through the injected drafter (production: `draft_refresh_in`). `Ok(Some(id))` → `drafted`
   line with the change id; `Ok(None)` → `nothing_new` line; `Err(failure)` → `failed` line with
   `failure.message` as `detail`.
8. **Failures retry, a little:** a `failed` line does not finish the week. The next try comes no sooner than one hour
   after the newest `failed` line of that week, and after three `failed` lines in one week, the week is finished.
   Every other outcome finishes the week.
9. **A line belongs to the week** when its `at` is at or after the week's slot (compare instants, not a stored week
   label, so a clock change or a time zone change mid-week can't cause a second run).
10. **A damaged or unreadable log** for an assistant: skip that assistant for this check (draft nothing, append
    nothing) and print one sentence to standard error. Fail closed.

## Code

### 1. `builder/core/src/member.rs`: the setting

- In `validate_config`: when `weekly_learning` is present it must be a JSON object whose only key is `computer`, a
  string of 1 to 64 characters with no control character. Otherwise
  `member config: <source>: weekly_learning must be {"computer": "<the computer's name>"}`.
- In `read_member`: refuse `weekly_learning` in `private.json` exactly as `ceilings` is refused there:
  `member config: private.json: weekly_learning goes in member.json, not private.json` (so a computer can't name
  itself by its own private file).
- Keep it in `Member::extra` (do **not** add a typed field: 58 struct literals would change). Add
  `pub fn weekly_learning_computer(member: &Member) -> Option<&str>` in `member.rs` reading
  `extra["weekly_learning"]["computer"]`.
- Tests beside the existing member tests: accepted shape; wrong type, extra key, empty string, 65 characters, a
  control character each refused with the sentence; `private.json` holding it refused.

### 2. `builder/grow/src/schedule.rs` (new `pub mod schedule;` in `lib.rs`): pure rules and the log

- `pub const MIN_NEW_CASES: usize = 20;`
- `pub struct LocalWall { pub weekday: u8, pub hour: u8, pub minute: u8, pub second: u8 }` where `weekday` is
  0 = Sunday … 6 = Saturday (the `tm_wday` convention).
- `pub fn week_start(now: SystemTime, wall: LocalWall) -> SystemTime`: truncate `now` to whole seconds, then
  subtract the wall-clock seconds since the latest Monday 09:30:00 at or before `wall`
  (`days = (weekday + 6) % 7`; `offset = days*86400 + h*3600 + m*60 + s - 34200`; if negative add `604800`).
  Doc comment: this is a wall-clock offset, so in a week where clocks change it can be off by up to an hour, which
  rule 9 makes harmless.
- The log: `growth/schedule.jsonl` in the member's private state, one JSON line per decision, read and appended
  through the `Store`'s existing private line helpers under the store lock (the way `append_signal` does), so it is
  0600 in the private folder and never follows a link. Line shape, `#[serde(deny_unknown_fields)]`:

  ```json
  {"schema": "voice.weekly-learning/v1", "at": "2026-03-02T14:30:05Z", "outcome": "drafted",
   "change": "prop-2026-03-02-001", "new_cases": 24, "computer": "Studio", "detail": "…"}
  ```

  `outcome` is one of `drafted`, `nothing_new`, `too_few`, `waiting`, `other_computer`, `failed` (snake_case enum).
  `change` (drafted, waiting), `new_cases` (too_few, drafted), `computer` (other_computer: the named computer, or
  absent when the member's value was invalid) and `detail` (failed, other_computer when this computer's name
  couldn't be read) are optional and omitted when `None`. `at` uses the store's UTC stamp format (`store::utc_now`'s;
  add `pub fn utc_stamp(SystemTime) -> String` beside it and make `utc_now` call it). Since the stamp is fixed-width
  UTC, comparing stamps as strings compares instants; parse nothing.
- `impl Store { pub fn schedule_lines(&self) -> Result<Vec<ScheduleLine>>; pub fn append_schedule_line(&self, line: &ScheduleLine) -> Result<()> }`
  (the append takes the store lock itself).
- `pub fn due(lines: &[ScheduleLine], week_start: SystemTime, now: SystemTime) -> bool` implementing rules 8 and 9.
- Unit tests in the module: `week_start` at Monday 09:29:59 (the previous Monday), Monday 09:30:00 (that instant),
  Wednesday 14:00, Sunday 23:59; `due` with no lines, a `too_few` line before the slot (due), one at the slot (not
  due), a `failed` line 30 minutes ago (not due) and 61 minutes ago (due), three `failed` lines this week (not due);
  a log round trip in a temp home (file mode 0600; an unknown field refused).

### 3. `builder/api/src/weekly.rs` (new `pub mod weekly;` in `lib.rs`): pause, the runner and the background check

- **Pause** lives at `<home>/.claude/voice/weekly-learning-paused`, an empty file.
  - `pub fn pause_in(home: &Path) -> std::result::Result<(), Failure>`: create `<home>/.claude/voice` with mode 0700
    if missing (refuse when it is a link or not a folder); create the file with `O_CREAT | O_NOFOLLOW`, mode 0600.
    An existing regular file is fine (already paused). Anything else at the path: a `Failure` sentence.
  - `pub fn resume_in(home: &Path) -> std::result::Result<(), Failure>`: remove the path if present (`NotFound` is
    fine). Removing a link removes the link only.
  - `pub fn paused_in(home: &Path) -> bool`: `symlink_metadata` of the path: `NotFound` → `false`; **anything else,
    any kind of entry or any other error → `true`** (fail closed: a stray entry stops drafting, never starts it).
  - `pub fn pause()`, `pub fn resume()` wrappers that use the existing `home(...)` helper.
- **Local time:** `fn local_wall(now: SystemTime) -> Option<LocalWall>` with `libc::localtime_r` after `tzset`,
  following `builder/agent/src/ledger.rs` `local_tm` (copy the pattern, with its SAFETY comments).
- **The runner:**

  ```rust
  pub struct Ran { pub slug: String, pub outcome: voice_grow::schedule::Outcome }
  pub fn run_due_in(
      home: &Path,
      now: SystemTime,
      wall: LocalWall,
      this_computer: Option<&str>,
      draft: &mut dyn FnMut(&str) -> std::result::Result<Option<String>, Failure>,
  ) -> Vec<Ran>
  ```

  It returns at once, empty, when `paused_in(home)`. Otherwise for each `voice_core::assistants::list(home)` entry
  (on a list error: one stderr sentence, return empty), in order, apply rules 1–10 using `listed.dir` as the member
  folder and `Store::open(home, &listed.member)`. Read errors from `refresh::waiting` or `store.cases()` become a
  `failed` line with a plain sentence. Each decision appends exactly one line and pushes one `Ran`.
- `pub fn run_due() -> Vec<Ran>`: the production call: `home`, `SystemTime::now()`, `local_wall` (None → empty),
  `voice_save::computer::name()`, and a drafter that calls
  `review::draft_refresh_in(&home, std::env::var_os("PATH").as_deref(), &claude::fallbacks(&home), SlugRequest { slug })`
  and maps `RefreshDrafted.change` to its `id`.
- `pub fn start_on_launch()`: start, once per process (a `std::sync::Once`), a thread named `weekly-learning` that
  loops `run_due(); thread::sleep(Duration::from_secs(300))`. A failed spawn prints one sentence to stderr. It never
  panics and never blocks the caller.

### 4. `builder/app/src/main.rs`

In `.setup`, beside `radio::install_on_start`, call `voice_api::weekly::start_on_launch();` with a one-line comment
("Weekly learning runs while Voice runs; nothing waits on it.").

### 5. `builder/cli/src/growth.rs`

Add `Pause` and `Resume` (no arguments) to `GrowthCommand`, doc comments "Pause weekly learning on this computer."
and "Turn weekly learning back on for this computer.". They call `voice_api::weekly::pause()` / `resume()` and print:

- pause: `Weekly learning is paused on this computer. Voice won't draft changes here until you run voice growth resume.`
- resume: `Weekly learning is on again on this computer. Voice drafts at most one change a week for each assistant whose settings name this computer.`

A `Failure` prints its message to standard error and exits 1.

### 6. `docs/spec/growth-loop.md`

Add a section `## Weekly learning on one computer` after *A change waiting for an answer*: the `member.json`
setting (and that `private.json` may not hold it), rules 2–10 in plain words, the log's path and line shape with an
invented example, and `voice growth pause|resume`. Name no outside product.

## Tests (red first; each must fail before its code exists)

`builder/api/tests/weekly.rs`, with a temp home and a member folder built the way `builder/api/tests/review.rs`
builds one (consent agreed, `member.json` carrying `weekly_learning`, N `new` cases appended through the `Store`), a
fake clock (`now` and `LocalWall` passed in) and a fake drafter that counts its calls:

1. Monday 09:30 on the named computer, 20 new cases: the drafter runs once; one `drafted` line with its id.
2. Monday 09:29 with last week's line present: nothing runs, no line; at 09:30 it runs.
3. Thursday 10:00, no line since Monday's slot (Voice wasn't running): it runs.
4. A second check the same week (and a second "start"): the drafter is not called again; still one line.
5. Another computer (`this_computer = Some("Attic")`, named `Studio`): the drafter never runs; one `other_computer`
   line naming `Studio`; a second check that week adds none. `this_computer = None`: same, with a `detail`.
6. Paused: no drafter call, no line, no log file created; after `resume_in`, a check the same week runs.
7. 19 new cases: `too_few` with `new_cases: 19`; no drafter call.
8. A change already waits (draft one through the store first): `waiting` with its id; no drafter call.
9. No `weekly_learning`: nothing at all.
10. Drafter fails: a `failed` line with its message; 30 minutes later no retry; 61 minutes later a retry; after three
    failures that week, no more.
11. An invalid named computer (`"bad@name"`): no drafter call; one `failed` line with a plain sentence.
12. Pause file: `pause_in` makes a 0600 file under a 0700 folder; `resume_in` removes it; a link at the path reads as
    paused and `pause_in` does not write through it; a folder at the path reads as paused.

`builder/cli/tests/growth.rs`: `voice growth pause` then `voice growth resume` in a temp `HOME`: exit 0, the two
sentences, the file appears then goes.

## Before you finish

Run `cargo fmt`, `cargo clippy --all-targets --locked -- -D warnings`, and
`cargo test --locked -p voice-core -p voice-grow -p voice-api -p voice-cli` (2 test threads: `-- --test-threads=2`;
the machine is loaded). All must pass. Report: files changed, each test you saw red first, and anything you could not
do.
