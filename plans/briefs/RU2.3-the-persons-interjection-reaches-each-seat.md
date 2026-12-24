# RU2.3: the person's interjection reaches each seat

Card: RU2.3 `UD6UG4Hw` (plan RU, § RU2.3). Small. Branch `lane-v1/ru2.3`, off `origin/main` `c93bc360`. Built by
Claude directly: Codex's tool host still times out on every call.

## What changes

A person can post in a panel's room from Radio's screen while the panel runs. Today no assistant ever reads it. After
this, each seat's next brief shows it.

1. **Which posts.** Messages of kind `post` whose author kind is `human`: the person at this computer, a kind Radio
   gives nobody else. A turn, another member's plain post and a status change are never shown, as today.
2. **Since the seat's last turn** means since the brief that turn answered. A post that lands while the assistants are
   answering has a lower number than some of their turns, so comparing with the turn's own number would lose it. So
   each counted turn's line in `notes.jsonl` keeps `seen`: the newest message when its brief was made. A seat whose
   answer failed, was withheld or couldn't be read had no turn, so its next brief shows the posts again. With no such
   line, or none with `seen` (a panel from before this, or a run that ended before it saved), the seat's earlier one
   counts, or none does: a post may then be shown twice, never lost.
3. **How they are shown.** In room order, each in a fence of its own labelled *the person in the room*, never *steer
   from the convener*. The first line inside the fence is the name and the computer: both are anyone's words, so they
   stay out of the label. They go in through `make_brief`'s `steers`, which now says what each one is.
4. **The guard.** Each post, its name and computer included, is checked as a post read back from Radio is, with every
   seat's filters. A finding leaves that post out, and one line says how many and why. It doesn't stop the panel: the
   post stays in the room for good, so the panel could never go on.
5. **The cap** is 8 KiB of posts a brief, their fences not counted. The newest are kept, and one line says how many
   earlier ones are left out.
6. **No turn, no vote.** Radio counts only `deliberation_turn`, and the replay reads only the turns Radio counted.

## What does not change

The five panel commands, their DTOs, the screens, and what is read from a room that belongs to a network.

## Test seams

- `make_brief` (`tests/brief.rs`): the label, the fence and the order. It misses which posts are picked.
- `convene` and `resume` over the stand-in Radio (`tests/runner.rs`): which posts reach which brief. It misses the
  daemon.
- A live panel on the pinned daemon in a scratch home, for the real message shape.

## Follow-up

The person isn't told when a post of theirs is left out, or came after a finished panel's last briefs: only the brief
says so, or nothing does. Filed as VF82 (`fQtWVmGw`).
