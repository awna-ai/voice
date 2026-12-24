# RU2.2: Radio's screen in Voice

Card: RU2.2 (label `phase: RU`). Spec: plan RU § RU2.2 and the approved Voice mocks (assistants, rooms).

## What it adds

- **The package.** `builder/ui` pins `radio-ui` to Radio commit `62aeef27eaaf43712f16d824995d0e3220e63cc4` (not a tag:
  the newest release's types fail a strict check), with the peers it asks for: `tabler-vue` v0.1.0, `awna-app-ui`
  v0.1.1, `@tabler/icons-vue` 3.48.0. The Radio program and `radio-client` stay on v0.4.0.
- **The bridge, `voice_api::radio::screen`.** `radio_call` forwards one request. The ops and fields it lets through are
  the table in Radio's README, "A screen for your app", held as one constant. Any other op or field, and any `post`
  whose author isn't the person, is answered `{"ok": false, "error": "not allowed"}` and never reaches the socket.
  - Radio not running: the command fails, and the screen says so.
  - No answer, or one that can't be read: `null`. The screen then says it can't read the answer and, after a post, to
    check the room before sending again. An `ok: false` there would read as "nothing was sent", which may be false.
- **The person's name.** `radio_person` answers the name every assistant on this computer learns from, when it is one
  name Radio keeps as it is (its own rule: at most 64 bytes, trimmed, no invisible character); otherwise "You". The
  bridge checks each post against it, and reads it only for a post.
- **The buttons.** `radio_start` installs Voice's copy, which starts Radio; `radio_restart` runs that copy's
  `radio restart`; `radio_show_log` shows Radio's log in its folder. The plan asks for the installed copy; Voice's own is used instead:
  `radio restart` acts on the launch agent, so any copy restarts the running Radio, Voice already checks that
  nobody else can change its copy, and the installed copy's place is not part of Radio's contract.
- **The screen, `Radio.vue`.** Reached from the assistants page as mocked: a Radio card beside Panels, and *Open rooms*
  on each assistant. It takes the page's full width, so the steps column is hidden while it shows.
- **The command line.** `voice radio restart`; `voice radio install` already starts it. The other three have no `voice`
  command: Radio's own `radio` command does those.

## Not in this slice

- The rest of the assistants mock (each assistant's status, rooms and next learning; *Pause*).
- An off switch: turning Radio off lives only on Flightdeck's Services page, and Voice can't assume Flightdeck is there.

## Test first

- Rust: each op with all its fields goes through exactly as sent; each other op Radio serves is refused with nothing
  sent; each op with one field more is refused; a post as anyone else is refused; not running, no answer, a refusal and
  an unsafe phrase; the person's name; restart's exit codes; the log.
- Screen: it mounts on a fake bridge and shows a room; words; the bridge's answers reach it; Start, Restart and the log.
- App: the command lists agree, and the page opens Radio from both places.
