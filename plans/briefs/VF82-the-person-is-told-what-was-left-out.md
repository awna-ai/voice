# VF82: the person is told when a post of theirs is left out of a panel

Card: VF82 `fQtWVmGw`. Small. Branch `lane-v2/vf82`, off `origin/main` `4cc0f3f3`. Follows RU2.3.

## What changes

Since RU2.3, a post of the person that holds a private detail, or an older one past a brief's 8 KiB, is left out of
the assistants' briefs. Only the assistants are told.

1. **One sentence when a round starts.** After *Round n is starting.*, a new progress line says how many posts were left
   out and what kind of detail they have, never the detail: *2 of your posts in the room were left out of what the
   assistants read: they have an email address or something personal.* It goes through `Progress` and
   `text::progress`, so the panel screen and `voice panel convene` and `resume` show it alike.
2. **Once for each post.** Each post left out gets one line in `notes.jsonl` (`leftout`: its room, its number there, the
   kinds). A post with a line is never told again, in a later round or when the panel is carried on. A post counts as
   left out as soon as one assistant's brief leaves it out.
3. **When the panel is opened later.** `PanelDetail.leftOut` is the same sentence over the whole panel, or null. The
   screen shows it unless the run above has just said exactly that; `voice panel status` prints it.
4. **A post after a finished panel's last briefs is shown in the next round** when a new direction opens the panel again.
   A seat's brief holds every post after what its last counted turn could read, across the panel's rooms: a post's
   place is its room and its number there, compared in that order. An answer Radio no longer took, because the
   panel had ended, is not a counted turn.
5. The kinds are said in the words `findingWords` in the screens' `words.ts` uses, held together by a test.

## What does not change

What the assistants are told, the guard, the 8 KiB, the five panel commands and their requests.

## Test seams

- `convene` and `resume` over the stand-in Radio (`panel-runner/tests/runner.rs`): when the line comes, how often, and
  which posts reach a reopened panel's brief. It misses the daemon.
- `text::progress` for the sentence's forms.
- `panel_in` (`api/tests/panels.rs`), `voice panel status` (`cli/tests/panel.rs`) and `PanelRun.test.ts` for a panel
  opened later.

## Limit

A post made in a finished panel's old room after the panel was opened again, and after the new room's first counted
turn, reaches nobody and is not said.
