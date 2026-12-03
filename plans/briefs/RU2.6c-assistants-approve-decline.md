# RU2.6c brief: the Assistants page shows a waiting change with Approve and Decline

Card: RU2.6c (`HRzTjYU4`). Plan RU § RU2.6, as V-Q37 (answer A) splits it. RU2.6a (landed) added the private
waiting file (`builder/grow/src/waiting.rs`: `show`, `answer`, `Outcome`, `Via`) and `voice growth show|answer`.
This slice puts that question on Voice's Assistants page. Applying an approved change, the schedule and the outside
answerer are other slices: don't build them.

Read first: the repo's `AGENTS.md`, `.ai/PROJECT.md`, then these skills:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/frontend/SKILL.md`,
`~/.codex/skills/design-guide/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`. Public repo: invented fixtures only (the existing tests' invented
assistants, such as `example` or `wren`), no real names, and no outside product's terms in any user-facing text.

## What the person sees

On the Assistants page, an assistant with a waiting change gets a block inside its row:

- a bold line: **A change to {name} waits for you**
- the change's summary (the proposal's `summary`, as Review shows it)
- a `<details>` element whose summary reads **See the change**, holding the change's points with **Before** and
  **After**, exactly as Review's Refresh panel shows them today
- two buttons, **Approve** (`btn btn-primary`) and **Decline** (`btn btn-secondary`), disabled while an answer is
  being saved
- under them, in `text-secondary`: "Approve: {name} changes only after the change is tested on all your answers and
  nothing gets worse. Decline: nothing changes, and your answers stay saved for the next change."

After a click, the block is replaced by one line:

- approved: `alert alert-success`, "Approved. Open {name} and test the change on Review to put it to use."
- declined: `alert alert-info`, "Declined. Nothing changed; your answers stay saved for the next change."
- superseded: `alert alert-info`, "{name}'s decisions changed since this change was drafted, so it no longer
  applies. Your answers stay saved for the next change."
- the answer failed: `alert alert-danger small`, the failure's own message
  (`failureMessage(failure, "Voice couldn't save your answer. Try again.")`), and the block stays so the person can
  try again.

**Answered elsewhere:** the page reads every assistant's waiting change when it loads and again each time the window
gets focus (a `window` `focus` listener added in `onMounted` and removed in `onUnmounted`). If a change the page showed
as waiting is no longer waiting on a later read, and this page didn't answer it, the block becomes one
`text-secondary` line: "The change to {name} was answered elsewhere."

**Refused file:** when the backend says the waiting file failed a check (`refused`), the row shows that sentence in
`alert alert-warning small`, and no buttons.

Light and dark both work with Tabler's classes as above; add no custom colours.

## Backend (Rust)

### DTOs, in `builder/api/src/dto.rs`, next to `RefreshChange`

Match the surrounding derive and serde attributes (`TS`, `#[ts(export)]`, `rename_all = "camelCase"`; requests get
`deny_unknown_fields` like the other request DTOs there).

```rust
pub struct WaitingChangeView {
    /// The change waiting for the person's answer, shaped as Review shows it.
    pub change: Option<RefreshChange>,
    /// The file names a change that has been answered or no longer applies.
    pub closed: Option<WaitingClosed>,
    /// A plain sentence when the waiting file failed a check; nothing can be answered then.
    pub refused: Option<String>,
}
pub struct WaitingClosed {
    pub id: String,
    pub decision: WaitingDecision,
    /// True unless the answer that closed it was given in Voice's app.
    pub elsewhere: bool,
}
pub enum WaitingDecision { Approved, Declined, Superseded }   // serde: camelCase strings
pub struct WaitingAnswerRequest { pub slug: String, pub id: String, pub approve: bool }
```

Run `cargo test` once so ts-rs writes the TypeScript types into `builder/ui/src/types/generated/`, and commit them
(the gate fails on uncommitted generated types).

### `builder/api/src/waiting.rs` (new), exported the way `review.rs`'s functions are

