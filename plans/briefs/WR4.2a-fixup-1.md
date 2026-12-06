# WR4.2a fix-up 1: the review findings

Applies on top of `lane-v1/WR4.2a` (brief `plans/briefs/WR4.2a-flights-screen.md`; every rule there still holds:
skills, words, tests first, no new dependency, invented fixtures, never a real name or an absolute path). Findings
come from the security review sub-task (one medium, two low) and the first Verifier pass (FAIL: one must-fix, now
fixed by the generated-types commit, two should-fixes and notes). Each item below is red first, then green, then a
mutation check with a `cp` backup and `cmp`.

1. **Approve only what the person has read (security, medium).** In `builder/ui/src/screens/flights/HeldRow.vue`,
   *Approve* is disabled until this row's detail has loaded (*Open* clicked and `flightsHeldItem` answered for this
   room and seq), with the line *Open it first to read what would be posted.* under the disabled button. The confirm
   step keeps the body and line comments visible above *Post it…*. Tests: Approve is disabled before Open and sends
   nothing when clicked; after Open it works as before; a failed Open leaves it disabled.
2. **A failed approve or decline keeps its sentence when the row goes away (Verifier, should-fix).** Pass the failure
   sentence up to `Flights.vue` with the `changed` event (as the outcome sentences already are) and show it in the
   screen's notice or error area, instead of only in the row's own `error`. Test: the re-read after a failed approve
   returns `[]` and the sentence *That result isn't held any more. Refresh to see what is.* is still on screen.
3. **Refresh clears the last notice (Verifier, should-fix).** `refresh()` in `Flights.vue` clears `notice` as well as
   `error`. Test: after *Posted.*, *Refresh* removes it.
4. **Voice checks who owns the socket (security, low).** In `builder/api/src/flights.rs`, right after the connect
   succeeds and before any byte is written, read the peer's user id with `libc::getpeereid` (libc is already a
   dependency of `voice-api`) and require it to equal `libc::geteuid()`; otherwise fail with `text::OTHER_USER` and
   write nothing. Test over `UnixStream::pair` or a real listener: the same-user path still works; the check is a
   small function taking the two ids, unit-tested for a mismatch.
5. **The screen says when it is busy (Verifier, note).** `Flights.vue` emits `running` (true while an approve,
   decline or open is pending) and `VoiceApp.vue` uses it as it does for Panels and Ask: the *Your assistants* link is
   disabled and the line *Wait for Flight to answer before you leave.* shows. Test in `Flights.test.ts`.
6. **The CLI-parity exemption names the six commands (Verifier, note).** In `builder/app/tests/lockdown.rs`, replace
   the `starts_with("flights_")` filter with an explicit list of the six command names and keep the one-line reason.

Accepted, no change: the connect thread can outlive its 5 s wait on a wedged socket (security, low). On macOS a full
backlog refuses at once; revisit when Voice reaches Linux (plan VL). Unknown enum values failing the whole answer and
the bad-key sentence conform to the brief (Verifier notes).

Verify as the first brief says; Claude runs the UI tests and the listener tests your sandbox can't. Commits in a file,
`(written by Codex; lane: V1)`, no AI trailers; if git writes are refused, leave the work uncommitted and say so.
