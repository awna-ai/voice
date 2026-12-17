# PB8.9e2 brief: *Your other computers*, the screens for sending this computer's history

Lane V, runner V9, 2026-12-17. Card `LYUy6TQL` (split from PB8.9e). Codex implements; Claude reviews.

Read first: `AGENTS.md` (no real person in any file, fixture or string: invented names only, such as Wren, Ari,
Work laptop and Studio desktop), `.ai/PROJECT.md`, `.ai/DECISIONS.md`, then
`plans/briefs/PB8.9d2-add-another-computer-screens.md` (the card this slice extends) and the PB8.9e1 record in
`.ai/handoffs/persona-builder.md` (search `## PB8.9e1`). Skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/frontend/SKILL.md`, `~/.codex/skills/tabler-ui/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`
(every sentence the person sees), `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md` (other computers' names are untrusted text).

## Why

PB8.9e1 built the engine and three app commands, already bound in `builder/ui/src/backend.ts` and faked in
`builder/ui/src/test-support.ts`: `radioSendHistory` (answers `Sent { to, at, bytes }`), `radioTakeDeliveries`
(answers `Taken { taken, refused, computers }`) and `radioHistoryStatus` (answers
`HistoryStatus { pending, lastSent, computers }`, where `computers` is `SentFrom { name, at, records }[]`). `at` is
seconds since 1970 as a float. The engine already passes every other computer's name through `radio::shown`. No
screen uses these commands yet. This slice puts them on the *Your other computers* card
(`builder/ui/src/screens/OtherComputers.vue`), and changes the card's words that say linking doesn't teach the
assistant yet.

**This slice is UI only.** No Rust change, no new app command, no new backend method, no new dependency, no change to
`builder/ui/src/types/generated/`. Files you change: `builder/ui/src/screens/OtherComputers.vue` and
`builder/ui/src/screens/OtherComputers.test.ts`. Change `builder/ui/src/test-support.ts` only if a default fake
answer must change (it should not need to).

## What to build

All in `OtherComputers.vue`, keeping its style: `<script setup lang="ts">`, the one shared `action` ref that locks
every control while anything runs, `failureMessage(failure, fallback)` for every failure, Tabler classes only.

### 1. Load the history status with the role, without touching Radio

- Add `const history = ref<HistoryStatus>()` (type from `../types/generated/HistoryStatus`) and
  `const historyError = ref('')`.
- In `load()`, after `options.value` is set successfully, call
  `history.value = await backend.radioHistoryStatus({ slug: props.assistant.slug })` inside its own `try/catch`: a
  failure sets `historyError.value = failureMessage(failure, "Voice couldn't read the history status. Try again.")`
  and leaves the rest of the card working. `loading` stays true until both calls finish. A failed `saveOptions` does
  not call `radioHistoryStatus`. `load()` clears `historyError` at its start.
- `radioHistoryStatus` reads only Voice's own files; it is not a Radio call. Loading must still never call
  `radioLinkAddress`, `radioSetLinkAddress`, `radioInvite`, `radioJoin`, `radioName`, `radioSendHistory` or
  `radioTakeDeliveries`.

### 2. The card's words (both roles)

Replace the two intro paragraphs exactly:

- Builder (`builder` true): `Link another computer to this one. Each computer you link can send its history here, so
  {{ assistant.name }} learns from it too. Both computers need to be on your VPN, and the other one needs
  {{ assistant.name }} first: there, choose Make a new assistant, then Open one you saved on GitHub.`
- Member: `Link this computer to the one that builds {{ assistant.name }}, then send it this computer's history, so
  {{ assistant.name }} learns from it too. Both computers need to be on your VPN.`

No sentence on the card may still say the assistant doesn't learn from the other computer.

### 3. Member computer: *Send this computer's history*

Shown when `options` loaded and `builder` is false, after everything the card shows today (after the joined alert
and before the recovery-file alert), whether or not the address has been read. Markup:

```html
<div class="mt-4">
  <h3 class="mb-2">This computer's history</h3>
  <div v-if="historyError" class="alert alert-warning" role="alert">{{ historyError }}</div>
  <p>{{ sentLine }}</p>
  <button type="button" class="btn btn-primary" :disabled="busy" @click="sendHistory">{{ action === 'send' ? 'Sending…' : "Send this computer's history" }}</button>
