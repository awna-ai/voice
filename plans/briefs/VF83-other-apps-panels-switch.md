# VF83: the person sees, limits and can turn off an assistant's turns in other apps' panels

Card: VF83 `6cS2ONxP`. Medium. Branch `lane-v2/vf83`, off `main` at `82a8a567` (RU2.4 landed). Answers: V-Q46, part 1 a
(the switch starts off for each assistant) and part 2 a (20 turns a day for each assistant, changeable). Codex writes the
code, in the parts below.

Read first: `AGENTS.md`, `builder/api/src/panels/watch.rs`, `builder/panel-runner/src/guest.rs`,
`builder/agent/src/ledger.rs`, `builder/api/tests/seat_watch.rs`. Match the code around you. No new dependency. Invented
names only. Comments say why, once, and only where the code can't.

## What changes for the person

1. Each assistant has a switch, **Answer in other apps' panels**, and a daily number of turns. With no choice made it is
   off, at 20.
2. The Assistants page shows, per assistant with permission: the switch, the number, how many of today's turns are used,
   whether it is answering now, the last day it took a turn, and what it missed and why.
3. The first time an app gives an assistant a seat while the person has made no choice, the page says so, with the switch
   beside it. Any choice, *Keep it off* included, ends that notice for good.
4. While such a turn holds the assistant, "already working" says that it is answering in another app's panel.
5. The permission text names these turns. The wording changed, so it is version 4, asked once more.

## Part A: Rust

### A1. The ledger tells these turns apart (`voice-agent`, `voice-panel-runner`)

- `voice_agent::ledger`: `pub struct StepUse { pub today: u32, pub last_day: Option<String> }` and
  `pub fn step_use(home: &Path, slug: &str, step: &str) -> Result<StepUse>`: reads the ledger without the state lock (each
  write replaces the whole file), counts the lines of `step` whose `day` is today's `local_day`, and gives the newest `day` of any
  line of that step. A missing ledger is zero and `None`. A damaged ledger is the same error the session gives. Reuse the
  existing line reading; don't write a second parser of the file.
- `voice_panel_runner::turns`: `pub const GUEST_STEP: &str = "guest-panel-turn"` beside a `PANEL_STEP` for the existing
  `"panel-turn"`; `ClaudeTurns::for_another_app(self) -> Self` makes its calls carry `GUEST_STEP`. Voice's own panels keep
  `"panel-turn"`.
- `guest::take_turn` takes one more argument, `wanted: &dyn Fn() -> bool`, asked after the round is read again and before
  `remember_sat`: when it says no, the answer is dropped and the result is `Ok(())`. So turning the switch off, or
  withdrawing permission, while the model answers means nothing is posted.

### A2. The setting (`builder/api/src/panels/elsewhere.rs`, new)

- File `other-panels.json` in the assistant's private state folder, through `read_private_optional` and `write_private`:
  `{"on":bool,"daily_turns":u32}`, `deny_unknown_fields`, `daily_turns` from 1 to 1000.
- `Choice { on, daily_turns, made }`. Missing file: off, 20, not made. Present: made. Damaged (unparseable, unknown key, out of range, unreadable):
  an error, and the watcher treats an error as off. Saving again replaces a damaged file.
- `other_panels_in(home, SlugRequest) -> Result<OtherPanels, Failure>` and
  `set_other_panels_in(home, OtherPanelsRequest) -> Result<OtherPanels, Failure>`, plus the two wrappers without `home`.
  Both go through `history::readable` (so: a known assistant, with permission). A `daily_turns` outside 1 to 1000 is
  refused with `Choose a whole number from 1 to 1,000.` A failed save says
  `Voice couldn't save your choice. Check there's space on this computer, then try again.`
- Giving permission when it is not currently agreed removes the saved choice first; a failed removal writes no permission. Agreeing while already agreed keeps the choice.
- **Saving takes no state lock, on purpose**: a turn holds that lock for up to ten minutes, and turning the switch off has
  to work during one. The request carries both values, so there is nothing to read back and merge.
- DTOs in `dto.rs` (camelCase, `TS` export, the request with `deny_unknown_fields`):
  `OtherPanelsRequest { slug: String, on: bool, daily_turns: u32 }` and
  `OtherPanels { on: bool, daily_turns: u32, chosen: bool, answering: bool, turns_today: u32, last_day: Option<String>,
  asked_while_off: u32, missed_at_limit: u32, missed: u32, last_missed: Option<String>, problem: Option<String> }`.
  `missed` counts the turns missed for any other reason, and `last_missed` is the newest such reason, a sentence.
  `problem` is a sentence when the setting or the ledger can't be read (then `on` is false for a damaged setting):
  setting: `Voice can't read this setting, so it answers nowhere. Choose again to replace it.`; ledger:
  `Voice can't read what this assistant spent today, so it answers nowhere.`

### A3. What Voice saw (same new module)

