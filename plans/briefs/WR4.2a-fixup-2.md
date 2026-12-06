# WR4.2a fix-up 2: the socket reads that macOS cuts short, and a screen that could stay locked

Applies on top of `lane-v1/WR4.2a` at `7ef14647` (briefs `plans/briefs/WR4.2a-flights-screen.md` and
`plans/briefs/WR4.2a-fixup-1.md`; every rule there still holds: skills, words, tests first, no new dependency, invented
fixtures, never a real name or an absolute path). Findings come from V1's listener test run outside your sandbox, the
repeat Verifier (Opus, FAIL: one must-fix, two should-fixes) and the delta security review (three lows). Each item is
red first, then green, then a mutation check with a `cp` backup and `cmp` (never `git checkout --`).

Skills: your `tdd-skill`, `code-quality` and `plain-language` skills (the last for any new words on screen).

1. **Read Flight's whole answer after Flight has closed its end (must-fix, found by V1).** On macOS,
   `UnixStream::set_read_timeout` fails with `EINVAL` (`ErrorKind::InvalidInput`, os error 22) once the peer has
   closed the connection, even while unread bytes are still buffered. Flight answers one request per connection and
   closes, so `read_line` in `builder/api/src/flights.rs` turns any answer that takes more than one `read` into
   *Flight didn't answer* (measured by V1: `answer_at_bound_is_accepted` fails every run, after 4,194,304 or 4,186,112
   bytes, and `error_sentences_are_exact`, `exact_requests_and_success_mapping` and
   `fixed_failures_never_echo_untrusted_text` fail now and then, one of them after 0 bytes).
   Fix: in `read_line`, when `set_read_timeout` fails with `ErrorKind::InvalidInput`, go on to the `read` (a peer that
   has closed never blocks a read: it returns the buffered bytes, then 0). Any other error still returns
   `no_answer()`. Keep the elapsed-time check after each read as it is. One short comment says why.
   Red test first, deterministic, in `builder/api/src/flights/tests.rs`: over `UnixStream::pair`, the companion side
   writes a complete `{"ok":true,...}` status line, then drops its end; only then call `exchange` on the client side.
   It must return the value. Also keep `answer_at_bound_is_accepted` as the big-answer case. Claude reruns the listener
   tests outside your sandbox.
2. **Leaving Flights can never stay blocked (Verifier must-fix; security review low).** Vue 3.5 drops `emit` from an
   unmounted component, so a row taken off the page while its request waits never sends `running(false)` or its
   outcome, and *Your assistants* stays disabled until Voice restarts. Fix both ways:
   - `Flights.vue` allows one Flight request at a time on the screen: while `activeRequests > 0`, both *Refresh*
     buttons are disabled and each `HeldRow` gets a new `busy` prop (true while any request on the screen is pending)
     that disables its *Open*, *Approve*, *Post it…*, *Cancel* and *Decline* buttons, as its own `pending` does now.
   - `HeldRow.vue` adds `onBeforeUnmount`: if its request is still pending, emit `running(false)` there and mark the
     request as gone, so its `finally` doesn't emit a second `false`.
   Tests in `Flights.test.ts`: with an approve pending, *Refresh* is disabled and another row's buttons are disabled;
   a row unmounted while its request is pending (for example the component is re-keyed or `held` is replaced in a
   test harness) leaves *Your assistants* enabled again and the wait line gone. Add the missing test the Verifier named:
   while `changed()`'s re-read is pending, *Your assistants* stays disabled (the `running(true)` in `changed()` must be
   caught by a mutation).
3. **A failed approve or decline shows once, as a failure (Verifier should-fix).** Today the sentence shows twice when
   the row stays: in the row's red alert and in the page's blue notice. Change the `changed` event to
   `changed: [message: string, failed: boolean]`. On a failed approve or decline, `HeldRow` does not set its own
   `error`; it emits `changed(sentence, true)`. `Flights.vue` keeps a `problem` ref shown as
   `<p class="alert alert-danger" role="alert">` (next to the existing error), sets it for `failed` and `notice` for an
   outcome, clears the other one each time, and `refresh()` clears both. A failed *Open* keeps its sentence in the row,
   as now. Tests: the sentence appears exactly once and as `role="alert"`, both when the row stays and when it goes; the
   existing fix-up 1 tests keep passing.
4. **A test that `exchange` refuses another user's socket (Verifier should-fix).** Today deleting
   `check_peer(&stream)?;` from `exchange` leaves every test green. Make the current user id a parameter of an inner
   function (`exchange_as(stream, bytes, deadline, current: libc::uid_t)`; `exchange` passes `geteuid()`), and test over
   `UnixStream::pair` with `current` set to the real euid plus one: it returns `text::OTHER_USER`, and the companion
   side reads 0 bytes (EOF once the client end is dropped), so nothing was written. Mutation: removing the check turns
   it red.

Accepted, no change (recorded by V1): the "open it first" rule lives only in the UI (a compromised webview could call
`flights_held_item` first anyway); Approve sends only room and seq, as Flight's contract defines; a mismatched Open
answer is dropped silently (Flight answers the key it was asked); the connect thread low from fix-up 1.

Verify: `cargo fmt --check`; `cargo clippy -p voice-api --all-targets --locked -- -D warnings`;
`cargo test --locked -p voice-api --lib flights` (listener tests may be refused by your sandbox: say which);
`pnpm -C builder/ui exec vitest run src/screens/Flights.test.ts src/VoiceApp.test.ts --maxWorkers=1` if your sandbox
allows it; `pnpm -C builder/ui exec vue-tsc --noEmit` if it allows it. The machine is under heavy load: one cargo
process at a time, `-j 2`. Commits in a file, `(written by Codex; lane: V1)`, one commit for the api items (1, 4) and
one for the UI items (2, 3), no AI trailers; if git writes are refused, leave the work uncommitted and say so.