</div>
```

`sentLine` is a computed string, first match wins:

1. `history.value?.pending` → `This computer's history hasn't reached the computer that builds {name} yet. Choose
   Send this computer's history to try again.`
2. `history.value?.lastSent` → `Last sent to {lastSent.to}: {when(lastSent.at)}.`, or, when `when` gives `null`,
   `Last sent to {lastSent.to}.`
3. otherwise → `This computer hasn't sent its history yet.`

`{name}` is `props.assistant.name`. `when(at: number): string | null` is a plain function in the `<script setup>`:
`Number.isFinite(at) && at > 0 ? new Date(at * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })
: null`. Use it for every time on the card.

`sendHistory()`:
- returns at once when `busy.value`; sets `action.value = 'send'` and calls `clearMessages()`;
- `const sent = await backend.radioSendHistory({ slug })`; on success sets
  `history.value = { pending: false, lastSent: sent, computers: history.value?.computers ?? [] }`, sets
  `historyError.value = ''` and sets `sentNotice.value = `Sent this computer's history to ${sent.to}.``;
- on failure sets `error.value = failureMessage(failure, "Voice couldn't send this computer's history. Try again.")`,
  then re-reads the status (`radioHistoryStatus`, its own failure ignored: keep the old `history.value`) so a
  pending send shows its sentence;
- `finally` clears `action`.

`sentNotice` is a `ref('')` cleared by `clearMessages()`, rendered once inside the section as
`<span v-if="sentNotice" class="visually-hidden" role="status">{{ sentNotice }}</span>` (a screen reader hears it;
the visible line is `sentLine`). Failures show in the card's existing `error` alert, which already sits above the
section.

Add `'send'` and `'take'` to the `action` union type.

### 4. Build computer: each computer's last delivery, and *Take what they sent*

Shown when `options` loaded and `builder` is true, in the same place:

```html
<div class="mt-4">
  <h3 class="mb-2">History from your other computers</h3>
  <div v-if="historyError" class="alert alert-warning" role="alert">{{ historyError }}</div>
  <p v-if="!history?.computers.length">None of your other computers has sent its history yet.</p>
  <ul v-else class="list-unstyled">
    <li v-for="computer in history.computers" :key="computer.name">{{ deliveryLine(computer) }}</li>
  </ul>
  <p v-if="takenLine">{{ takenLine }}</p>
  <button type="button" class="btn btn-outline-primary" :disabled="busy" @click="takeHistory">{{ action === 'take' ? 'Taking it…' : 'Take what they sent' }}</button>
</div>
```

- `deliveryLine(c: SentFrom)`: `{c.name}: last sent {when(c.at)}, {records}.` where `{records}` is `1 record` for 1
  and `{n} records` otherwise, written with `toLocaleString()` on the number; when `when` gives `null`, drop the time:
  `{c.name}: {records}.`
- `takeHistory()`: same guard and locking as `sendHistory` with `action.value = 'take'`;
  `const taken = await backend.radioTakeDeliveries({ slug })`; on success sets
  `history.value = { pending: history.value?.pending ?? false, lastSent: history.value?.lastSent ?? null, computers:
  taken.computers }`, clears `historyError`, and sets `takenLine.value` to the first match:
  1. `taken.taken === 0 && taken.refused === 0` → `Nothing new has arrived.`
  2. `taken.refused === 0` → `Took {taken} new {delivery|deliveries}.`
  3. `taken.taken === 0` → `Voice turned away {refused} {delivery|deliveries} it couldn't use.`
  4. otherwise → `Took {taken} new {delivery|deliveries}. Voice turned away {refused} it couldn't use.`

  (singular `delivery` for exactly 1, plural otherwise, each count separately.) On failure:
  `error.value = failureMessage(failure, "Voice couldn't take the history your other computers sent. Try again.")`.
- `takenLine` is a `ref('')` cleared by `clearMessages()`.

### 5. Untrusted text