- In memory only, for as long as Voice runs, keyed by home and slug, behind one `Mutex` (recover a poisoned one, as the
  code around does). Never a panel's title, question or seat name. It holds: whether it is answering; the missed rounds, keyed by
  (room, round) with why: off, at the limit, or other; and the newest other reason.
- A round recorded again replaces its entry, so it counts once however often Voice looks. A round answered later is removed.
  At most 1,000 rounds per assistant are kept; a new one replaces the oldest entry (lowest sequence number).
- "Answering" is a guard value whose drop ends it, so a panic can't leave it on.

### A4. The watcher (`panels/watch.rs`)

- In `due`, for an assistant **with permission** that has a seat to answer: the switch off (or unreadable) records "off" and
  goes no further; today's `GUEST_STEP` turns at or over its number (or a ledger that can't be read) records "at the limit" (an unreadable ledger: other, with the `problem` sentence) and goes no further.
  Neither starts Claude Code, neither marks the round tried: the person turning it on, raising the number, or a new day
  lets the still-open round be answered at the next look. Read each assistant's setting at most once per look, and only
  when it has a seat to answer. An assistant without permission keeps today's path.
- In `ready`, once `ClaudeTurns::new` holds the assistant's session, check the switch and the number **again**: that is the check
  that holds, because the session's lock covers every copy of Voice. A turn refused there is recorded the same way, spends nothing and doesn't mark the
  round tried. Then build the turns with `.for_another_app()`, and hold the "answering" guard until the turn is over. Never set
  "answering" before the session is held: a build of the person's own may be what holds it.
- `answer` records every missed turn it prints today, with the same reason, and removes the round when a turn ends well.
  The standard error line stays for those. Off and at the limit print nothing.
- `wanted` for `take_turn`: permission still given and the switch still on.

### A5. "Already working" says what

- `history::busy(home, slug) -> Failure`: when the assistant is answering in another app's panel,
  `This assistant is answering in another app's panel. Wait for it to finish, then try again.`; else today's `BUSY`. Use
  it at each place in `voice-api` that turns `private::BUSY` into `history::BUSY`. `use_it::busy(name)` and its callers
  get the same treatment, with the name: `{name} is answering in another app's panel. Wait for it to finish, then try again.`
  What the reader process sends back as `history::BUSY` is replaced the same way by the caller in the app's process.
- Starting or carrying on one of Voice's own panels: the runner's `<Name>: This assistant is already working.` becomes
  `<Name>: This assistant is answering in another app's panel.` when that is why. `voice panel`'s exit code for a busy
  assistant stays 3.
- Voice's command line is another process, so it keeps the plain sentence. Leave it.

### A6. Commands and the permission text

- `other_panels` and `set_other_panels` through `builder/app` the way `assistant_provider` and `set_assistant_provider`
  are: `commands.rs`, `main.rs`, `command_names.rs`, the capability, `tests/lockdown.rs`, and the generated files that are
  committed.
- `voice_core::consent`: add to *What goes to Claude*, as its last line: `Other apps on this computer can ask your
  assistant to answer in their panels. It does that only once you turn it on, and each answer uses your own Claude plan too, up to the number of turns a day you
  choose.` `VERSION` 4, `WORDING_SHA1` re-pinned, the pinned-version test updated.

### A7. The command line (added after the first review: every app command has a `voice` one, `api/src/parity.rs`)

- `voice other-panels show <member_dir>` and `voice other-panels set <member_dir> <on|off> [--daily-turns <n>]`, in
  `builder/cli/src/other_panels.rs`, over `voice_api::other_panels_in` and `set_other_panels_in` with the member's slug. With no
  `--daily-turns` the saved number is kept; a setting that can't be read is replaced, at 20 unless a number is given.
- Both print, on standard output: `Answer in other apps' panels: on.` (or `off.`), then `{n} of {m} turns used today.`, then, only with none
  today and an earlier one, `Last turn: {day}.`. With a `problem`, omit the count and Last turn; the problem goes to standard error. `show` exits 0 with a problem shown. A refused `set` prints the API's
  sentence and exits as the neighbouring commands do for a refusal.
- It doesn't show whether the assistant is answering or what it missed: those live in the app's memory. The command's help says so in one line.
- `PARITY` rows for both; no exemption in `lockdown.rs`.

### Seams for the Rust tests

- `builder/api/tests/seat_watch.rs`, through `Watch::look` and the two `_in` commands (the high seam; misses the daemon
  and the screen). `Desk` turns the switch on for its assistants when it is made with permission, so the tests there keep
  their meaning; don't change any existing assertion.
- `builder/agent/tests/` for `step_use`; `builder/core/src/consent.rs`; `builder/app/tests/lockdown.rs`.

The tests to write, each with values written by hand:

1. With no choice made nothing is asked of Claude Code (`starts() == 0`) and nothing is posted; `other_panels_in` says off,
   not chosen, 20, `asked_while_off` 1 after three looks. Then turning it on answers **that same round** at the next look,
   and `asked_while_off` is 0.
