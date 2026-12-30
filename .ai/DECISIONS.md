# Decisions: voice

## 2026-11-17: sending history to the build computer (PB8.9e1)

1. The build computer is the fleet's one accepted founder (no `invited_by`); send by its id.
   No founder or multiple founders refuses the send.
2. Only this computer's already filtered `decisions-claude-code.jsonl` travels.
3. One private `pending-send.jsonl` replaces any older pending copy before sending. Keep it on
   failure; remove it only after Radio answers with the sent size.
4. Names are `history-<Unix nanoseconds>-<process id>.jsonl`, decimal, with no random source.
   Taking accepts only `^history-[0-9]{1,20}-[0-9]{1,10}\.jsonl$`; a name collision means busy.
5. Use the authenticated delivery key's first 16 hex characters in `decisions-from-<peer>.jsonl`.
   Keep the computer's supplied name for status only, never a path.
6. Preserve every existing record; add new string ids once, re-run the member's filters through
   `privacy::privacy` (as `corpus::merge` does), and sort by timestamp and id. A shorter read
   never shrinks the computer's history.
7. Page Radio deliveries after the saved cursor, 500 at a time until empty. Open only real files
   without following links, at most 64 MiB. Merge, delete, then save the cursor and computer's
   count. Refused files are deleted and passed; missing files are skipped. Repeating is harmless.
8. Status lives privately in `last-sent.json` (`at`, `to`, `bytes`) and `deliveries-taken.json` (`after`,
   `computers` keyed by authenticated key, with `name`, `at`, `records`). These are 0600.
   Export byte and record counts as TypeScript numbers, matching the JSON bridge.
9. Forget already removes the entire state folder recursively, including pending copies, both
   status files, received histories and the delivery folder; no new deletion list is needed.
10. Raw history stays in the assistant's state folder and travels only from a member computer to
    the build computer over Radio's link (plan D-1), landing in that computer's state folder.
    Nothing else of it leaves the computer.

Send and take use the existing assistant state lock to prevent overlapping writes. A local status
read makes no Radio call. The CLI shows pending sends, the last destination and time, and received
computer counts; the exact status sentences were not prescribed by the brief.

## 2026-11-17: adding another computer (PB8.9d1)

- Setting this computer's VPN address replaces the existing address of the same family;
  setting the same address again leaves it in place.
- One assistant per computer takes deliveries: Radio keeps one delivery folder per app,
  so Voice refuses an invite while another listed assistant has a `deliveries` entry.
- Voice initializes the fleet as `voice`; an already linked computer keeps its fleet and
  produces no new recovery file.
- The delivery folder is set before the fleet is made, so a refusal after the fleet is
  made can still name the recovery key's file.
- A computer's name travels in Voice's section of Radio's signed computer record, as the
  single JSON key `computer_name`. Voice writes that section only once this computer is in a fleet
  (after a join, or with `voice radio name`);
  if naming fails, *Save the name* in the app or `voice radio name` lets the person try again (VF26).
  A join on a computer that is linked already says so and never renames it.

## 2026-11-12: look for an older assistant before making one (PB8.7a)

Making an assistant now looks for an older one with the same slug and refuses to reuse it:

- A private state folder counts when it holds files recursively, without following links;
  a link (including a dangling one) or something other than a folder counts too, but an empty
  folder does not. Top-level `decisions.jsonl` and `live.jsonl` are reported by name only.
- An existing skill counts unless Voice's readable install record claims that exact skill
  folder for the same slug; a record that cannot be read does not claim it.
- Lines in `CLAUDE.md` naming `/<slug>` as a word count outside all Voice blocks, without
  regard to ASCII letter case; the read is capped at 4 MiB and retains line numbers.
- An unclaimed, real skill folder's regular `SKILL.md` (at most 1 MiB) can identify the old
  folder through its first `--member` path: absolute or home-relative, ending in `/member.json`,
  with no links followed and a readable member whose slug matches.

The check writes nothing. PB8.7b brings an older assistant in after a backup; this slice only
finds and reports it. This replaces VO2's "Nothing is migrated" only for this case.

## 2026-11-09: Claude Code keeps its own login file in Voice's profile (VF3)

The owner chose option 1 of V-Q15, reconfirming the login file chosen by V-Q10 on 2026-10-31.
The sandbox may start `/usr/bin/security`, but the Keychain stays closed: no Keychain services
are allowed and `Library/Keychains` is denied. When the Keychain refuses the write, Claude Code
keeps its own `.credentials.json` (0600) in Voice's profile. Voice never reads, copies or passes
that login, excludes the profile folder from Time Machine, and signs out through Claude Code's
own `auth logout`.

The RAM-volume option was rejected for its memory cost; the Voice-held-login option was rejected
because Voice would hold the login. Console sign-in on macOS waits for VF5: it creates an API key
but cannot save it with the Keychain closed, so Voice refuses it before starting Claude Code.

## 2026-10-23: a public kit with no members

- **The repo ships no member.** Only `crew/_template/` and the build. Builders keep their member in a
  private copy of their own; a fork of a public repo is public, so the README says not to fork.
- **Miners are generic.** A script that mines a person's messages takes the people, their labels,
  the workspace and any filters from a config file outside the repo, and its tests use fictional
  fixtures.
- **No fixed paths.** Scripts locate the repo from their own path; docs never name a clone folder.
- **The folder keeps its name.** `crew/` and `crew_decisions.py` stay as they are; the docs say
  "AI assistant" and "member".

## 2026-10-23: a route for a principal with no Claude history

- **Two sources replace the history:** the principal's own documents, distilled into a lens
  (`documents` plus `lens-brief.md`), and question rounds answered on a form an adult relays
  (`round`). The kit names no principal; the case behind it is anyone without a Claude account of
  their own, such as someone under 18.
- **A round trains unless imported with `--heldout`;** a held-out round keeps that split through
  `merge --rounds` and never moves the history's cutoff, so the existing backtest scores the
  model blind on it. A whole round is held out or none of it.
- **`install.sh --no-history` never mines the Mac it runs on.** That Mac's history is the adult's.
- **PDF text comes from poppler's `pdftotext` when it is installed,** not from a Python
  dependency: the kit stays standard-library only, and a missing tool is a skip that says how to
  fix it.

## 2026-10-25: extra sources, each behind a consent date

- **Sources live in the gitignored `private.json`** as a `sources` list (kind, path, the kind's
  options); `member.json` may not hold one. A source is read only once its `consent` date is set,
  which the build writes after the principal's yes.
- **Mail comes from a local mbox** (Google Takeout), sent mail only, never a live mail connector:
  the kit reads only local files, and the agent never sees received mail. The filters run per
  paragraph, so one address in a mail drops that paragraph, not the mail.
- **Project folders feed the lens only,** read in place; files Claude wrote or edited start as not
  mine. Documents are not decisions, so they stay out of the decision corpus.
- **The live log trains, never tests** (`decisions-live.jsonl` is Train in install.sh and in the
  Rust `discover`), and skips a question already mined from the history.
- The Rust port of `sources` waits for the app's sources screen.

## 2026-10-26: shipped decision commands (PB8.1)

An app-made assistant's SKILL.md runs the `voice` shipped inside the app
(`Contents/MacOS/voice`), named as one quoted path when the assistant is made; the guided
build keeps `scripts/crew_decisions.py`. The template names both through `{{SIMILAR}}` and
`{{RECORD}}`. An assistant made before this keeps its old SKILL.md; make it again to get the new one.

## 2026-10-26: texts go to the decision commands on stdin (PB8.3)

The SKILL.md's look-up and record commands take their texts as one JSON object on stdin
(`--stdin`, a quoted heredoc), never as shell words, in the app's `voice` and the
guided build's Python alike; the flags stay for people typing the commands. JSON over one field
per line because a text can hold line breaks and a line that matches the heredoc's end. An
assistant made before this keeps its old SKILL.md; make it again to get the new one.

## 2026-10-31: files the app never opens (VO8.3)

