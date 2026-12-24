# RU2.4: Voice answers its seats in deliberations other apps convene

Card: RU2.4 `qDufc4n8` (plan RU, § RU2.4). Medium. Branch `lane-v1/ru2.4`, off VF82's `be95def6`. Built by Claude directly:
Codex's tool host still times out on every call.

## What changes

Any app on this computer can convene a deliberation in Radio and seat one of the person's assistants. Today that seat
never answers unless Voice convened the panel itself. After this, Voice takes the turn while it runs, with or without its
window.

1. **The assistants are members from the start.** Voice registers them with Radio when it starts and when the list
   changes, not only when it convenes a panel, so another app can seat one.
2. **The watcher** (`voice_api::panels::watch`) looks every 5 s: this computer's rooms, then each open deliberation that
   seats an assistant of ours. A room that can never have a turn for us is read once. Voice's own rooms are never answered:
   a panel the person stopped stays stopped.
3. **One turn** (`voice_panel_runner::guest`): read the deliberation, replay the counted rounds as Voice's own panels do,
   make the same brief, ask the assistant through its own provider, ledger and limit, check the answer, and post it.
4. **A turn that fails** (no permission, no build, a model error, a withheld or unreadable answer) is not asked again in
   that round, and Voice never steps: the convener does (V-Q27). An assistant busy elsewhere in Voice is asked at the next look, and a panel Radio
   couldn't read is tried three times: neither cost anything.
5. **What another app wrote is untrusted.** A private detail in the question or a name: no turn. In another seat's post: that
   post is left out with a fixed line. In the assistant's own post: no more turns there. A seat's name is data too: it stays
   out of the system prompt and off the fences' labels.
6. **The person's posts** reach the seat as RU2.3 has it, since its last turn's brief.
7. **Forget** says that what the assistant wrote in panels stays in Radio, for these panels too.

## Decided at pickup

- The plan left open whether Radio needs a "turns waiting for my members" op. No: a look costs 1 to 2 ms (`DECISIONS.md`).
- At most six assistants answer at once, and one assistant in one room at a time, the panel with the fewest rounds first.

## What does not change

The panel commands, their DTOs, the screens, `voice panel`, and what Voice's own panels do.

## Test seams

- `Watch::look` over the stand-in Radio with a second app speaking to the same socket (`builder/api/tests/seat_watch.rs`).
  It misses the daemon.
- A live run on the pinned v0.4.0 daemon in a scratch home.
- `builder/app/tests/lockdown.rs` for the start's hook. It misses the installed app: RU5.1's walk.

## Limits

- The brief holds the room's title only, at most 120 characters: Radio has no field for a background.
- Seats on other Macs are VO16.8.
