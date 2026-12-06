# WR4.2a: Voice reads the companion (the Flights screen: status, held work, approve and decline, the log)

Card: WR4.2a (`kOvG70n0`, board "Persona Builder"). Spec: `~/.flightdeck/projects/voice/handoffs/lane-v.md`
§ *Plan WR slices*, WR4.2a. Plan: `~/.flightdeck/projects/voice/plans/pending/2026-12-02-work-runner.md` § Phase 4.
Branch `lane-v1/WR4.2a`, in its own worktree of the voice checkout.

## What you build

Voice gets a **Flights** screen that talks to Flight's companion (`flight serve`) over its local Unix socket and
shows: what the companion is doing now, the held results (with approve and decline), and the recent runs. Voice
never runs work, never reads Flight's state files, never writes Flight's config, and never posts to a room or to
GitHub itself: approve and decline are socket requests, and the companion does the writing.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`, and these skills:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/frontend/SKILL.md`, `~/.codex/skills/design-guide/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`.

## The protocol you speak (the source of truth)

Flight's contract is in the Flight repo at commit `f24d8b6e66b98c4b2bbff8724253331ba28d35c7`. Read it with
`git -C ~/projects/flight show f24d8b6e66b98c4b2bbff8724253331ba28d35c7:CONTRACT.md` (§ *The companion's
socket*), and the types with the same `git show` on `crates/flight/src/socket.rs` (`socket_path`, `call`,
`read_line`), `crates/flight-core/src/config.rs` (`state_dir_for`), `crates/flight-core/src/record.rs` (`RunRecord`,
`RecordStatus`), `crates/flight-core/src/held.rs` (`HeldItem`) and `crates/flight-core/src/contract/result.rs`
(`Review`, `LineComment`, `Side`) plus `crates/flight-core/src/contract.rs` (`Action`, `Status`, `Reason` and how
each serializes). Never edit the Flight repo.

**Do not add Flight as a Cargo dependency.** It pins `libc = "=0.2.189"` and Voice pins `=0.2.191`, so the graph
can't resolve. Write a small client in Voice instead that follows the contract exactly:

- Socket path: `$HOME/.local/state/flight/flight.sock` on macOS (Flight's `state_dir_for` for macOS, then
  `socket_path`). `HOME` must be absolute and nonempty, else Voice's existing "can't find your home folder" style of
  failure (new Flight-specific text, see *Words*).
- One connection per request. Connect with a 5 s limit; write one compact JSON object plus `\n` (refuse to send more
  than 4096 bytes including the newline); write timeout 5 s; read one line, bounded at 4 MiB, with one 150 s total
  read deadline; then close. Mirror Flight's own `call`: a `NotFound` or `ConnectionRefused` connect error means
  *not running*; any other failure to get a parseable answer line means *did not answer*. Still try to read the
  answer when the write fails (the server may have refused first).
- Requests (all carry integer `"v":1`): `{"v":1,"op":"status"}`, `{"v":1,"op":"runs","limit":50}`,
  `{"v":1,"op":"held"}`, `{"v":1,"op":"held","room":R,"seq":N}`, `{"v":1,"op":"approve","room":R,"seq":N}`,
  `{"v":1,"op":"decline","room":R,"seq":N}`. Build them with `serde_json`, never by string formatting. `room` and
  `seq` come back from the held list; validate before sending: room 1 to 256 bytes with no control characters,
  `seq` 1 to 2^53 - 1. Out of range: refuse locally with a fixed failure, send nothing.
- Answers: every answer has boolean `ok`. `ok:false` carries `error`, a fixed phrase. Deserialize `ok:true` answers
  into Voice-local private structs that mirror the contract's shapes (status; runs → `RunRecord`; held list items;
  one `HeldItem` with its `Review`; approve `outcome` `posted` (optional `link`), `expired`, `closed`,
  `head_moved`; decline `outcome` `declined`). Accept unknown extra fields (a newer Flight may add some); require
  the fields Voice shows. A malformed answer is *did not answer*.

## Where things go (mirror the existing Radio and Panels code)