Follow `review.rs`'s shape: `*_in(home, request)` functions that tests call, plus the thin public wrappers using the
real home, as `answer_refresh` / `answer_refresh_in` are.

`waiting_change_in(home: &Path, request: SlugRequest) -> Result<WaitingChangeView>`:
1. Find the member and its folder as `review.rs` does (`history::readable`, `assistants::assistant_dir`), and open the
   `Store`.
2. **Locking:** `voice_grow::waiting::show` and `waiting::answer` take the assistant's state lock themselves. Find
   out whether `Store::lock` is the same lock as `private::lock_state` (the one `review.rs`'s `locked` helper takes).
   Never hold one while calling `show` or `answer` if they are the same lock or could deadlock; write down in your
   report what you found.
3. Call `waiting::show(&store, &dir, &store::utc_now())`. Map:
   - `Outcome::Waits { reason }` → `refused: Some(reason)`, the rest `None`.
   - a file with `closed: None` → find the proposal with `voice_grow::refresh::waiting(&store, &dir)`; when it is
     `Some((p, false))` with `p.id == file.change`, `change: Some(review::change(p, false))` (make `review.rs`'s
     `change` function `pub(crate)` and reuse it; don't copy it). Otherwise `refused: Some("Voice couldn't read the
     change that's waiting. Use the voice command to see what's wrong.")`.
   - a file with `closed: Some(c)` → `closed: Some(WaitingClosed { id: file.change, decision: from c.r#as,
     elsewhere: !file.answers.last().is_some_and(|a| a.via == Via::Voice) })`.
   - no file → every field `None`.
   - the error `text::NOT_BUILT` (as `review.rs` matches it) → every field `None`; any other error → the
     `GROWTH_DAMAGED` failure sentence `review.rs` uses (reuse the constant; make it `pub(crate)` if needed).

`answer_waiting_change_in(home: &Path, request: WaitingAnswerRequest) -> Result<WaitingChangeView>`:
1. Same lookup, then `waiting::answer(&store, &dir, &request.id, Approve|Decline, Via::Voice, None, &utc_now())`.
2. `Ok(Outcome::Settled { .. } | Outcome::Superseded { .. })` → return `waiting_change_in(home, slug)`.
3. Any other `Ok(outcome)` → a failure with `voice_grow::text::waiting_outcome(&outcome, &dir)`.
4. `Err(Error::Invalid(message))` → a failure with that message (it is Voice's own sentence). Any other error → the
   failure "Voice couldn't save your answer. Try again."

Use the existing `failure(...)` helper and `Result` type the other API modules use.

### The app, `builder/app`

Add two Tauri commands exactly the way `answer_refresh` is wired, everywhere it appears:
`waiting_change(request: SlugRequest) -> Result<WaitingChangeView>` and
`answer_waiting_change(request: WaitingAnswerRequest) -> Result<WaitingChangeView>`. That means
`src/commands.rs`, `src/main.rs`'s handler list, `src/command_names.rs`, the files under `permissions/` (check how
`answer_refresh`'s got there; if a build step generates them, run it rather than writing them by hand), any
capability file that lists commands, and the list in `tests/lockdown.rs`.

`builder/api/src/parity.rs`: add `Parity { app: "waiting_change", cli: &[&["growth", "show"]] }` and
`Parity { app: "answer_waiting_change", cli: &[&["growth", "answer"]] }`, next to the refresh rows.

## Frontend, `builder/ui`

- `src/backend.ts`: `waitingChange(request: SlugRequest): Promise<WaitingChangeView>` and
  `answerWaitingChange(request: WaitingAnswerRequest): Promise<WaitingChangeView>`.
- `src/app/tauri-backend.ts`: both, `invoke('waiting_change', { request })` and
  `invoke('answer_waiting_change', { request })`; add their rows to `tauri-backend.test.ts`'s table.
- `src/test-support.ts`: `fakeBackend` defaults, `waitingChange` resolving
  `{ change: null, closed: null, refused: null }`, `answerWaitingChange` resolving the same.
- **Extract** the points block of `src/screens/review/Refresh.vue` (the `v-for="(point, index) in status.change.points"`
  `div` with its Before and After columns) into `src/screens/review/ChangePoints.vue` (prop `points:
  RefreshPoint[]`), with identical markup and text, and use it in Refresh.vue. Refresh's existing tests must pass
  unchanged.
- `src/screens/Assistants.vue`: after the list loads, read each assistant's waiting change in parallel
  (`Promise.allSettled`; a failed read for one assistant shows nothing for that row, never an error for the page).
  Keep per-slug state: the view, the change id shown as waiting, the line after an answer, an answer error, and a
  busy flag. Render the block above the row's buttons, using `ChangePoints` inside the `<details>`. Re-read on window
  focus, skipping a slug while its answer is being saved.

## Tests: red first

Write the tests first, run them, and record that they fail for the right reason, before writing the code.

Rust, `builder/api/tests/waiting.rs` (build the fixture the way `builder/api/tests/review.rs` builds an assistant with
a drafted change; reuse its helpers by copying only what you need):
1. nothing drafted → every field `None`;
2. a drafted change → `change` is `Some` with the proposal's id, summary and points;
3. `answer_waiting_change_in` approve → `closed` approved, `elsewhere: false`, and the proposal is approved (as
   `refresh::waiting` reports it);
4. decline → `closed` declined, `elsewhere: false`;
5. answered through `voice_grow::waiting::answer(... Via::Command ...)` → `closed` with `elsewhere: true`;
6. approved through Review (`answer_refresh_in`) → the next `waiting_change_in` reports `closed` approved with
   `elsewhere: true`;
7. the waiting file made mode 0644 → `refused: Some(..)` and `answer_waiting_change_in` fails without changing the
   proposal;
8. answering an id that isn't the waiting change fails and changes nothing.

UI, `src/screens/Assistants.test.ts` (Vitest, the file's existing style):
1. a waiting change shows the heading with the name, the summary, **See the change** with Before and After lines,
   and both buttons;
2. Approve calls `answerWaitingChange` exactly once with `{ slug, id, approve: true }`, then shows the approved line
   and no buttons;
3. Decline likewise with `approve: false` and the declined line;
4. a superseded result shows the superseded line;
5. answered elsewhere: the first read is waiting, then a `window` `focus` event's read returns
   `closed: { elsewhere: true }` → the "answered elsewhere" line, no buttons;
6. a refused file shows its sentence and no buttons;
7. an answer that fails shows its message and keeps the buttons;
8. no waiting change → none of the above appears (the page looks as it does today).

Mutation checks (report each): remove the `elsewhere` computation (always `false`) and confirm a Rust test fails;
remove the focus re-read and confirm UI test 5 fails. Back up with `cp`, restore with `cp`, confirm with `cmp`.

## Commands (load is high: one cargo command at a time, two test threads)

```
cargo test --locked -p voice-api --test waiting -- --test-threads=2
cargo test --locked -p voice-api --features claude-subscription --test waiting -- --test-threads=2
cargo test --locked -p voice-app -- --test-threads=2
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cd builder/ui && pnpm install --frozen-lockfile && pnpm test && pnpm run typecheck
```

If your sandbox refuses sockets, git or a test's temp files, say exactly which, and leave that step to Claude.

## Commits

Two commits, messages in files, `git commit -F`: first the failing tests
(`test: RU2.6c, the Assistants page's waiting change: tests first (lane: V1)`), then the code
(`app: RU2.6c, the Assistants page shows a waiting change with Approve and Decline, and says when it was answered
elsewhere (written by Codex; lane: V1)`), each with a two- or three-sentence body. No AI trailer. Don't push.

## Report

The red results, the green results of every command, the mutation results, what you found about the locks, and
anything you couldn't run.