The app checks every file of the person's it is about to read against a list of password and key
files (`voice_core::deny`), as given and with links resolved, without regard to letter case,
and never opens one that matches. The list is built in (the VO plan's list) plus the person's own
`filters.denied_paths` in member.json or private.json: names, or `~/`/`/` paths, in plain
letters only, because the app has no Unicode normalisation and macOS writes accented names
decomposed. It lives in core because every reader depends on core. Only the app applies it: the
Python kit's own readers don't, and its `private.json` reader refuses a `denied_paths` list, so a
member that sets one is read by the app only. A hard link to a key file under an ordinary name
gets past a path list; the text filters still apply to what is read.

## 2026-10-31: one provider interface for every model call (VO8.1)

Every place the app asks a model takes a `Provider` (`voice_agent::provider`), not
Claude Code itself: an id, a name, where its data goes (`Reach`: your own machines, Anthropic, a
third party) and one tool-less call. A `Brief` has no tools field, so no provider can be handed
one. The person's own Claude Code is the first provider, unchanged. Finding, checking and signing
in to Claude Code stay Claude Code's own, because a later provider will have none of them.

## 2026-10-31: where each source's data may go (VO8.2)

Every brief names the sources of what it carries, and every model call goes through the privacy
guard (`voice_agent::guard`): it hands the brief only to a provider whose reach every
source's ceiling allows, seals it for that provider, and refuses in plain words when none is
allowed, before anything is spent. A provider takes only a sealed brief and checks the seal again
first. The ceilings (`local-only`, `anthropic`, `any-consented`) default to the VO plan's gate
answer Q6: the person's Claude history, the assistant's own folder and the copy of their skills
may go to Anthropic; mail, calendar, contacts, family and legal skills stay on their own
machines. Two choices made at pickup:

- **What the person types into Voice is a source of its own** (`typed`: interview
  answers, notes on answers, a panel's question and steers), defaulting to `anthropic` because
  it is typed into steps that run on Claude Code. The person can keep it home like any other.
- **Ceilings live in member.json** (`"ceilings": {"<source>": "<ceiling>"}`), changed with
  `voice ceilings show|set`; private.json may not hold them, so one file is the only
  setting. The app gets its screen in a later slice.

`any-consented` reaches no third party yet: there is no third-party provider and no record of
the person agreeing to one. The build names mail when mail mined by the guided build can be in
its corpus (a `decisions-src-*` file in the state folder, or an `mbox` source in the config),
because merged records do not say where they came from. Claude Code's child no longer inherits
the variables that switch it to another provider or endpoint. The interview's draft is labelled
with the assistant's own folder only: it sends the kinds of decision and how many of each the
last build found, numbers but no record.

## 2026-10-31: a model server on the person's own machines (VO9)

The second provider is any model server on this computer or the person's own network that speaks
the OpenAI-style `POST /v1/chat/completions` with a JSON-schema reply (Ollama, llama.cpp's
`llama-server`, LM Studio, vLLM all do), set up per assistant with
`voice self-hosted set --url … --model …` and kept in the assistant's state folder
(`self-hosted.json`, 0600), never in member.json, because the address belongs to this Mac.
Choices made at pickup:

- **Claude Code first, the server second.** A step goes where it goes today unless its data is
  kept home; a person who wants everything local sets every ceiling to `local-only`.
- **This computer only, unless the person says their network.** The check is on the address
  connected to, not the name typed, for every address a name resolves to at each connection:
  loopback by default; with `--network`, also `10/8`, `172.16/12`, `192.168/16`, IPv6 unique-local
  (`fc00::/7`) and link-local.
  A private address isn't proof of the person's own network (on other Wi-Fi a stranger's device
  can answer at the same address or name), so `--network` is the person's choice and the words
  say so. `100.64/10` is left out (carrier-grade NAT is shared with strangers), so a Tailscale
  address doesn't count yet. No proxy, no redirects.
- **No token yet.** The common servers need none on a home network; a token kept in the
  Keychain is a later card.
- **A call costs $0 but still waits for the daily limit,** so one limit governs every step and
  every refusal reads the same.
- **The build cache keeps Claude Code's keys** (a rebuild reuses what the person already paid
  for) and keys another provider's replies apart; the backtest entry names who answered.
- **Panel turns take the narrowest ceilings across every seat,** because a seat's post carries
  its folder's data into the other seats' briefs.

The app's screen for it is a later card, as for ceilings.

## 2026-10-31: the operating-system sandbox is Seatbelt, one profile per child (VO11)

The VO11 spike (`docs/spikes/VO11-os-sandbox.md`) decides how the broker is packaged on macOS:

- **Seatbelt, not App Sandbox.** Each sandboxed process is started through `/usr/bin/sandbox-exec`
  with a profile kept in the repo and its folders passed as parameters. App Sandbox has a single
  on-or-off network switch, gives a child the whole app's grants, can't run a Claude Code
  installed outside the app, and needs a signed app (PB-D3).
- **Siblings, never nested.** macOS refuses a sandbox inside a sandbox, so an unsandboxed
  launcher (the app) starts each sandboxed piece itself: the `claude` child first (VO11.1), the
  broker's reading in a helper of its own later (VO11.2).
- **One port out.** A sandboxed child may connect only to a proxy on this computer, which allows
  `CONNECT` to port 443 of a listed name only. Claude Code follows `HTTPS_PROXY` and has no SOCKS
  support.
- **The profile's own tests are part of the checks.** `builder/agent/tests/sandbox_profile.rs`
  runs on every Mac in `scripts/ci-local.sh` (`VOICE_REQUIRE_SANDBOX=1`), since Apple
  doesn't document the profile language and an update could change it.
- **Not wired in yet.** Nothing runs under the profile until VO11.1, which waits on the owner's
  answer about where Claude Code's login lives inside it (the profile reaches no Keychain).

## 2026-10-31: the anonymizer copies a skill whole or not at all (VO3)

`voice anonymize` copies the skills a person agreed to, with private details taken out
(`voice_ingest::anonymize`, `::skills`; brief `plans/briefs/VO3-anonymizer.md`):

- **A yes per skill, kept in private state** (`~/.claude/state/<slug>/anonymizer/skills.json`),
  with the folder it was given for: a skill that moves waits for a new yes. claude.ai's synced
  skills are never offered; naming one is the yes. The person's `never_copy` list beats a yes.
- **The rules are data.** Built-in detectors (emails, phone and long numbers, secrets, other
  people's home folders, private hosts and addresses, ticket ids) are always on; the person's
  terms, patterns, allow list, never-copy list, dropped files and project folders live in the
  `anonymizer` object of their gitignored `private.json`, never in `member.json`.
- **Transform, then re-scan, then refuse.** Invisible characters and `<!-- private -->` sections
  go, home folders become `~`, a listed term becomes a placeholder (`<company-1>`) that keeps its
  number for good (`anonymizer/placeholders.json`, private). Then everything is checked again,
  terms included (wrapped over a line, or inside a longer word); any hit refuses the whole skill.
  `LOCAL.md`, `LEARNINGS.md`, hidden, password and key files, links and files over 1 MiB are left
  out unread.
- **The report names file, line and kind**, the line being the source file's, never the text.
- **`skills list` shows ids and folders as they are**, numbered (`1. <id>…`): the person needs
  them to agree. `anonymize`'s report never shows a found term; a skill whose name holds one is
  named by its number in that list, and a file path's private parts print as `*`.
- **A term is found inside longer words and through punctuation** (`mypebble-freight.com`), when it
  has 4 or more letters or digits, and `ss` and `ß` match each other. An allow entry exempts a hit
  only when one entry covers all of it; a file or folder that can't be read is left out as
  `unreadable`, and the run goes on.
- **A term needs a letter or a digit** (`\p{L}` or `\p{N}`, the classes the separator leaves out).
  Words with neither inside a term (a sign-off dash)
  are left out of its search, and a term with no letter or digit at all is refused when the rules
  load. Separators between a term's words have no length cap.
- **No hashes yet.** Refreshing on change, and the review screen for new skills, are VO4 (the
  mirror and its hashes: VO4.1, below).

## 2026-10-31: the app is Voice, and nothing is migrated (VO2)

The app in `builder/` was Persona Builder; it is Voice now, everywhere (brief
`plans/briefs/VO2-rename-to-voice.md` holds the whole name map).

- **The names:** the command is `voice`; the crates are `voice-core` (library `voice_core`) and
  `voice-<x>`; the app is `Voice.app` (`voice-app` inside, with the `voice` command beside it);
  the screens are `@voice/screens` with `VoiceApp` at the root; variables are `VOICE_*`; the
  bundle id is `dev.voice.desktop`, still a placeholder until signing.
- **Nothing is migrated.** The app is not released and no assistant exists outside invented test
  ones, so every name on disk moved and nothing reads the old ones: Claude Code's own sign-in
  (`Application Support/Voice/claude-code`), the GitHub sign-in in the password store
  (`voice.github`), the CLAUDE.md markers (`<!-- voice:`), the report schema (`voice/report/1`).
  An older build's files under the old names are left where they are.
- **Turning on uses the shared `~/.claude/voice/`**, which Panels use too: the rules go in
  `assistants/<slug>/RULES.md` and the record is `installed.json`. Turning on creates the shared
  folder (0700) when it is missing and never counts it as its own, so turning off never removes
  it or the panels in it, and an assistant named "Panels" can't land in the panels' folder.
- **The consent wording names Voice, so it is version 2**: a yes given to version 1 is asked again.
- **`.ai/handoffs/persona-builder.md` keeps its name and its old wording:** it is the dated record
  of what was built, under the names of the day.

## 2026-11-01: the skill mirror is fresh, absent, or marked out of date (VO4.1)

- **The mirror lives in private state**, `~/.claude/state/<slug>/mirror/` (0700 folders, 0600
  files), so `voice forget` deletes it with the rest.
- **Hashes of the copies only.** `.manifest.json` lists the SHA-256 of each file as written in the
  copy. A hash of a private source file would let a reader test a guess about what it says.
- **Every refresh starts from nothing**, so no copy made under older rules survives a refresh that
  succeeds. Withdrawing a skill removes the mirror at once.
- **A failed refresh never leaves the mirror looking fresh.** Once the overlap check has passed,
  a failure removes Voice's own copy (only a folder bearing its exact stamp, never a link). Before
  that check (the rules or the saved placeholders can't be read) or when the check refuses, Voice
  removes nothing and only drops the manifest. Each message says which happened, and none tells
  the person to delete a folder that may hold their own files.
- **Voice never empties a folder that overlaps the person's own**: a skill root, anything listed
  in one (even an entry discovery skips), a skill's folder, or a project listed in `private.json`.
- **Readers trust the mirror only with Voice's stamp and a regular, valid manifest**, and refresh
  first anyway (VO4.2).
- **A panel refreshes each seat's mirror before its first round** (VO4.2), in convene and in a
  resume that will run a round, under the state locks the panel already holds. A seat is refreshed
  when it has agreed to a skill, its agreements can't be read, or a mirror is there (or can't be
  checked), so after the start every seat's mirror is fresh, absent, or marked out of date; an
  assistant that never agreed to a skill gets no mirror. A failed refresh never stops the panel:
  one fixed line names the assistant, never a skill, a path or the error.
- **The mirror's path is shown starred** (`~/.claude/state/*/mirror`) whenever the slug holds a
  term, or the rules didn't load and the terms are unknown.

## 2026-11-01: a read-wide turn's fence, and how it is proven (VO1)

- **The fence is Claude Code's own permission rules**, given per turn: `--tools Read,Grep,Glob`,
  no MCP server, `--permission-mode manual` with `--permission-prompts none`, `--add-dir` per
  root, and the built-in deny list as `Read(//**/<name>)` and `Read(//**/<name>/**)` rules in a
  `--settings` file. `docs/spikes/VO1-read-fence.md` has the full argv; `scripts/read_fence_probe.py`
  holds it in one place and a test keeps its rules equal to `voice_core::deny`.
- **Anchored at `//`**, because Claude Code reads `**/.env` as "under the current directory", which
  a folder added with `--add-dir` is not.
- **A turn whose settings weren't applied is refused.** `-p` ignores a broken settings file
  silently, so the caller passes `--debug-file` and requires Claude Code's line saying it added
  exactly the rules sent. The line isn't documented, so this fails closed.
- **Proven on a person's own Mac, attended.** An unattended run's nested `claude` can't sign in, so the
  live runs are the person's: `python3 scripts/read_fence_probe.py run`, which passes only when
  every deny-list canary's read is denied by Claude Code (`permission_denials`) and no canary's
  contents appear in the turn's output. Until both Macs have passed, nothing relies on the fence.

## 2026-11-02: every `claude` runs in the sandbox (VO11.1c)

Supersedes the VO11 entry's *Not wired in yet*. The owner chose a login file in Voice's own
Claude Code folder (V-Q10, option 1), so VO11.1 went ahead in three parts: the proxy (VO11.1a), the
launch as a library (VO11.1b) and the wiring (VO11.1c).

- **One launch per `claude`, each with a proxy of its own.** The check's two runs, each call and
  the sign-in each start `sandbox::Launch` with an `egress::Egress` that lives exactly as long as
  the child. The environment is built from nothing, so no credential, provider switch or endpoint
  of the person's reaches Claude Code. `ANTHROPIC_API_KEY` can't either, so the note saying it might
  bill that key is gone.
- **Each launch gets a fresh run folder, never the session's work folder.** Measured on Mimi:
  a sandboxed `claude -p` leaves a `claude-<uid>/` folder in `CLAUDE_CODE_TMPDIR`, so a reused work
  folder would refuse the next call. A fresh 0700 folder in `runs/` beside the profile is just as
  empty and Voice-owned, and is removed when the launch ends. The work folder is gone.
- **The app opens the sign-in page itself.** Claude Code hands its link to a helper in the run
  folder. Voice checks it (`sandbox::valid_link`), opens it once with `/usr/bin/open`, and never
  shows, logs or returns it. A link that fails the check, or a page that won't open, stops the
  sign-in. `voice claude sign-in` works the same way, and Ctrl-C stops the sandboxed child too.
- **Tests run stub `claude`s directly, never production.** A `#!` script can't run in the sandbox.
  So the `voice-agent` feature `test-stubs`, enabled only from `[dev-dependencies]`, runs a script
  directly with the same arguments and environment. Native programs go through `sandbox-exec` in
  every build. Test builds of the CLI (`cargo test`, or any `--all-targets` build) carry the feature;
  its shipping build and the app's don't. `scripts/ci-local.sh` checks, for every target, that the
  CLI and app builds lack it, and builds them clean without it.
- **Still owed: the walk.** Nobody has yet signed in and asked inside the sandbox on a person's own
  Mac (lane V's walk list). Until that passes, the result rests on the stub tests and the signed-out
  runs measured here.

## 2026-11-02: the app reads through the reader (VO11.2c)

- **The app reads history only through the sandboxed reader**, with exactly the step's source and its permission checked both before launch and inside the reader.
- **Protocol violations are one fixed error.** Output is bounded and progress relayed line by line; a final line must agree with the exit status.
- **Reader deadlines bound silence.** A reader silent for 10 minutes, or keeping output open 5 seconds after its answer, is stopped.
- **Only Voice's fixed sentences reach the screen.** Any other reader refusal becomes the step's own sentence.
- **The export kind is stored and enforced on the opened handle.** A choice without its kind must be made again.
- **Missing projects need no reader.** With no `~/.claude/projects`, the app returns the empty answers itself (after the lock for the read) and reads nothing.
- **macOS only.** Other platforms keep reading in-process; skills wait for VO11.2d.

## 2026-11-02: the reader starts with only stdin, stdout and stderr (VO11.2c.2)

- **The reader starts through `posix_spawn` with close-by-default**, with only fds 0 to 2, instead of `Command`: Rust's macOS spawn can hand it another child's descriptors.
- **History and an export folder are read through the listed folder's descriptor** (`openat` with `O_NOFOLLOW`), not by path: a folder swapped for a link between listing and opening can't redirect the read (VO11.2c.1).
- **The reverse case is a retry.** Another child started while the reader's pipes are being made (marked close-on-exec a step later; macOS has no `pipe2`) can still inherit either end of its stdin or stdout; the deadlines (5 seconds after an answer, 10 silent minutes) bound the wait and the person tries again.

## Recordings

- Recordings of a real person's voice never enter git. `.gitignore` blocks audio; never weaken it.

## 2026-11-02: skills through the reader (VO11.2d)

- **Link targets are sources one by one and must hold a skill.** Their parent folders would let the reader see unlinked neighbours.
- **A refused source drops its skills.** It does not fail the skills screen. No source may be inside any assistant's state or crew folder.
- **A panel asks with `refresh-held`.** It already holds each seat's state lock, so the lock does not pass across processes.

## 2026-11-02: permission for each capability, and a log the person can read (VO14.1)

A grant says whether Voice may read a source for one assistant; its ceiling still says where that
source's data may go. Every grant is dated on the person's local day, scoped to a window, and
revocable. It lives in `grants.json` in the assistant's private state folder, never member.json:
permission belongs to this person and this computer, so copying an assistant doesn't copy consent.

- **Reads only.** The first capability is `calendar.read`. A write or send will need the person's
  confirmation for each action (A4), never a standing grant.
- **Every grant, revoke, read and refusal leaves an audit line.** `audit.jsonl` holds only the UTC
  time, event and capability, plus the window for a grant, the step and item count for a read, or
  the step and fixed reason for a refusal. Never a path, title, name, error text or source content.
  The person reads it with `voice audit show`; `voice grants show|give|revoke` manages permission.
- **Damaged permissions refuse reads.** A grant or revoke that can't be logged restores the exact
  previous permissions file (or removes the new file when there wasn't one). Permission nobody
  can see in the log must not stand.
- **Calendar first, from an exported file (VO14.2),** following mail's local-export precedent,
  rather than a live connector. Nothing reads a calendar in this slice. The app's screens come
  in VO14.3.

## 2026-11-02: the calendar, from a file the person exported (VO14.2)

- **The person chooses an export:** one `.ics` file or a folder of them, kept as
  `calendar-export.json` in the assistant's private state. Like mail, it needs no live connector
  or macOS calendar prompt. `voice calendar choose|show` makes the choice and shows the read;
  the app's screens wait for VO14.3. Choosing needs no agreement to read conversation history:
  `calendar.read` is this source's permission.
- **Only the sandboxed reader reads the export**, through `read-calendar`, with that export as
  its only source. Off macOS, choosing still works but reading refuses. The broker checks the
  grant before launch; the reader loads it again and takes the window from that grant, never
  from the request. It refuses a requested day more than one day from its own UTC date. The
  broker checks the returned window, event count, dates, overlap and cleaned text before use.
- **No read without a trace.** After checking the answer, the broker logs its step and item
  count. If the append fails, the answer is dropped. The log holds no calendar text or path.
  With no grant and no state folder, the refusal is the fixed no-permission sentence; nothing
  is created and there is nowhere to log it. A reader refusal after opening the export, such
  as a too-big or bad file, leaves no audit line by design: no calendar answer came out.
- **Five fields leave the parser:** title, place, start, end and status, with an all-day flag.
  `DESCRIPTION` is never parsed into a field: meeting links and codes often live there.
  Attendees, organizer, URL, contact, comments, attachments, `X-` properties and all other
  properties outside the calendar rules never leave the parser. The member's personal and
  secret filters check both title and place before any display cutoff; left-out occurrences
  are counted. Titles and places are cleaned to one line and cut to 200 characters plus `…`.
- **Times use the system zone database, never a guess.** UTC and named times are converted to
  the person's local time; floating times already mean that local time, and dates stay dates.
  Named zones come from `/usr/share/zoneinfo` (TZif v2 or later, its 64-bit block), never a file's
  `VTIMEZONE`. The broker finds the person's zone from nonempty `TZ`, else `/etc/localtime`,
  outside the sandbox: the reader can't follow that link into `/var/db`. A leading `:` is
  dropped; a zone path uses the part after its last `zoneinfo/`. No loadable zone means refusal,
  with no UTC fallback. Unknown zone names make entries not understood. A spring-forward gap
  moves forward by the gap; a repeated hour uses its first instant. An empty TZif footer, or
  one with daylight-saving rules, gives no offset beyond the last transition; an empty footer
  without transitions gives none anywhere. A fixed-offset footer still works in the future.
- **Recurrence is deliberately bounded.** Daily rules have no `BY` part; weekly rules allow
  plain `BYDAY`; monthly rules allow `BYMONTHDAY` ±1–±31 or ordinal `BYDAY` ±1–±5; yearly rules use
  the start's month and day, with optional `BYMONTH` and `BYMONTHDAY` equal to that month and day.
  Every frequency allows `WKST`, which affects only weekly rules here. `INTERVAL` is 1–1,000; `COUNT`
  is 1–100,000, or `UNTIL` is inclusive. The start counts first, before `EXDATE` removes any;
  missing month days and leap days skip. Expansion uses the start's own clock, then converts.
  Timed `EXDATE` and `RECURRENCE-ID` values match by UTC instant, even across different zones;
  all-day values match by date, and the value types must match the start.
  `RECURRENCE-ID` replaces one occurrence, including a cancelled one; without its series in the
  export it is a single event. An unmatched override whose series is present is not understood.
  Other rules, extra recurrence forms, invalid entries and unavailable future zone information
  are left out and counted as not understood when they could touch the window; old unrelated
  history does not count.
- **The grant's window is overlapping local days**, from today minus its past days through
  today plus its next days, both included. An event that starts earlier but ends within it is
  kept. All-day ends are exclusive in the file and inclusive in the answer; a timed end at
  midnight belongs to the preceding day unless start equals end. Calendar's default ceiling
  stays local-only. This slice sends no calendar to a model and grants no write or send.
- **Caps bound every export:** at most 64 `.ics` files, 64 MiB per file, 128 MiB together and
  200,000 components. An unfolded line over 64 KiB makes its entry not understood, or the file
  bad when outside an entry. Bad UTF-8 or unmatched components refuse the whole read. Files
  must be regular and not hard-linked; links inside a folder are skipped. At most 2,000 events
  come out, earliest first, with `more` when some were cut. Each property has at most 16
  parameters and each entry at most 10,000 `EXDATE` values; exceeding either makes the entry
  not understood. A rule takes at most 500,000 candidate steps, and the whole read shares a
  5,000,000-step budget. Each attempted period (even an empty one) and each candidate uses a
  step. Once spent, remaining entries are not understood when they could touch
  the window. Rules without `COUNT` skip ahead to periods that could reach the window, after
  visiting the start; rules with `COUNT` walk from the start so earlier occurrences still count.

## 2026-11-03: Ask is where a capability's read first reaches a model (VO14.4a)

The person chose it (V-Q12, answer a): one question to one assistant, where they tick which granted
permissions feed it this time. Panel seat briefs stay unchanged, so no other assistant's data is
mixed in and one seat's calendar can't keep a whole panel on local models.

- **What goes in:** the assistant's `decisions.md` (`crew-folder`), the typed question (`typed`),
  today's local date, and for each ticked permission what it read (`calendar.read` adds
  `calendar`). Nothing else: no history, no skills, no other assistant.
- **The guard routes before any source is read or anything is spent.** (The assistant's own
  settings, its `decisions.md` and its model-server settings are read first, to know what to
  route.) A refusal (the calendar ticked and no model
  server set up, by default) reads nothing, logs nothing, opens no session and runs no `claude`.
  The calendar is read only after the route is found, through the sandboxed reader, under the
  grant and its window, with step `ask` in the audit log.
- **Claude Code's sign-in is checked only when the route picks it**, so an ask that goes to the
  person's own model server needs no Claude sign-in. Claude Code must still be installed, as for
  every step.
- **Nothing is kept.** The reply is returned, never written; the only writes are the ledger line every
  model step leaves and the audit log's read line. The reply isn't withheld for looking private,
  because it goes only to the person who asked (a panel withholds posts because they go to other
  assistants); it is cleaned of control and invisible characters (line breaks and tabs kept) and capped at
  4,000 characters.
- **Fixed text only in the system prompt** (it is in the `claude` child's argv): the names, the
  decisions, the question and the events go in the prompt. The decisions, the question and the
  events are fenced as data; the two names go in the unfenced first line, cleaned and cut to 64
  characters, as a panel turn does. At most 500 events go, and
  the person is told when more were left out.
- **One call, no retry.** The app's screen is VO14.4b.

## 2026-11-04: the read-wide fence is proven, on one Mac (VO1)

Supersedes the VO1 entry's *Until both Macs have passed, nothing relies on the fence*.

- **The fence held.** `python3 scripts/read_fence_probe.py run` passed on one Mac with Claude Code
  2.1.292: every deny-list canary inside the granted folder (nested, upper-case and symlinked ones
  included) and the file outside it were refused by Claude Code itself, and no canary's word reached
  a turn run under the `//` rules. The output is in `docs/spikes/VO1-read-fence.md`.
- **One Mac is enough.** The owner accepted that run as the proof, so VO6 and any later read-wide
  turn may rely on the fence now. A second Mac's run is owed for the record and blocks nothing.
- **The `//` form stays required:** on the live run a `**/.env*` rule did not hold for a folder
  added with `--add-dir`, and with no rules `.env` was read.
- **Glob showed names, not contents** (2 of 22 denied names on the run), and **Grep held** there.
  Grep's fence is still "best-effort" in Claude Code's docs, so whether to keep Grep, and whether a
  denied file's name may reach a turn, are VO6's decisions.

## 2026-11-05: the read-wide fence held on a second Mac (VO1.1)

Supersedes the 2026-11-04 entry's *A second Mac's run is owed for the record*.

- **The same result.** `python3 scripts/read_fence_probe.py run` passed on a second Mac with Claude
  Code 2.1.292, from another account's own sign-in and a fresh clone of the public repo. Every
  check line matched the first Mac's; only the Mac's own hooks and plugins (7 and 1, against 18
  and 7) and the cost (US$0.23, against US$0.15) differed. The output is in
  `docs/spikes/VO1-read-fence.md`.
- **Nothing changes for VO6.** The `//` form stays required, Glob again listed 2 of the 22 denied
  names (the probe prints counts, not which ones), and Grep held again; whether to keep Grep, and
  whether a denied name may reach a turn, are still VO6's decisions.

## 2026-11-13: a member computer opens a saved assistant and never saves it (PB8.9b1)

- **One building computer.** The computer that builds an assistant is the only one that saves her to GitHub. A
  computer that opened her from there is a member computer: its `save.json` says `"role": "member"` (a building
  computer's record keeps its old bytes, with no `role`), and Save and every save choice refuse there. An older
  Voice can't read a member record at all, so it can't save from one either.
- **The building computer's name travels in the commit.** Save adds a `Saved-on: <computer name>` trailer; opening
  reads it from the newest commit into `save.json`'s `builder`, so the refusal can name that computer. A copy saved
  before this has no trailer, and the sentence then says "the computer that builds <Name>".
- **Opening takes nothing it doesn't check first.** Only `crew/<slug>/` from `main`, plain ASCII names, no
  dot-files, the deny list, size caps, never `private.json`, and a member whose private folder is
  `~/.claude/state/<slug>`. Everything is staged and checked before an older assistant is backed up or anything
  of the person's is touched.

## 2026-11-14: on a Mac, the Console sign-in is an API key the person pastes (VF5)

Supersedes the 2026-11-09 entry's *Console sign-in on macOS waits for VF5*, and amends PB-D9's "Voice
never reads, sets or passes a credential" and the VO11.1 entry's "`ANTHROPIC_API_KEY` can't either",
for this one key (V-Q15 answer 2, 2026-11-09).

- **The person pastes a Console API key** on Connect Claude or into `voice claude sign-in` (a terminal
  prompt with echo off, or one line on stdin; never an argument). Voice checks its shape (`sk-ant-`,
  never an Admin key's `sk-ant-admin`), keeps it in its own Keychain item (`voice.claude-console`,
  written through `security -i` on stdin, the GitHub sign-in's store), and checks Claude Code reads it
  as signed in before keeping it. Claude Code checks a key with the server only when it is used
  (measured on Claude Code 2.1.311, 2026-11-14: `auth status` reads a made-up key as signed in, and the
  first call fails with "Invalid API key"), so a mistyped key is kept, and the first call says Claude Code
  rejects the key and to sign out, then paste a new one.
- **Voice passes it as `ANTHROPIC_API_KEY`** to the sandboxed Claude Code on each check and call, never
  to the sign-in or sign-out runs. The sandbox doesn't change: the Keychain stays closed to Claude Code.
- **Sign-out forgets the key first**, even when Claude Code can't be found or the stored value is
  unreadable, then runs Claude Code's own `auth logout` (also when forgetting failed, which it then reports), and says it worked only when Claude Code is signed out
  or isn't installed and has left no login file. Each run reads the key from the Keychain as
  it starts, so a sign-out also stops builds already going from using it. A key and a
  subscription login never mix: a refused subscription login is signed out before a key is kept, and
  a key is offered only when Voice isn't signed in. A leftover login file is signed out the same way. A stored
  value Voice can't read doesn't lock the person out: Connect Claude and `voice claude sign-in` still take a new key, and a pasted key of the wrong shape never costs that value. Only Claude Code's reply for a key passed in the environment (`Invalid API key · Fix external API key`) asks for a new key; its other `Invalid API key` reply means its own login, so it reads as signed out.
- **Claude Code keeps nothing of the key:** after a check and a call with a made-up key in the
  environment, no part of it was in the throwaway `CLAUDE_CONFIG_DIR` (measured on 2.1.311).
- **Off a Mac nothing changes:** Claude Code's own `auth login --console` keeps its login itself.
- **Tests never touch the Keychain:** with the agent's `test-stubs` feature the key lives in a 0600
  file in the test's home; `scripts/ci-local.sh` already fails a shipped build that has `test-stubs`.

## 2026-11-15: the permission text says how a subscription stops, so it is version 3 (VF7d)

- **One wording for every build:** Voice stops for the day at the person's daily limit or, signed
  in with a Claude subscription, when Claude Code says the plan is nearly used up (VF7b's stop).
- **The wording changed, so it is version 3:** a yes given to version 1 or 2 is asked again, once.

## 2026-11-19: the repo moved to `awna-ai/voice`

- **The kit's home is `https://github.com/awna-ai/voice`**, transferred from a personal account.
  GitHub redirects the old web and git URLs, so an existing clone keeps working; point it at the
  new URL with `git remote set-url origin git@github.com:awna-ai/voice.git` (or `upstream`).
- **Nothing else moved by hand:** the repo had no Actions secrets or variables, environments,
  deploy keys, webhooks, Pages site, branch protection or rulesets to carry over.

## 2026-11-19: a fenced folder that is a link refuses the whole compartment map (VF31)

- **Refuse, never follow:** when a path under `fenced` is itself a symbolic link, the member does not load
  and every command exits 2, naming the link and the fix (fence the folder it points to, or remove the link).
  The owner picked this over reading the link's target and fencing both spellings: refusing needs only one
  `lstat` of the fence path itself, never anything inside it or the target, and it fails closed. A fence path
  that can't be checked (any error but "not there") refuses the map too.
- **A link in the fence's parent is fine:** `fenced_forms` already fences both spellings of that.
- **Nothing that would need a look inside a fence:** a fence path with a `..` part, or a fence inside
  another fence, refuses the map before any `lstat`, since checking either could read through a link or
  inside a fence. Write fence paths plainly and list only the outer folder.
- **An OS read-deny on a fence stops the tool too:** where a sandbox denies reading a fenced folder, its
  `lstat` fails and every command exits 2. That is the fail-closed choice; a setup that needs both would
  have to allow reading the fence's own metadata.
- **One TODO item per link:** a member config may name a `todo_command` (an argv list, run without a shell).
  A refusal adds one item per linked fence, and none while an open item for that link exists; a done item
  doesn't count. The tool's own output is never shown, since it is the person's private list.

## 2026-11-20: a member's `follow` list names the folders whose links Voice may follow (VF31)

- **The rule is the member's own config:** the compartment map's optional `follow` lists folders (a
  shared projects folder, a wiki). On a fenced folder's path, a link is followed only when it sits at or
  below a follow folder; any other link stops the load (exit 2) before Voice reads it, and the message
  names the link and the two fixes (add its folder to `follow`, or write the fence by its real path).
  With no `follow`, no such link is followed. Voice never builds in a folder layout, and a member never
  has to regroup their folders.
- **Inside the home folder or outside it, the same rule (the owner's pick, V-Q31 A):** the only links
  followed without a `follow` entry are those on the home folder's own path, meaning every folder Voice
  passes on the way to the home folder: the folders above it (such as `/var` on a Mac, when the home
  folder sits under it), the home folder itself, and, when the home folder is a link, the folders on
  the way to where it points. They are matched exactly (no case folding). A fence under another system
  link (`/tmp` on a Mac, say) needs that link in `follow` (`"follow": ["/tmp"]`). So a fence written by
  another spelling of home, or through a link outside home that leads into it, meets the same rule,
  with no check of which folder is which on disk.
- **Follow folders are compared by spelling, never probed:** part by part and exactly (no case
  folding), written by their real path or under `~/`. A follow folder inside a fence, by either
  spelling of the fence, is refused, since a fence's links are never followed.
- **No list that looks inside a fence loads (V-Q31 A):** while it checks, Voice keeps a list of every
  folder it looked at. Once every fence's real place is known, a look at or inside any fence, other than
  that fence's own single check, refuses the map (exit 2), with a message naming the fence. The
  comparison is the one the walk's own guards use, so a look by a Mac's `/System/Volumes/Data/...`
  spelling inside a plainly written fence counts as inside it. It matches one way only: a fence written
  in the data-volume spelling is not matched by a plain look (VF35). And because the guards' match also
  takes the folder name as text, a fence whose name begins another folder's name (`notes` beside
  `notes-old`) can be refused with this message in a list that also follows a link; that fails closed.
- **The accepted limit (V-Q31 A, replacing V-Q30's "one look"):** in a list that sends one fence through
  a link into another inside a `follow` folder (R1, a fenced link plus a fence inside the folder it
  points to; R2, a fence written through a link into another fence), Voice may look at several folders'
  names, sizes and dates inside the other fence (one per folder down to the inner fence), and read where
  a link at or inside it points, the other fence's own link included when that fence is itself a link
  (V-Q31's "a fenced link can be read"), and then it refuses. The same holds when the home folder's own
  path runs into a fence, or through a fenced link written by another spelling: Voice looks, and may read
  that link, along the home folder's path before it finds the fence, then refuses. Never a file's
  contents, and the list never loads. Avoiding those looks would mean knowing where a fence written
  through a link really is before walking to it, which needs reading the fenced link first. Every case
  needs a fence list that routes one fence, or the home folder, into another fence through a link; no
  config we know of does. Tests pin each case.
- **Rule (b), outside that limit:** a fenced folder that is itself a link refuses the map, and Voice
  never reads that link, except in the cases the accepted limit above names.
- **Not covered here, filed separately:** a fence reached through a link into the `/System/Volumes/Data`
  spelling, or written in it, was fenced after the load only by that spelling; VF35 (below) now refuses it. A
  fence written with two leading slashes fences nothing (VF36). Both predate VF31.

## 2026-11-20: a fence or follow folder in a Mac alias spelling refuses the map (VF35)

- **The rule:** a `fenced` or `follow` value that starts with `/System/Volumes/Data` (any case), or whose first
  folder after `/` starts with a dot (`/.nofollow`, `/.resolve`, `/.vol`), refuses the compartment map (exit 2)
  before Voice looks at anything on disk. So does a fence whose path, once its links are followed, lands in either,
  and, when there is a fence, a home folder whose path, once its links are followed, lands in either. Each is a
  plain config error, never the fenced-link error, so no TODO item is added. A `/.resolve` spelling is named with
  its number (`/.resolve/1`), since dropping only `/.resolve` leaves `/1/<path>`, which fences nothing. A value or
  link target that starts with two slashes (`//System/Volumes/Data/...`) is not caught yet: VF36.
- **What the messages say:** a value written in an alias spelling: write its path without that start, or, if it
  has no path without it, move the folder into the home folder. A fence reached through a link into one: Voice can
  only fence a folder it can name without that start, so move the folder into the home folder or fence the folder
  the link stands in for. Neither message sends the reader to the other spelling.
- **Accepted cost (fails closed):** a folder that exists only on the data volume, such as stock macOS `/home`
  (`/home -> /System/Volumes/Data/home`), cannot be fenced by any spelling: written `/home/x`, it is reached through
  a link into the data volume; written `/System/Volumes/Data/home/x`, it starts with it. The fix is to move the
  folder into the home folder. Root links made by `synthetic.conf` meet the same refusal (reasoned, not run). Such
  fences are rare, and refusing is the safe side, like rule (b) for a fence that is a link.
- **Why refuse, not compare spellings:** on a Mac, `/System/Volumes/Data/<path>`, `/.nofollow/<path>` and
  `/.resolve/1/<path>` are all the same folder as `<path>` (checked: same device and inode), and Voice compares
  spellings. A plainly written fence catches a look by those spellings at or inside the fence, since its name
  appears inside theirs (except when the look also spells a letter of the name with a long s or a Kelvin sign,
  VF39), but a fence written in one of them is never matched by a plain look. Refusing them means
  every fence that loads is plain, written and resolved. The dot rule covers the aliases rooted in a dot folder
  directly under `/` without listing them, since no real fence sits in one. The checks are by spelling only, so
  they run the same on every system.
- **Not covered here, filed separately:** a plain fence does not catch a look at a folder that holds it (an
  ancestor) written in an alias spelling or with `//`, so such a `--dir` can read a fenced file (VF37); a look
  written `/.vol/<dev>/<ino>` matches no spelling (VF38); a fence or link target with two leading slashes keeps its
  `//` (VF36); a look in an alias spelling that writes an `s` or `k` of the fence's name as a long s or a Kelvin
  sign is not matched, because the match encodes before it folds (VF39, from VF35's security review). Those four
  predate VF35. Left as it is: a fence that holds the data volume (`/System/Volumes`)
  loads but does not fence the plain spellings inside it; no real fence holds a system folder.
- **What still needs the backstop's one-way match:** a link that enters an alias spelling inside a fence and climbs
  back out with `..` ends at a plain path, so this rule lets it through. The backstop still refuses that list for
  its look inside the fence. A test pins it.

## 2026-11-20: a member config Voice cannot read as a JSON object exits 2, on every Python (VF40)

- **The rule:** a member config that is not UTF-8, is not JSON, is nested deeper than
  `MAX_CONFIG_DEPTH`, or has a top level that is not an object raises `MemberConfigError` and exits 2.
  A readable object with a wrong or missing value (a missing key, a bad regex, `filters` that is not
  an object, bad `pasted_prefixes`, bad `queue_answerer`, or `sources` in `member.json`) still raises
  `Failed` and exits 1. The existing exit-2 refusals for `todo_command` and compartment maps stay
  unchanged, as does the exit-1 non-object report from `privacy-check --dir`.
- **Why a depth cap:** the JSON decoder's recursion limit differs between Python versions: Python
  3.12 raises on a 10,000-deep list, while 3.14 and 3.15 parse it. The cap of 64 levels is checked on
  the text before parsing, so the answer no longer depends on the interpreter. Real configs are
  4 levels deep.

## 2026-11-20: a fence's spelling folds before it is encoded (VF39)

Encoding first lost long s and sharp s, letting their Mac data-volume spellings evade a fence.
`matches_fence` compares the folded spelling, which never unfences a spelling that opens the fence.
Folder and record checks compare both the plain and folded spelling, because Claude Code builds folder names
the plain way; every check fails closed. The folded half also fences folders and projects that hold the folded
letters (a fence `~/straße` also fences `strasse-photos`); that over-match is accepted, as the plain half's
substring match already over-matches. A capital ASCII letter with a combining mark (`J̌` for `ǰ`) still slips
past the data-volume check: VF42. `fence_encode` folds non-ASCII characters before encoding.
`encode` stays unchanged to match real project-folder names, and routing stays unchanged to avoid moving
records between compartments.
The Kelvin sign stays fenced through the existing NFC normalization.

## 2026-11-20: a "-" in a transcript folder's name may stand for a folded letter (VF43)

Claude Code 2.1.311 resolves the cwd, normalizes it to NFC, then replaces each UTF-16 unit outside
`[a-zA-Z0-9]` with `-` (`e.replace(/[^a-zA-Z0-9]/g, "-")`); a name over 200 characters is cut and given a hash.
So a name on disk holding ſ, ß or a ligature leaves a lone `-` in the folder name, with no letter of it left.
A `-` in a folder name may stand for any non-ASCII character whose fold is ASCII letters (`FOLDS_TO_ASCII`).
A `-` that stands for a fence's last letters counts only at the end of the name or before another `-`, so
`~/clients` still fences `~/clientſ` and its children but not `~/client-portal` or `~/client/acme`.
On a stored record's project only the project's leading `.` may stand for `-`; a hidden fence's `.` matches a `.`,
or `--`, which is how the fence reads after a home that `project_name` could not strip (a data-volume folder,
`.System-Volumes-Data-Users-<u>--ssh`, or a home typed with ſ, `.Users--am--ssh`). A fence's full spelling, its
home included, is matched against the project too. So `~/.ssh` also fences a record of a hidden `.ssh` below
any other folder (`code--ssh`); that over-match is accepted. A fence outside home has no home to strip, so its
full spelling matches any project that holds it: `/opt/vault` fences a data-volume record
(`.System-Volumes-Data-opt-vault`) and also `my-opt-vault` and `code--opt-vault`, and `/Volumes/Secret` fences
`backup-volumes-secret`; that over-match is accepted too.
The accepted over-match: `~/secret-notes` fences the folder of a real `~/.ecret-notes`, whose name is identical.
`~/projects/clients` fences the worktrees (`…-client--claude-worktrees-…`) and hidden children
(`~/projects/client/.git`) of `~/projects/client`, whose folder names equal those of `~/projects/clientſ/…`.
A fence whose last name is only fold letters, such as `~/s`, fences what is spelled like `~/ſ` and its children
(a real `~/-` too) and every stored record whose project holds `--`; it no longer fences every hidden folder.
This fails closed only for those letters: a character outside the BMP becomes `--`, and a cut name is not
matched; both are VF44. VF39's Kelvin line holds for looks; for folder names this rule covers the Kelvin sign
too, in case it ever reaches the replace unnormalized.

## 2026-11-21: a stored record is re-checked against the fences when it is read (VF45)

A stored `compartment` is kept only when the record's project passes today's fences; a stored `p:`
compartment is re-checked like a project name, covering live records saved under one.
A fence on home, `~/projects`, another Mac's home or a folder above one fences every stored record;
`similar` says so on stderr, including for an empty fence spelling. A fence on `~/.claude`, `~/.claude/projects`
or one transcript folder fences the records mined from it. The accepted over-fence includes records from
`~/notes` and a fence spelling found anywhere in a project name. A fence spelled in another case, or on a
project's `.claude` or `.claude/worktrees` folder, fences that project's records. The check reads no file or folder.
A record whose message was in a later fence but whose transcript folder was not is dropped only by mining again.
A live record saved under a declared compartment is not dropped even then, since the live log's `work` path
is never re-checked; both gaps are VF48.

## 2026-11-21: a stored record keeps its folder spelling, re-checked against the fences when it is read (VF48)

Python and Rust mine and `voice record` keep `fence_folder`, the folded encoding of the normalised absolute
path; `~text` other than `~` and `~/` is an ordinary name. Under a compartment map, recorded `work` keeps its
resolved spelling beside the written one and both are checked; resolution follows links before `..`, as the
filesystem does, so neither a link nor a fence written through one can hide it. A stored spelling is also
checked against each fence's spelling with its parent's links resolved, so a fence written through a link
hides a record stored by the real path. Stored spellings also match a `~` fence under any home, a
fail-closed over-fence like VF45's; they must match `-[a-z0-9-]*` or the record is fenced. Re-checks read no
record's folder, only the links on each fence's parent path (once per map), so a later fence hides stored
records from `similar` and drops live lines; `chunk`, `split`, `merge` and `shingle` don't re-check yet
(VF52). `chunk` leaves the spelling out of labeling files.
Pre-VF48 records gain the spelling on re-mine; older relative-work live lines are dropped under any fence.
The full path spelling, home included, stays in the member's private state. Rust writes the same spelling.

## 2026-12-02: a mined message's cwd is resolved through its links, as `record`'s work is (VF51)

Under a compartment map, `mine` follows the links on each message's cwd the way `record` follows them on
`work`: each part is checked against the fences before it is looked at, so nothing inside a fence is read. The
cwd is walked as written, so a `..` after a link goes up from where the link leads, as the system does. A
message whose resolved cwd is fenced is dropped as a fenced record, and the record keeps the resolved spelling
as `fence_folder_resolved` beside `fence_folder` when the two differ, so a fence added later still hides it,
whichever spelling the fence uses. A cwd whose links can't be followed (a part that is a file, a folder it may
not read), or that is not an absolute or `~/` path, is dropped too. Each cwd's parts outside the fences are
looked at once per run, so a cwd on a network folder that doesn't answer can slow `mine`. Without a map
nothing is resolved and no new field is written, as in Rust's `mine`; records mined before the member had a
map keep only the written spelling until they are mined again under the map. `follow` limits the links a fence's own path may use when the map loads; it does not limit a cwd's.

## 2026-12-02: a "-" in a folder name may stand for a multi-character fold the fence holds (VF50)

About 90 characters fold to two characters or more, not all letters: `İ` folds to `i` and a combining dot, spelled
`i-`; `և` folds to two Armenian letters and `ᾀ` to two Greek letters, each spelled `--`. APFS opens a name and its
fold as the same folder, and Claude Code spells such a character in a cwd as one `-`. So a `-` in a folder name may
also stand for such a fold's spelling (`MULTI_FOLDS`), but only when one of the map's fences holds that fold once
folded (`fold_runs`; a combining mark between the fold's letter and its mark doesn't hide it). The fences are read as
written and made absolute; stored records are also checked against each fence's real parent folder, through its
links. A map whose fences hold no such fold gets no new runs, so `~/.config` alone never fences `app-config`. The runs
apply to the whole map: once one fence holds `ἀι` (or Greek `και`, or `եւ`), a `-` may stand for any two characters
spelled `--` in every fence, and `~/.config` then also fences a record of `app-config`. That over-match fails closed
and is accepted, like VF43's. A project whose name starts with such a fold is matched from its first character.
A fence is spelled both ways after folding, normalized to NFC and not, so a fence `~/ǰx` also fences a cwd
typed `~/J̌x`, whose capital has no single character, and still fences everything the NFC spelling alone did.
This closes VF42's capital-letter case. A cwd typed with a letter and a separate accent that NFC can't join,
such as `Ϊ́` for `ΐ`, `ſ́` for `ś` or `ϵ́` for `έ`, is spelled with a number of dashes that no fence spelling
has; VF50b (below) closes that gap. `FOLDS_TO_ASCII` stays on for every map.

## 2026-12-02: on macOS Voice keeps running after its window closes; elsewhere closing it quits (RU2.1)

Plan RU makes Voice the app that hosts the assistants, so it has to stay up when its window is closed. On macOS
the close hides the main window and Voice keeps running; macOS 27 then lists it as running in the background, and
its Dock menu offers Stop Running in Background. A Dock click shows the window again, and Quit Voice (Cmd-Q, from
Tauri's default macOS menu) still ends it through the same exit path as before. On Windows and Linux nothing
changes: Voice has no tray icon and no Dock, so a hidden window could not be brought back, and closing it quits.
`voice_api::KEEPS_RUNNING_IN_BACKGROUND` is the one switch; `app_info` reports it as `keepsRunningInBackground`, and
the Assistants page shows the mock's note only when it is true. The note uses `role="note"` rather than the
mock's `role="alert"`, so screen readers don't announce a standing hint on every visit, and it has no icon, since
the app loads no icon font.

## 2026-12-02: a fence is also matched by its folded key, letter by letter, with no list of spellings (VF50b)

APFS opens two names as one folder when `NFD(casefold(NFD(name)))` is equal, and Claude Code spells a cwd as its
NFC form with one `-` per UTF-16 unit outside `[A-Za-z0-9]`. A letter can be typed so that NFC cannot join it
(`ſ́` for `ś`, `Ϊ́` for `ΐ`, `ᲂ̈` for `ӧ`), with two accents in either order (`ſ́̇` for `ṥ`), mixed with other
letters typed the usual way (`strasse-ſ́x` for `straße-śx`) or inside a ligature (`ﬁ̀` for `fì`), so the number
of dashes a fenced cwd gets is not one fixed spelling. A first design listed the alternate spellings in a table
capped at 64 per fence; its Verifier found two-accent letters and mixed names it could not reach, and the cap
refused ordinary names (seven `ş`). Instead, `key_in` walks a folder or project name against the fence's key one
cluster at a time (a letter and its accents, in any order), letting each `-` stand for any one character the key
could have been typed with: a single code point (two dashes outside the BMP), or a character whose key covers
more than one code point (`key_producers`, 11,758 distinct entries, the Hangul syllables among them, scanned once
on first use in about a tenth of a second here),
whose leftover accents are typed after it. It is an extra check beside the existing spellings in
`folder_fenced`, `stored_folder_fenced` and `project_fenced`, so nothing fenced before stops being fenced. Two
rules keep it from over-matching where the spellings did not: a `-` that ends the key by standing for an ASCII
letter (`ſ` for `s`) must be followed by `-` or the end of the name, so `~/clients` still doesn't fence
`~/client-portal`; and a project-name key that starts with anything but a letter or digit (`.ssh`) is matched
only from the name's start, since `project_name` turns a leading `-` into `.`, so `~/.ssh` doesn't fence
`open-ssh`. A fence under another user's home is also matched by the rest of its path after the user
name, anywhere in a project name, because `project_name` strips such a home only up to the user name's first
character that isn't a letter or digit (`jean.doe` leaves `doe-…`); so `/Users/other/.ssh` also fences a project
`foo--ssh`, an over-match accepted as failing closed. A fence with more than 12 accents in all, repeats counted, on one letter or
on up to three neighbouring letters (the most one character's key spans) is refused when the map loads, and such a
key matches every name, since checking it would take seconds per name. The over-match it does accept fails closed: the fence `aśx` also fences `as-x`, as a typed `as.x`
would. A sweep over every cased BMP letter alone, with one accent, and with two of eight common accents checks every pair with equal keys
(973,865 pairs, about 3 s; measured 2026-12-02).

## 2026-12-16: with nobody watching, Voice never pushes an existing-repo save (VF60)

The weekly tick applies and keeps an approved change. For an assistant saved to an existing repo it then commits
nothing, pushes nothing and runs no git, so that repo's own hooks (its `pre-push` hook, or whatever `core.hooksPath`
names) never run on a timer, and the branch's other commits never leave with nobody watching. It prints one
sentence instead: the change is kept, and the person saves it from the assistant's Save page. The Save button still
runs that repo's hooks and pushes its branch, with the person there. A GitHub save is pushed from Voice's own copy
with Voice's own git setup, so it still goes out unattended.

## 2026-12-24: a panel is a Radio deliberation (VO16.6b2b2, V-Q27)

Radio holds a panel's posts, rounds, outcome and result, and Voice only what Radio has no place for (the background,
directions, withheld and unreadable posts, usage, durations, how the last run ended). There is no in-process fallback:
two stores would need a rule for which one is right. With Radio down a panel can't start, carry on or be read, and Voice
says so in one sentence.

- **Voice counts the rounds again.** Radio answers only the group's distances, and a brief shows each seat its own. Voice
  replays Radio's counted turns through the same `radio-panels`, and stops when its answer differs from Radio's. So
  Voice's pin of `radio-panels` must step rounds as the daemon's does; a change to that arithmetic moves both together.
- **The guard runs on what Radio is given,** before it is given, because a post in Radio can't be taken back. What Radio
  gives back is guarded again before a brief holds it: any program of the person's own can post there.
- **A round nobody could post in is asked again,** each withheld seat told why, and the run fails after three tries:
  Radio can't step a round with no turn.
- **A closed deliberation can't be reopened,** so a new direction opens another, with the old result as *where you left
  off*. `convene.json` lists the rooms in order and Voice shows them as one panel.
- **A panel from before Radio stays readable and can't be carried on.** Its posts were never in Radio.

## 2026-12-24: the panel screen starts Radio, and goes on only with what the person asked (VO16.6b2c, V-Q27)

With Radio down the panel screen says so and offers *Start Radio*, which runs the install Voice runs on each start.

- **It knows Radio is down by the sentence,** `RADIO_DOWN`, held to the Rust one by a test, as the build screen knows a
  used-up plan. A failure stays one plain sentence for every screen, and only this one acts on it.
- **Starting Radio carries on with what the person asked, and no more.** A panel that never opened is asked again,
  which the screen says beside the button. One that did is read again, and *Carry on* stays the person's own press,
  since a run costs money.
- **Whether a panel can only be read is Voice's answer, `readOnly`,** the same test that refuses to carry it on.

## 2026-12-24: a seat reads what the person posts since the brief its last turn answered (RU2.3)

The person can post in a panel's room while it runs, and each seat's next brief shows it.

- **Since the brief, not since the turn's number.** A post that lands while the assistants answer is older than some of
  their turns, so the turn's number would hide it from those seats for good. `notes.jsonl` keeps the newest message at
  each counted turn's brief. A turn that failed, was withheld or couldn't be read didn't happen, so the post is shown again.
- **A private detail leaves the post out and never stops the panel.** Radio keeps the post for good, so stopping, as for
  an assistant's post that got past the guard, would end the panel. The brief says how many were left out and why. The
  person isn't told yet.
- **Only the panel's newest room is read.** A post made after a finished panel's last briefs reaches nobody, even when
  a new direction opens the panel again: that direction is where the person says it.
- **Only `human` counts:** the person at this computer. A person on another computer has another kind, and rooms of a
  network aren't read here yet.

## 2026-12-24: the person is told once of each post that was left out, and a new direction carries over the late ones (VF82)

This settles two limits of RU2.3: the person wasn't told, and only the panel's newest room was read.

- **Told when the round starts, once for each post.** `notes.jsonl` keeps the number and kinds of each post left out, so
  a later round, or carrying the panel on, doesn't say it again. The panel screen and `voice panel status` show one
  sentence over the whole panel.
- **Left out of one brief is left out.** When an answer didn't count, a post that seat had been shown may no longer fit
  beside newer ones; the person is told although another seat read it.
- **What a turn could read is kept for each of the panel's rooms.** A seat's brief holds the posts, in any of them, after
  what its counted turns could read there: at most 8 KiB, the ones sent last. So a post made in a finished panel's room is
  in the next round when a new direction opens the panel again, and one made in an older room meanwhile isn't lost. An
  answer that came after the end was not a turn.

## 2026-12-24: Voice answers the seats other apps give its assistants (RU2.4)

While Voice runs, an assistant with a seat in a panel another app convened takes its turn there, window open or not.

- **Voice polls, and Radio needs no new op.** Every 5 s Voice lists this computer's rooms and reads the open deliberations
  that seat one of its assistants. Measured on the v0.4.0 daemon with 302 rooms: 1.2 ms a look, and 1.7 ms with 10 of them
  open. A room that can never have a turn for Voice (a plain one, a finished one, one without its assistants, its own) is
  read once.
- **The panel is the other app's.** Voice keeps no folder for it, lists it nowhere and never steps a round, so a turn that
  fails or is withheld is left to the convener's `deliberation_step` (V-Q27). A round is asked once: asking again would
  spend the person's money on another app's behalf. What cost nothing is tried again: an assistant busy elsewhere in Voice
  at each look, a panel Radio couldn't read up to three times. An answer to a round the convener has ended is dropped.
- **Voice's own rooms are told apart by its panel folders,** read again once the assistant's spending session is held. A
  run of Voice's own holds the same session from before it convenes until it ends, so the two can't cross. A panel
  opened again writes its next room down (`opening.jsonl`) before Radio opens it. Beside a panel whose list is there but
  can't be read, any room with a name of Voice's making counts as Voice's.
- **Another app's names stay out of the instructions.** Radio lets a seat's name be a sentence. In Voice's own panels a name
  is a folder's, so it labels a fence and makes the draft ids in the system prompt. Here both are inside fences.
- **Another seat's private detail is left out, and the assistant still answers.** In Voice's own panel it stops the panel,
  because Voice's guard should have caught it. Another app has no such guard, and its panel isn't Voice's to stop.
- **What a seat remembers between turns lives in memory only.** After a restart its next brief shows all of the person's
  posts again, and it may be asked once more in a round it had missed.
- **The question is the room's title,** the only place Radio has for it: at most 120 characters, with no background.

## 2026-12-24: an assistant answers in other apps' panels only once the person turns it on, up to a number of turns a day (VF83)

Since RU2.4 any app on this computer could give an assistant a seat and it answered, on the person's own plan, unseen.
The two picks are V-Q46's: the switch starts off for each assistant, and the number starts at 20 a day for each.

- **No choice is off, and any choice ends the notice.** A missing `other-panels.json` means off, 20 and never chosen. The
  first time an app gives a seat meanwhile, the Assistants page says so with the switch beside it. *Keep it off* writes the
  file too, so the notice never comes back. A damaged file answers nowhere until the person chooses again.
- **A round asked while off or past the number stays open.** It isn't marked as asked, so one click, a higher number or a
  new day answers it at the next look if the other app still waits.
- **The turns are counted on the ledger.** A turn in another app's panel has its own step, `guest-panel-turn`, and a call is on
  the ledger before it starts. So the number holds across a restart, a killed call and a second copy of Voice, on every
  sign-in. The check that holds is the one made once the assistant's session is held; the one before it only saves
  starting Claude Code. Every paid call counts, an answer that was withheld or came too late included.
- **A new yes starts at off.** Giving permission when there is none removes an old choice first, so a new assistant of the same
  name, or one opened from a saved copy, never answers because of a choice made before. A later version of the text does the same.
- **Saving the switch takes no lock.** A turn holds the assistant's lock for up to ten minutes, and turning it off has to
  work during one. The answer that comes back after that is dropped, not posted.
- **What was missed lives in memory only,** as RU2.4's memory of a seat does, and holds no title, question or seat name
  of the other app's, only its room's id. It starts again when Voice is opened again.
- **The permission text names these turns, so it is version 4:** a yes given to an earlier version is asked again, once.
  Until then nothing is read or spent for that assistant, as at versions 2 and 3.

## 2026-12-26: `voice check-text` prints only the kinds of finding, and only exit 0 is clean (VF77)

Another program on this computer can ask Voice whether a text holds anything private before it shares it. The rules
stay in one place (VO-D6): the panel guard's checks and the anonymizer's rules, shared, not copied.

- **Only 0 is clean.** 3 means something was found; 5 means nothing was, but the assistant has no `anonymizer` list, so
  nothing of the person's own was looked for; 4 means the model check that was asked for didn't run. Anything else
  means the text wasn't checked. "Found" isn't 1 or 2, because an error and wrong usage already use those. When more
  than one is true, 3 comes before 5, and 5 before 4, because the model check is optional.
- **Clean means no listed pattern was found, not that nothing private is there.** The filters and terms are patterns, and
  another spelling always gets past a pattern. Voice reads the text as it is and also simplified copies of it, which undo
  common formatting: extra spaces, tabs and line breaks; a hyphen at the end of a line; the marks `> # * _ ~ | / \ -` and a
  backtick between words; curly apostrophes and hyphens; most hidden characters; JSON escapes. Copies are added, and none
  replaces another, because a filter may hold the very mark another copy takes out.
- **The copies are a help, not a promise, and the command says so.** Rewriting the text can't cover every combination:
  several kinds of formatting at once, a mark inside a word, or a slash where a pattern with a mark of its own has a space
  (`x-ray/results` for `x-ray results`) can still get past. Seven checks each found one more, so another copy isn't the
  answer. The patterns themselves now allow formatting between their words, once for every reader of them (VF91, below).
  A caller that needs more adds the model check or asks the person.
- **An allowed phrase quiets the person's list and the anonymizer's built-in checks that run with it** (among them keys,
  phone numbers, ticket ids, private hosts and network addresses), as in `voice anonymize`. The member's filters (some
  phones and keys) and the panel guard's own checks (email, path) never read the allowed list, and a copy can change the
  phrase, so a text that was fine may be refused.
- **An allowed phrase never hides a match that only overlaps it (VF92).** A match stays quiet only when one allowed phrase
  holds all of it. Voice looks for the longest match from each place inside such a match, and from its end, so
  a lazy pattern counts too: `maple.*?orchard` with `maple orchard` allowed is reported when another `orchard` follows on
  the line. Reporting too much is the safe side here: allow the longer phrase, or write a narrower pattern.
- **An address skipped on purpose never hides a real one (VF93).** An email at a reserved domain (`example.com`, `.test`) is
  skipped, but in `z@w.test@…` a second address starts in its domain, so Voice looks once more after its `@`. The other
  skipped kinds (a standard's name, a private host with more name after it) hide none; a test tries every start.
- **A missing list isn't clean.** `private.json` is never committed, so a second copy of an assistant has none. A
  caller that is fine with Voice's own checks alone accepts 5 on purpose; `"anonymizer": {}` says there is nothing to list.
- **The text is reported, never changed.** What the anonymizer would replace in a copied skill (a term, a home folder, a
  private section) is a finding here, because this text goes out as it is.
- **No words come back.** The kinds are fixed, errors are fixed sentences without a path or a setting, and a crash prints
  one line, because Rust's own message can quote the text.
- **The model check only adds.** It asks the assistant's own model server and nothing else, whichever provider the
  assistant uses, and its "clean" removes nothing. A text over 8 KiB isn't sent, because a server may cut a long prompt
  short without saying so.

## 2026-12-28: a pattern allows for formatting itself, and the copies stay for what that can't reach (VF91)

A filter or a pattern written `maple orchard` finds the phrase over a line wrap, in bold, or with a hidden character in it.
Voice makes a looser pattern from each one and runs it on a plain copy of the text, beside the pattern as written.

- **One rewrite for every reader.** The member's `personal` and `secret` filters have it (VF91a), and so do the `patterns` in the person's
  list (VF91c), in `voice anonymize`, the skill copy and its file names, and `voice check-text`. Python's half is VF91b.
- **The looser pattern only adds.** What the pattern finds as written is found as before. An allowed phrase quiets a looser hit
  only when the phrase, read the same way, holds all of it (VF92's rule). That looser reading never quiets a hit found as written, so
  `maple orchard budget` with only `maple orchard budget sample` allowed is still reported when the line breaks before `sample`.
- **Underscores around a phrase are Markdown's, not the pattern's.** They don't count as reaching past an allowed phrase, unless
  the pattern could match an underscore of its own.
- **`voice check-text` keeps its three simplified copies.** The plan was to drop them, and none can go. The copy with single
  spaces is the only one that finds `ref > \d{4}` in `ref >  1234`: a looser pattern leaves a gap beside a digit's shape as
  written, and the other two copies take the pattern's own mark out. The other two stay because a looser pattern does not cross
  a slash, a bar, or the mark of a comment, a heading or a list item. There those can't be told from a path, a table or the
  next item, and the privacy check stops a save on one finding.
- **A padded hit is reported.** When the match the looser pattern finds first is more than 1,024 bytes, no allowed phrase is asked, because
  looking into it again takes time in step with the square of its length. A longer match found while looking into a short one still asks
  them, and is quiet only when one phrase holds all of it. An allowed phrase is at most 200 characters.
- **Hidden characters are taken out before a filter is read as written, too,** beside the text as it stands. A number's shape, and the run
  of letters and digits in a key or an email address, stay as written in the looser pattern, so a hidden character inside one hid
  it from the privacy check and the history readers.
- **A part Voice can't loosen is said, never guessed.** It runs only as it is written. The privacy check names the field, and `check-text`'s
  help says so; neither shows the pattern. A number's shape is left as written on purpose, so it is not named.

## 2026-12-28: Python reads a filter past formatting with Rust's pattern, printed from bounded pieces (VF91b)

`scripts/crew_filters.py` makes the same looser pattern as `builder/ingest/src/filters/loose.rs`, and one table of examples
(`builder/ingest/tests/fixtures/loose_patterns.json`) holds both. Change the two together, with a row in the table.

- **Python never runs that pattern as it is.** Its engine backtracks: a search took 4 seconds over 1,000 hidden characters, and
  eight times that for each doubling. So the junk between a phrase's characters is printed from pieces that take the same
  text in one way only, and a test compares each piece with Rust's on every short text.
- **The junk has a bound, which Rust's doesn't:** 32 characters of mixed junk on each side of a line break, and 17 line wraps in
  one place inside a word. A run of one junk character is cut to 8 first. Past the bound Python finds the phrase only as
  the filter is written, and Rust's check still finds the rest.
- **A repeated class of separators (`[. ]+`) gets a slightly wider gap than Rust's:** its own marks may stand anywhere in the gap,
  and below a line break a class may take a space, or a list hyphen when it names a break (`**maple**` over `- orchard`). A class
  that names a line break crosses at most three. In Python, Rust's form of a class repeated twice ran past 30 seconds on an
  88-character message.
- **The core file check reads whole files too.** It went line by line, so a phrase over a line break was on no line. A filter that
  starts with `\s+` is slow there: seconds on a file of 20,000 blank lines.
- **What a filter as written costs is its author's.** The template's own email shape takes about 15 seconds on 64 KiB of hyphens
  in Python, before this and after it. Two shapes are slow in the looser reading alone, on a long line of marks: ` .* ` between two
  words, and three or more hyphens with spaces between them (`maple - - - orchard` took 14 seconds on 64 KiB made to be slow).
- **Known differences from Rust, in the looser reading only:** a filter that counts one mark (`-{8}`, `-{40}`); vowel marks of
  scripts such as Thai, Hebrew and Arabic, which Python's tables class otherwise (Latin and Devanagari agree); and in the core
  check, a phrase with U+001C to U+001E inside a word. A part Python can't loosen, such as `(?x)`, runs only as written.
- **Not in Python yet (VF101):** two things VF91c gave Rust. Python doesn't run a filter as written on a copy without the hidden
  characters, so a number or an email address split by one is found only by Rust. And its privacy check doesn't name a part it
  can't loosen.