- **api** (`builder/api`): a new module `src/flights.rs` (client, request building, answer parsing, the mapping to
  Voice DTOs and Voice's words) with its tests in `src/flights/tests.rs` (as `src/radio/tests.rs`). Public functions,
  each returning `voice_core::error::Result` like the radio functions do:
  `flights_status() -> FlightsStatus`, `flights_runs() -> Vec<FlightRun>`, `flights_held() -> Vec<HeldSummary>`,
  `flights_held_item(HeldRequest) -> HeldDetail`, `flights_approve(HeldRequest) -> Approved`,
  `flights_decline(HeldRequest) -> Declined`. Give each an inner variant that takes the socket path, for tests.
- **DTOs** (`builder/api/src/dto.rs`, `ts-rs` `#[ts(export)]`, `camelCase`, as `PanelSummary`): `FlightsStatus`
  (`running: Option<RunningFlight { room, seq, flight }>`, `waiting: u32`, `held: u32`, `version: String`),
  `FlightRun` (`room, seq, flight, started, ended: Option, status, reason: Option`), `HeldSummary` (`room, seq, flight,
  action, repo, pr, heldAt, expiresAt, headMoved, summary, comments`), `HeldDetail` (`summary: HeldSummary`,
  `body: Option<String>`, `lineComments: Vec<{ path, line, side, body }>`), `HeldRequest { room, seq }`, `Approved`
  (`outcome` as a string enum `posted | expired | closed | headMoved`, `link: Option<String>`), `Declined {}` or a
  unit-like struct. Times are Unix seconds (`u64` → TS `number` is fine below 2^53; follow how existing DTOs export
  `u64`). Commit the regenerated `builder/ui/src/types/generated/*` files (`cargo test -p voice-api` writes them;
  ci-local fails on uncommitted ones).
- **app** (`builder/app/src/commands.rs`, `command_names.rs`, `main.rs`'s handler list): Tauri commands
  `flights_status`, `flights_runs`, `flights_held`, `flights_held_item`, `flights_approve`, `flights_decline`, each a
  thin pass-through as the radio commands are. Follow whatever test guards `command_names.rs`.
- **ui**: `backend.ts` (interface), `app/tauri-backend.ts` (invoke), `test-support.ts` (mocks); a new screen
  `builder/ui/src/screens/Flights.vue` with `Flights.test.ts`, split into `screens/flights/*.vue` parts if it grows
  past the size of `Panels.vue`; `VoiceApp.vue` gets a `flights` view and a third home card after *Panels*:
  title *Flights*, text *See what Flight is doing on this computer, approve the work it holds for you, and read its
  log.*, button *Open Flights*. Tabler classes as the other screens.

## The screen

- **Now** (top card): idle (*Flight is waiting for requests.*) or running (*Working on a request in {flight}.*), plus
  *{n} waiting* and *{n} held for you*. When the socket is missing or refused: *Flight isn't running on this
  computer.* and nothing else on the screen but *Refresh*.
- **Held for you**: one row per held result: the action in plain words (`pr.review` *Review of*, `pr.summarize`
  *Summary of*, `ci.explain` *Checks explained for*) + `{repo} #{pr}`, the flight name, the summary, *{n} line
  comments*, *Expires {date}* (local date and time), and a *The pull request changed since this was written* mark when
  `headMoved`. *Open* loads the detail (review body and each line comment as `path:line` then its text) below the row.
  Empty: *Nothing is waiting for your approval.*
  - **Approve is two steps**: *Approve* turns into *Post it to GitHub* and *Cancel*, with the line *This posts the
    review on GitHub under your name.* (for `pr.review`; for the other two actions: *This posts the reply in the
    room.*). Only *Post it…* sends `approve`. Outcomes: posted: *Posted.* and, when there's a link, the link shown as
    plain text (never an `<a>`, never opened by Voice); expired: *It expired, so Flight dropped it.*; closed: *The
    pull request is closed, so nothing was posted. It stays here until you decline it.*; head moved: *The pull
    request changed since this was written, so nothing was posted. Decline it, or ask for a new review.*
  - *Decline* is one step; outcome *Declined. Nothing was posted.*
  - Disable the row's buttons while a request is in flight. After every approve and decline, re-read status and the
    held list.
- **Log**: the latest runs, newest first: flight, room, started and ended (local time; *still running* when no end),
  status in plain words (`started` *Running*, `done` *Done*, `refused` *Refused by your command*, `failed`
  *Failed*), and the reason when present. Empty: *No runs yet.*
- A *Refresh* button re-reads all three. No timers or background polling.
- Light and dark must both read well (follow the existing theme tokens; no new colours).

## Words for failures (api, `flights::text`, as `radio::text`)

Map Flight's fixed phrases to plain sentences; never show the phrase itself, a path, a room id beyond what the
screen shows, or any OS error text:
`the companion is not running` → *Flight isn't running on this computer.*; `the companion did not answer` and any
malformed answer → *Flight didn't answer. Try again in a moment.*; `busy` → *Flight is busy. Try again in a moment.*;
`the companion is stopping` → *Flight is stopping. Try again once it has started again.*; `refused: another user` →
*Flight belongs to another user on this computer.*; `no such held result` → *That result isn't held any more.
Refresh to see what is.*; `not a request`, `unsupported version`, `request too long` → *This Voice and the Flight on
this computer don't speak the same version. Update both.*; anything else → *Flight couldn't do that. Try again; if
it fails again, please report it.* No home → *Voice can't find your home folder, so it can't reach Flight.*

## Untrusted text (security, part of acceptance)

Summaries, review bodies, line comments, paths, flight names, rooms, reasons and links are other people's or a
model's text. Render them only with Vue text interpolation (never `v-html`, never as an `href` or `src`). Never put
them in a log line, an error message or a failure text. Never write to disk.

## Tests first (red before green, each must fail for the right reason first)

- api, against a stub `UnixListener` server in a temp folder: the exact request bytes for each op (compact, one
  line); each `ok:true` answer maps to the DTO; unknown extra answer fields are accepted; a missing socket and a
  listener that was dropped → not running; a server that closes without answering, a non-JSON line, an answer over
  4 MiB → did not answer; each fixed phrase → its sentence; an unknown phrase → the generic sentence; a room or seq
  out of range is refused with nothing sent; HOME unset or relative → the no-home sentence. Keep each test well
  under a second (no real 150 s waits: make the read deadline a parameter of the inner function).
- ui (`vitest`, as `Panels.test.ts`): not running; idle; running; empty and full held list; open detail; approve
  step one shows the confirm line and sends nothing; *Post it* sends approve once; each approve outcome's text;
  cancel; decline; buttons disabled while pending; re-read after an action; log empty and full; a summary and a
  comment holding `<img src=x onerror=alert(1)>` render as literal text; the home card opens the screen.
- After green, a mutation check per claim: break one thing (e.g. drop the confirm step, use `v-html`, skip the
  4 MiB bound) with a `cp` backup, watch the matching test fail, restore with `cp` and `cmp`.

## Verify before you hand back

Run, and paste the summaries: `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
`cargo test --locked -p voice-api` (then check `git status` for regenerated types and commit them);
`cargo test --locked -p voice-app` (or the app crate's real package name: read `builder/app/Cargo.toml`);
`pnpm -C builder/ui test` (2 workers at most: the machine is loaded) and the typecheck step `ci-local.sh` runs for
`builder/ui` (read `scripts/ci-local.sh` for its exact `pnpm -C builder/ui …` steps and run those). Do not run the
full `scripts/ci-local.sh`; Claude runs it at the land.

## Commits

Commit on `lane-v1/WR4.2a` with messages in a file (`git commit -F`), atomic: (1) the api client, DTOs and tests,
(2) the Tauri commands, (3) the screen and its tests. Each message ends `(written by Codex; lane: V1)`. No AI
trailers. If your sandbox refuses a git write, leave the work uncommitted and say so; Claude commits it.

## Never

No real person's name, handle or data anywhere (invented fixtures only: members like `alex`, repos like
`example/widgets`). No fixed paths in code beyond `$HOME`-relative ones. No new npm or Cargo dependency. No change
to any file outside `builder/api`, `builder/app`, `builder/ui` and this brief. No network calls in tests.