2. *Keep it off* (saved off) is `chosen`; the next round asked still counts.
3. The number holds: at 1 a day, round 1 is answered, round 2 isn't started, `missed_at_limit` is 1; raising it to 2
   answers round 2. Turns of yesterday (a ledger line dated by hand) and today's `panel-turn` and `ask` lines don't count.
   Two assistants in one panel have their own numbers.
4. On a **subscription** sign-in the number holds too (the daily dollar limit doesn't apply there).
5. A damaged setting, a number of 0 and one of 1001 in the file each answer nowhere, say so in `problem`, and are replaced by a new choice.
   `set_other_panels_in` refuses 0 and 1001 and leaves the file as it was; it refuses an assistant without permission, and
   creates nothing for it.
6. Turned off while the model answers (the stand-in Claude changes the file before it replies): nothing is posted, and `left`
   stays `None`.
7. The switch can be turned off while the assistant's session is held.
8. While a turn runs, `other_panels_in` says answering, `set_spending_limit_in` and one `use_it::busy` caller refuse with the new sentences; after it,
   not answering, and a plain held session still gives today's sentence. (Hold the stand-in Claude on a file it waits for, with a deadline.)
9. A failed turn is counted once in `missed`, with its reason in `last_missed`; no title, question or seat name of the other app is in the DTO.
10. A turn's ledger line has step `guest-panel-turn`, and one of Voice's own panels still `panel-turn`.

## Part B: the screen (`builder/ui`)

- `screens/OtherPanels.vue`, one per assistant, mounted by `Assistants.vue` for an assistant whose permission is given,
  after its roles and before the waiting change. Props: `assistant`. It owns its calls and errors.
- `backend.ts`, `app/tauri-backend.ts`, `test-support.ts` (default: off, 20, not chosen, all counts 0): `otherPanels(request)` and
  `setOtherPanels(request)`, commands `other_panels` and `set_other_panels`, arguments under `request`.
- It reads on mount, on window focus, and every 5 seconds while mounted; the timer and listener end on unmount. A read never overwrites a
  number the person is typing, and one that comes back after a save began is dropped. A failed repeat read keeps what is shown.
- Words (exact; `{name}` is the assistant's name):
  - heading, an `h3` with class `h4`: `Other apps' panels`
  - the switch's label (Tabler `form-check form-switch`): `Answer in other apps' panels`; under it, secondary text: `Other apps on this computer can ask {name} to
    answer in their panels. Each answer uses your own Claude plan.`
  - when on: a number field `Most turns a day` (1 to 1000, whole) with `Save`; the switch saves at once with the saved number and keeps a number being typed. Only saving the number clears that edit. An invalid
    number disables Save and shows `Choose a whole number from 1 to 1,000.`
  - `{name} is answering in another app's panel now.`; `{n} of {m} turns used today.` (when on, or when any were used today); at or over the limit and on: `{name} has used today's {m} turns, so it stays
    silent in other apps' panels until tomorrow.`; `Last turn: {lastDay}.` (only when no turn was used today)
    Hide the used-today, used-up and Last turn lines while `problem` is set.
  - missed, on one line: `Since Voice was opened, {name} missed {n} turn(s) because that day's turns were used up.` and
    `Since Voice was opened, {name} missed {n} turn(s) for another reason. The last one: {lastMissed}` ("1 turn", "2 turns").
    Off and chosen, with `askedWhileOff` over 0: `Since Voice was opened, other apps asked {name} for {n} turn(s) while this was off.`
  - the notice (`alert alert-info`), when off, not chosen and `askedWhileOff` over 0: `Another app asked {name} to answer in a panel. {name} answers there only if you
    turn this on.` with `Turn it on` (primary) and `Keep it off` (secondary); after either choice, focus the switch only if the notice disappeared
  - `problem` in an `alert alert-warning`; a failed call in an `alert alert-danger`, through `failureMessage`: reading `Voice couldn't read this setting. Try again.`, saving
    `Voice couldn't save your choice. Try again.`
- What the backend sends is shown as text only. Labels are tied to their fields with ids that hold the slug, and the changing lines are in an `aria-live="polite"` region. The two `role="alert"` blocks sit just after that region.
- Tests: `OtherPanels.test.ts`, one behaviour each, at the mounted component over `fakeBackend`: the notice and both its buttons with the exact
  request; the switch; saving a number; the invalid number; each status line; a poll with fake timers that doesn't
  overwrite typing; the late read dropped; the unmount; the two errors. In `Assistants.test.ts`: shown with permission, absent without. `tauri-backend.test.ts` rows for both.

## What does not change

Voice's own panels, `voice panel`, what a guest turn reads or may post (RU2.4's rules), the assistant's dollar limit, and
a panel's rounds: Voice still never steps another app's panel.

## Limits, for the record

- What was missed is kept in memory: it starts again when Voice is opened again. Today's used turns are on the ledger and don't.
- Any program of the person's own can write the setting's file, as it can already run Claude Code. The switch protects the
  person's plan and their say, not against a bad program.
- An installed screen: RU5.1's walk.