`lastSent.to`, `computer.name` and every backend sentence go on screen only through `{{ }}` text interpolation:
never `v-html`, never in an attribute (`:key` is the one exception: Vue does not render it), never in `console`,
storage or a log.

## Tests first (`OtherComputers.test.ts`)

Write these red first, watch each fail on its assertion, then build. Reuse the file's `ready`, `linked`, `button`,
`deferred` helpers; invented names only (`Studio desktop`, `Work laptop`, `Wren`).

1. **Loading:** extend the first test: `radioHistoryStatus` is called exactly once with `{ slug: 'example' }` after
   `saveOptions` resolves, and `radioSendHistory` and `radioTakeDeliveries` are never called on load. While
   `radioHistoryStatus` is still pending the spinner stays. When `saveOptions` fails, `radioHistoryStatus` is not
   called.
2. **Status failure:** `radioHistoryStatus` rejects with `new Error('private detail')` → the history section shows
   `Voice couldn't read the history status. Try again.`, the page never contains `private detail`, and the card's
   link button still works. A plain `{ message: 'Plain sentence.' }` failure shows `Plain sentence.`.
3. **Words:** for both roles the intro holds the new sentence, and the card's text never contains `doesn't learn`.
4. **Member lines:** one test per `sentLine` case: pending (pending wins even when `lastSent` is set); last sent with
   `at: 1800000000` showing `Last sent to Studio desktop: ${new Date(1800000000 * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })}.`;
   `at` of `0`, `-1`, `NaN` and `Infinity` (it.each) showing `Last sent to Studio desktop.`; never sent.
5. **Send:** with a `deferred` `radioSendHistory`: called once with `{ slug: 'example' }`, the button reads
   `Sending…`, every `button` and `input` is disabled while it runs; on resolve the line reads the new time and
   `to`, and the `[role="status"]` element reads `Sent this computer's history to Studio desktop.`. On a rejected send
   (`{ message: 'Plain refusal.' }`), the alert reads `Plain refusal.`, `radioHistoryStatus` is called a second time,
   and when that second status says `pending: true` the pending sentence shows. An `Error` rejection shows the
   fallback sentence and never its own message.
6. **Builder list:** no computers → `None of your other computers has sent its history yet.`; two computers
   (`Work laptop`, 1 record, `at: 1800000000`; `Studio desktop`, 2500 records, `at: 0`) → exactly
   `Work laptop: last sent <that time>, 1 record.` and `Studio desktop: ${(2500).toLocaleString()} records.`.
7. **Take:** deferred `radioTakeDeliveries`: called once with `{ slug: 'example' }`, `Taking it…`, all controls
   disabled; each of the four `takenLine` cases (it.each, singular and plural); the list re-renders from
   `taken.computers`; an `Error` failure shows the take fallback sentence only.
8. **Roles:** the member section never shows on the builder and the builder section never shows on a member
   (`Send this computer's history` / `Take what they sent` absent).
9. **Untrusted names:** a name such as `<img src=x onerror=alert(1)>` in `lastSent.to` and in a computer's `name`
   renders as literal text (no `img` element in the DOM), and no element's attributes contain it.

Then a mutation check by hand for each rule above: break it (for example drop `pending` from `sentLine`, swap
`> 0` for `>= 0` in `when`, drop the `refused === 0` case, call `radioTakeDeliveries` in `load`), run the suite,
see it go red, restore the file and `cmp` it against your copy. List each mutation and the test that caught it in
your report.

## Verify, then report

From the repo root:

```
pnpm -C builder/ui typecheck
pnpm -C builder/ui test
pnpm -C builder/ui build
```

All three green. Do not run `scripts/ci-local.sh`; Claude runs the gate. Commit on the current branch
(`lane-v9/pb8.9e2`) as one commit with the message file `/tmp/pb8.9e2-commit.txt` you write:

```
ui: the Your other computers card sends this computer's history and shows each computer's last delivery (PB8.9e2, lane: V9)
```

followed by a blank line and three or four plain lines on what changed. No `Co-Authored-By` or AI attribution line.
Report: the files changed, the test count before and after, the three commands' results, and the mutation list.
