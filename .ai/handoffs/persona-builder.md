# Persona Builder: slice records

One record per slice, newest first. Paraphrase only; no real person.

## VF91b: the Python filters find a phrase that formatting or a line wrap breaks (2026-12-28, lane: V9)

- **What:** `scripts/crew_filters.py` ports Rust's `filters/loose.rs`. `compile_pattern` in `scripts/crew_decisions.py` now makes a `Filter` for
  `personal` and `secret` (a compartment's own `personal` too). It searches the text as written, then a looser pattern on a plain copy, so
  mining, merging, the core file check and `privacy-check` all read past bold, a line wrap or a hidden character.
- **Not the same pattern text as Rust's when it runs:** `loosen` equals the shared table, and Python runs one printed from bounded pieces,
  because its engine backtracks. The bounds and the known differences are in `.ai/DECISIONS.md` (2026-12-28).
- **Who:** Teo's runner 1, run `awna-work/2026-12-28T205149-0500-r1`. Claude wrote it: Codex printed nothing in 75 seconds.
- **Commits:** the red tests, the change, fix-ups 1 and 2, this record.
- **Red, then green:** 128 assertions failed on the old code, none by an error. `tests/crew_filters_test.py` (22 tests) passes on Python 3.9 and
  the Mac's newer one. The gate runs it, also when Rust's looser pattern, its hidden characters or the shared table change.
- **Held to Rust's:** no difference on the shared table. On 460,000 random cases from Rust's own `Filters` (44,608 with a hit) 4 differ, and in
  each Python finds more: three from its `\b` after a Hindi vowel sign, one from the wider class gap.
- **Mutants:** every one is killed, a few only by the time limit. The one that survives is a lookahead that only saves time.
- **Security review** (Sonnet, on the change, 8 files, +887 -13): nothing critical or high. One medium: a class of separators repeated twice ran for
  over 30 seconds on 88 characters; fixed in fix-up 1. Two lows accepted: a part with no looser form gives no signal (VF101), and two plain
  copies stay in memory until the command ends. She did not read the fix-ups; the Verifier did.
- **Verifier, three passes:**
  1. Fable, on the change: FAIL, rightly. The same hang, with an optional word between the classes. Fixed in fix-up 1.
  2. Opus, on fix-up 1: FAIL, rightly. The new class gap missed a list item Rust finds (`Allergies:` over `- Penicillin`). Fixed in fix-up 2, with a
     test on every short text.
  3. Opus, on fix-up 2 (`3303827`): PASS-WITH-SHOULD-FIX. Nothing lost over 4.8 million comparisons, no slowness back. Her should-fix was a clause
     the decision left out, added with this record. No code changed after her pass.
- **Accepted:** vowel marks of Thai, Hebrew, Arabic and some other scripts; a filter that counts one mark; U+001C to U+001E inside a word in the core
  check; slow shapes on a long line of marks (`student .* id`, `maple - - - orchard`); the template's filters add 0.13 seconds to a command
  that uses them.
- **Timed** (64 KiB of prose, both template filters): about 0.135 seconds, against 0.054 as written.
- **Run on the final code:** `crew_filters`, `crew_decisions`, `crew_facets`, `crew_sources`, `crew_labels`, `crew_rounds`, `crew_personas`, `crew_hardening`,
  `crew_extra_sources`, `crew_documents` and `ci_local`; `voice-ingest` and `voice-steps` with their parity tests (433 passed).
- **Not run:** the full `ci-local.sh`, which the land runs (on the first commit it stopped at `ci_local_test.sh`, fixed in fix-up 1), and the tests of
  `ai-personas`, which uses `crew_decisions.py` and has no clone on Teo.
- **Left:** VF100 (the template's email filter is slow on one long line, before this too) and VF101 (what VF91c adds to Rust's half).
- **Skills:** ✅ tdd-skill, security-and-hardening, code-quality, plain-language, project-config. ⚠️ tdd-skill: the first timing test had no
  class whose marks are junk, so it could not see the hang.

## VF26: name this computer again from the app (2026-12-28, lane: V9)

- **What:** on a computer that takes an assistant from another one, *Your other computers* now offers the name field and **Save the
  name** once this computer is linked: after a join, after a join whose name was refused, and when Radio says it is linked
  already. The join form and its code go away. The sentence the app shows no longer ends in a terminal command.
- **How:** those two partial joins are answers, not failures. `dto::Joined` has `fleet` (null when it was linked already) and
  `unnamed` (why the name isn't saved). `voice radio join` turns them back into the same sentences and exit 1 (`joined_line`).
- **Not done on purpose:** a join on a linked computer renames nothing. The screen learns it is linked only from a join, so a card
  opened afresh still shows the join form, and *Join* there now leads to the name.
- **Who:** Teo's runner 4, run `awna-work/2026-12-28T194236-0500-r4`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, fix-up 1 (the screens' stand-in answers in the new shape), fix-up 2 (the test
  below), this record. Brief: `plans/briefs/VF26-name-this-computer-again.md`.
- **Red, then green:** eight card tests, two engine tests and one command-line test failed first.
- **Mutants:** 20 of 20 killed. One lived at first: a join that quietly renamed a linked computer went unseen, because the
  stand-in Radio had stopped listening. Fix-up 2's test sends a request of its own straight after, and kills it.
- **Run:** `ci-local.sh --tier touched`, all 20 steps, on fix-up 1. After fix-up 2, which changes one test: the pairing tests and
  clippy on `voice-api`. The full `ci-local.sh` has not run; the land runs it.
- **Security review** (Sonnet, on the change, 9 files, +291 -61; the fix-ups change only tests and came after it): nothing from this
  change. One low, there before and accepted: a name may hold `!`, which a shell expands inside the quotes of the
  command line's *Try again with* line; the person typed that name.
- **Verifier:** none; the spec says no.
- **Not verified:** the card in the real app, light and dark, and a real refused name. The look is owed under *Walks owed*.
- **Skills:** ✅ tdd-skill and security-and-hardening (the review's standards); ⚠️ frontend, design-guide and plain-language not loaded.

## VF21: Voice.app carries its licence notices, and a Radio pin bump is checked (2026-12-28, lane: V9)

- **What:** `scripts/third_party_notices.py` writes `THIRD-PARTY-NOTICES` from `cargo metadata` and the screens' installed
  packages, and `build-mac-app.sh` puts it in `Contents/Resources` with Voice's own `LICENSE`. `fetch-radio.sh` now takes
  Radio's `THIRD-PARTY-NOTICES` out of the pinned tarball too (v0.4.0 carries one) and refuses a tarball without it.
  `CONTRIBUTING.md` (*Moving to a newer Radio*) has the steps for a pin bump.
- **Decisions at pickup:** no new tool (`cargo about` would have to be installed on every Mac that builds); the same method as
  Radio's own release script. The screens' packages are covered too, since the app embeds them. The file is made at each
  build, never committed. A crate with no licence file is named with its licence and counted.
- **Today's file:** 267 crates and 51 packages, 2.6 MB. 19 ship no licence file, `awna-app-ui` and `radio-ui` among them (pnpm
  installs only their sub-folder, so their repository's `LICENSE` stays behind).
- **Who:** Teo's runner 2, run `awna-work/2026-12-28T193528-0500-r2`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, fix-ups 1 to 3, this record.
- **Red, then green:** the new test file, `fetch_radio_test.sh` and `build_mac_app_test.sh` failed first. 42 of 42 mutants killed.
- **Run:** the full `ci-local.sh` passed on the change. On fix-up 3, which with the two before it touches the script, two tests and
  two docs only: `third_party_notices`, `fetch_radio`, `build_mac_app`, `crew_install`, `ci_local` and the logger check, green.
- **Live:** `scripts/build-mac-app.sh` on fix-up 3, for one chip, with the real cargo, pnpm and Radio v0.4.0 download. The unpacked
  app holds both licences and both notices files, and `codesign --verify --deep --strict` passes. It was not installed.
- **Security review** (Sonnet, on the change, 13 files, +504 -27): nothing critical, high or medium. Four lows, all fixed in
  fix-up 1: a repository's `.git` folder could be read, a package name could be a path, a named licence file could replace the
  top one, and the pin steps ran the new code before saying to read it.
- **Verifier** (Fable, on the change): PASS-WITH-SHOULD-FIX, taken in fix-up 1. **Repeats** (Opus): fix-up 1 FAIL (a link to `.GIT`
  got past the check on a Mac's disk, and Vite adds code of its own), fixed in fix-up 2; fix-up 2 PASS-WITH-SHOULD-FIX (a build
  tool that is also a dependency lost its own), fixed in fix-up 3; fix-up 3 PASS.
- **Not done:** the gate does not run the script on the real lock file (card VF99). Radio's v0.4.0 was not rebuilt again; the
  VO16.6b2a record has that check. No universal build was run live, only in the test.

## VF98: the state lock and the panel room lock unlock when they are dropped (2026-12-28, lane: V9)

- **What:** `StateLock` (`builder/ingest/src/private.rs`) and `RoomLock` (`builder/panel-runner/src/room.rs`) unlock when dropped, as VF74's
  `RunLock` does. Both were freed only by closing the descriptor, so a child another thread was starting kept them until it ran its
  own program. For an assistant that could read as busy past the 300 ms second try; resuming a panel had no second try at all.
- **Who:** Teo's runner 3, run `awna-work/2026-12-28T095331-0500-r3`. Claude wrote it: Codex printed nothing in 60 seconds on Teo. No brief.
- **Commits:** the red tests, the fix, a fix-up to one test's comment, this record. They stack on VF74.
- **The 300 ms second try stays, and stays 300 ms.** A dropped lock no longer needs it: with it set to 0, the test that takes 2,000 locks
  beside starting children still passes. It still lets a caller wait for a holder about to finish, and for one whose process ended while it was
  starting a child, where nothing ran the unlock. So VF70's raise to 2 seconds is not needed.
- **The panel lock beside real children,** measured with a probe that is not in the repo: taken again straight after a drop, without the unlock it
  was refused 577 times in 10,000 beside `std` children and 803 beside ones from `builder/agent/src/spawn.rs`, so
  `POSIX_SPAWN_CLOEXEC_DEFAULT` does not close that window. With the unlock, 0 and 0.
- **Red, then green:** `a_dropped_state_lock_…` and `a_dropped_panel_lock_is_free_while_a_starting_child_holds_a_copy` failed on their
  assertions, each still busy. `a_refused_lock_is_tried_again_until_its_holder_ends` pins the second try. VF74's test child moved, unchanged but
  for `pub`, to `builder/ingest/tests/common/holding_child.rs`, which the three suites share.
- **Run on the final code:** `ci-local.sh --tier touched --base` VF74's tip, all passed (16 steps). The full gate has not run.
- **Mutants,** five of five killed: either unlock removed, the second try set to 0, either refusal ignored.
- **Security review** (Sonnet, on the first two commits, 6 files, +160 -75): nothing above low. The low, accepted: "a failed unlock still ends at
  the close" leaves out that a starting child could keep it a moment longer. An unlock of a live descriptor has no expected way to fail.
- **Verifier** (Fable, on the same two): PASS, three nits. One taken in the fix-up, which changes a comment only. Accepted: the second-try test could
  fail if its thread stopped for 300 ms inside one system call; a SAFETY comment there is easy to misread.
- **Not verified:** Linux, and a real process that ends while it is starting a child, which rests on reasoning.

## VF74: a weekly run unlocks its folder when it ends (2026-12-28, lane: V9)

- **What:** the weekly run's lock on Voice's folder is now a guard, `RunLock` in `builder/api/src/weekly.rs`, that unlocks when dropped.
  It was freed only by closing its descriptor, so a child another thread was starting kept the lock until that child ran its own
  program. The next check then found it held and did nothing, without a word. The app could skip a check the same way, not only the test.
- **Who:** Teo's runner 1, run `awna-work/2026-12-28T072053-0500-r1`. Claude wrote it: Codex does not start on Teo. No brief.
- **Commits:** the red tests, the fix, a test that the lock is held while a run works, two fix-ups to the test's child, this record.
- **The cause, measured on the old code** with real children starting: the lock outlived the finished call in 665 of 5,000 calls on an idle
  machine, and for up to 286 ms on an overloaded one. With applies and drafts run in turn, 4 of 10,000 calls were refused idle and 5,672
  overloaded (a tight loop, so one long hold is counted many times). The same probe on the fix: 0 and 0, on a much slower, busier
  machine, so not like for like; the two fork tests are the stronger proof. The probe is not in the repo.
- **What ties it to the red gates:** they failed in `approved_tick_settles_external_answer_and_reports_apply_then_save`, where the draft
  straight after the apply did nothing. The one captured failure printed nothing from Voice. The only other silent ways are failed file
  reads, just after the same files were read. That test was never seen to fail here: 48 runs of the whole suite on the old code,
  under load, were red only on the two new tests.
- **Red, then green:** `applying_…` and `drafting_releases_the_run_lock_while_a_starting_child_holds_a_copy` failed on their assertions,
  left 0, right 1. They run in a process of their own, so the child they fork copies no other test's descriptors.
- **Run on the final code:** `ci-local.sh --tier touched`, all passed (the weekly suite is 60 tests). The full gate has not run.
- **Mutants,** five of five killed: no unlock on drop, either guard dropped at once, a refused lock taken anyway, a test child that ends early.
  They ran before the second fix-up; the first was killed again after it.
- **Security review** (Sonnet, on the first three commits, 2 files, +166 -8): nothing above low. The low, a test helper that could signal a
  child it had already reaped, is fixed in the first fix-up.
- **Verifier** (Fable, on the same three): PASS-WITH-SHOULD-FIX, no must-fix. The evidence on the fixed code has since run (above), and the
  state lock and the panel's room lock, which have the same shape, are VF98 (https://trello.com/c/q9IF5m2X). Until VF98, a state lock held
  past its 300 ms grace can still turn that test red, but then with Voice's log line.
- **Verifier, repeat** (Opus, on the fix-ups and this record): PASS-WITH-SHOULD-FIX. A wrong count in this record, corrected. She ran a copy
  of the child's loop on a Mac: it ends when its parent is killed, and an early end is told from a stop.
- **Accepted:** nothing bounds the test child but its parent's life, so a later blocking lock left with it would hang the test;
  `VOICE_TEST_HOLDING_CHILD` set by hand makes the two tests fork inside the whole suite.
- **Not verified:** Linux, where the same unlock is documented but was not run.

## VF93: an address skipped on purpose no longer hides a real one that overlaps it (2026-12-28, lane: V9)

- **What:** the email check skips reserved domains, and in `z@w.test@…` the skipped address hid the one that starts in its domain.
  `counted` in `builder/ingest/src/anonymize/detect.rs` now looks once more, right after the skipped one's `@`, for both searches.
- **Only emails had the gap.** For ticket ids and private hosts the test that tries every start of every text of up to five
  pieces passed on the old code. One look is enough for an email, and it keeps a long line linear; the brief says why.
- **Who:** Teo's runner 3, run `awna-work/2026-12-28T205222-0500-r3`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, this record. Brief: `plans/briefs/VF93-skipped-email-overlap.md`.
- **Red, then green:** the every-start test for emails and two cases in `tests/anonymize_overlap.rs` failed on their assertions
  first. Six mutants, all killed; one (starting one character late) lived until a domain that starts with a hyphen was added.
- **Compared with the build before** (release builds, 400,000 random texts, with and without allowed phrases): nothing found
  before was lost, only `email` was added (217 texts), and an address reader without a regex agreed on every text.
- **Time** (measured, 1 MiB on one line, six shapes): no slower than before, 7 to 20 milliseconds each.
- **`ci-local.sh --tier touched`** on the change: all 16 steps passed. The full gate has not run; the land runs it.
- **Security review** (Sonnet, on the change, 5 files, +177 -11): nothing critical, high or medium, two lows. The brief spelled out a
  made-up address, shortened with this record. Accepted: with odd allowed phrases a text can name one kind fewer than before (`email`
  without `private host`), and it is still refused.
- **Verifier** (Fable, on the change): PASS, two nits. Her own oracles found no miss in about 200 million cases with allowed phrases and 5.4
  million through the whole check. Not taken: wider pieces in the committed test (she ran them, nothing found), and VF92's
  record calling this gap VF93's, which was true when written.
- **Older, seen by the Verifier, left as it is:** `a@b.co.test` with `test` allowed is refused, because `a@b.co` is left behind.
- **Not verified:** the file check where a replaced term sits right beside such an address, beyond the tests there were.
- **Skills:** ✅ tdd-skill, security-and-hardening; ⚠️ code-quality and plain-language not loaded.

## VF91c: the person's own patterns are found past formatting and line wraps (2026-12-28, lane: V9)

- **What:** a pattern in the person's list, such as `maple orchard`, is also found over a line wrap, in bold, or with a hidden
  character in it. VF91a's looser pattern runs beside the pattern as written (`anonymize/looser.rs`) in `voice anonymize`, the skill copy and its
  file names, and `voice check-text`. An allowed phrase quiets a looser hit only when one phrase holds all of it (VF92's rule).
- **`voice check-text` keeps its three copies.** The card asked to drop those no longer needed. None can go; the reasons are in
  `.ai/DECISIONS.md`. The first build dropped the one with single spaces with every test green, and both reviewers found what it lost:
  `ref > \d{4}` in `ref >  1234`. It is back, with a test.
- **Two gaps found on the way and closed:** a hidden character inside a number, a key or an email address hid it from the
  member's filters; and a filter part Voice can't loosen was silent, so the privacy check now names its field.
- **Who:** Teo's runner 5, run `awna-work/2026-12-28T194508-0500-r5`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, fix-ups 1 and 2, the docs, fix-up 3 (tests and wording), the first record, fix-ups 4 and 5 (tests only), one
  sentence of `.ai/DECISIONS.md`, this record. Fix-ups 4 and 5 are from Teo's runner 4, run `awna-work/2026-12-29T213610-0500-r4`.
- **Red, then green:** 8 of the 12 tests that `anonymize_looser.rs` had before the first commit failed until the pattern half was built; two of
  those 8 were mistakes in the tests. The filter half was built before its tests ran, so its proof is the mutants.
- **Mutants:** 36, all killed. They ran grouped in one gate call, on fix-up 2's code. An earlier round on fix-up 1 left four alive; fix-ups 2 and 3 added
  the tests that kill them: the fourth Verifier pass saw two mutants live with the tests before fix-up 3 and die with them. One more for
  fix-up 5: with the copy without hidden characters left out, the control-character address test fails.
- **Run on the final code:** `ci-local.sh --tier touched`, all 16 steps, on Teo; after it only this record changed. Two reds came before it, in
  steps the first run never reached: clippy, on a regex built in a loop in a test (seen by the VF93 run; fix-up 4), and
  `forwarded_control_email_is_withheld` in `voice-panel-runner` (fix-up 5).
- **What fix-up 5 is about:** the template's `secret` filter reads email addresses. A panel post that hides an address behind control
  characters now gets `email` and `secret`, as a post with the plain address did before this change. The test wanted `email` alone.
  No post the Verifier tried stops being withheld, but a label can change: a filter gives one answer per text, `secret` first, so a post with a private phrase and a
  disguised address now says `secret` where it said `private`, as with the plain address.
- **Security review** (Sonnet, on the change, 14 files, +910 -112): one high (the dropped copy, above) and one medium (two loops that took time in
  step with the square of a padded phrase), both fixed in fix-up 1. **Second** (Sonnet, on fix-up 1, 7 files, +143 -36): nothing critical, high or
  medium. **Third** (Sonnet, on fix-ups 2 to 4 and the docs, 6 files, +117 -21): no findings. Her one cost note was measured: hits padded
  to just under 1,024 bytes, repeated, take 5 ms for 260 KB in a release build, and the time grows with the length only.
- **Accepted lows:** 500 patterns of 1,000 bytes cost about 1.35 GB and 321 seconds to read in a debug build, and the list is the
  person's own. A pattern with an open end of its own (`maple(?:.*grove)?`) still takes time in step with the square of a long line, as it
  did on main.
- **Verifier** (Fable, on the change): FAIL, on the dropped copy and on a match that starts at an underscore after an allowed phrase. Both fixed.
- **Verifier, repeat** (Opus, on fix-up 1): PASS-WITH-SHOULD-FIX. A pattern with `\B` could still start between two underscores; fix-up 2
  looks from every character.
- **Verifier, third** (Opus, on fix-up 2 and the docs): PASS-WITH-SHOULD-FIX. Two tests did not pin what they name and two
  sentences were wrong; fixed in fix-up 3, which changes no code but a comment.
- **Verifier, fourth and fifth** (Opus, on fix-ups 3 and 4, then on fix-up 5): PASS-WITH-SHOULD-FIX, a sentence in `.ai/DECISIONS.md` and this record,
  both put right; then PASS.
- **Reports more than before, on purpose:** `**maple street**` with the pattern `maple street,?` and `maple street` allowed; and `maple ~ orchard`,
  which is what is left of a home folder between two words of a pattern.
- **Time** (release build of the first version, 64 KiB through the shared-text check): prose 29 ms with no patterns, 34 ms with 20, 137 ms with 500; a text of
  hidden characters 451 to 635 ms. Reading 20 patterns takes 11 ms, 500 takes 245 ms.
- **Not verified:** the full `ci-local.sh`, which the land runs; Linux; a real person's list.
- **For VF91b:** Python's half should also read each filter as written on a copy with the hidden characters taken out.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality, source-driven-development and plain-language not loaded.

## VF97: the updater's agent starts a copy that green keeps current (2026-12-28, lane: V9)

- **What:** the LaunchAgent starts `~/.local/state/voice/update/starter.sh`, not the main checkout's script, which nothing updates.
  `install-voice-updater.sh` puts its own neighbour there and names the checkout in `VOICE_UPDATE_REPO`. Green's updater
  replaces it, so a fix to how green is picked reaches the next run with the checkout left where it is.
- **A broken green copy can't cut off later fixes:** it becomes the starter only once it has fetched green, taken the lock and
  passed `bash -n` and a rehearsed start: in `/`, no arguments, launchd's environment, its own fetch, 300 seconds at most.
  Otherwise the old starter stays, the reason is in `rehearsal.log`, and the update goes on.
- **Who:** Teo's runner 3, run `awna-work/2026-12-28T023604-0500-r3`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, fix-up 1, fix-up 2, this record. Brief: `plans/briefs/VF97-updater-starts-from-its-own-copy.md`.
- **Red, then green:** four new cases in `voice_update_test.sh` and the changed ones in `install_voice_updater_test.sh` failed on
  their assertions first. The done-when is `starter_agent`. Every guard has a mutant that a test kills, but two: reading the running
  copy's hash early (a race no test can time), and the restored green's reflog flag.
- **Run on the final code:** `voice_update`, `install_voice_updater`, `ci_local`, `crew_install`, `build_mac_app` and `logger_check`,
  shellcheck and the logger check, all green. The full `ci-local.sh` has not run: a change to it makes the touched tier the
  whole gate, which the land runs.
- **Live,** in a throwaway home: the real installer, then the plist's own command with launchd's PATH in `/`, against the real origin
  (a dry run). Then, against a private mirror whose green was the first commit: one run made green's copy the starter, the next
  started from it and did nothing, and the checkout stayed on the old commit. Fix-up 2's wrapper reached the real origin over ssh.
- **Security review** (Sonnet, on the change, 7 files, +429 -39): nothing critical or high. One medium (the rehearsal passed an
  argument, which launchd does not) and two lows (inherited folder and environment, no time limit) are fixed in fix-up 1. Two
  lows accepted: the installer does not check that its neighbour is green (the brief's hand step now installs green), and
  overlapping runs can put an older starter back for one run.
- **Verifier** (Fable, on the change): PASS-WITH-SHOULD-FIX; a log that can't be written ended the run, fixed in fix-up 1.
- **Verifier, repeat** (Opus, on fix-up 1): PASS-WITH-SHOULD-FIX. A copy whose fetch brought no green passed on the old starter's,
  and a set trap outlived the alarm; both reproduced, both fixed in fix-up 2.
- **Verifier, third** (Opus, on fix-up 2): PASS, eight nits. Three were wording in the brief, corrected with this record. Accepted: putting a
  ref back can overwrite one a second run fetched in the same milliseconds, only after a refused rehearsal (git's empty old value on
  `update-ref` would close it); the time limit kills git without letting it remove a lock file; a second run by hand in the
  middle of a rehearsal can lend it green; a rehearsal outlives a killed run; a limit of 0 is no limit.
- **Accepted:** a refused copy is tried, fetched for and logged again on each run; green's reflog starts again at each rehearsal; the installer takes a subfolder of a checkout.
- **The limit of that promise** (Verifier at the land, Opus): green's own copy runs the rehearsal, so a green whose `renew_starter` is
  itself faulty could install a bad starter unrehearsed. Only the tests that run before green moves guard against that.
- **Not verified:** a real launchd start of the starter, a real build and install through it.
- **By hand, once per Mac that has the agent,** after green carries this: the brief's four commands. Until then nothing changes there.
- **Flightdeck:** FU.1249 (https://trello.com/c/JX82bNeO) finds the checkout by the new key, and should ship before that hand step.
  FU.1250 (https://trello.com/c/07NagdfP) has the same rehearsal gaps in Flightdeck's own updaters.
- **Skills:** ✅ tdd-skill, security-and-hardening; ⚠️ code-quality, source-driven-development and plain-language not loaded.

## VF96: no branch on origin can stand in for green in the updater (2026-12-27, lane: V9)

- **What:** `scripts/voice-update.sh` keeps its copies of green and `main` at `refs/voice-updater/green/main` and
  `refs/voice-updater/main`, and reads each once a run by its exact name. They sat in `refs/remotes/origin/`, where any
  ordinary fetch writes origin's branches. Green keeps a reflog, for Flightdeck's trailing-updater row.
- **Reproduced first,** in throwaway repositories with Apple's git 2.54.0: `green-main` when another fetch lands during the
  run; `Green-main` once the clone's refs are packed (the updater's own fetch exits 0 and leaves it); and, found at
  pickup, `Main` in place of the copy of `main` that the "green is on main" check reads, which stops updates.
- **Who:** Teo's runner 2, run `awna-work/2026-12-27T181749-0500-r2`. Claude wrote it: Codex does not start on Teo.
- **Commits:** the change, fix-up 1, fix-up 2, this record. Brief: `plans/briefs/VF96-green-out-of-branch-reach.md`.
- **Red, then green:** each of the three names on its own, the reflog and the full-name case fail against the old script. Every flag and
  ref name in the fetch, and `show-ref`, has a mutant that a test kills. `voice_update_test.sh` and the touched tier pass on the final code.
- **Verifier** (Fable, on the change): PASS-WITH-SHOULD-FIX. 32 combinations of 25 look-alike names, 0 broken; the old script
  broke in 19. Her should-fixes (a branch named `refs/green/main` while origin has no green; a comment) are fix-up 1.
- **Verifier, repeat** (Opus, on fix-up 1): PASS-WITH-SHOULD-FIX. Fix-up 1's wider pattern let `refs/green/Main` in, and `fetch.prune`
  drop the last green. Fix-up 2 is the edit she tested on both gits, with a test for each. No pass has run on fix-up 2 itself.
- **Security review** (Sonnet): on the change, nothing new, one older high (next line) and three older lows: two closed by fix-up 1; one
  accepted (two runs overlapping inside one fetch could mark a good green as failed until green moves). On both commits
  up to fix-up 1 (3 files, +164 -13): no findings. Fix-up 2 had no review of its own.
- **A Mac is covered only once its main checkout holds this change:** the LaunchAgent starts the checkout's copy, which nothing
  updates. VF97 (https://trello.com/c/RbG53PJh) has the step by hand and the lasting fix.
- **Live:** `--dry-run` against the real origin, in a throwaway clone, named green's commit. Origin has no branch of these names today.
- **Not verified:** a real build and install through the changed script; a disk that respects case.
- **Next:** Flightdeck's row reads the old name until FU.1240 (https://trello.com/c/A8mKPjg0); until then it stays silent for Voice.

## VF92: an allowed phrase no longer hides a private match that overlaps it (2026-12-26, lane: V2)

- **What:** `maple orchard|orchard budget` with `maple orchard` allowed read `maple orchard budget` as clean. A match that one
  allowed phrase holds is now looked into again: from each character start in it, and from its end, for the longest match
  there. A match is quiet only when ONE allowed phrase holds all of it. The rule is in `.ai/DECISIONS.md`.
- **Who:** Mimi's runner 2, run `awna-work/2026-12-26T125606-0500-r2` (its commits say V1), finished in run
  `awna-work/2026-12-26T150111-0500-r2`. Codex wrote it from `VF92-allowed-overlap.md` and `VF92-fixup-1.md`.
- **Commits:** the change, the decision, fix-up 1, this record.
- **Where:** `anonymize/overlap.rs` is new (`Allowed`, `Pattern`); `scan.rs` puts back only what reaches past, with the one
  character on each side that `\b` and `\B` look at; the built-in checks apply their exemptions after the search; an unbounded term is
  searched from every start. `voice check-text`, `voice anonymize` and the panel guard's `pattern_kind` share it.
- **Dependency:** `regex-automata` `=0.4.18` (MIT or Apache-2.0) is now named directly. It is `regex`'s own engine, by the same authors, and
  `Cargo.lock` already held that version, so nothing new is downloaded. Why: `regex` can't return the longest match.
- **Red, then green:** the card's case and each form in the brief. Ten mutants, all killed; one lived until a test with a later
  allowed phrase was added.
- **Security review** (Sonnet, on the change before fix-up 1): nothing critical, high or medium, two low. An exempt address
  (`a@example.com`) hides a real one that overlaps it where no allowed phrase is involved; older than this, and VF93's
  (https://trello.com/c/wPWPXBAJ). A `.*` pattern on one very long line is quadratic, below; accepted.
- **Verifier** (Fable, on `5e70b131`): FAIL, rightly. `maple|\b|-orchard-` with `maple-orchard` allowed read `maple-orchard-` as
  clean, because `find_iter` drops an empty match that touches the match before it. Fix-up 1 looks at a held match's end too.
- **Verifier, repeat** (Opus, on `db6006bb`): PASS, two notes on wording, both taken after it. Her oracle uses no regex engine: 72.9 million
  checks, 0 wrong, and it goes red without fix-up 1. End to end, 502,902 cases, 0 missed and 0 over-reported.
- **Security review, repeat** (Sonnet, on `db6006bb`, 14 files, +677 -77): no findings.
- **Compared with the build before:** 180,000 random cases, three seeds, against a slow search in Python: nothing found before was lost, and
  nothing missed or added. Some texts that are refused either way now name one kind fewer, or one more.
- **Time** (release build, measured): 957 KiB with 500 patterns takes 2.1 seconds, as before; many emails or allowed phrases on
  one line are much faster (999 KiB of emails: 9.2 seconds, now 0.1). The slow case is the person's own `.*` pattern beside an
  allowed phrase repeated on one line: 0.09 seconds at 63 KiB, 5.4 at 511 KiB (0.6 before). `voice check-text` stops at 64 KiB.

## VF90: the zero-matcher-steps test no longer fails by chance (2026-12-26, lane: V2)

- **Who:** V2 (Mimi, runner 2), run `awna-work/2026-12-26T075900-0500-r2`. Codex wrote the change from
  `plans/briefs/VF90-zero-steps-test-home.md`; Claude briefed, reviewed and measured. Commit `48c150fb` before its rebase.
- **Why it failed:** `test_unrelated_folder_takes_zero_matcher_steps` ran in a random temporary home, whose name is part of
  the fence and of the folder it compares. `~/straße` leaves `ra` as fixed letters, so a home that held `ra` ruled nothing
  out and the matcher rightly ran.
- **The change:** one test, no script. It runs with `HOME` set to the invented `/Users/sam`, as another test there does.
- **Red, then green:** under a temporary folder named `straq` it failed every time (315 steps), and passes now, there and
  with the default folder. Three mutants, all killed: `fixed_text` returning nothing, and each matcher's skip removed.
- **The other step-counting tests, checked:** many accents, equal pairs, NFC changes, steps count work, steps grow linearly,
  hub steps, hub slices, no cap or blow-up, and the two megabyte hub tests. All pass under `straq`, a name made of dashes and fold letters, and `notesfab`.
  Their bounds are upper limits with headroom, or both sides share the home, so a random name can't tip them.
- **What a chosen folder can still break, left as it is:** a `TMPDIR` of about 160 characters or more pushes folder names past
  the 200-character cut, and three tests then fail; one named after the fixtures' own words (`garden-…`) fails two filter
  tests; one under `/tmp` itself fails `test_tmp_link_requires_follow`, whose outside folder is then under the same link. None is
  random: a gate's own temporary folder has none of these.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `48c150fb`, 2 files, +47 -9): no findings. If a
  machine has a real `/Users/sam`, loading the map only looks at its metadata.
- **Verifier:** not run; a 12-line test change on no trigger path.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config, code-quality.

## VF91a: a filter finds its phrase when formatting or a line wrap breaks it (2026-12-26, lane: V1)

- **What:** `Filters::kind` and `Filters::lines` run each `personal` and `secret` filter as written, and again, when it requires a letter or names every character itself, as a looser pattern
  (`builder/ingest/src/filters/loose.rs`) on a plain copy of the text. The change is in the pattern, not the text, as VF77 asked. A table of
  examples (`tests/fixtures/loose_patterns.json`) says what each kind of pattern becomes; VF91b holds Python to the same table.
- **Who built it:** Codex, from `VF91a-filters-allow-formatting.md` and `VF91a-fixup-1.md` to `-4.md`; V1 briefed and reviewed.
- **Verifier, five passes:**
  1. Fable, on the first build: FAIL, rightly. The gap crossed blank lines, headings, list items and table cells; number shapes read the plain copy, where a tab is a space;
     and names such as `credit_card` were found.
  2. Opus, on fix-up 1: PASS-WITH-SHOULD-FIX, four should-fixes, closed in fix-up 2.
  3. Opus, on fix-up 2: PASS-WITH-SHOULD-FIX. Nothing lost over 636,000 runs. Three should-fixes, closed in fix-up 3: one `#` branch took the line break from every branch
     of a group (the fix-up 2 brief asked for that, and was too wide), phone filters still read a table row, and `24/7 clinic` was lost over a line break.
  4. Opus, on fix-up 3: PASS-WITH-SHOULD-FIX. Two should-fixes, closed in fix-up 4: a phone filter with an optional `x` or `tel` part read a table row, and `\B#` after a gap was never found.
  5. Opus, on fix-up 4: PASS-WITH-SHOULD-FIX, nothing lost over 621,960 checks. A group with one branch of digits lost its looser form, and a `\b` before a group with a `#` branch brought back the
     fault of pass 3. Both corrected after her pass, each with a test, in a few lines; the rest is under *Accepted limits*.
- **Security review** (sub-tasks, on the first build, then on `624145be..` fix-up 2: 7 files, 752 lines added): nothing critical or high in either. Fix-up 1 took the first one's three mediums. The
  second has two lows, accepted: text with accents, CJK or emoji is read more slowly, in step with its length (2 MiB with the template took 2.4 s, against 1.0 s for the filters as written); and a second wrapped
  phrase that starts at the end of a line with a hit is not listed on its own line, though the text is still refused.
- **Left for VF91c:** saying so when an alternative has no looser form (`check-text`'s help and the privacy check).
- **Accepted limits:** a very long filter takes much memory to compile (measured: 445 MB for 52 KB, 882 MB for 104 KB; past about 150 KB the filter as written is refused first). No hidden character inside a word that a
  bracket class starts (`[Mm]aple`). A heading can still join when something optional comes before the `#`, or the `#` is in a class.
  A filter whose only word is optional (`(?:maple )?\d+`) runs only as written. Under a bare flag (`(?i)maple|\d{3}[ -]\d{3}`), or inside a group with a word branch, a number branch also reads the plain copy,
  so it can report a row of a table.
- **Chosen on purpose:** a slash between two words (`x-ray/results`) and an underscore (`credit_card`) are not a gap, because neither can be told from a path or a name in
  code, and the privacy check stops a save on one finding. A hyphen is (`credit-card`). A gap crosses one line break, never a blank line. Digit shapes, keys, email addresses and a filter of digits alone are, but for that case,
  read only as they are written, so a hidden character inside one still hides it, as before.
- **Counted** (`voice privacy-check`, `main`'s build against this one): 1,279 public files, 589 findings became 600, none lost. Two real member folders: 869 became 872, and 3 stayed 3 (counts only).
- **Timed** (release build, the template's filters, 64 KiB): prose 1.3 ms, a run of hyphens or stars 0.6 ms, `maple` with a tail of hidden characters 60 ms.
- **Verified:** `voice-ingest` (411, on `main` with VF92), `voice-panel-runner` and `voice-grow` (537), fmt and clippy, then the full `ci-local.sh` as it landed.
- **Skills:** ✅ tdd-skill, security-and-hardening, code-quality, plain-language, project-config.

## VF77: `voice check-text` prints only the kinds of private detail in a text (2026-12-26, lane: V1)

- **What:** a text on stdin, at most 64 KiB, checked with the panel guard's checks and the anonymizer's rules, shared
  and not copied; `--model-check` also asks the assistant's own model server. The exits and the reasons are in
  `.ai/DECISIONS.md`, under this date.
- **Commits:** the command, then fix-ups 1 (the security review), 2 (the first Verifier pass), 3 to 7 (the repeat passes) and
  8 (V1's own probe), 9 (the seventh Verifier pass) and 10 (wording, V1 directly).
  The review and the first pass read `e1e7f1bf` and `e8161c33`, the same commits before the rebase onto VF90.
- **Who built it:** Codex, from `VF77-check-text.md` and `VF77-fixup-1.md` to `VF77-fixup-9.md`.
- **Security review** (sub-task, on `e1e7f1bf`, 11 files, 1,003 lines added): nothing critical or high, four medium, five low.
  Fixed in fix-up 1: control characters, forms cut at 8,000 characters, a missing private list read as clean, a long text
  a model server could cut short, private markers inside a line. Put in the command's help: an allowed phrase passes, `--help`
  exits 0, text given as an argument is echoed. Accepted: a repeated key in the model's answer takes the last value, which
  is no worse than a model that answers `false`, and never clears a rules finding.
- **Verifier** (Fable, on `e8161c33`): PASS-WITH-SHOULD-FIX. One hole, closed in fix-up 2: a JSON-escaped control character
  beside a second hidden character gets a phrase past the member's own filters. Her nit that a text with nothing visible
  reads as clean is taken too. Her other nit, that 8 KiB counts bytes and not the model's tokens, is accepted: a server
  with a very small window could still cut the text, and nothing here can see that.
- **Verifier, repeat** (Opus, on `1626d456`): PASS-WITH-SHOULD-FIX, no text, match or term in any output. Two holes for
  fix-up 3: a hidden separator between words beside a hidden character inside one, and JSON's `\b` and `\f`.
- **Verifier, third pass** (Opus, on `4f9fbe22`): FAIL, rightly. A plain line wrap inside a phrase from the member's own
  filters read as clean, and always had. Fix-up 4 has the filters read each form with single spaces too, reads a hidden
  character alone between words as a space, and gives the panel guard back its own reader, which fix-up 3 had changed.
- **Verifier, fourth pass** (Opus, on `7db0d0e2`): FAIL, rightly. A phrase wrapped inside a quoted reply, and one written
  with a curly apostrophe, read as clean. Fix-up 5 gives the filters one reading for all ordinary writing, undoes line
  wraps for every check (V1's own probe: a phone number wrapped after its hyphen was missed), brings back a form fix-up 4
  had dropped, and says in the help and in `.ai/DECISIONS.md` what exit 0 promises.
- **Verifier, fifth pass** (Opus, on `61b77967`): FAIL, rightly. Fix-up 5's reading had taken the place of fix-up 4's, so a
  filter with its own mark in it (the shipped `patient #4`) was lost across a line wrap. Fix-up 6 adds readings and
  replaces none, reads typographic hyphens as plain ones, and reads a hyphen at a wrap both dropped and kept.
- **Verifier, sixth pass** (Opus, on `3099ddfe`): FAIL. Nothing found at `7db0d0e2` was lost over 5,000 inputs, but Markdown
  emphasis beside a filter's own mark (`**Patient** #4`) reads as clean, and 14 inputs with a curly apostrophe beside a hidden
  character, found at `61b77967`, are missed. Fix-up 7 adds a reading that takes off markup and keeps a filter's own marks, reads
  curly marks as plain ones in every copy and a JSON line break as a line break, and the help now gives a closed list.
- **V1's probe of that list** (each listed spelling, one at a time, against every kind of phrase) found one more hole: the
  person's own `patterns` never got the extra readings, so one broken by a line wrap or a bold word read as clean. Fix-up 8
  gives them the same readings as the member's filters.
- **Verifier, seventh pass** (Opus, on `5476d177`): FAIL. No loss over 2,200 random inputs, no text in any output, and every
  listed spelling found on its own; but combinations beside a pattern's own marks, and a hidden character at a hyphenated wrap,
  are missed, so the help promised too much. Fix-up 9 closes the wrap in code and makes the help say what is true: the copies
  undo common formatting and can be got past. **Why not one more copy:** seven checks each found one more combination.
  The general fix, in the patterns and not the text, is VF91's, with every case found here on its card.
- **Verifier, eighth pass** (Opus, on `2bc177ea`): FAIL on one false sentence and nothing in the code: about 12,350 inputs, no
  listed formatting missed, no loss, no leak. The decision said an allowed phrase quiets only its own list; it also quiets the
  built-in checks that run with it. Fix-up 10 corrects that sentence and the help, and tells a caller about the slowest text.
- **Verifier, ninth pass** (Opus, on `67bee083`, the wording only): PASS-WITH-SHOULD-FIX. The decision now says which checks
  read the allowed list and which don't.
- **Accepted, so exit 0 does not cover it.** A pattern with a `#`, `/`, `\`, `-` or `_` of its own, when one of those marks
  stands where it has a space (`x-ray/results`), or when markup touches that mark (`**x**-ray results`, `c\# lessons`), or when
  its own mark is `*`, `|`, `~`, `>` or a backtick and markup is added anywhere in it. A mark between two digits (`plan 9/2024`). Against the member's filters and the person's own patterns: two hidden characters that Voice treats
  alike, one between words and one inside a word (U+200B and U+200C, or `\b` and `\u0007`); full-width letters; and marks
  outside the list in `filter_reading`, such as a bracket, a quotation mark or `==` between the words. For every
  check: a word broken without a hyphen; a different spelling; HTML between the words; markup inside a number or an
  email address; and, a hidden
  character outside the shared list, between words or inside one (U+2800, U+FFF9 to U+FFFB, U+1BCA0, U+E0080).
- **Accepted the other way:** an allowed phrase with a mark, a curly apostrophe or two spaces in it can be reported, because a copy
  changes the text and not the phrase; an allowed phrase never quiets the member's filters. Code with `\b` or `\f` in it can be reported as holding a path, and words that only meet over
  a paragraph break or a list item can be reported as a phrase. Numbers set apart by extra spaces, or a quoted column of them, can be
  reported as a phone number, because they can't be told from one.
- **Left for VF91** (https://trello.com/c/8FbefzT9): every other reader of a member's filters, the privacy check and the panel
  guard included, still misses a phrase that a line wrap breaks.
- **Left for VF92** (https://trello.com/c/LaB7B0l1): an allowed phrase can hide a longer hit of the same pattern that overlaps it (`mask` in `scan.rs`), on `main`
  before this and shared by `voice anonymize`.
- **Compared with the older builds:** 1,500 random disguises of 18 phrases, then 900 and 600 with the person's own
  patterns added: nothing that `61b77967`, `8cad65c6`, fix-up 7 or fix-up 8 found was lost. A 64 KiB text takes 0.04 seconds in a release build. The slowest one found (hidden characters,
  escapes, curly marks and wraps mixed) takes about 5, and up to 90 in a debug build on a busy machine, so a caller needs a time limit.
- **One kind for each filter reading:** a text with both a personal and a secret phrase can be reported as `secret` alone,
  because the member's filters give one answer for a text, as in the panel guard. The exit is 3 either way.
- **Verified:** `voice-ingest`, `voice-panel-runner` and `voice-api` whole; the command's own tests, the fake model server's
  cases included; and the full `ci-local.sh` as this landed. Eight of nine mutants killed at fix-up 1. Every missed case
  the later passes found failed as a test before its fix. Some checked forms cover for each other, so taking one out may
  fail no test.
- **Not verified:** a real model server; the panic hook (no text was found that causes a crash); a side-by-side run
  against `voice anonymize`.
- **Skills:** ✅ tdd-skill, security-and-hardening, code-quality, plain-language, project-config.

## VF34: the runtime fence walk takes the load's guards and follow rule (2026-12-16, lane: V9; finished 2026-12-26, lane: V2)

- **Why:** `fenced_forms` re-walked each fence's parent with `walk_resolve(raw.parent, ())`, no guards and no
  `follow` rule, so a folder swapped for a link after the load was followed and the walk could `lstat` inside another
  fence (invented: `["~/vd", "~/hop/x/f"]`, then `~/hop` a link to `~/vd`: an `lstat` of `~/vd/x`).
- **Direction chosen at pickup:** option 1 of the card, the load's guards and follow rule in the runtime walk, failing
  closed (the fence's form becomes the root, which fences everything). Option 2 (an `O_NOFOLLOW` and `dir_fd` walk)
  was not taken; the load-time full-path `lstat` race the card also names is **not** closed by this slice.
- **What:** `scripts/crew_decisions.py`: `follow_rule` is lifted out of `refuse_fence_links` unchanged and shared;
  `runtime_fence_forms` walks each parent with the other fences' lexical forms, the resolved forms walked so far and
  (fix-up 1) the resolved forms the load kept on the map (`_load_fence_forms`) as guards, and the follow rule; an
  unfollowed link, a blocked walk, a fenced home, or (fix-up 1) a walk that looked inside a fence adds the root form.
  `OSError` and `ValueError` still propagate, as before.
- **Commits:** (V9's, rebased) the brief, tests and code; fix-up 1; this record. (V2's) fix-ups 2 and 3, with this record.
- **Who built it:** Claude-direct. Codex started from the brief `plans/briefs/VF34-runtime-fence-walk-guards.md` but
  her tool host timed out (`gRPC code-mode host timed out`) before she read it, and she changed nothing.
- **Tests first:** the card's scenario and the unfollowed-link test were red on their assertions before the code
  (`lstat` of `~/vd` and `~/vd/x`; no root form); the followed-link control passed before and after. Fix-up 1's
  longer-fence test was red on its assertion against `45b6723` and green after.
- **Verified (Teo, under load):** `tests.crew_decisions_test.FenceLinks` 94 passed on `45b6723` and 96 on `17d1ed5`
  (1 skipped each). Mutations with `mutate-check.sh`, all killed: no guards, no follow rule, never failing closed, an
  unfollowed link not blocked, no load-forms guards, load forms not saved, no looked check. The no-guards mutant
  survived the first three tests, which is why fix-up 1 adds the `follow: ["~"]` variant.
  The whole `crew_decisions_test` module and `ci-local.sh` were not run to the end in this run.
- **Security review** (sub-task, on `45b6723`): no critical or high. One medium, fixed in `17d1ed5`: a shorter
  fence's guards lacked longer fences' resolved forms and the runtime walk had no looked check, so a link swapped
  inside a follow folder could `lstat` inside a longer fence's real folder. Lows accepted: `OSError` propagates (every
  caller traced fails closed or propagates, none reads it as not fenced; unchanged); `follow_rule` calls `Path.cwd()`
  though every follow value is absolute or `~/` (unchanged from the load); the walk starts from `raw` not `lexical`
  (equal once `..` is refused); the forms are cached after the first call (unchanged).
- **Verifier:** Fable on `45b6723`, PASS-WITH-SHOULD-FIX. S1 (the guards unpinned) is fix-up 1's `follow: ["~"]`
  test; S2 (a linked home, a later fence guarded only by its lexical spelling) is closed by fix-up 1's load-forms
  guards. Nits left as they are: `OSError` propagates, the cache, `raw` versus `lexical`, no `mac_alias` re-check
  at runtime. Fix-up 1 adds 41 lines in files she saw, so her pass holds.
- **Rebased on 2026-12-26** (V2, Mimi, run `awna-work/2026-12-26T044919-0500-r2`) onto `05df5c74`, which had gained VF32, VF37,
  VF84, VF87 and VF88 in the same file. The one conflict was this record.
- **Fix-up 2, a test, not the walk:** VF48's `test_real_path_stored_spelling_matches_a_link_parent_fence` had been red since
  VF34's first commit, unseen because only `FenceLinks` had been run to the end. Its map fenced a folder behind a link that no follow folder allows, which every load refuses, so no assistant could run with it.
  The test now follows the link, passes the load's own check, and also asserts that the runtime walk refuses what the load
  refuses. No script here or in `ai-personas` uses a map that skipped the load's check (read by the Verifier).
- **Fix-up 3, two looks both reviewers found:** the walk to the home folder was guarded by the fences as written only, so a
  home swapped for a link into a fence's real folder was looked at inside, and nothing failed closed; `main` had no home walk,
  so this look was new. And a fence's walk did not count its own real folder as a guard. Both walks now take every form the load
  kept, and a look on the way to home counts too. Codex wrote both fix-ups; two of three new tests were red first. Six
  mutants, all killed, two of them only after a plain-dict case was added to the first two tests.
- **On the real map of the assistant that runs here:** old and new gave the same forms, and no root form (counts and a hash only).
- **Second security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `366feb00`, 4 files): nothing above low. The new low
  and the own-fence low are fix-up 3. Accepted, all older than this slice: a fence whose own link was moved after the load can still be
  looked at inside in its new place, before the walk fails closed, since that place is not yet known; a fence folder itself replaced by a
  link after the load is not noticed until the next load; and an error on the way to a fence can name its parent folder.
- **Verifier, second pass** (Opus, at `366feb00`): PASS-WITH-SHOULD-FIX, all three taken in fix-up 3. On 16,000 invented maps the
  load refused the same ones, with the same looks, as `main`; the 4,373 that loaded gave the same forms as `main`.
- **Verifier, delta pass** (Opus, at `b4746d93`): PASS-WITH-SHOULD-FIX; the should-fix was two wrong sentences in this record, now
  corrected. On 6,869 loaded maps the forms equalled `main`'s, and after random swaps the walk looked inside a fence's
  load-time folder in 0 of 4,574 (`main`: 276). Accepted: the walk to home is a new place that can raise when a folder above home
  becomes a file after the load (callers fail closed), and a plain dict, which only tests pass, has fewer guards.
- **Verified:** the whole `crew_decisions_test.py` (431 run, 1 skipped, none failed).

## VF89: a file opened by a fixed name inside a checked folder is checked too (2026-12-26, lane: V1)

- **Who:** V1 (Mimi, runner 1), run `awna-work/2026-12-26T044328-0500-r1`. Codex wrote the tests and the change in seven
  dispatches from `plans/briefs/VF89-fixed-names-inside-a-checked-folder.md`; Claude reproduced, briefed and reviewed.
- **Why:** found by VF37's security review. `claudeai --export <folder>` checked the folder against the fences, then opened
  `conversations.json` inside it by name. When that name was a link into a fenced folder, the fenced file was read.
- **It was wider than the card.** Reproduced on `05df5c74` with invented files: `claudeai titles` and `mine` wrote the fenced text to
  `--out`; `record` and `sources mark` copied the fenced file's lines into the state folder; `similar`, `pending`,
  `sources review`, `documents --sources`, a live source's look at earlier corpora, and `privacy-check` read it.
  `privacy-check` also walked a fence inside its folder and printed a fenced file's name.
- **The change** (`scripts/crew_decisions.py`; red tests `c00075e2`, change `dacf6a57`, fix-up 1 `85f64327` and `bdc12d32`): each of
  those opens now goes through `refuse_fenced_path` first (exit 4, `refusing: fenced`), and `privacy-check` refuses a folder that
  holds a fence. A link to an unfenced file still works, and nothing changes for a member with no compartments,
  except that the export's `files:` count leaves links out.
- **Every other fixed-name open, checked** (the card asked for the list):
  - Already checked: `live.jsonl` in `sources mine`, `core-check` and `core-import` files, each `queue.md`, each transcript.
  - Refuse links themselves: `facets.json`, `decisions.md`, the taste files.
  - Read before any fence is known, so not checked: `member.json`, `private.json` and the compartments file.
  - Writes: each replaces the name in its checked folder, and never follows a link on the file.
  - Outside this script: `slack_mine.py` and `crew_personas.py` take no member and know no fences. The Rust `voice` refuses
    a member with compartments.
- **Dependency intake:** none.
- **Verified:** 6 new tests: five red first, on their own assertion or killed by the sandbox tripwire, and one control. The whole file (429 tests) passes on
  Python 3.12 and 3.9. ai-personas' tests pass against this branch. One mutant per added check, and five that move a
  check after the read: all killed. Two more that only reorder lines are equivalent.
- **Real set-up:** a yes/no script on this Mac's own member found none of the default files fenced and no fence in the member
  folder, so no daily command is newly refused.
- **Security review** (sub-task, Opus, `git diff origin/main...HEAD` at `dacf6a57`, 3 files, +193 -3): nothing the diff adds. One medium
  and two lows that were already on main, all three fixed in fix-up 1: `privacy-check` read through a tracked folder
  replaced by a link into a fence; a `.git` linked into a fence; the export listing looked at what other links point to.
- **Verifier** (Fable, at `dacf6a57`): PASS-WITH-SHOULD-FIX. Taken: the same `privacy-check` gaps, its check running after a look at the
  linked `member.json`, and a tripwire test that pins the order. Accepted: a fence whose own name is the state folder's
  plus `-live`, `-autonomous` or `-decisions` now refuses those default files too, since the matcher compares dashed names and
  fails closed, as it did for an explicit `--log`. Also accepted: `sources mine` can finish one source and then
  refuse at the next, and a link swapped between the check and the read is still followed, as elsewhere in the file.
- **Verifier, repeat pass** (Opus, at `bdc12d32`): PASS-WITH-SHOULD-FIX. Nothing fenced was printed in about 35 invented folders. Taken: the
  two clone cases also run under the tripwire, which kills two order mutants she found alive. Accepted, and listed in the
  brief: git can still find a fenced repo through a parent folder's `.git`, a `.git` file, or a linked `index`; it prints
  nothing from it. A mutant that lets git open the linked `.git` before the refusal is not caught by a test. `privacy-check`
  on 400 files takes about 0.1 s longer (her measurement). No third pass: the last change adds five test lines.
- **Found on the way:** `test_unrelated_folder_takes_zero_matcher_steps` fails when the random temp folder's name happens to start
  like its `straße` fence. It is on main too, and is its own card, VF90 `dfF4qHJ9`.
- **First land:** the full gate passed on Mimi on `05df5c74`, ai-personas' tests included, but VF34 landed while it ran and this
  records file conflicted. Rebased onto `95372570` with both entries kept; every other commit's patch is unchanged (the
  commit names above are from before the rebase). VF34 changes how a fence is resolved, which these checks call, so on the
  combined code the whole file (437 tests, Python 3.12 and 3.9), the mutants and ai-personas' tests ran again: all as before.
- **Not verified:** Linux, a case-sensitive disk, and a real claude.ai export.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config, flightdeck; ⚠️ code-quality through the briefs and reviews.

## Ejatf1sT: the gate also runs ai-personas' tests (2026-12-25, lane: V2)

- **Who:** V2 (Mimi, runner 2), run `awna-work/2026-12-25T211558-0500-r2`. Codex wrote the tests and the change in four
  dispatches from `plans/briefs/Ejatf1sT-personas-tests-in-the-gate.md`; Claude briefed, reviewed and measured.
- **Why:** `ai-personas` imports `scripts/crew_decisions.py`. A change here (`bcb01ff`) left three of its tests red for two days,
  because this gate never ran them.
- **The change** (`scripts/ci-local.sh`): the full tier runs that repo's `scripts/ci.sh` with `VOICE_DIR` set to the
  checkout under test, after the Rust checks, and fails with its exit code. The touched tier does so when a `scripts/crew_*.py`
  file changed. The checkout is `AI_PERSONAS_DIR`, or the folder beside the main checkout, so linked worktrees find it
  too. A missing one, or one another account owns, prints one line and the gate goes on. The gate prints the commit it judged.
- **Where it really runs:** only on a machine that has the checkout. The five Voice lands before this one were all gated on
  such a Mac, but a gate that another host takes prints the skip line and passes. The nightly `verify-main.sh`, on the Mac
  that has the checkout, is the backstop, within a day.
- **Red, then green:** case 1 failed on its own assertion first. Nine mutants killed on the first commit.
- **Replayed:** the touched gate, with `crew_decisions.py` changed by a comment and `ai-personas` as it was just before its own fix,
  ran every step before it green, then exited 1 on two of the tests that had been red. The three tests there that need a
  built `voice` pass with this branch's.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `92a75e98`, 5 files, +208 -3): no critical or high.
  Taken: the ownership check, the judged-commit line and the row in `.ai/SECURITY.md`. Accepted: `verify-main.sh` judges the
  sibling as it stands (the printed commit and "uncommitted changes" show when that is the cause); its output goes to
  the local log only; a relative `AI_PERSONAS_DIR` resolves against the repo root; a remote slot's neighbouring folder is
  the same account's.
- **Verifier** (Fable, at `92a75e98`): PASS-WITH-SHOULD-FIX, 15 of 17 mutants killed. Taken: the vacuous half of case 7 and the
  judged-commit line. Accepted: a checkout backed by a bare repo looks beside the bare repo (`AI_PERSONAS_DIR` covers it),
  `--list` now needs a git checkout, and the step's place in the touched tier is not pinned by a test.
- **Verifier, second pass** (Opus, at `75f4b198`): PASS-WITH-SHOULD-FIX, 18 of 20 mutants caught. Taken: a failed
  `git status` read as clean (now "changes unknown"), the status call wrote the other checkout's index, and the security
  row said more than the code does. The folder-owner half of the ownership check has no test, because it needs root; it
  was checked by reading, and the row says so.
- **No third pass:** the last fix-up adds about 14 lines in files she read, with a red test first.
- **Not verified:** `verify-main.sh` end to end with the new step, and a git older than 2.31.
- **Skills:** ✅ tdd-skill, security-and-hardening, code-quality, project-config, plain-language.

## VF87: `pending` does less for each folder and each transcript (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 1), run `awna-work/2026-12-25T201432-0500-r1`. Codex wrote the tests and the change in four
  dispatches from `plans/briefs/VF87-pending-does-less-per-folder.md`; Claude measured, briefed and reviewed.
- **The change** (`scripts/crew_decisions.py`; red tests `620ac42d`, change `0234b82d`, fix-up 2 `9f3c92c7`):
  - A folder name that lacks text every match must hold is ruled out before the two fence matchers run. Only a letter that no
    single dash can stand for counts as such text, so the shortcut can't say "not fenced" where the matcher would not.
  - The transcripts folder is resolved once per call, and each folder in it is then checked by its own name.
  - An attended session is read only up to its entrypoint. A headless one is parsed in full only when a line calls an ask tool.
  - The table of characters that fold or decompose skips blocks of 256 that nothing changes.
- **The card's profile named the fence only.** Without the profiler, parsing 390 MB of recent transcripts was the largest part
  (1.6 of 3.4 s), and none of the 130 held an ask.
- **Measured** (processor time, 5,590 folders, 10,270 files, load 13 to 17, old and new in turn): at background priority
  17.6 to 19.8 s before and 7.2 to 8.6 s after; at normal priority 3.4 s and 1.5 s. A 240-hour window went from 47 s to 5 s.
- **Same answers:** on this Mac's real history old and new printed the same 23 lines for a 240-hour window and wrote the same
  seen file, byte for byte, and `folders --json` is the same.
- **Dependency intake:** none.
- **Verified:** 20 new tests, seven of the first 17 red first on their own assertion. The whole file passes on Python 3.12 and
  3.9. 29 mutants: 27 killed, five of them only after fix-up 2; of the two left, one builds the same table and the other only
  parses more. Old and new matchers agreed on millions of random names, by three separate scripts.
- **Security review** (sub-task, Opus, `git diff origin/main...HEAD` at `0234b82d`, 3 files, +574 -42): nothing critical, high or
  medium. One low, fixed: a transcripts link pointed into a fence during the call got a folder there listed; the
  folder that was checked is now the one listed. One low, accepted: a tool name written by hand with a JSON escape is no
  longer seen. Claude Code writes none, and whoever can edit a transcript can leave the ask out.
- **Verifier** (Fable, at `0234b82d`): PASS-WITH-SHOULD-FIX. Both should-fixes were missing tests, added in fix-up 2: a fence
  written through a followed link, and an attended session read whole. A malformed line after the
  entrypoint used to end the call; it is now skipped when no line of its session names an ask tool.
- **Verifier, delta pass** (Opus, at `9527b88a`): PASS, three nits. The sentence above is corrected. Accepted: the list of folder
  names itself is still read through the path as given, as before; and a transcripts link moved during the call to a place
  that lacks a listed file ends the call with an error.
- **Not verified:** a day of the scheduled job without a 120 s stop, which needs the computer that runs it to have this
  version. Nothing ran on Linux or a case-sensitive disk.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality through the brief and the review.

## VF88: an answer to a job run's question is reported, and a day log keeps its compartment (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 2), run `awna-work/2026-12-25T172710-0500-r2`. Codex wrote the tests and the change in three
  dispatches from `plans/briefs/VF88-answers-and-day-logs.md`; Claude briefed, reviewed and measured.
- **The change** (`scripts/crew_decisions.py`): `pending` also reports an answer to a question whose header says
  `job run <job>/<run> (Autonomous on)`, with a null `session` and the `run`. `record` files a day log under
  `<state_dir>/autonomous/<compartment>/` in that compartment, where it used to make up a project from the path.
- **Why by path, not a new flag:** the callers already pass the day log as `--work`, so none has to change.
- **What is refused:** a day-log folder that names a fenced project (exit 4), or no known compartment (exit 2). Nothing is
  written either way.
- **Red, then green:** 17 new tests. Fifteen mutants, all killed in the end: one lived at first (the check of the plain
  name), and a fence on a hidden folder, which only that check catches, now has its own case.
- **On real files, with a scratch log and seen file:** the new code prints the same session answers and open questions as
  the old, and adds 13 older answers to job runs' questions; a second call prints nothing.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `393b3e6d`, 4 files, +327 -3): one medium, taken:
  a project fenced inside the hub, or by a name with a dot or underscore, could be recorded under its own name. Of three
  low, the run's shape is now fixed to `<job>/<run>`, and the other two were in the private skill's wording, taken there.
- **Verifier** (Fable, at `393b3e6d`): PASS-WITH-SHOULD-FIX. The should-fix was a sentence in the private repo. She tried 36
  ways through the compartment wall and none got through. Nits left: a folder named for a project the hub routes elsewhere
  keeps its own `p:` name (`pending` never gives a run such a name), and a folder that is itself a link files under
  its target.
- **No second pass:** the fix-up is under 30 added lines in the three files she read, covered by its own tests and mutants.
- **Not verified:** a run of the assistant itself on the new events, and a case-sensitive disk.
- **Skills:** ✅ tdd-skill, security-and-hardening, code-quality, project-config.

## KT3V.4: on a Mac, a saved credential stays in its own pipe (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 1), run `awna-work/2026-12-25T153523-0500-r1`. Codex wrote the tests in one dispatch from
  `plans/briefs/KT3V.4-keychain-own-pipe.md`; Claude briefed, pinned, wrote the documents and reviewed.
- **The change** (`3462307d` red spec, `60a6a51a` pin and documents): `awna-keystore` 0.1.0 to 0.2.2 in
  `builder/save/Cargo.toml`. It starts `/usr/bin/security` through `awna-run` 0.4.0: under the start lock, holding only
  its own three descriptors. No product code changed. This ends the limit VF78b, VF85 and VF86 left open.
- **Red, then green** (`builder/save/tests/keychain_inheritance.rs`, a stand-in for `security`, never the real Keychain):
  load and save beside another child, `git` beside `security`, and a GitHub call's connection beside `security`. On 0.1.0
  all four fail (118 s); on 0.2.2 all pass (4 s). On 0.2.1, which has only the lock, the connection test alone fails, so
  the tests hold both halves of the fix (all measured).
- **`Cargo.lock` holds `awna-run` 0.4.0 twice:** Cargo tells git packages apart by tag, and the kit's keystore brings the
  same commit (`33a0244a`) under its own. Both copies share one start lock on a Mac (one `_awna_run_start_lock_v1` in the
  test binary, by `nm`). `cargo update` also moved five unrelated packages' edges; they were put back.
- **The value limit:** Voice's own is 1,024 bytes, on save and on load, under both the old macOS limit and the new one.
- **Moved:** VF86's `socket` hook, to `builder/test-support/socket_window.rs`, shared by both socket tests.
- **Dependency intake:** the kit's own package, already a dependency; no package new to the tree.
- **The real `security`:** a read and a delete of an item that doesn't exist, through a throwaway test, both right.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `60a6a51a`, 8 files, +409 -67): two low, both
  wording in `.ai/SECURITY.md`, both taken: what else waits on a locked keychain, and what clippy doesn't refuse.
- **Verifier** (Fable, at `60a6a51a`): PASS, no should-fix. She reran the tests on all three versions, then on 0.2.2
  nine times in a row and as three copies at once, on a busy machine, with no failure. Four nits: two are the wording above. Two are left: the
  connection test would hang if Voice never connected at all, and the `git` test alone doesn't prove the shared lock (the
  load and save tests do).
- **Second pass** (Opus, on this record and the wording): PASS-WITH-SHOULD-FIX, taken: a build or the weekly learning also
  holds its lock while the keychain waits.
- **Not verified:** the installed app, a real save, a locked keychain's prompt, and Linux and Windows beyond the
  type check of the package.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality through the brief and the review.

## VF86, the fix: a child Voice starts on a Mac no longer keeps one of Voice's connections (2026-12-25, lane: V2)

- **Who:** V2 (Mimi, runner 2), run `awna-work/2026-12-25T141901-0500-r2`. Codex wrote the test and the test repair in two
  dispatches from `plans/briefs/VF86-sockets-stay-with-voice.md`; Claude briefed, pinned, wrote the documents and reviewed.
- **The change** (`ff61e3e7` red spec, `11b51d4d` pin, `694b1aa8` test repair): `awna-run` 0.3.0 to 0.4.0 (KT1.1i) in the four
  manifests that name it. On a Mac each child marks every descriptor above its own three close-on-exec before it becomes
  the new program. No product code changed.
- **What a person gets:** a model server of their own that serves one connection at a time answers the next question at
  once, whatever else Voice started beside the first.
- **Red, then green:** the new test asks such a server twice through `SelfHosted::check` and starts a 60 s child in the
  first call's gap. On 0.3.0 the second question ran into its 15 s limit; on 0.4.0 the test takes 0.01 s (measured).
- **The pipe tests had gone hollow, and are repaired:** VF78b's and VF85's tests start a neighbour through `awna-run`, which
  now drops the pipe itself. With either of the reader's two pipes made outside the lock, the test still passed (measured).
  The neighbour is now a stand-in for a copy older than 0.4.0: it takes the shared lock and passes on what it inherited.
- **No clippy rule against bare sockets or `UnixStream::pair`:** the child drops them, whoever made them (VF85's open point).
- **What 0.4.0 changes for Voice** (read in its changelog and checked by grep here): a child starts through `fork`, so a lock
  Voice has just let go of can look held for a moment. The state lock already tries again for 300 ms for this reason; the
  weekly learning lock skips to its next check, and a panel's lock would say it is busy; both need a start in the
  lock holder's process at the moment it lets go, and both are accepted. Voice passes no descriptor on purpose, and neither ignores nor reaps children globally.
- **Still outside `awna-run`:** the keychain's `security` child (KT3V.4 `dGGEGy7V`, which should now take
  `awna-keystore` 0.2.2). `.ai/SECURITY.md` keeps that limit and drops the rest.
- **Dependency intake:** the kit's own package, already a dependency; `Cargo.lock` holds the tag's commit `33a0244a`. No new package.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `497209b0`, 11 files, +268 -31): two low, both in the
  security text, both taken: `security` can also catch another child's pipe, and could read or write what it caught.
- **Verifier** (Fable, at `497209b0`): PASS, no should-fix. She saw the new test fail on 0.3.0 on its last assertion (15.00 s) and
  pass on 0.4.0, and killed 5 of 5 mutants: each reader pipe, the `git` start and both starts in the folder check. With the
  old neighbour put back, both reader mutants pass again. A start works under each sandbox profile Voice ships, and with
  SIGCHLD ignored. Two wording nits taken. One left: if the child in the new test can't start, the message doesn't say why.
- **Not verified:** the installed app, a real Claude Code child beside a real model server, a real keychain prompt, and Linux
  (0.4.0's new step is macOS only).
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality through the brief and the review.

## VF86: a child Voice starts on a Mac can keep one of Voice's connections open: measured, the fix is `awna-run`'s (2026-12-25, lane: V2)

- **Who:** V2 (Mimi, runner 2), run `awna-work/2026-12-25T092018-0500-r2`. No code changed. The measurement was a throwaway
  test, written by Claude and removed; its source and logs are in `~/.local/state/flightdeck-lane-v/vf86/` on Mimi.
- **The question:** VF85's Verifier read that sockets are outside `awna-run`'s start lock, and nobody had reproduced it.
- **How:** the test replaced `socket` and `accept`, as `builder/test-support/pipe_window.rs` does for `pipe`, and started a
  6 s child through `awna_run::spawn` inside the gap. `lsof` confirmed the child held the socket, except in the 503 case,
  where it ran after the child had ended: there the timing and the run with the fix show it. Each case also ran with no child. Built on `4120ba29` (`awna-run` 0.2.0; 0.3.0 changes only pipes).

| What Voice does | What it got | When the other end saw it close |
|---|---|---|
| Asks a model server, which answers | the answer, in 1 ms | 6,001 ms late |
| Asks a model server, which stays silent (1 s limit) | the timeout, at 1,002 ms | 4,999 ms late |
| **Asks a server that serves one kept-open connection at a time, twice** | **the second answer after 6,010 ms, not 1 ms** | when the child ended |
| Asks Flight for its status | the answer, at once | 6,012 ms late; Flight reads one line and doesn't wait for it |
| Asks Radio (`hello`) | the answer, at once | on time: the client shuts its writing side down before it closes |
| The proxy refuses a host (403) | the refusal, at once | on time |
| The proxy is full (503, the 17th connection) | the refusal's first line (when was not timed) | 6,020 ms late: this path, like the proxy's other early exits, drops the socket without a shutdown |
| The proxy's tunnel; `stop` with a client connected | everything, at once | on time |
| The proxy stops | at once | its old port still accepts a connection until the child ends (whether anything answers was not tested) |

- **What a person would see:** nothing, except with a model server of their own. If it takes one kept-open connection at a
  time, the next reply waits for the unrelated child (measured). If it works on one request at a time, a call that timed
  out keeps it busy until the child ends, because closing the connection is the only way Voice cancels, so the retry waits
  (read, not tested). The wait lasts as long as the child, or anything it leaves running: 15 minutes for a Claude Code call,
  no limit for `git`. I know of no common server of the first kind; `mlx_lm.server`'s source, read today and not run,
  takes connections in parallel.
- **How rare:** without stretching the gap, 0 of 3,000 child starts hit it beside 1,903 connections. The control, a loop that
  only opens sockets, gave 60 of 3,000 beside 386,987.
- **The fix, tried:** the child marks every descriptor past its own three before it becomes the new program. Every
  model-server and proxy case then matched its run with no child, and the loop gave 0 of 3,000 (beside 901,149 sockets).
  The Flight, Radio and tunnel cases were not run with it. It belongs in `awna-run`, where it covers `ureq`'s own
  connections too, so it is filed as KT1.1i (`bh4G8hlf`). A lock is the wrong tool here: held while a
  connection opens, it would hold up every start.
- **Next, once KT1.1i's tag is out:** pin it in the four manifests that name `awna-run` (agent, api, ingest, save), and
  add the one-at-a-time server as the red-then-green test. Clippy then needs no rule against bare sockets. Take the limit
  out of `.ai/SECURITY.md` only when KT3V.4 (`dGGEGy7V`) is in too: the keychain's `security` child starts outside `awna-run`.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `822ea28e`, 3 records files): one medium, that the
  sandbox consequence was understated, and four low; all taken.
- **Verifier** (Fable, at `822ea28e`, from the logs, nothing rerun): PASS-WITH-SHOULD-FIX. Every number matches its log and the
  method is sound; her five should-fixes and the nits are in this text and on the KT1.1i card.
- **Not verified:** a real Claude Code child, a real model server, the hosted and GitHub calls (read: the same `ureq`
  client), and the installed app.
- **Skills:** ✅ debugging-and-error-recovery (reproduced before deciding), security-and-hardening; ⚠️ tdd-skill (the red case is
  measured, the test waits for the fix).

## VF85: the history reader's answer is no longer lost when an assistant starts beside it (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 1), run `awna-work/2026-12-25T080232-0500-r1`. Codex wrote the test and the change in two
  dispatches from `plans/briefs/VF85-reader-pipes.md`; Claude briefed, pinned and reviewed.
- **The change** (`d9a251cb` red spec and pin, `f05d8549`): the history reader makes its own two pipes, which VF78b's one
  start lock didn't cover. A Claude Code child started at that moment held the reader's output open, and Voice said its
  reader stopped unexpectedly, though it had finished. Both pipes now come from `awna_run::pipe()` (KT1.1h), which makes
  them under the lock. The reader's own start is unchanged: `POSIX_SPAWN_CLOEXEC_DEFAULT` already gives it only its three
  descriptors.
- **The guard:** clippy now refuses `std::io::pipe` and `libc::pipe` outside tests, as it does a bare start.
- **Still outside the lock:** the keychain's `security` child, until `awna-keystore` 0.2.1 (KT3V.4 `dGGEGy7V`), and sockets,
  which macOS also marks in a second step (VF86 `vwsvY5Hf`: read, not reproduced).
- **Dependency intake:** `awna-run` 0.2.0 to 0.3.0, the kit's own package, already a dependency; `Cargo.lock` holds the tag's
  commit `5703b642`. No new package.
- **Verified:** red first, on its own assertion: the reader answered only after a 30 s child beside it had ended. Then green. 4
  of 4 mutants killed: either pipe alone put back turns the test red, and clippy refuses each of the two bare pipes. The
  reader's sandbox, protocol and command-line tests pass, and clippy passes on the code only Linux compiles.
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `bd902c48`, 12 files): nothing to fix. One
  note, accepted: a history read now waits its turn too, so a child whose start is stuck in the system holds it up, as it
  already does every other start.
- **Verifier** (Fable, at `bd902c48`): PASS-WITH-SHOULD-FIX. She put each pipe back alone and saw the test go red. Her should-fix,
  that sockets are outside the lock too, is in the wording here and in `.ai/PROJECT.md`, and filed as VF86.
- **Limits of the guard, accepted:** clippy names `std::io::pipe` and `libc::pipe`. The reader's pipes swapped for a
  `UnixStream::pair` would pass it and the test; the Linux-only code uses that call, so VF86 decides whether to refuse it.
- **Not verified:** the installed app, and a real reader beside a real Claude Code child. The fault was found by reading and
  has not been seen in the app.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality through the brief and the review.

## VF84: `pending` skips an old transcript before working out where it belongs (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 2), run `awna-work/2026-12-25T033349-0500-r2`. Codex wrote the code and the tests from
  `plans/briefs/VF84-pending-skips-old-files-first.md`; Claude measured, briefed and reviewed.
- **The change** (`f93944db`, tests in `0067fdb0`): in a folder that passed the fence check, a regular file older than the
  window is skipped on its own age, once its name is checked against the fences. A link still gets the whole check. A
  folder is refused on its name first, then on its resolved path, without naming its compartment a second time. Declared
  folders, folder prefixes and a fence key's clusters are worked out once.
- **Why it was slow only for the scheduled job:** macOS runs a background job on its slow cores. The same call on `main` took
  7 to 8 s at normal priority and 40 to 47 s under `taskpolicy -b`, which matches the processor time the card measured.
- **Measured** (5,607 folders, `taskpolicy -b`, load average 12 to 20): before 40.3 and 46.2 s; after 23.8 and 20.0 s, with
  processor time down from 38 to 41 s to 18 to 20 s. The aim was under 30 s. Time still grows with the number of
  folders, about half as fast.
- **Same answers:** on this Mac's real history old and new printed the same 11 lines for a 240-hour window, byte for byte, and
  `folders --json` gave the same row for all 5,607 folders.
- **Not taken from the card:** `key_producers` and `fence_encodings` were already kept, so they were left alone.
- **Dependency intake:** none.
- **Verified:** each new test red first, on its own assertion; `tests/crew_decisions_test.py` in full on Python 3.12 and 3.9.
  13 mutants: 10 killed at once; the other three showed missing tests, added in fix-up 2, which kill them.
- **Security review** (sub-task, Opus, `git diff origin/main...HEAD` at `f93944db`, 3 files, +340 -27): nothing critical, high or
  medium. She ran old and new on 1,500 random trees: same output, and no path looked at that the old code didn't. One low,
  accepted: a folder's resolved path is used for all its files, so someone who swaps that folder for a link during the scan
  gets one look at a fenced file's age, never its content, and it takes the person's own write access.
- **Verifier** (Fable, at `0067fdb0`): PASS-WITH-SHOULD-FIX. Old and new gave the same output and exit code over 16 argument
  sets on four invented trees, and the new code looked at nothing the old one didn't. Her should-fix, a test for a relative
  transcripts folder, and two nits on the tests are in fix-up 3 (`334eaa75`). Accepted: when a declared folder's parent can't be
  searched, one contrived setup that used to stop with an error now ends normally; no test holds a file that vanishes mid-scan.
- **Verifier, delta pass** (Opus, at `30a4d2ab`): PASS-WITH-SHOULD-FIX, one wrong sentence in this record, corrected here.
- **Rebased over VF78b**, code unchanged: `f93944db` is now `660a6e96`, `0067fdb0` is `11e306f7`, `334eaa75` is `d43ddc2d` and
  `30a4d2ab` is `84b7d9fb`.
- **Not verified:** a day of the scheduled job without a 120 s stop. It can only be read a day after the computer that runs it
  has this version. Nothing ran on Linux or a case-sensitive disk.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ code-quality through the brief and the review.

## VF78b: a child started beside another one no longer costs Voice its answer (2026-12-25, lane: V1)

- **Who:** V1 (Mimi, runner 1), run `awna-work/2026-12-25T033350-0500-r1`. Codex wrote the tests and the change in four
  dispatches from `plans/briefs/VF78b-one-start-lock.md`; Claude briefed, pinned and reviewed.
- **The change** (`59d4f591` red specs, `ef199a73`, `9621b76f` and `23499771` fix-ups): on a Mac, a child that another thread starts at the wrong moment inherits
  the pipe another child writes to (VF78a's record has the cause). `awna-run` 0.2.0 holds one lock around every start made
  through it, so every child Voice's code starts now goes that way: `tmutil` under `awna_run::run`, with the same 2
  seconds, and the 15 other bare starts (`git`, the openers, Radio's own command, `scutil`, `PlistBuddy`) through
  `awna_run::spawn`, each with the program, arguments, environment and output it had.
- **The guard:** clippy refuses `Command::spawn`, `output` and `status` outside tests (`clippy.toml`, and a `deny` at the top
  of every crate, which `tests/ci_local_test.sh` checks). Run before the change, it named exactly those 16 starts.
- **Still outside the lock:** the history reader, which makes its own pipes (VF85 `T49S2TBs`, after KT1.1h `OhJvE2vE` on the
  kit's board), and the keychain's `security` child, until `awna-keystore` 0.2.1 (KT3V.4 `dGGEGy7V`).
- **Dependency intake:** `awna-run` 0.1.0 to 0.2.0, the kit's own package, already a dependency; `Cargo.lock` holds the tag's
  commit `7ff382f3`. `voice-save`, `voice-ingest` and `voice-api` now name it too. No new package.
- **Verified:** red first, all four: a finished run ended `Unfinished`, and three `git` calls answered only after a 30 s child
  beside them had ended. Then green. With `pipe()` paused 2 ms, the sign-in suite is green 8 of 8 in each build (29 and 36
  tests; it was 0 of 6 before, VF78a), and red in 1 of 3 runs with only `tmutil` put back. 6 of 6 mutants killed, one of them the
  guard's. The guard also passes on the code only Linux compiles (`--target x86_64-unknown-linux-gnu`).
- **Security review** (sub-task, Sonnet, `git diff origin/main...HEAD` at `ef199a73`, 43 files, +508 -103): nothing critical,
  high or medium; one low, accepted: `git` is started by name with `PATH` set, so its start waits on an extra pipe while it
  holds the lock. If the keychain's `security` child took that pipe and then waited on a password window, every start would
  wait with it. Before, only that `git` call did. KT3V.4 puts `security` under the same lock, which ends it. Her other point,
  that the guard doesn't name the `libc` calls, is accepted: the two places that use them are known.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX. Taken in fix-up 1: a new crate could leave the guard out, so
  a test checks every crate root; and the backup test's witness could fail on a busy Mac. Her
  other nits, accepted: the 2 seconds for `tmutil` start once it is started, so waiting for its turn comes on top; `tmutil`'s
  group is also killed when it ends by itself; no gate step lints the Linux code, where this fault can't happen.
- **Verifier, delta passes** (Opus): PASS-WITH-SHOULD-FIX at `9621b76f`: that test sat in `voice-core`, which the touched gate
  tier doesn't run for a change to another crate. Fix-up 2 moves it to `tests/ci_local_test.sh`, which both tiers run. Then PASS
  at `23499771`. Two nits accepted: an `allow` that names several lints at once gets past the check, and a comment in
  `scripts/ci-local.sh` doesn't name it. Also accepted: on a very busy Mac the backup test can pass without testing the race.
- **Not verified:** the installed app, and two assistants answering at once with a real model.
- **Skills:** ✅ tdd-skill, security-and-hardening, flightdeck; ⚠️ code-quality and project-config through the brief and the
  gate script, not loaded; the rest don't apply (no user-facing text or screen).

## VF83: an assistant answers in other apps' panels only once you turn it on, up to a number of turns a day (2026-12-24, lane: V2)

- **Who:** V2 (Mimi, runner 2), run `awna-work/2026-12-24T223621-0500-r2`. Codex wrote the specs and the code from
  `plans/briefs/VF83-other-apps-panels-switch.md`; Claude briefed, added two specs and reviewed.
- **The change** (`05bc67e1` red specs, `1fbdd143`, `3bd4714b` fix-up 1): each assistant has a switch, off until the person chooses,
  and a number of turns a day, 20 unless changed (V-Q46, both parts a). The turns are counted on the ledger under the step
  `guest-panel-turn` and checked again under the assistant's lock. The Assistants page shows the switch, the number, today's
  turns, whether it is answering now, and what it missed and why; the first request before any choice is a notice there.
  `voice other-panels show` and `set` show and change the switch, the number and today's turns in a terminal. "Already working" names such a turn. The permission text is version 4.
- **What the person will notice after updating:** every assistant asks for permission once more, and until then Voice
  doesn't read, build or draft for it, nor test or apply a change in the weekly job. One thing goes on: practice answers
  already given are still kept (`weekly.rs`, as before). And seats in other apps' panels wait for the switch.
- **Dependency intake:** none.
- **Verified:** red first, each on its own assertion (10 in `seat_watch`, 2 in `step_use`, committed as red; 10 in the
  command's and 41 on the screen, as Codex reported them before the code);
  then green: `voice-core`, `-agent`, `-panel-runner`, `-api`, `-cli` and `-app` in full, and 1,001 screen tests. 19 mutants over 18 claims, all killed, one of
  them on a subscription sign-in.
- **Security review** (sub-task, Opus, `git diff origin/main...HEAD` at `1fbdd143`, 46 files, +2,056 -53): nothing critical, high or medium;
  five lows. Taken in fix-up 1: a choice outlived the permission it was made under, so an assistant made again under an old
  name answered at once; the record of missed rounds refused new ones when full; two sentences in the security model.
  Accepted, and written there: the page sends the switch and the number together from a read up to 5 s old, or older while its reads fail, so it can put back a choice just changed in a terminal.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, seven, six taken in fix-up 1: tests for permission withdrawn during a
  turn and for a panic, a count shown when the ledger can't be read, the used-up line after midnight, a typed number lost
  by the switch, and focus. Accepted: a turn that is turned off while the model answers was paid for, and the page doesn't say so.
- **Verifier, delta pass** (Opus): PASS at `3bd4714b`, nothing to fix; she broke the new tests ten ways and all were caught. Her nit,
  accepted: no test holds that saving the number ends the edit.
- **Planning miss:** the brief first left out the command line, which this repo pairs with every app command. Codex
  exempted the two commands from that test; the review caught it, and the command was built instead (section A7).
- **Limits:** what was missed is kept in memory only. The command line can't see that the app is answering, so it still says
  "already working". Nobody has measured how many turns a usual panel takes; if real ones reach 20, the card asks for the count.
- **Not verified:** the installed app, a real model's turn, a real midnight, a second running copy of Voice, a screen reader.
- **Skills:** ✅ tdd-skill, security-and-hardening, project-config; ⚠️ frontend, tabler-ui, code-quality through Codex's brief and
  the review; ❌ plain-language, design-guide not loaded.

## RU2.4: assistants answer the seats other apps give them (2026-12-24, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-24T145421-0500-r1`. Built by Claude directly from
  `plans/briefs/RU2.4-seats-in-other-apps-panels.md`: one probe showed Codex's tool host still times out.
- **The change (`b0b4f12e`, fix-up 1 `a6a1aac9`, and fix-up 2 with this record):** while Voice runs, window open or not, it
  looks every 5 s for deliberations on this computer that seat one of its assistants, and takes each open round's turn
  once. A turn that fails or is withheld is left to the convener's step. Voice registers its assistants when it starts, so
  another app can seat them. Its own panels' rooms are never answered.
- **Decided at pickup:** the plan asked whether Radio needs a "turns waiting" op. No: on the v0.4.0 daemon with 302 rooms a
  look took 1.2 ms (median of 50), and 1.7 ms with 10 of them open (measured, `b0b4f12e`).
- **Dependency intake:** none.
- **Verified:** red first (17 of 19 end-to-end tests failed with a watcher that found nothing), then green: `seat_watch` 29,
  `voice-panel-runner` 198, `voice-app` 45, clippy; `voice-api` in full before the reviews. 37 mutants on `seat_watch`: 32
  killed. The five that live: a turn that panics counts as tried; two rooms on equal rounds; a seat that posted between
  the look and the read; a counted post by no seat, which Radio never lists; and paging, which has its own test since.
- **Live, on the installed v0.4.0 daemon in a scratch home** (a throwaway harness, not committed; the answers came from the
  tests' Claude substitute). At `b0b4f12e`: another app convened, the person's post reached the brief, a failed turn left
  the round to the convener's step, and the panel ended agreed in three rounds. On fix-up 2's code: a `text` panel whose
  other seats were a person and one named with an instruction; the name was only inside fences.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `b0b4f12e`, 24 files, +1281 -109): nothing critical or high,
  two mediums, eight lows. Taken in fix-up 1: another app's seat names no longer reach the instructions or a fence's label;
  a reopened panel's room is written down before Radio opens it; a damaged panel's rooms are left alone; an answer to a
  round that ended is dropped; *Forget* is told before the post; busy means busy only before the model is asked. Accepted
  and written in the security model: no daily limit on a Claude subscription, and no off switch or notice yet (VF83).
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, six should-fixes. Taken in fix-up 1, beside the above: a panel Radio
  couldn't read is tried three times, a shared computer registers none, and most of the missing tests. Accepted: the
  daemon runs are by hand, as for Voice's own panels; the start's loop is held only by a source check; more than six
  assistants at once, and permission withdrawn between the two checks, have no test.
- **Verifier, delta pass** (Opus, at `a6a1aac9`): PASS-WITH-SHOULD-FIX, one should-fix, taken in fix-up 2: a stray file or a
  panel that never opened made every room with a name of Voice's making count as Voice's. Accepted: a turn the person
  posts between two reads milliseconds apart is shown as a post of theirs.
- **Verifier, second delta pass** (Opus, at `86ac99aa`): PASS, five nits. Accepted: a panel reopened by an unreleased build
  before fix-up 1 that then loses its `convene.json` isn't known as Voice's; damage in the moment between the look and the
  turn costs that seat one round in silence; a doubt is said once per room until Voice restarts.
- **Rebased onto VF78a's `main`** (2026-12-25 UTC, run `awna-work/2026-12-24T195059-0500-r1`): the code is unchanged, and only this
  file conflicted. **Verifier** (Opus, at `afd4b57f`): PASS. Her nit, accepted: until VF78b lands, a Claude Code run that VF78a's
  cause ends early uses up that round's turn, and the round is left to the convener's step.
- **Land 1 went red, and rightly:** the slice needs Radio's `list_rooms`, and the command line's own stand-in Radio
  (`builder/cli/tests/radio.rs`) didn't offer it, so `send` and `take` read it as an older Radio. Fix-up 3 adds the op to
  the stand-in (Codex; 14 of 14 in that suite). The installed v0.4.0 daemon has it. Missed because no check before
  the land ran `voice-cli`.
- **Limits:** the brief has the room's title only, at most 120 characters, since Radio has no field for a background. One
  slow answer delays the next look, up to ten minutes.
- **Left:** VF83 (`6cS2ONxP`): the person sees, limits and can turn off these turns. Seats on other Macs are VO16.8.
- **Not verified:** the installed app with its window closed, and a real model's turn. RU5.1's walk covers both.
- **Skills:** ✅ tdd-skill; ✅ project-config, from the repo's own files; ⚠️ security-and-hardening through the review only;
  ⚠️ plain-language and code-quality by the repo's own patterns, not loaded; the rest don't apply.

## VF78a: the sign-in tests say why they failed (2026-12-24, lane: V2)

- **What landed:** every assertion on a status's `ready`, `can_sign_in` or `can_sign_in_with_subscription` in
  `builder/api/tests/claude_sign_in.rs` prints the whole status when it fails (52 assertions). Tests only. Brief:
  `plans/briefs/VF78a-sign-in-tests-say-why.md`. Codex wrote it.
- **Why:** `already_signed_in_never_starts_login_and_releases_the_slot` failed once in a full gate and said nothing.
- **The cause, found here and fixed in VF78b:** macOS has no `pipe2`, so Rust makes a pipe and sets close-on-exec in a second
  step. A child that another thread starts in between inherits the write end. The Claude Code run whose pipe it is then ends
  `Unfinished`, one second after its own child exited, and its output is dropped. Voice says Claude Code didn't start. In
  this suite the neighbours are the other tests' logins, and `tmutil`, which Voice starts itself for each new profile.
- **Not the cause:** the stub being written just before it runs. On this Mac a script starts while another process still
  holds it open for writing.
- **Measured** with `pipe()` interposed to pause 2 ms, which makes the rare window wide: the suite was green 0 of 6 as it
  is, 1 of 6 with a lock around the start in `awna-run`, 0 of 3 with only `tmutil` moved to `awna-run`, and 8 of 8 with
  both. The fix needs both, so it waits for an `awna-run` release (KT1.1f on the kit's board).
- **Verified:** both builds green (29 and 36 tests); with the interposer the original assertion fails again and prints
  "Claude Code is on this computer but didn't start"; all 52 conditions compared before and after by a script, unchanged.
- **Security review:** of the slice's whole diff (3 files, 115 lines added, 52 removed): no findings. A status can't hold a
  key, an address or a real home path. No Verifier: tests only, and no trigger path.
- **Not fixed yet:** the suite can still fail this way until VF78b, now with its reason. In the app, two assistants answering
  at once can lose an answer the same way.

## VF82: the person is told when a post of theirs is left out of a panel (2026-12-24, lane: V2)

- **Who:** V2 (Mimi), run `awna-work/2026-12-24T132351-0500-r2`. Built by Claude directly from
  `plans/briefs/VF82-the-person-is-told-what-was-left-out.md`: one probe showed Codex's tool host still times out.
- **The change (`14634c49`, fix-up 1 `f9879d5d`, fix-up 2 `df131cef`):** when a round starts with posts of the person left
  out of a brief, one line says how many and what kind of detail they had, never the detail, once for each post. The
  panel screen (`PanelDetail.leftOut`) and `voice panel status` show the same sentence over the whole panel. A post made
  after a finished panel's last briefs, in any room the panel ran in, is in the next round when a new direction opens it
  again.
- **Departures and choices:** of the card's "say so, or show that post in the new round", it shows it. Each turn's note
  keeps the newest message it could read in every room of the panel (`seen_before`), so every room is read each round. An
  answer that came after the panel ended no longer counts as having taken the posts in.
- **Dependency intake:** none.
- **Verified:** red first on the assertions, then green: `voice-panel-runner` 197 tests, `voice-api` `panels` 19, `voice-cli`
  `panel` 11, the screens 950, the type check, clippy. 42 mutant runs: after new tests and two simplifications, one lives, an
  empty answer noted as unread, which no brief shows.
- **Live, on the installed v0.4.0 daemon in a scratch home** (`voice` built with the tests' features; the answers came from
  the tests' Claude substitute): a post with a path and a clean one, sent while round 1 was being answered, gave the line
  once, at round 2, and `voice panel status` repeated it. Posts made in the first room after the panel had finished, and
  again after it had been opened a second time, were each in the next round's briefs and in no later one.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `14634c49`, 20 files, +730 -69): nothing above low, four
  lows. Taken: unknown kinds in a damaged note are said once; the security model names the earlier rooms; the stated
  limit was too narrow, and fix-up 1 removes it. Accepted: every post is checked again each round, as RU2.3 does.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, one should-fix, taken in fix-up 1: a post in an older room was lost
  once a newer room had had a turn. Accepted: two posts of one kind, left out in two rounds, give two equal lines.
- **Verifier, delta pass** (Opus, at `f9879d5d`): PASS-WITH-SHOULD-FIX, one should-fix, taken in fix-up 2: the newest posts went
  by room, not by when they were sent. Accepted: a panel with a room of over 5,000 messages can't go on.
- **Verifier, second delta pass** (Opus, at `df131cef`): PASS, two nits. The decision's wording is fixed with this record.
  Accepted: if the computer's clock goes back between posts, and more than 8 KiB of them wait, the newest can be the one cut.
- **Seen, not changed:** the filters every assistant starts with call an email address a secret too, so such a post is said
  to have "an email address and something that looks like a password or key", as a withheld answer's is.
- **Not verified:** the sentence in the app's own window, and a real model's panel. RU5.1's walk covers the panel.
- **Skills:** ✅ tdd-skill; ✅ project-config; ✅ security-and-hardening, through the review; ⚠️ plain-language, frontend and
  code-quality by the repo's own patterns, not loaded; the rest don't apply.

## RU2.3: what the person posts in a panel's room reaches each seat (2026-12-24, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-24T112800-0500-r1`. Built by Claude directly from
  `plans/briefs/RU2.3-the-persons-interjection-reaches-each-seat.md`: one probe showed Codex's tool host still times out.
- **The change (`3b1a48bf`, fix-up 1 `2c121279`, and fix-up 2 with this record):** a seat's next brief shows what the person
  posted in the room since the brief its last turn answered, in the room's order, under their name and computer, in a
  fence labelled *the person in the room*. `make_brief`'s `steers` now says whose words each one is. A post with a private
  detail is left out with the reason, and so are older posts past 8 KiB, with how many. Nothing the person posts is a turn
  or a vote.
- **Departures and choices:** "since the seat's last turn" is counted from that turn's brief, not its number in the room: a
  post that lands while the assistants answer is older than some of their turns and would be lost. `notes.jsonl` keeps the
  number (`seen`) for turns Radio counted. A private detail leaves the post out and doesn't stop the panel, since Radio
  keeps the post for good. Only author kind `human` counts, the person at this computer.
- **Dependency intake:** none.
- **Verified:** red first on the assertions, then green: `voice-panel-runner` 183 tests, clippy on every target. 29 mutants:
  28 killed; the one that lives changes nothing (`take_while` has already stopped).
- **Live, on the installed v0.4.0 daemon in a scratch home** (a throwaway harness, not committed, on `3b1a48bf`'s code; the
  answers came from the tests' Claude substitute): two posts sent as the person while round 1 was being answered took
  numbers 1 and 2, below both seats' turns. Both round 2 briefs held the first, under its name and computer, and said the
  second, which held an address, was left out. The panel still ended agreed in two rounds.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `3b1a48bf`, 12 files, +442 -13): nothing above low, four
  lows. Taken in fix-up 1: a rule about how a text starts missed the body behind the name line; the guard ran once a seat
  instead of once a round; the security model now says the 8 KiB leaves the fences out. Accepted: this computer's name in
  Radio goes to the model provider, because the card asks for it; the security model says so.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, two should-fixes and three nits. Taken in fix-up 1: tests for an
  answer that failed and one Radio can't read. Recorded as a limit: a post after a finished panel's last briefs reaches
  nobody, even when the panel is opened again.
- **Verifier, delta pass** (Opus, at `2c121279`): PASS, five nits, all taken in fix-up 2 (two tests and wording).
- **Left:** the person isn't told when a post of theirs is left out: VF82 (`fQtWVmGw`).
- **Not verified:** a post typed on Radio's screen in the installed app reaching a real model's brief. RU5.1's walk covers it.
- **Skills:** ✅ tdd-skill; ✅ security-and-hardening; ✅ project-config; ⚠️ code-quality through the reviews only; the rest
  don't apply.

## VF81: the gate finds what the screens read (2026-12-24, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-24T095549-0500-r2`. Built by Claude directly from
  `plans/briefs/VF81-gate-finds-the-screens-reads.md`: Codex was dispatched with it, and her tool host timed out on
  all three calls, so she read and changed nothing.
- **The change:** `ci-local.sh` now runs the screens' checks, as well as `voice-api`'s, when `builder/api/src/roles.rs`
  changes, because the screens' role words test reads that file. The drift guard in `ci_local_test.sh` also scans the
  screens' `.ts` and `.vue` files for paths that leave `builder/ui`, so the next such read fails until it is mapped. A path
  is resolved from `src` (`join(source, …)`), from the file's own folder, and from `builder/ui`, where the tests run.
- **Verified (measured):**
  - Red with the finder and the map unchanged: `cross-crate read lost the screens: builder/api/src/roles.rs
    (src/screens/roles/words.test.ts)`. Green after the map line: `screens=1`, the other counts unchanged (173, 118, 56).
  - Three mutants, all killed: the map line without the screens; the map line without `voice-api` (it survived until the
    file joined the mapping cases); and a finder that scans no file, which the count of 0 catches.
  - Nine throwaway probes of the finder: `join` with one or many parts, a template string, `new URL`, a path from
    `builder/ui`, a path after an apostrophe, two missing targets and a missing file in `src` (all reported), and plain
    imports (ignored).
  - `ci_local_test.sh` passes under Bash 3.2 too; shellcheck is clean.
- **Security review** (an Agent sub-task, on `git diff origin/main...HEAD` at `30da31d8`: 4 files, +113/-7): no
  findings. No Verifier pass: the card says none, and the land gate's check asks for none.
- **Left:** a path built from a variable alone is not seen, as in the Rust and Python scans.
- **Skills:** ✅ tdd-skill; ✅ project-config (from the repo's own files); ⚠️ security-and-hardening through the review
  sub-task only; the rest don't apply.

## VO16.6b2c: the panel screen starts Radio, and older panels are read only (2026-12-24, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-24T064733-0500-r1`. Built by Claude directly from
  `plans/briefs/VO16.6b2c-start-radio-on-the-panel-screen.md`: one probe showed Codex's tool host still times out.
  V-Q27, answered A. The last of the three cards split from VO16.6b2.
- **The change (`66ce9a1c`, fix-up 1 `2b2f6c6a`, fix-up 2 `6c4aebc5`, and the gate's map with this line):** with Radio down, the panel list and an open panel say so in one
  sentence and offer *Start Radio*, which runs the install Voice runs on each start. Then the list is read again, a panel
  that never opened is asked again (the screen says so first), and one that did is read again, with *Carry on* left to
  the person. A panel from before Radio carries `readOnly`: the list marks it, and it opens with its rounds and result and
  no *Carry on*, *Stop for now*, time question or *Reconsider*.
- **Departures and choices:** the card asked for a new app command; RU2.2 had already added it (`radio_start`), so this
  adds none. The screen knows Radio is down by Rust's own sentence, held to it by a test, as the build screen knows a
  used-up plan. With Radio down the list still shows no panels once any of them is in Radio (V-Q27: one sentence, one store).
- **Dependency intake:** none.
- **Verified:** red first on the assertions, then green: the screens 947, the type check, `voice-api` `panels` 18,
  `voice-panel-runner` in full. 36 mutants: 34 killed at first; one that lived was a check the button's own `disabled`
  made useless (removed), the other is killed by a changed test. Rendered headless, light and dark
  (`~/.local/state/flightdeck-walks/VO16.6b2c/` on Mimi), before fix-up 1 added its one line of text.
- **Live, on the pinned v0.4.0 daemon in a scratch home:** with Radio stopped, `voice panel list` gave exactly the sentence
  the screen looks for; with it started, the older panel was listed; stopped again, the sentence came back. An older
  panel read back with `"readOnly": true` while Radio was down.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `66ce9a1c`, 18 files, +342 -31): nothing above low, two
  lows, both taken in fix-up 1: the screen now says that Voice asks the question once Radio runs, and the security model's
  install row names the button.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, two should-fixes and four nits. Taken in fix-up 1: a run started
  again after Radio came back by itself still said Radio was down; going back to the list while Radio started offered a
  second start and never read the list again; the shown sentence is now held to Rust's; a test that carrying on with
  Radio down gives the sentence. Accepted: *Start Radio* clears whatever other failure stood beside it, and the keyboard's
  place is lost when the button goes.
- **Verifier, delta pass** (Opus, on fix-up 1): PASS-WITH-SHOULD-FIX, one should-fix, taken in fix-up 2: *Cancel* on
  a new panel went back to a list that still said Radio was down. Left: a list read that fails just after Radio came up
  shows the sentence until the next press. Radio's own screen still makes its own start; the panel screens share one.
- **The first land was red:** `ci-local.sh` didn't know that a `voice-api` test now reads the panel screen's `words.ts`, so
  the touched tier would have skipped that test. The file is now in its map.
- **A later land was red too** (run `awna-work/2026-12-24T082552-0500-r1`): clippy's `cloned_ref_to_slice_refs` on one
  line of the `panels` test. Fixed there (Claude-direct, for the same reason); all three clippy forms the full gate runs
  and the 18 `panels` tests are green.
- **Not verified:** *Start Radio* in the installed app, which installs and starts the real daemon. Owed as a walk.
- **Skills:** ✅ tdd-skill; ✅ frontend; ✅ security-and-hardening; ✅ plain-language; ✅ project-config; ⚠️ design-guide and
  tabler-ui not loaded: the screens reuse the alert and buttons already there.

## VO16.6b2b2: Voice's panels run as Radio deliberations (2026-12-24, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-24T040127-0500-r1`. Built by Claude directly from
  `plans/briefs/VO16.6b2b2-panels-run-as-radio-deliberations.md`: one probe showed Codex's tool host still fails every
  call. V-Q27, answered A.
- **The change (`94fd72e3`, `c340f99d`, `39f373dc`, `c083768b`, fix-up 1 `3b624205`, fix-up 2 `56ea9518`, and fix-up 3 with
  this record):** Radio holds a panel's posts, rounds, outcome and
  result; Voice keeps the background, directions, withheld and unreadable posts, usage, durations and how the last run
  ended. The runner reaches Radio through a trait, `Rooms`, which `voice_api::panels` carries to the socket. With Radio
  down a panel can't start, carry on or be read, and one sentence says so. A closed panel goes on in a new deliberation,
  shown as one panel. A panel from before opens and lists as it did and can't be carried on.
- **Departures and choices:** Voice replays Radio's counted turns through the same `radio-panels`, because Radio answers
  only the group's distances and a brief shows each seat its own; it stops when the two differ. A round nobody could post
  in is asked again, three times at most, since Radio can't step a round with no turn. A post over Radio's 4 KiB loses the
  end of its prose, never its block. The command prints the result, since there is no `result.md`. *Forget*, in the app and
  the terminal, says that what an assistant wrote in panels stays in Radio.
- **Dependency intake:** no new package. `radio-client` joins the runner, and both `radio-client` and `radio-panels` join the
  command's tests, all at the tag and commit already locked.
- **Verified:** `voice-panel-runner` 172 tests, `voice-api` and `voice-cli` in full, the panel screens' 103, clippy. The API's
  and the command's tests run over a stand-in Radio on a socket that steps rounds with `radio-panels`. 31 mutants: 21
  killed at first, 8 more after new tests. The two that live change nothing a person could see go wrong: a counted turn by
  someone who isn't a seat is refused by the replay too, and the byte-order mark is already taken out by the scrub.
- **Live, on the pinned v0.4.0 daemon in a scratch home** (a throwaway harness, not committed; the assistants' answers came from
  the tests' Claude substitute): a panel convened through `voice panel convene` ended agreed and read back the same with
  `radio deliberation state`, `read` and `result`. A post holding an address was withheld, its round was ended with the other
  seat, and Radio's room never held the address. A new direction opened a second room, rounds numbered on. With the daemon
  stopped, *status* and *convene* gave the one sentence.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `39f373dc`, 36 files, +3,252 -1,311): nothing above low, three
  lows, all taken in fix-up 1: a detail behind a JSON escape outside the last block passed the guard; an unread post was not
  checked again on carrying on; the security model said the how-to's uninstall removes the rooms, which it doesn't.
- **Verifier** (Fable, at `78a888e5`): PASS-WITH-SHOULD-FIX, two should-fixes and five nits. Taken in fix-up 2: a reopened
  panel that ended before a round showed the earlier result under the new outcome; the stand-in now cleans a body and its
  block as the daemon does, and the runner's tests check that what Radio keeps is what Voice posted; a posted block keeps no
  spaces after its fence; a round's costs are saved when Radio goes away between two posts; a reopening cut short no longer
  leaves the panel closed. Left as they are: the empty folder of a panel Radio refuses to open (the list skips it), and the
  stand-in's remaining differences, none of which changes a result.
- **Verifier, delta pass** (Opus, `78a888e5..56ea9518`): PASS-WITH-SHOULD-FIX, one should-fix and four nits. Taken in fix-up 3:
  a reopening cut short lost the person's direction, which is now saved before the new room is named; the screen says how a
  finished panel with no result ended; the stand-in drops repeated items as the daemon does; the test of hidden characters
  sends every one. Left: an answer Radio couldn't take twice in one round makes the next brief forget why an earlier one was
  withheld.
- **Not covered:** a real model's answers in a panel on Radio, and the panel screens in the app's own window. *Start Radio* and
  hiding *Carry on* for older panels are VO16.6b2c's.

## RU2.2: Radio's screen in Voice (2026-12-24, lane: V2)

- **Who:** V2 (Mimi), run `awna-work/2026-12-24T014622-0500-r2`. Built by Claude directly from
  `plans/briefs/RU2.2-radio-screen.md`: one probe showed Codex's tool host still times out.
- **The change (`fe12268f`, `d44e62f9`, fix-up 1 `391766da`):** Voice shows `radio-ui`, Radio's own screen, pinned to
  Radio commit `62aeef2` with the packages it is made of (`tabler-vue`, `awna-app-ui`, `@tabler/icons-vue`). It opens
  from a Radio card beside Panels and from *Open rooms* on each assistant, and takes the page's whole width.
  `voice_api::radio::screen` forwards only the 17 requests and the fields in Radio's README, and a post only as the
  person on this computer (the name every assistant learns from, or "You"). `radio_start`, `radio_restart` (also
  `voice radio restart`) and `radio_show_log` stand behind the screen's buttons.
- **A departure from the plan:** the plan asks for the installed copy's `radio restart`; Voice runs its own checked copy. The
  command acts on the launch agent, so it restarts whichever Radio is installed, and the installed file's place is not
  part of Radio's contract.
- **Dependency intake:** the three packages are the team's own, MIT, fixed to a commit by the lock file. The lock gains
  their tree (mainly `reka-ui`, `@floating-ui/*`, `@vueuse/*`, `@internationalized/*`, `@tanstack/vue-virtual`), none with an
  install script; `tabler-vue` alone builds itself, allowed at one commit. The app's script is 355 KB (107 KB packed).
  The build and the gate now ask for pnpm 11.
- **Verified:** red first on the assertions, then green: `voice-api` `radio::` 47, `lockdown` 11, the screens 916, the
  type check, clippy. 31 mutants run, 30 killed at first; the one that lived (the person's name written into the check)
  is now killed by a changed test.
- **Live, against the pinned v0.4.0 daemon in a scratch home** (a throwaway harness, not committed): the real screen over
  the real bridge listed rooms, showed a post holding HTML as plain text, a panel, the log and the stopped state; the
  bridge posted as the person, and refused a post as an assistant, `networks` and `register`. Rendered headless, light
  and dark.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `d44e62f9`, 37 files, +1,158 -62): nothing above low;
  two lows and three nits. Taken: the pnpm floor, the SECURITY.md row's list of what a script in the page would gain, the
  name rule, the two rows' disagreement. Accepted: no second question in a system window before a computer is let in,
  trusted or removed, or a code made (the approved screen asks before a removal, and only Voice's own pages can load);
  Voice puts no cap of its own on a code's life.
- **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, two should-fixes on the person's name, both taken, with six nits.
  Accepted: `voice radio restart` has one sentence for every failure of the restart itself; the log's alert shows at the top of the page; a
  name changed from the command line while the screen is open needs the screen opened again. A second
  Verifier pass (Opus) on fix-up 1: PASS-WITH-SHOULD-FIX, three on wording (the pnpm version that can read `allowBuilds`,
  what stops an unlisted build script, two gains missing from the SECURITY.md list), taken in the next commit. Accepted:
  the scripts check only pnpm's major version, so 11 releases before 11.5.3 pass the check and then fail in the install.
- **Not verified:** the installed app on a Mac (Start, Restart and *Open the file* from the window), a second computer on
  the Computers tab, and Linux. Owed as a walk.
- **Skills:** ✅ tdd-skill; ✅ security-and-hardening; ✅ project-config; ⚠️ frontend, design-guide and tabler-ui were not
  loaded: the look is the package's and the mocks'.

## VO16.6b2b1: Voice's assistants are Radio members, and Voice can call the deliberation operations (2026-12-23, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-23T215310-0500-r1`. Built by Claude directly from
  `plans/briefs/VO16.6b2b1-radio-members-and-deliberation-calls.md`: one probe showed Codex's tool host still times out.
  The card is the first of two split from VO16.6b2b, which does not fit one run.
- **The change (`101e5bb`, `59eb2dd`, fix-up 1 `66d4eda5`):** Radio's `register` replaces an app's whole member list, and
  Voice sent an empty one whenever it linked or named a computer, or sent or took history. Both callers now send every
  assistant Voice can read (kind `assistant`, name the slug, at most 64 characters). A shared computer still registers
  Voice with none; any other refusal is shown and leaves Radio's list alone. `voice_api::radio` gains
  `deliberation_convene`, `_turn`, `_step`, `_time_box`, `_state`, `_result` and `room_messages`, which answer a public
  `AskError`, so the runner can tell a closed deliberation from Radio being down. Nothing calls them yet: panels are
  unchanged.
- **Verified:** red first (the lists were empty; the operations were stubs), then green: `voice-api` `radio::`,
  `pairing::` and `sending::` 119 tests, `voice-cli --test radio` 14, fmt, clippy. 17 mutants killed; one that first
  survived (an op dropped from the list `hello` checks) now fails, because the tests check that list against the ops sent.
- **Live, against the pinned `v0.4.0` daemon in a scratch home** (a throwaway test, not committed): three assistants
  registered through `pairing::name`, a deliberation convened, a round stepped with two of its three seats, the time box
  set in the middle, Voice registering again in the middle with every seat kept, and round 2 `agreed`. `radio
  deliberation state` read the same back. Radio's refusals came through as phrases: not a member, the room exists, no
  valid block, posted already, a box already set, closed.
- **Security review** (sub-task, `git diff origin/main...HEAD` at `59eb2dd`, 8 files, +494 -22): nothing above low, five
  lows. **Verifier** (Fable, same diff): PASS-WITH-SHOULD-FIX, four should-fixes. Fix-up 1 takes the 64-character
  boundary's missing test, a cap of 5,000 messages on a room read, `register` made private, and the SECURITY.md row's
  wording: a member also stops Radio marking the computer shared, an assistant Voice can't read is left out, and
  removing Voice leaves the list. Accepted: Radio's own limit of 256 members and 16 KiB a request, and that a crew
  folder that can't be listed now stops naming and linking a computer, and sending and taking history. A second
  Verifier pass (Opus) on fix-up 1 and this record: PASS, two nits, one taken here.
- **Not verified:** two linked computers after this change (the live run had no link), and a real shared computer.
- **Next:** VO16.6b2b2, the runner on these calls. Its spec entry holds what its brief must settle.

## VO16.6b2a: Voice pins Radio v0.4.0, and takes history only from the person's own computers (2026-12-23, lane: V1)

- **Who:** V1 (Mimi), run `awna-work/2026-12-23T182711-0500-r2`. Built by Claude directly from
  `plans/briefs/VO16.6b2a-radio-v0.4.0-pin.md`: Codex's tool host timed out on all three of her calls, so she read and
  changed nothing. The card is the first of three split from VO16.6b2.
- **The change (`0623851`):** `radio-client`, `radio-panels` and the shipped `radio` move from v0.3.0 to v0.4.0
  (`32d5891`, socket protocol 1.45), so `hello` now refuses a daemon below 1.45. `Cargo.lock` changes those two packages
  only (cargo also re-picked `syn` for one unrelated package; that line was put back and `--locked` accepts it).
- **Found while reading the contract between the tags:** since protocol minor 25 a file can arrive in Voice's delivery
  folder from a computer of an internal network, which belongs to someone else, and v0.4.0 would have had Voice merge it
  into the person's own assistant. `take_one` now takes only `scope == "personal"`. Radio's receiving daemon sets the
  scope, never the sender, and lists arrivals from before minor 25 as `personal`.
- **Independent check of the release (SECURITY.md's pin rule):** v0.4.0 rebuilt from its tag in a throwaway clone with
  Radio's `scripts/release.sh v0.4.0` (no `--publish`). Both `radio` binaries are byte-identical to the release's (`cmp`;
  arm64 `899eaaab83636cb02109b91fccec6129f719f31f1d526d88d3bc3c7537bc4324`, x86_64
  `70625e676853766fc73431bd49955904943178cc566db209294d87b5316bd96c`); the archives around them differ.
  `fetch-radio.sh` at the new pin fetched and checked both, signed ad hoc as `ai.awna.radio`.
- **Verified:** red first on the old pin (`hello` accepted minor 44; an `internal` history file was imported, `(0, 1)`
  where `(1, 0)` was expected). Then green: `voice-api` and `voice-panel-runner` 1,005 tests, `voice-cli --test radio` 14,
  fmt, workspace clippy. Three mutants of the scope rule killed. Live: `voice radio status` against the real v0.4.0
  daemon in a scratch home printed `version 0.4.0, protocol 1.45`.
- **Security review** (sub-task, `git diff origin/main...HEAD`, 13 files, +168 -30): no critical, high or medium, three
  lows. **Verifier** (Fable): PASS-WITH-SHOULD-FIX, four should-fixes. Taken: v0.3.0 is immutable on GitHub too (the
  row said it wasn't); this record, which the row cites; the shared delivery folder's cap is under *Not covered*. The
  fourth, that no test pins "never opened": the code doesn't open such a file, but a mutant that opens it and then
  refuses it survives, so the row now says "taken", which the test does pin. Two nits accepted: a malformed name from another network is
  left on disk, as the row already says of any malformed name; and Radio's Work together rule is stricter than the row.
- **Not verified:** an upgrade of an installed v0.3.0 daemon to v0.4.0 by Voice.app, a live link between a v0.3.0 and a
  v0.4.0 computer, and the x86_64 binary running.
- **Next:** VO16.6b2b (panels run as Radio deliberations), then VO16.6b2c (*Start Radio*).

## VF75: the key-save sign-in test waits up to 30 s for its stub to start (2026-12-18, lane: V9)

- **Who:** V9 (Teo), run `awna-work/2026-12-17T222015-0500-r3`. Codex built it from
  `plans/briefs/VF75-sign-in-start-wait.md`; Claude reviewed and verified it.
- **The change (`a8da604`, test-only):** `key_save_is_refused_while_signing_in` polled at most 3 s for its stub to
  touch `status-started`. It now polls up to `STUB_START` (30 s), the ceiling every other stub-start wait in the file
  has used since VF16, and its assertion says `status did not start`. The loop still returns as soon as the file
  appears, so a passing run is no slower. The other short durations in the file were checked and left alone: the
  `< Duration::from_secs(1)` checks assert that a call returned at once, and the stubs' own `sleep`s hold a step
  open; neither waits for a stub to start.
- **Verified:**
  - `cargo test --locked -p voice-api --test claude_sign_in`: 29 of 29 pass, and 36 of 36 with
    `--features claude-subscription` (2 test threads, gate at throttle). `cargo fmt --check` is clean.
  - Red, then green: a temporary probe made the stub sleep 4 s before touching `status-started`, which is what a
    loaded Mac did. With the fix the test passed (8 s); with the old 3 s wait put back, `mutate-check.sh`
    reported KILLED (exit 101). The probe was removed and the tree matched the commit.
  - 32 runs of the test, 8 at a time, all passed. Load was 11 to 16 then, lower than the load around 25 that
    failed PB8.7d1's land, so the probe is the stronger proof.
- **Not verified:** the full `ci-local.sh`. A test-only slice lands with the checks it touches (V-Q19).
- **Security review:** sub-task on `git diff origin/main...HEAD` (2 files, +41 -2): no findings at any severity.
  No Verifier trigger (test-only, not a PB2, PB3, PB5 to PB8 or VO slice).
- **Author identity:** the commit is authored with Patrice's GitHub noreply address. Teo's voice checkout resolves
  `user.email` to a personal address, so a commit with no override would have put it in this public repo.

## VF32: a live record is filtered with its compartment's own personal filter too (2026-12-16, lane: V1)

- **Who:** V9 (Teo) wrote the brief (`76675fe5`) and stopped on a gate hold. `job next` then handed the card to
  V1 (Mimi), who continued on `lane-v1/vf32`, cut from `lane-v9/vf32`'s tip.
- **The brief changed before the build (`d4922b3f`).** V9's version filtered a live record with the
  compartment's override alone. A compartment override *replaces* the member-wide `personal` pattern
  (`mining_filter`), and `similar --corpus state/decisions-live.jsonl` reads the mined file with no second
  filter. So under a narrower override, that version would have kept a record the member-wide filter drops
  today. The amended brief drops a live record when either filter matches. A live line names its own
  compartment, so this miner fails closed.
- **The change (`dfeeaa2a`, Codex):** two lines in `mine_live`. The member-wide check runs first, unchanged. The
  compartment check runs only when that check kept the record and the member has a map. One new test,
  `Compartments.test_mine_live_filters_a_record_with_its_compartments_own_personal_filter`, covers six steps: the
  override drops a record, removing the override keeps output byte for byte, a member with no map, and the
  member-wide filter still applying under a narrower override.
- **Fix-up 1 (`cee17c2b`, Codex):** the Verifier's should-fix. `merge` re-filters live records with the member-wide
  filter only, so an override tightened after a mine reaches them at the next `sources mine`. The `merge`
  docstring now says so. The behaviour change is filed as VF73 (`EPFj61FT`, Backlog, blocked by VF32).
- **Verified (measured):**
  - Red on its assertion without the code change: `dropped 1 personal records` was not found, and the miner kept 2.
  - Green after it: the 3 `mine_live` tests pass.
  - The whole `tests.crew_decisions_test` suite: 377 tests, OK, 8 skipped, in 1,389 s, run serially at load1
    about 20.
  - V9's override-only version fails step 6: the miner kept 1 where the test expects 0.
  - `mutate-check.sh`, three mutants, all KILLED: the compartment check disabled; the member-wide check removed; the
    override swapped for the member-wide pattern.
- **Security review** (an Agent sub-task, on `git diff origin/main...HEAD` at `dfeeaa2a`: 3 files, +128): no
  findings. One older low note, outside this diff: a live line's `compartment` is not checked against its
  `work` folder. Here that can only make filtering stricter, but `similar --compartment` could still list the
  record under the compartment the line names. Not filed.
- **Verifier** (Fable, first pass on this branch, at `dfeeaa2a`): `PASS-WITH-SHOULD-FIX`. She ran a
  differential test of HEAD against `origin/main`'s script on 37 live lines: odd `compartment` values, with a map
  and without one. Both versions gave the same output. Her should-fix is fix-up 1 above; it adds 2 lines in a
  file she saw, so her pass holds.
- **Not verified:** the full `ci-local.sh` (the land runs it), and a test for a `compartment` value that is not in
  the map (the differential run covered it; no committed test does).

## VL1.5: sign-in on Linux (2026-12-16, lane: V2)

- **Status:** built and verified. Card `Y2WH23vs`. Built on branch `lane-v2/VL1.5` as `a6f28dbf` (the brief),
  `8c6bd291` (the slice), `908e8e63` (the fix-up 2 brief) and `2f2de137` (fix-up 2), then rebased onto PG3a (`b4dcf8f3`)
  as `lane-v2/VL1.5-rebased`: `2a4d8ddb`, `19db23b7`, `8ebdc8a5` and `2113ce16`, each with the same patch-id, so every
  measurement below taken at an old sha holds at its rebased twin. Then this record and the SECURITY.md correction.
  Code written by Codex; the SECURITY.md correction in the record commit is Claude's. Rebased again onto VF71, VF68
  and VF60 (`2c19f041`) as `lane-v2/VL1.5-r2`: `8019880b`, `43feab0b`, `cefd6e06` and `92692dd3`, the same
  patch-ids again (see *Second rebase* below).
- **What it does:**
  1. For a sandboxed sign-in launch on Linux, Voice listens on its own `callback-<pid>-<n>.sock` (0600, made through
     the folder descriptor like VL1.4's egress socket). The starter forks a callback bridge inside, after the
     Landlock rule and the seccomp filter, which connects once and waits.
  2. When a valid sign-in link arrives, `Launch::open_callback` takes the `redirect_uri` port, refuses one outside
     the kernel's ephemeral range before any bind, binds the host's `127.0.0.1:<port>`, takes one Unix connection
     whose peer uid is the person's, sends the port and removes the socket's name. Voice keeps the TCP listener,
     accepts each browser connection itself, and passes one end of a socketpair inside per connection (16 at once).
     The bridge accepts only `AF_UNIX` stream ends and connects each to `127.0.0.1` (then `[::1]`) on the sandbox's
     own `lo`. Dropping the launch stops the accept thread, frees the port and closes every live connection.
  3. Linux opens the link with `/usr/bin/xdg-open`; `ANTHROPIC_CONFIG_DIR` is `<profile>/anthropic` on Linux, so a
     keyless Console sign-in stays in Voice's 0700 folder (the WIF reference names the folder and its files; none is
     on the deny list, so the next launch can read it).
  4. `voice-api`'s Unix peer check reads `SO_PEERCRED` on Linux. `libc::getpeereid` doesn't exist there, so
     `voice-api` hadn't compiled on Linux since WR4.2a (2026-12-05); it does again.
- **Departure from the brief:** the first design passed the host's listening socket inside. The first security
  review measured that a listening TCP socket, after `shutdown(SHUT_RD)`, can `connect()` to any port on the host's
  `127.0.0.1` (Linux 6.12, in a container), so fix-up 2 changed the design (the brief's *Fix-up 2*).
- **Verified (measured, the Debian 13 build server, `ai`, umask 022, a copy of the working tree, at `2f2de137`):**
  - `VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent -j 6`: all passed (322 tests ok). The live
    `callback_linux` test ran, not skipped: a C probe inside the real bwrap and starter listens on its port, hands a
    Console-shaped link to `BROWSER`, and a request from outside to `127.0.0.1:<port>` gets the probe's reply.
  - `cargo test --locked -p voice-api --test claude_sign_in`: 25 passed; with `--features claude-subscription`: 24
    passed (at `8c6bd291`; fix-up 2 touched neither crate's sign-in path).
  - `cargo clippy --all-targets --locked -p voice-agent -p voice-api -- -D warnings` and `cargo fmt --check` clean.
  - On this Mac: `cargo check --locked -p voice-agent -p voice-api --tests` and `cargo fmt --check` (by Codex).
  - Mutations on `8c6bd291`: the bridge dialling another port, killed; a non-listening descriptor taken, killed; a
    port under 1024 taken, survived (an unprivileged bind of 80 fails anyway), so fix-up 2's test asserts the
    refusal is Voice's; the peer-uid check removed, survived (no second account on the host; read-confirmed by
    the Verifier). On `2f2de137`: the bridge dialling another port, the ephemeral-range check removed and a
    non-`AF_UNIX` descriptor taken were each killed; no stop flag on drop was killed by the test hanging.
- **Gates:**
  - **Security review 1** (Opus) on `origin/main...8c6bd291` (8 files, +1186 −58): 2 high (the passed listener
    reaches the host's loopback; SECURITY.md saying it couldn't), 1 low (any unprivileged port), infos sound.
    All fixed in fix-up 2.
  - **Verifier** (Fable) on `8c6bd291`: PASS, two test-strength nits (the two surviving mutants above). She did
    not catch the high: she accepted the brief's claim that a listening socket can only accept.
  - **Security review 2** (Opus) on `8c6bd291..2f2de137` (3 files, +428 −131): no high or critical; the high is
    fixed (measured: on a passed end, `connect` and `listen` give `EINVAL`, `sendto` `EISCONN`, before and after
    `shutdown`). Two lows, accepted with card VL1.5.s1 `kssglAzd`: the ends Voice makes belong to the host's network
    namespace, so a child can read the host's interfaces, addresses and MAC address and squat a host abstract socket
    name; SECURITY.md left that out (now corrected). Info, same card: `ip_local_reserved_ports` isn't checked.
  - **Repeat Verifier** (Opus) on `2f2de137`: PASS. Under the real bwrap and starter, a scratch probe pulled every
    descriptor out of both bridges with `pidfd_getfd` and tried `connect`, `shutdown(SHUT_RD)` then `connect`, and
    `connect(AF_UNSPEC)` then `connect` toward a host `127.0.0.1` listener: the `AF_UNIX` ends gave `EINVAL`, the
    sandbox's own TCP sockets `ECONNREFUSED`, and the host listener saw nothing; with Voice mutated to pass a host
    TCP socket, the same probe reached it. Mutants killed: the bridge's port, a TCP stream passed instead of a
    socketpair end, the `AF_UNIX` check, the ephemeral-range check, no stop or join on drop. Her nit, added to card
    `kssglAzd`: the live test checks the callback only, not the escape. `voice-agent` on the build server: 137 lib
    tests passed, every integration binary ok. The record commit after her pass changes only this record and one
    SECURITY.md paragraph (four sentences on the second review's lows).
- **Rebase and delta checks (2026-12-16):** the rebase onto PG3a conflicted only in this record (both kept, VL1.5
  above). PG3a and VL1.5 share no code file, and PG3a calls nothing VL1.5 changes (Verifier, grep both ways).
  Delta Verifier (Opus) on `3fe57cfa`: PASS-WITH-SHOULD-FIX, the should-fix being this record's stale shas (taken here).
  She measured on the Debian build server: `cargo check -j 2 --locked --all-targets -p voice-agent -p voice-api` exit 0,
  and `VOICE_REQUIRE_SANDBOX=1 cargo test -j 2 --locked -p voice-agent --lib --test callback_linux --test launch
  --test hosted` exit 0 (lib 145 passed and 1 ignored, callback_linux 1, launch 32, hosted 14). A Mac
  `cargo check --all-targets` of both crates passed too. Security review of the record commit: no high, medium or
  critical finding; two info notes were taken here (the sentence count, the rebased shas), and one, that a child can
  probe which abstract socket names exist in the host's namespace by a failed `bind`, is reasoned and not run. It was
  added to card `kssglAzd`, whose planned fix closes it too.
- **Second rebase and delta checks (2026-12-16, run `awna-work/2026-12-16T081953-0500-r2`):** the first land of
  `lane-v2/VL1.5-rebased` passed its full gate but lost the push race to VF68, so the work was rebased onto voice main
  `2c19f041` (VF71, VF68, VF60). Only this record conflicted (both sides kept, VL1.5 on top). The four code and brief
  commits kept their patch-ids (`git range-diff`: `=`); the first record commit is now `4e4031e9` (was `3fe57cfa`).
  This time the two sides share one code file, `builder/agent/src/claude.rs`: VF68's one-line `session.start(REACH, …)`
  on the tool-less call path, a separate hunk that merged cleanly; VL1.5's sign-in path never reaches `Session`,
  `Reach` or the ledger (grep both ways). Delta Verifier (Opus) on `a3c7248e`: PASS-WITH-SHOULD-FIX, the should-fix
  being this record's stale shas (taken here). She measured on the build server: `cargo check --all-targets` of
  `voice-agent` and `voice-api` and `cargo test -p voice-agent` exit 0 (350 passed, 1 ignored), and with
  `VOICE_REQUIRE_SANDBOX=1` `callback_linux` 1 passed and `launch` 32 passed, not skipped; on a Mac, `cargo test -p
  voice-agent` (368 passed) and `cargo clippy --all-targets -p voice-agent -p voice-api -- -D warnings` exit 0.
  Security review (Opus, the full `origin/main...HEAD` diff, 9 files, +1557 -58): no findings.
- **Not verified:** a real sign-in with Claude Code through the sandbox (needs a person at the browser: owed to
  VL3.4 or the tester's walk, VL4.2); which `authMethod` Claude Code reports after a keyless Console sign-in
  (`sign_in_status` accepts only `api_key` for Console; if the profile reports something else, Voice would call a
  finished sign-in failed); whether Claude Code listens on IPv4 or IPv6 inside; Ubuntu (VL1.2); the full
  `ci-local.sh` gate.

## VF71: the crew_decisions test children get a 300-second base limit (2026-12-16, lane: V9)

- **Why:** VF60's land attempt 2 on Teo (load1 about 23 on 12 cores) went red in its first step: a `mine` child of
  `Compartments.test_filter_override_grid_only_adds_its_own_records` ran past its 114.6 s limit
  (`subprocess.TimeoutExpired`). VF60 touches neither file.
- **Measured:** at load1 about 11 the same test's four `mine` children took 5.0, 7.0, 7.2 and 6.6 s (limit 60 s).
  The suite's green runs took 285 to 391 s; the red one took 2,173 s. So the child slowed 16 times or more while
  load1 over cores read 1.9: the load average misses what slows it (memory pressure; Teo's resource gate read
  `vm-pressure` throughout), and no stretch on it can be trusted to hold.
- **What:** `subprocess_timeout()`'s default base goes from 60 to 300 s; the load stretch and the 10x cap stay, so a
  hung child still fails (300 s idle, at most 3,000 s). `LoadProofTiming` pins the new values. No call site changed.
- **Commits:** the brief (`plans/briefs/VF71-child-time-limit.md`), the test change, this record.
- **Who built it:** Claude-direct (V9): Codex's tool host timed out on Teo (`gRPC code-mode host timed out waiting
  for session opening response`), as in the runs before.
- **Verified:** red first (`LoadProofTiming`: 4 failures on the new values, `60 != 300` and alike), then green.
  Mutants by `mutate-check.sh`, all killed and the file restored: the base back to 60 (4 failures), the cap at 100x
  (1), the stretch dropped (2). The live proof is this land's check: the whole `crew_decisions` suite at Teo's
  current load (load1 22 to 24 when it started, the condition that turned VF60 red).
- **Gate (test-only, V-Q19):** the `crew_decisions` suite with `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1`,
  `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, run by `direct-to-main.sh land
  --check`. Security review (Agent sub-task, Opus, `git diff origin/main...HEAD`, 2 files): no critical, high or
  medium. Two lows accepted: a real hang now fails after 300 s (up to 3,000 s at the cap) rather than 60 s, a
  slower red but never a masked one; the brief names the Mac and the card id, as earlier briefs and this file do.
  Verifier: no, per the card (test harness only).

## VF68: Claude Code's spend no longer stops calls to the person's own machines (2026-12-16, lane: V1)

- **Why:** a should-fix from PG1a's Verifier, outside PG1a's diff. `Session::start` refused every call with the
  plan-stopped or spending-limit message from today's ledger, whichever provider was called. Since PG1a an assistant
  can run every step on the person's model server, so someone who hit Claude Code's plan stop or daily limit and
  switched to their server was refused until the next day, though a server call costs nothing.
- **Settled at pickup:** a call whose provider's reach is the person's own machines (the model server, or their own
  command set to `own-machines`) skips **both** checks, since both are Claude Code's: the plan stop is Claude Code
  saying the plan is nearly used up, and the daily limit counts dollars "as Claude Code estimates it". Claude Code
  and third-party providers keep both checks. A damaged ledger still stops every call.
- **What:** `Session::start` takes the provider's `Reach`; own-machines calls go on the ledger at no budget (cost 0).
  The three callers pass their reach (`claude.rs`, `self_hosted.rs`, `command.rs` with the command's own reach).
  Fix-up 1: the `Guard` notes each call's reach on the `Session` (`note_reach`, `last_call_on_own_machines`), and
  `call_failure` (`builder/api/src/building.rs`) no longer swaps an own-machines call's own error for the
  spending-limit message.
- **Commits:** `0eb35cef` (the slice), `ebb842f3` (fix-up 1). Briefs `plans/briefs/VF68-own-machines-skip-claude-spend.md`
  and `plans/briefs/VF68-fixup-1.md`.
- **Who wrote it:** Codex wrote the slice and nearly all of fix-up 1; her sandbox could not bind sockets or write the
  git index, so Claude ran the socket tests and committed. Fix-up 1's Codex run was stopped by the session's
  10-minute background limit after she had written the change; Claude reviewed it and added one doc line.
- **Tests (measured):** new `listener_runs_past_claude_codes_daily_limit`, `listener_runs_past_claude_codes_plan_stop`,
  `listener_is_stopped_by_a_damaged_ledger` (`tests/self_hosted.rs`), `own_machines_command_runs_past_claude_codes_daily_limit`,
  `third_party_command_is_refused_past_claude_codes_daily_limit` (`command.rs`),
  `call_failure_shows_an_own_machines_error_past_the_daily_limit` (`building.rs`); the old
  `listener_stop_and_daily_limit_prevent_requests` became `listener_stop_prevents_requests`. On `0eb35cef`:
  `cargo test -p voice-agent --locked` all green, `cargo clippy --all-targets --locked -- -D warnings` and
  `cargo fmt --all --check` clean. On fix-up 1: `cargo test -p voice-agent -p voice-api --locked --no-fail-fast`,
  44 test binaries green and 0 failed; the last binary (`voice-api` `tests/waiting.rs`) was cut off by the
  background limit and not re-run (the resource gate was holding).
- **Mutants (`mutate-check.sh`, on `0eb35cef`):** the exemption off (`reach != reach`) failed the three new
  own-machines tests; the exemption for every reach (`reach == reach`) failed the third-party test plus three
  `cap.rs` and four `plan.rs` Claude Code tests. Both killed. Not run for fix-up 1 (gate holding).
- **Security review** (Agent sub-task, Opus, on `0eb35cef`, `git diff origin/main...HEAD`, 7 files, +196/-29):
  no high or critical. Low: no damaged-ledger test for own machines (fixed in fix-up 1). Low, accepted: a command
  the person wrongly labels `own-machines` that calls a paid outside API now also runs past Claude Code's limits;
  its data exposure was already allowed by the guard and its cost was never counted, and the command docs already
  say Voice can't check where a command sends data.
- **Verifier:** Fable on `0eb35cef`, PASS-WITH-SHOULD-FIX: two should-fixes (`call_failure` masking; the damaged-ledger
  test), both fixed in fix-up 1. Nits not taken: third-party and own-machines commands are not tested against a plan
  stop (one shared branch); `Folder::seed` reads the wall clock (midnight race); `used_today` counts own-machines
  calls in "calls to Claude" (existing).
- **Delta Verifier** (Opus, on `ebb842f3`, by reading; the gate was holding, so no cargo): PASS, nits only. She
  traced every `call_failure` caller to `Guard::call` on its own `Session` with one fixed route and no concurrent
  calls, so "the last call's reach" is always the failing call's. Nit not taken: the `last_reach` doc could say it
  assumes one route and no concurrent calls per `Session`.
- **Not landed** (this run): past voice gates under this load took up to 3 h 04 min, longer than the run had
  left. Branch `lane-v1/VF68` is pushed to `origin`; the card is In Review for the next session to land.
- **Not verified:** the full `scripts/ci-local.sh` gate (the land runs it); the app on a live model server.
- **Rebased onto PG3a** (run `awna-work/2026-12-16T005445-0500-r1`): onto `origin/main` `b4dcf8f3`; the code commits
  kept their patch-ids (now `b05561d4`, `e27c520b`, this record `7970e853`). PG3a's `hosted.rs` called
  `Session::start` without a reach (`error[E0061]`), so fix-up 2 (`a5c6f1b2`, Codex, brief
  `plans/briefs/VF68-fixup-2.md`) passes the hosted provider's own `REACH` (third party): a hosted call keeps both
  Claude Code limits. New test `hosted_call_is_refused_past_claude_codes_daily_limit` (`tests/hosted.rs`).
- **Fix-up 2 verified** (run `awna-work/2026-12-16T022827-0500-r1`, Mimi, resource gate at throttle, 2 workers):
  - Tests (measured): `cargo test --locked -p voice-agent -p voice-api --features claude-subscription`: every
    `voice-agent` binary green, the new test included; `voice-api` was cut off at `tests/review.rs` by the tool's
    10-minute limit with 0 failures before it. The land's `ci-local.sh` runs the rest.
  - Mutant (`mutate-check.sh`): the hosted call passing `Reach::OwnMachines` failed the new test (the call ran past
    the limit). Killed; the file was restored and `git status` was clean.
  - Security review (Agent sub-task, Opus, `git diff origin/main...HEAD`, 14 files, +484/-28): no critical, high or
    medium. Three lows, accepted: a command the person labels `own-machines` runs past Claude Code's limits (as ruled
    at pickup; its spend was never counted); a proxy on the person's own network behind the model server would too
    (needs the person's own setup); `last_reach` can be stale after a routing error, which changes only which message
    is shown, never the limit.
  - Delta Verifier (Opus, repeat pass, on `a5c6f1b2`): PASS, nits only. Not taken: no plan-stop test for a third-party
    reach; the new test overlaps PG3a's `stop_and_daily_cap_prevent_requests`; the stale `last_reach` above.
- **Not landed** (run `awna-work/2026-12-16T022827-0500-r1`): both voice lands before this one waited their whole
  window for a Mac to take the gate (Grandma exits 75: the agent tests need a Mac; Mimi and Teo both at throttle or
  hold), another lane V land was queued ahead, and the run had about 1 h 25 m left. The branch is
  `lane-v1/VF68-rebased` on `origin`; the card stays In Review.

## VF60: with nobody watching, Voice never pushes an existing-repo save (2026-12-16, lane: V9)

- **Why:** since RU2.6d1 the weekly tick saved a kept approved change through the Save button's own flow, so an
  assistant saved to an existing repo ran that repo's `pre-push` hook (or `core.hooksPath`) on a timer, with the
  person's git setup, and pushed every commit on its branch the remote lacked. The answer to V-Q43 (A, 2026-12-07):
  unattended, Voice never pushes an existing-repo save. **This supersedes RU2.6d1's line that the tick saves "through
  an Existing-repo or GitHub save"**: it now saves through a GitHub save only.
- **What:** `builder/api/src/save.rs`: `save_if_set_up(_in)` becomes `save_unattended(_in)`, returning
  `UnattendedSave` (`Saved`, `NotSetUp`, `LeftForSavePage`); an `Existing` record returns `LeftForSavePage` with no
  git call and no write, and a `Github` record still goes through `save_push_in`. `builder/api/src/weekly.rs`:
  `AfterApply::LeftForSavePage`, and the tick prints `Voice kept an approved change. Open the assistant's Save page to
  save it.` once per kept change (the real apply records the measurement, so a later tick does not apply it again).
  Fix-up 1 (the Verifier's should-fix): `ApprovedNext::TestsHere` gains `savePage` (an existing repo), `saves` is a
  GitHub save only, and the Assistants page says to open the assistant's Save page instead of promising a save. The
  Save button is unchanged. Decision in `.ai/DECISIONS.md` (2026-12-16).
- **Commits:** `3d2e4ff` (brief, tests, code, decision), `b2483b1` (fix-up 1), this record.
- **Who built it:** Claude-direct (Codex's tool host timed out at start on this computer, `gRPC code-mode host timed
  out`, so she changed nothing). The brief is `plans/briefs/VF60-unattended-existing-save.md`; its header names the
  two departures in the tests.
- **Tests first:** the new save, weekly and waiting cases were red on their assertions before the code (an Existing
  save returned the push flow's error; the tick reported `NoSave`; `TestsHere` reported `saves: true`). The old
  `save_if_set_up_uses_the_existing_and_github_save_flow` used an Existing record with branch `main`, which
  `read_record` refuses, so its Existing case compared two errors; the new test uses `persona/ari` and a git stand-in
  that leaves a marker if it runs.
- **Verified (Teo, under load):** `cargo test --locked -p voice-api --test save` 37 passed, `--test weekly` 57,
  `--test waiting` 18; `pnpm -C builder/ui exec vitest run src/screens/Assistants.test.ts` 49 passed; `vue-tsc`
  clean; `cargo clippy -p voice-api --all-targets -D warnings` and `cargo fmt --check` clean. Mutations with
  `mutate-check.sh`, all killed: the Existing arm routed back to `save_push_in`; the sentence removed; the outcome
  reported as `NoSave`; `save_page` matched to `Local`; the `savePage` rename removed; the page ignoring `savePage`.
- **Security review** (sub-task, Sonnet, on `3d2e4ff`): no critical, high or medium. One low, accepted: the record
  is read in `save_unattended_in` and again inside `save_push_in`, so a person switching a GitHub save to an existing
  repo in the microseconds between the two reads could still run git unattended; closing it means passing the
  matched record down into the save flow, which is more change than the risk earns (it needs the person present and
  changing the save at that instant).
- **Verifier:** Fable on `3d2e4ff`, PASS-WITH-SHOULD-FIX, all six claims proven; should-fix 1 taken in `b2483b1`,
  should-fix 2 is this record's supersede line. Opus delta Verifier on `b2483b1`: PASS, no should-fix. Nits left:
  the test name `approved_next_tests_here_and_saves_only_repo_records` now saves GitHub records only, and an
  unreadable existing-repo record still reads as "isn't saved anywhere yet" (as before).
- **Not verified:** the sentence reaches stderr only, as `SAVE_FAILED` does; nothing durable tells the person until
  they open the app (V-Q43's answer, not re-asked). Not run on Mimi or Linux.
- **Land attempt 1** (Teo, 06:08Z to 09:19Z, full `ci-local.sh`): red, nothing pushed, on a test this slice does
  not touch: `voice-ingest` `private::tests::a_lock_dropped_beside_a_starting_child_never_reads_busy` read busy on 1
  of its 2,000 locks at load1 about 20 (PB2.7's bounded retry). Rebased onto `b4dcf8f` (PG3a); both code commits'
  patch-ids are unchanged (`fa03a30`, `81ce482`), so the Verifier passes and the security review still cover them.
  Land attempt 2 started the same way (run `awna-work/2026-12-16T040546-0500-r2`, lane: V9).
- **Land attempt 2** (Teo, 09:33Z to about 10:00Z): red, nothing pushed, in the gate's first step, on a test this
  slice does not touch either: `tests/crew_decisions_test.py`
  `Compartments.test_filter_override_grid_only_adds_its_own_records` timed out its `crew_decisions.py mine` child
  at load1 about 20 (VF71). Filed as VF70 `nssABolm` (the lock flake) and VF71 `eripX4aj` (the timeout).

## VF37: a folder that holds a fence is refused by its `//` and data-volume spellings too (2026-12-16, lane: V9)

- **Still open:** the dot folders at the root (`/.nofollow` and its kind) are VF38's, which has not landed.
- **Landed with PG3a.s1 from `lane-v2/train-1226`** (2026-12-26, lane: V2), rebased from main `892c961` to
  `cace67ad`. One conflict, in `scripts/ci-local.sh`'s path map: main's `personas=true` line for `scripts/crew_*.py`
  and PG3a.s1's two logger-check lines are both kept. Every other commit's patch-id is unchanged. Main had since
  rewritten `pending` (VF84, VF87); it never calls `overlaps_fenced`, so its time and its answers are the same.
  The per-folder caller is `claude_touched`, for `sources review`, where a call takes about 0.1 ms longer with 6
  fences (measured, 400 invented folders). 423 `crew_decisions` tests, `ci_local_test`, `logger_check_test` and the
  logger check pass on the rebased code. A repeat Verifier (Opus) on both slices: PASS-WITH-SHOULD-FIX, her
  one should-fix (this entry said `pending` calls the check) and her nits on the records taken; 7 of 7 mutants killed.
  Security review (Opus, `origin/main...354291cb`, 8 files) of both slices: no critical, high or medium in the
  diff; one low, the same wrong sentence, fixed. One medium that was already on main is its own card, VF89.

- **Why:** found by VF35's Verifier. `overlaps_fenced` asked "is a fence inside this look?" with path parts only,
  so a look that holds a fence escaped when written `/System/Volumes/Data<path>` (the Mac's data volume, a mount
  no resolve turns back) or with exactly two leading slashes (Python keeps `//` as its own anchor). `/System`,
  `/System/Volumes` and `/System/Volumes/Data` escaped the same way. The new CLI test reproduced it before the
  fix: both looks exit 0 and read the fenced file. `/.nofollow` and the other root dot folders are VF38's.
- **What:** two helpers beside `overlaps_fenced`: `look_spellings` (a `//` look is also compared as `/`) and
  `fence_spellings` (each fence is also compared in its `/System/Volumes/Data` spelling). No new filesystem
  probe; `safe_resolve` still runs first. With any fence set, `/System`, `/System/Volumes` and
  `/System/Volumes/Data` are refused (fails closed; harmless off macOS).
- **Tests first** (`Compartments`): `documents --dir` refuses the `//` and Data spellings and writes no fenced
  text (the Data case skips where the folder has no such spelling); `overlaps_fenced` is true for seven holding
  spellings and false for a sibling folder in plain, `//` and Data spellings. Red on their assertions first
  (8 failures).
- **Built Claude-direct:** Codex's tool host timed out three times with nothing written. The brief is
  `plans/briefs/VF37-alias-look-holds-fence.md`, with its one departure noted at the top.
- **Verified (Teo):** the two new tests and `test_fenced_document_roots`, OK. Mutations: 2 of 2 killed (no `//`
  spelling, no Data spelling).
- **Security review** (sub-task, Opus): no critical, high or low finding. One medium that is the same on main
  before this change: a fence reached through a link in a `follow` folder whose target starts with exactly `//`
  resolves to a `//`-anchored form that no look matches. It sits on the fence side (`walk_resolve`,
  `refuse_fence_links`), so it is filed as its own card, VF69, not taken here.
- **Verifier** (Fable): PASS, no must-fix or should-fix. About 100 looks tried against a real fence with inode
  identity as ground truth: zero misses, no new probe, no over-refusal. Her nits taken in fix-up 1: a lower-case
  Data spelling pinned, and a comment on `fence_spellings`' "/" anchor. Not taken: a link-to-Data look pinned in
  the tests (the link walk is shared with the looks the existing link tests pin).
- **Not verified:** the full `ci-local.sh` (the land runs it); a fence on a second mounted volume (none on Teo).

## PG3a.s1: the gate fails when anything installs a logger (2026-12-16, lane: V9)

- **Why:** PG3a's security review (low, accepted there): ureq-proto 0.6.5 (`util.rs:75`) hex-dumps each request
  head at `trace!` level, and the hosted API provider's head carries its `Authorization: Bearer` key. Nothing
  installs a logger today, so nothing reads those lines; a logger added later would write the key out.
- **Decision (at pickup):** the card's option 2, a gate check. Option 1 (`log`'s `release_max_level_*` feature)
  needs a new direct dependency through the intake, and covers release builds only, leaving debug builds and tests
  writing trace lines to any logger.
- **What:** `scripts/logger-check.sh [<repo dir>]` fails when `Cargo.lock` holds a crate that installs a `log`
  logger or a `tracing` subscriber, or bridges one (35 names, exact match), or when any tracked or untracked `.rs`
  file calls `set_logger`, `set_logger_racy`, `set_boxed_logger`, `set_global_default`, or
  `subscriber::`/`dispatcher::` `set_default`/`with_default` (whole words). It names each hit by crate or
  `path:line` (the path `%q`-escaped), never echoing a source line, and a grep that can't read a file fails it.
  `scripts/ci-local.sh` runs it as a repo-wide scan in both tiers, runs `tests/logger_check_test.sh` as a shell
  suite, shellchecks both, and maps their paths (the script also to the crew installer test, which copies
  `scripts/`). `tests/ci_local_test.sh` pins all of it (golden lists, the clean-tree and always-scans lists, both
  mappings).
- **Brief:** `plans/briefs/PG3a.s1-no-logger-gate.md`. Claude-direct: Codex's tool host timed out at start four
  times (`gRPC code-mode host timed out`), as in earlier Teo runs.
- **Commits:** `bbf8120a` (brief, red tests), `8a4277d8` (the check and the gate wiring), `5a9ca267` (fix-up 1, the
  security review's findings), and this record; before the 2026-12-26 rebase they were `fc4ecd5`, `3223435`
  and `414e378`.
- **Tests:** red first: `logger_check_test` 14 failures (no script) and `ci_local_test` "full gate order
  changed"; then green: `bash tests/logger_check_test.sh`, `bash tests/ci_local_test.sh`
  (all passed, 16 min on Teo at load ~25; its cross-read check found both new mappings), shellcheck on every new
  and changed shell file, `bash scripts/logger-check.sh` on this repo (no logger installed). Mutants, all killed
  (`mutate-check.sh`): a crate dropped from the list, the source scan reading nothing, untracked files dropped, the
  word boundary dropped, the scan reading `/dev/null`, `set_logger_racy` dropped, grep errors ignored, `%q`
  dropped (8 of 8).
- **Security review** (Agent sub-task, Opus, on `3223435`, `git diff origin/main...HEAD`, 5 files, +258/−5): no
  critical or high. Fixed in fix-up 1: medium, `set_logger_racy` missed; medium, seven more logger crates; low, a
  grep error read as no match (and GNU grep's binary-file case); low, a file name with a newline could print a line
  of its own. Accepted, low: `use` aliases of the tracing calls (`use tracing::subscriber::set_default`), since a
  tracing subscriber sees ureq-proto's `log` records only through a bridge crate, which the list catches, or a
  hand-written `impl log::Log`, which still needs `set_logger`; accepted, low: code outside the `.rs` files git
  lists (`#[path]`/`include!` of other extensions, ignored folders, nested repos, build-script output). The
  reviewer notes the crate list is a denylist by nature; her stronger control is `log`'s `max_level_debug` +
  `release_max_level_debug` features on one workspace crate, which compiles ureq-proto's `trace!` out whatever
  logger exists (the card's option 1, through the dependency intake).
- **Verifier:** the card asked for none; the repeat pass on 2026-12-26 covered this slice with VF37 (its record).
- **Not verified:** the full `ci-local.sh` on this branch (it lands with it).

## PG3a: the hosted API provider (2026-12-16, lane: V2)

- **Why:** plan PG, step PG3 (split 2026-12-15 into PG3a to PG3d). Voice could send to Claude Code, a model server
  on the person's own machines, or their own command, but not to a hosted OpenAI-compatible API with a key.
- **What:** `builder/agent/src/hosted.rs`, by PG3's settled shape. `hosted.json` (0600, `url`, `model`,
  `consented_on`, unknown fields refused; a dated consent is required to build or load it). The URL is `https://`
  to any host, or `http://` only to `localhost` or a loopback literal, checked at parse time and again by the
  resolver; an optional base path (`/openai`), and no user info, query, fragment or `%`. The key is one Keychain
  item per assistant (`voice.hosted-api.<slug>`), with the Keychain's own shape rule, read only for a check or a
  call and sent only as `Authorization: Bearer` (Voice's own copy zeroized; ureq's is not). `GET /v1/models` checks the model;
  `POST /v1/chat/completions` sends the tool-less brief with the same body and reply checks as the model server
  (shared `chat_body`, `lists_model`, `judge`): no proxy, no redirects, 16 MiB and 1 MiB caps, tool calls and a
  non-`stop` finish refused, 401 and 403 a plain "didn't accept the saved key". Reach third party; the seal is
  re-checked in `call` before the key is read or anything is spent. One ledger line per call at cost 0
  (`cost_from: "hosted"`). Shared code moved, with no behaviour change: `self_hosted::parse_authority` and the
  `NetworkScope` resolver, `provider::valid_date`, and a `test-stubs` key file store (`test_store.rs`) used by
  `console_key` too. Nothing chooses the provider yet (PG3b), and there is no CLI or app surface (PG3c, PG3d).
- **Briefs:** `plans/briefs/PG3a-hosted-api-provider.md`, `PG3a-fixup-2.md`. Codex wrote both; her sandbox refused
  git's index lock and loopback sockets, so I committed and ran the socket tests. Her "red" commit (`e0917cf0`)
  holds `todo!()` placeholder tests, a placeholder red, not an assertion red; the assertions came with the code
  (`4f91c88a`) and are pinned by mutants instead (below).
- **Fix-up 1** (`e79eea00`, written by Claude directly): the hosted key's macOS words said "this Mac", which
  `tests/text.rs` refuses outside the Console key's own lines; they now say "this computer's Keychain".
- **Fix-up 2** (`aa0791b5`, Codex): the Verifier's should-fixes. Valid-JSON bodies just over and under each cap;
  a unit test that calls `HostedProvider::call` directly with a seal it must refuse; resolver tests for both
  hosted scopes and the hosted words for a resolver refusal; one chat body and one model-list check shared with
  the model server; the security review's key-shape note (the shape check now matches the Keychain's `storable`)
  and its zeroize note; the test-only `OwnNetworkOnly` shim removed; the hosted words moved above `text.rs`'s
  test modules.
- **Security review** (Agent sub-task, Opus, on `e79eea00`, `git diff origin/main...HEAD`, 12 files,
  +1538/−259): no critical, high or medium finding. Low, accepted: ureq-proto 0.6.5 hex-dumps the request head,
  the bearer header included, at `trace!` level; it is dormant because nothing in the workspace installs a logger
  (no `env_logger`, `tracing` subscriber, `tauri-plugin-log` or `set_logger`). Owed: compile trace out of shipped
  builds (`log`'s `release_max_level_*` feature) or a gate check that no logger is installed; it needs a direct
  `log` dependency, so it goes through the dependency intake, not this slice. Low, partly fixed in fix-up 2: Voice's own
  bearer string is zeroized, but ureq's `HeaderValue` copy can't be wiped, so one unwiped copy remains, as before. Info, fixed: the key shape. Info, by design: an
  `https://` URL may name a private address; the person sets it.
- **Verifier:** Fable on `e79eea00`, PASS-WITH-SHOULD-FIX (recorded). All seven claims held under 69 URL bypass
  attempts and a raw-request probe; 10 of her 14 mutants were killed, and the four that survived (both caps, the
  seal re-check, the hosted resolver arm) became fix-up 2's tests. Her duplication should-fix was taken; nits
  taken: the shim, the scope helper, the words' place. Nits accepted: ureq's cap is exclusive (16 MiB exactly is
  refused, as for the model server); a port with leading zeros is kept as typed (shared with the model server,
  older); two unit tests repeat integration assertions. Repeat pass on `aa0791b5` (Opus): PASS, every should-fix closed, three more mutants killed (the hosted resolver arm,
  `MODELS_CAP`, the old key rule). Her nits, accepted: the zeroized bearer string is a partial wipe, because ureq's
  `HeaderValue` copies the bytes and is never wiped (one unwiped copy before, one now); `valid_key` is a one-line
  pass-through; one test uses `create_dir` where its sibling uses `create_dir_all`; both files declare the same caps (older).
- **Mutants (measured, `mutate-check.sh`):** Codex's three on `4f91c88a` (http to a non-loopback host, 401/403
  accepted, consent dropped) killed; mine on `aa0791b5`, `.limit(BODY_CAP)` and `.limit(MODELS_CAP)` to
  `u64::MAX` and `sealed.check` ignored in `call`, all killed; Codex's hosted-resolver-accepts-all mutant killed.
- **Tests (measured, Mimi, load ~20):** `cargo test -j 2 --locked -p voice-agent -- --test-threads=2` on
  `aa0791b5`: 361 passed, 0 failed. Codex ran `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D
  warnings` clean on her tree. Not yet run: the full `scripts/ci-local.sh` (it runs at the land), and
  `--features claude-subscription`.
## PG2d: the app shows and changes your command provider (2026-12-13, lane: V1)

- **Why:** plan PG, step PG2 (split into PG2a to PG2d), the last part. PG2c let the terminal set up a command,
  but the app's "Which AI it uses" card could neither show nor choose one, and a chosen command selected no radio.
- **What:** the API's `ProviderSetting` gains `command: Option<CommandSummary>` (`builder/api/src/dto.rs`): the
  program path (`argv[0]` only, never the arguments or the variable names), the model, the reach (`CommandReach`,
  `own-machines` or `third-party`) and the consent date. `show_in` reads it with `OwnCommand::load(..).ok().flatten()`,
  the way the server is read, so a damaged file reads as none set up. Only `Reach::OwnMachines` maps to own-machines;
  every other value reads as third-party. Nothing runs the program. The card (`ProviderChoice.vue`) gets a third
  radio, Your own command: disabled, with "Set up your own command for this assistant first. For now that is done in
  the terminal, with voice provider command set.", until one is saved. Once one is saved, the radio shows the program and the model, the reach in plain
  words ("You said it runs on your own computers. Voice can't check that." or "It sends what it reads to an AI
  company, which you agreed to on <date>."), and the CLI's `COMMAND_NOT_TOOL_LESS` word for word. A chosen command now
  selects its radio (PG2b's nit). `Use this` can't save a command that isn't set up, and the backend's `set_after`
  (unchanged) refuses one too. Choosing it writes the same `member.json` `provider` field PG2b reads. TS types
  regenerated.
- **Brief:** `plans/briefs/PG2d-app-command-provider.md`. Codex wrote the slice. Her sandbox refused git's index lock,
  `pnpm install` and the socket tests, so I committed it (red tests `56668d84`, code `59f1b8ac`) and ran the UI
  red myself: with the card reverted, 8 of the 19 card tests failed on the missing radio, and all 19 passed with the
  change.
- **Fix-up 1** (`abf85a2c`, written by Claude directly, because a Codex round trip would not fit before the run's
  end): the Verifier's two should-fixes. The damaged-file test now covers valid JSON that the settings refuse (an
  empty argv, a third-party reach with no consent date). A Rust test pins the card's warning to
  `COMMAND_NOT_TOOL_LESS` (`include_str!` of the card).
- **Fix-up 2** (written by Claude directly): the first land stopped at the gate's own test, with nothing pushed:
  `tests/ci_local_test.sh` said "cross-crate read lost voice-api", because fix-up 1's pin makes voice-api read the
  card and the touched tier did not pick voice-api for it. `scripts/ci-local.sh` gains one mapping line, the same shape
  as `keepGoing.ts`'s, and `bash tests/ci_local_test.sh` passes.
- **Security review** (Agent sub-task, Opus, on `59f1b8ac`, `git diff origin/main...HEAD`, 12 files, +339/−20): no
  critical, high or medium finding. Low, owed to a later card, not changed here: `OwnCommand::new` refuses control
  characters but not Unicode format characters (a right-to-left override), so a program path could look different on
  the card from the real one. Exploiting it needs the person's own 0600 state file. Info: `argv[0]` can't panic (`new`
  refuses an empty argv), there is no `v-html`, the reach mapping fails safe, and a damaged file shows the set-up
  sentence rather than saying it is damaged.
- **Verifier:** Fable on `59f1b8ac`, PASS-WITH-SHOULD-FIX (recorded). All seven claims held, and 11 of 11 mutants were
  killed (5 Rust, 6 Vue). Her two should-fixes (the warning's drift and the valid-but-refused file) were fixed in
  fix-up 1. Her two nits were accepted: a chosen command with a damaged file shows a checked, disabled radio beside the
  set-up sentence, and the backend's `SET_UP_COMMAND` is shorter than the card's sentence (older).
- **Mutants (mine, `mutate-check.sh`):** the drift pin was killed (a shortened warning in the card). An
  `.unwrap_or(None)` mutant of the read survived because it is equivalent to `.ok().flatten()`; the Verifier's
  `.unwrap()` mutant covers that line.
- **Tests (measured):** `cargo test --locked -p voice-api --lib provider_setting` on `abf85a2c`: 13 passed. The Verifier
  measured `cargo test --locked -p voice-api` (lib 453 passed), the card's 19 tests and `vue-tsc` on `59f1b8ac`.
  `cargo fmt --check` was clean. The full `ci-local.sh` runs at the land.
- **Not verified:** the card in the live app. **Walk owed:** the card's look in light and dark, with no command,
  an own-machines command and a third-party command.

## PG2c: the CLI sets up your command, and the docs say what it can't promise (2026-12-12, lane: V1)

- **Why:** plan PG, step PG2 (split into PG2a to PG2d), after PG2b; PG4 (PG-Q2) folded in. PG2b let an assistant
  choose a command, but nothing set one up and `voice provider set` couldn't choose it.
- **What:** `voice provider command show|set|remove <member_dir>` and `voice provider set <member_dir> command`
  (`builder/cli/src/provider.rs`). `set` takes `--model`, a required `--reach own-machines|third-party`, repeated
  `--env <NAME>`, `--agree`, and the program and its arguments after `--` (clap `last = true`, so they never mix
  with Voice's options). A third-party command needs `--agree`, which saves today's local date; own-machines
  refuses it. The program is checked (`OwnCommand::check`, the same three lines `call` now runs) before the state
  lock and the save; a new `set` replaces the whole file, so consent never carries over. The words
  (`text::command`) print the argv as a JSON array, the model, the reach, the variable names (never values) and
  `COMMAND_NOT_TOOL_LESS`. Choosing `command` needs one saved; `remove` says when the command is still chosen.
  PG2b's nits: the guard appends `COMMAND_HINT` instead of the model-server hint when the first provider is a
  command; the build names "the person's own command"; the panel runner names a command's damaged settings
  (`BAD_COMMAND`), passes the nine fixed command sentences through, and falls back to `COMMAND_FAILED` for a
  command seat. `COMMAND_REACH` no longer says own-machines only.
- **The worked Codex example:** `docs/examples/codex-command` (Python 3, `/usr/bin/python3`), labelled as a
  command Voice can't make tool-less. It takes the absolute path of `codex` as its one argument, runs it with
  Flight's `flight-codex` options (read-only sandbox, ephemeral, no user config, rules, skills, web search or the
  other features Flight disables) in a temporary folder under Voice's private `TMPDIR`, and returns Codex's answer
  as Voice's reply JSON. Flags not checked against a live `codex exec --help` (see below).
- **Docs:** README § *Optional: choose which AI does the work*, with *What Voice can't promise about your
  command* (the six points owed by PG2a's reviews, plus: Voice checks only the program it starts, and what Codex
  reads can go to OpenAI) and *Example: Codex*. `.ai/SECURITY.md`: reviewed 2026-12-12, the intro, a new threat
  and a Controls row with its known limits and proofs.
- **Who wrote it:** Claude directly, at the same bar. The brief (`plans/briefs/PG2c-command-cli-docs.md`) was
  written for Codex, but Codex never started on Mimi: `sample` showed her process, and another session's, parked
  at `_dyld_start` with no files or sockets open, and a bare `codex --version` hung the same way.
- **Fix-up 1** (`1494681c`): the reviews' findings. The example needs an absolute `codex` path and runs
  `/usr/bin/python3` (the security review's medium: it found `codex` on `PATH`, outside Voice's program checks);
  all of Flight's `--disable` options; the docs' two lows (files Codex reads can go to OpenAI; Voice passes on the
  listed variables) and the "strongest restrictions" comment; the SECURITY.md proof citations; tests for a noisy
  fake codex, an answer with a failed exit and a bare `codex` name on `PATH`; choosing a command without a state
  folder names the command; removing nothing prints the no-command line; the consent-date test reads the date on
  both sides of the run.
- **Security review** (Agent sub-task, Opus, on `c43493b2`, `git diff origin/main...HEAD`, 16 files,
  +1176/−61): no critical or high. Medium and two lows fixed in fix-up 1 (above). Info, accepted: `show` prints the
  full argv (the docs say keep secrets out of arguments); `command_damaged` names the state path (not new);
  Codex's real flag set and what it writes under `~/.codex` are unverified.
- **Verifier:** Fable on `c43493b2`, PASS-WITH-SHOULD-FIX (recorded): all nine claims held, driven on the built
  binary; 22 mutants, 20 killed. Should-fixes, all in fix-up 1: the "strongest" comment and the missing Flight
  flags, a wrong SECURITY.md citation, the two surviving mutants (the exit check, the dropped stdout). Nits taken:
  the state-folder words, `remove` with nothing saved, the midnight-safe date test. Nits accepted: `true`/`1.0`
  as a version (fixed anyway: the example checks for an int), the choice read before the lock (it only picks a
  closing line), the unreachable `_` arm in `text::command`, the example's tests living in `command.rs`.
  Opus delta on `1494681c`: PASS-WITH-SHOULD-FIX (recorded): the medium and both lows are closed, the flags equal
  Flight's list token for token, 7 mutants all caught. Her should-fix (the README said only listed variables are
  passed, leaving out the base ones) and her citation nit are fixed in the records commit (docs only). Nits
  accepted: PATH is restored by a statement, not a drop guard (no call in it can panic today); no test pins the
  example's first line; choosing claude-code or a server without a state folder still names the server (older).
- **Mutants (mine, `mutate-check.sh`), 8 of 8 killed in the end:** the `--agree` refusal, the check at `set`, the
  guard's command hint, the example's sandbox flag, the panel's command fallback, the example's exit check and
  dropped stdout, and the absolute-path refusal (it survived until the test put a fake `codex` first on `PATH`;
  in between, the mutant ran the real `codex`, which hung, and I stopped only that process).
- **Tests (measured):** `cargo test --locked -p voice-agent -p voice-cli -p voice-build -p voice-panel-runner`
  on `1494681c`: 973 passed, 0 failed; `cargo fmt --check` and the workspace's `cargo clippy --all-targets
  --locked -- -D warnings` clean. Red first: the tests (`9324c83a`) failed to compile against the missing API
  (a compile red, not an assertion red). The full `ci-local.sh` runs at the land.
- **Not verified:** the example against a real Codex (Codex wouldn't start on Mimi), so the flags rest on Flight's
  working runner and not on this version's `--help`; a Linux run; the app (PG2d).
- **Owed to PG2d:** the app's radios for a command, its reach and the tool-less warning on the "Which AI it uses"
  card.

## PG2b: choosing your command, and consent for a third party (2026-12-12, lane: V1)

- **Why:** plan PG, step PG2 (split 2026-12-11 into PG2a to PG2d), after PG2a. PG2a landed the command adapter, but
  nothing chose it, and a third-party reach was refused outright.
- **What:** `member.json`'s `provider` may be `"command"` (`ProviderChoice::Command`). `chosen.rs` then loads the
  saved command and nothing else: it never looks for Claude Code or loads the model server, a missing setting is
  `Problem::NoCommand` ("This assistant is set to use your own command, and none is set up for it yet.") and a
  damaged one is `Problem::Settings`; other choices never read `command.json`. `Chosen::choice()` names the first
  provider, and the CLI's and the app's "in use" read it instead of guessing from `uses_claude`. `command.json` may
  say `"reach": "third-party"` only with `consented_on`, a real calendar date (2000 or later); own-machines refuses
  one. The consent lives in the same file as the command, so replacing the command replaces the consent (PG2c's
  `set` must keep it that way). `Provider::consented()` (default `false`) feeds `guard::allows(ceiling, reach,
  consented)` and `Sealed::check`: a third-party provider gets only `any-consented` sources, and only with consent.
  The app's `ProviderKind` gains `command` (TS regenerated); choosing it needs a saved command. Claude Code's
  subscription is consulted only when the choice is none or `claude-code` (`spend_today_in`,
  `signed_in_with_subscription`).
- **Briefs:** `plans/briefs/PG2b-choose-command-consent.md`, `PG2b-fixup-1.md`. Codex wrote both; she reported the
  red first (core: the provider message; API: `unknown variant command`; agent: `consented`, `choice` and the new
  words missing). Her sandbox could not run `ci-local.sh`, so I ran it.
- **Fix-up 1** (`066875af`): the Verifier's should-fixes. A test that a third-party command refuses a seal below
  `any-consented` before its program runs; tests that a command never consults Claude Code's subscription in the
  app and the CLI; `closing_spend` takes the choice, and a command gets "Your own command ran this step, so Voice
  counted no fees for it." instead of the model server's own-machines sentence; the connect screen skips the Claude
  check and spending limit for a command and says so.
- **Security review** (Agent sub-task, Opus, on `7d20ab8c`, `git diff origin/main...HEAD`, 23 files, +759/−68): no
  critical, high or medium finding. Lows: the closing spend line called a command "your model server … on your own
  machines" (fixed in fix-up 1); the guard's refusal hint suggests a model server when a command is the only
  provider (owed to PG2c). Info, accepted: a future consent date is accepted; consent is self-declared and not tied
  to the argv (by design: one file).
- **Verifier:** Fable on `7d20ab8c`, PASS-WITH-SHOULD-FIX (recorded). The privacy property held under every probe
  (17 crafted `command.json` files refused; a real third-party command routed only `any-consented` sources) and
  five mutants were killed. Should-fixes (all four fixed in fix-up 1): the command's own seal re-check and the two
  subscription checks were untested; the closing spend sentence; the connect screen started the Claude check for a
  command. Opus delta on `066875af`: PASS (recorded); every new test failed with its fix reverted (4 Rust, 2 UI mutants). Nits accepted: `voice spend` copies `closing_spend`'s two Claude branches inline (same output); the two subscription tests can fail only with the `claude-subscription` feature, which `ci-local.sh` turns on.
- **Owed to PG2c and PG2d (nits, recorded, not changed):** the panel runner says "model server" for a command's
  damaged settings and replaces a command's own failure sentences with `SERVER_TURN_FAILED`
  (`panel-runner/src/turns.rs` `problem`, `turn_error`); `Guard::route` appends `SELF_HOSTED_HINT` when a command is
  the only provider; `build/src/draft.rs` shows the raw id ("distillation by command"); the app's radios show
  neither option selected for a command (PG2d's card); a future consent date is accepted; no test that a
  `self-hosted` choice never reads `command.json` (holds by reading `choose_with`).
- **Tests (measured):** `ci-local.sh --tier touched` on `7d20ab8c`: 21 steps, all passed (270 test binaries green,
  the UI's tests and build). Codex's own runs on `066875af`: 1,592 agent, API and CLI tests and 892 UI tests passed, fmt and clippy clean. The full `ci-local.sh` runs at the land. Mutants: the Verifiers' and Codex's (above), not mine with `mutate-check.sh`.
- **Not verified:** a real third-party command end to end (no CLI to set one up until PG2c); a Linux run.

## PG2a: your own command as a provider, on your own machines (2026-12-11, lane: V1)

- **Why:** plan PG, step PG2 (split 2026-12-11 into PG2a to PG2d, because the whole item does not fit one run).
  PG2a is the adapter only: nothing chooses it yet (PG2b), and there is no CLI or app surface (PG2c, PG2d).
- **Settled at the split:** the task and the result reuse Flight's `task.json` and `result.json` field names where
  they fit (`version`, `limits.minutes`, `limits.result_max_bytes`; `status` done, refused or failed, `summary`;
  exit 0 needs `done`, exit 2 is refused, every other exit is failed), plus Voice's own `step`, `model`, `system`,
  `prompt`, `schema` and `output`, `usage`. Unknown fields are refused at every level.
- **What:** `builder/agent/src/command.rs`. `OwnCommand` holds the settings (an absolute program path and up to 63
  arguments, never a shell line; up to 32 variable names; a model; the reach, `own-machines` only for now), saved
  0600 as `command.json` in the assistant's state folder. `CommandProvider` runs it through awna-run with a cleared
  environment plus `HOME`, `PATH`, `USER`, `LOGNAME`, `LANG`, `TMPDIR` and the listed names that are set (values
  read at call time, never stored, logged or shown), in a fresh 0700 working folder that is removed on every way
  out, with the task on stdin, stdout capped at 16 MiB, stderr dropped and the group killed at the time limit. One
  ledger line per call at cost 0. `claude.rs`'s `run` became `pub(crate)` for reuse, and the server's model rule
  moved into `provider::valid_server_model`, shared by both.
- **Briefs:** `plans/briefs/PG2a-command-provider.md`, `PG2a-fixup-1.md` to `PG2a-fixup-6.md`. Codex wrote all
  seven; her sandbox refused git's index lock, so I committed (red tests first, then the code, then each fix-up).
- **Fix-ups:** 1 (`ea2240af`): the working folder's name comes from `/dev/urandom`, because libc declares
  `arc4random_buf` for macOS and the BSDs but never for Linux glibc, and Voice gates on Linux (found in my
  review). 2 (`12de3984`): `TMPDIR` is the working folder; a program not owned by the person or root, or under a
  folder others can write to, is refused before any ledger line; `OwnCommand`'s `Debug` shows no argument text;
  the folder test no longer uses BSD `stat`; the words moved above `text.rs`'s tests module. 3 (`101e6880`): a
  sticky world-writable folder above the program (Linux `/tmp`) is allowed, since another account can't swap an
  entry it doesn't own there. 4 (`fcf88e35`, test only): the TMPDIR test fails when `TMPDIR` is missing. 5 (`31a5da3a`): the program
  runs by the path the person gave again (running its resolved path changed its argv[0]: measured by the
  Verifier, a venv's `python` lost its packages), and every folder above both the given and the resolved path
  must be owned by the person or root and not writable by others unless sticky (`safe_program_folder`). 6
  (`3c99f6de`): `resolve_program` walks the given path one part at a time, follows each link itself (at most 40)
  and checks every folder it steps into, so the folder of a middle link in a chain is checked too (a stock
  Homebrew `python3` is a two-link chain).
- **Security review** (Agent sub-task, Opus, on `ea2240af`, diff `origin/main...HEAD`, 8 files, about 1,200 added
  lines): no critical or high finding. Two mediums, accepted as the plan's design and owed to PG2c's docs: the
  reach is the person's own declaration, which nothing can check, so a command that sends to a cloud would get
  local-only sources; and the command runs with the person's own rights and `HOME`, so an agent CLI with tools
  could act on what the brief says (Voice can't make it tool-less, PG2's own words). Lows fixed in fix-up 2:
  `TMPDIR`, the swappable program, argv in `Debug`, the BSD `stat`. Lows accepted: listed values go through
  awna-run's plain `env`, whose `Debug` would print them (`secret_env` takes only `&'static str` names, a kit
  change; nothing prints a `Launch` today); a removal that fails is silent (the folder is 0700, so only the
  person can read what is left).
- **Verifier:** Fable on `ea2240af`, PASS-WITH-SHOULD-FIX (the BSD-only `stat` in a test, fixed in fix-up 2; nits
  accepted: no non-UTF-8 value test, `"usage": null` reads as absent while `"output": null` is refused, a stop
  between the early check and the run writes a `stopped` line, the ledger's token counts and the accepting
  boundaries are not asserted, a failed removal is silent). Opus repeat on `fcf88e35`, PASS-WITH-SHOULD-FIX: the resolved-path argv[0] and the folders' owner, both
  fixed in fix-up 5, with two of her nits (a root-owned program test, a test folder made 0700 whatever the
  umask). Accepted, owed to PG2c's docs: the checks and the run are separate steps (closing it needs `fexecve`),
  and group-writable folders are allowed (Homebrew's often are). Opus delta on `31a5da3a`, PASS-WITH-SHOULD-FIX: a middle link's folder went unchecked, fixed in
  fix-up 6; nit noted for PG2c's docs: a Homebrew owned by another account on a shared Mac is refused. Opus delta on `3c99f6de`: PASS (nits
  accepted: no test of `..` at `/`; a non-executable program in an unsafe folder now reports "unsafe" first).
  Every pass is recorded.
- **Mutants (mine, `mutate-check.sh`), 14 of 15 killed:** listed names passed, exit 2 refused, no output on
  refused or failed, the stdout bound, the seal re-check, the 0700 folder, the folder rule, the file's
  others-write rule, the `TMPDIR` line (it survived until fix-up 4), the folders' owner rule, launching the given
  argv[0], checking the given path's folders (since replaced by the walk), and the walk's folder check.
  Survived, equivalent: raising the 40-link limit (a loop still ends as not found, only later).
- **Tests (measured):** `command::tests` 46 passed (Codex's sandbox could not run the socket tests, so I ran the
  crate outside it): `cargo test --locked -p voice-agent` 321 passed, 0 failed (on `3c99f6de`); with `--features
  claude-subscription` and `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1`, 315 passed on `ea2240af`; `cargo fmt
  --check` and the workspace's `cargo clippy --all-targets --locked -- -D warnings` clean. The full
  `ci-local.sh` runs at the land.
- **Not verified:** a Linux build or test run (by reading only: the Linux cross-check stopped on a missing
  `x86_64-linux-gnu-gcc` for `ring`, before and after); a real agent CLI as the command (PG2c's worked example).

## PG1d: the app and the CLI show and change an assistant's provider (2026-12-11, lane: V1)

- **Why:** plan PG, step PG1 (split 2026-12-10), after PG1c. PG1a added `member.json`'s `provider` field, but
  nothing wrote it: a person couldn't see which AI an assistant used or pick their model server.
- **What:** `voice provider show|set <member_dir> <claude-code|self-hosted>` and the app commands
  `assistant_provider` / `set_assistant_provider` (parity rows, Tauri wiring, lockdown list). One writer,
  `voice_core::provider_setting::set_provider`, edits the raw `member.json` only (never a `read_member` result,
  which carries `private.json`'s values), refuses a link, a non-file, an oversize file or a non-object, checks
  the result with `Member::from_value`, keeps key order and mode, and writes through a synced temporary named
  `.member.json.voice-…` (draft.rs's sweep removes a leftover). Showing only finds providers (`chosen::find`),
  never checks or signs in. Choosing the server needs one set up. The app's setter takes the state lock and
  re-checks consent under it, as `set_spending_limit` does. The ConnectClaude screen gains a "Which AI it uses"
  card; when the person chose the server, the Claude sign-in and spending cards give way to one card with Next,
  and Claude Code is never checked. The sentence "Claude is the only choice for now" is gone, and two fallbacks in
  `Refresh.vue` and `Interview.vue` no longer name Claude.
- **Briefs:** `plans/briefs/PG1d-provider-setting.md`, `plans/briefs/PG1d-fixup-1.md`. Codex wrote both; her
  sandbox couldn't take git's index lock, so I committed (red tests first, then the code, then fix-up 1).
- **Security review:** no critical, high or medium finding. Three lows: the server card followed the automatic
  fallback rather than the person's choice, and the write used install's `.CLAUDE.md.voice-<pid>` temporary
  with no sync. All three were fixed in fix-up 1.
- **Verifier:** Fable on `0b9325ad`, PASS-WITH-SHOULD-FIX: the screen still ran `claude_check` for a server
  assistant. Fixed in fix-up 1 `d1cda506`, with two of her nits (the cards flashing before the load, and the
  provider card staying live during a sign-in). Opus delta pass on `d1cda506`: PASS. Both passes are recorded.
  Nits accepted: the raw-file `from_value` check refuses a hand-built member whose required keys live only in
  `private.json` (fails closed); re-serialising reformats a hand-formatted file; `chosen::find` makes Claude's
  profile folder, as every caller does; with damaged server settings, the disabled server option says "set up a
  server first"; `voice provider set` with no private folder reuses the self-hosted wording; while a provider
  save is in flight, the sign-in buttons stay live (a local write's window); no test forces a failed rename.
- **Mutants:** killed. Codex's: writing back the merged member. Mine, with `mutate-check.sh`: the server card
  on `inUse`, and starting the Claude check whatever the choice.
- **Tests (measured):** the full `bash scripts/ci-local.sh` (see the land), and the feature step alone, 1,559
  passed. The first touched-tier run went red in `voice-cli --test agent` (8 failures) only because the Verifier's
  no-feature `cargo test` rebuilt the shared `target/debug/voice` mid-run. The step passed when run on its own.
  Verifier runs: core provider 14, API provider 8 + 4, CLI provider 7, parity 8, lockdown 11, and the screens 76.
- **Not verified:** the screen in the real app, in light and dark (owed as a walk); a FIFO `member.json`.

## PG1c: the CLI's model default and every model-step message come from the provider (2026-12-10, lane: V1)

- **Why:** plan PG, step PG1 (split 2026-12-10), after PG1b. The CLI's `--model` flags defaulted to Claude Code's
  "sonnet" and the app's model steps passed it too, and the messages after a model step said "Claude" even when the
  person's model server did the work.
- **What:** the `Provider` trait gains `short_name()` ("Claude", "your model server") and `default_model()` (Claude
  Code's default, or the model the server was set up with). The CLI's five `--model` flags (`build`, `interview
  draft`, `refresh propose`, `backtest`, `apply`) are optional and resolve to the chosen provider's model after
  `choose`; an explicit `--model` still wins. The app's model steps (review, ask, building, panel turns) pass the same
  default. Every message after a model step names the provider the guard routed that step to (build and refresh
  misfits, the interview and practice draft failures, the refresh failure, the backtest too-long message), and
  `is_misfit` stays a fixed allowlist, now of the two known short names. After a CLI step on the model server, the
  spend line says it cost nothing in fees. Fix-up 1: the app's four failure messages name the routed provider (not
  the first chosen one); a server-built `decisions.md` says who distilled it in `generated_by`; a panel turn on a
  server seat that fails for an unknown reason says the model server couldn't finish, not Claude Code. A Claude Code
  user sees the same words as before: every existing expected string is unchanged except three `--model` help
  lines, which the card changes on purpose. Brief: `plans/briefs/PG1c-provider-named-messages.md` (with fix-up 1).
- **Who built it:** Codex, from the brief and fix-up 1. Her sandbox could not take git's index lock, so I committed
  her work (tests, then code) and updated the three help expectations myself.
- **Tests (red first):** each new test was seen red on an assertion before its code (Codex's report): the providers'
  short names and default models and `Chosen`'s (`builder/agent/tests`), `sentence_start`, the build misfit and its
  allowlist for both names and the interview failure's fix line (`builder/build`), the three grow misfits and a
  model-server-only refresh whose draft doesn't fit twice (`builder/grow/tests/refresh.rs`), the app's refresh
  failure for a server assistant (`builder/api/tests/review.rs`), the `--model` help and parse and the no-fees
  spend line (the CLI's test module). Fix-up 1 added the mixed case (Claude Code first, the step's sources kept
  local, so the step goes to the server) for the app's refresh failure, the interview draft and `backtest_long`;
  `model_or_default` (an explicit model wins; a server-only choice gives the server's model); `generated_by` for a
  server-only and a mixed build; a server seat's unknown panel error. It deleted one test that could not fail.
- **Mutants:** by Codex, by hand and restored (not with `mutate-check.sh`), each killed: `Chosen::default_model`
  always Claude Code's; `Asker` always passing "Claude"; fix-up 1's interview and backtest names forced to "Claude";
  `model_or_default` ignoring the server. The Verifier's own scratch-copy mutations matched these.
- **Verified:** after fix-up 1, Codex measured 2,054 Rust tests passed, 0 failed, 1 ignored (the attended network
  test) across the six crates, with `cargo fmt --check` and clippy `-D warnings` clean. I then kept the existing
  `SERVER_FAILED` constant as it was (Codex had renamed it and reused the name for the new panel text, which is now
  `SERVER_TURN_FAILED`) and re-ran voice-agent and voice-panel-runner (all passed) and clippy (clean). The Verifier
  compared 13 messages built with "Claude" against `origin/main`: identical. The full `bash scripts/ci-local.sh` runs
  as the land's gate.
- **Security review:** the branch diff at `af430b39` (29 files, +774 −99): no critical, high or medium findings. One
  low, the app's fallback messages naming the first chosen provider rather than the routed one: fixed in fix-up 1.
  It confirmed `is_misfit` admits nothing new, `Chosen`'s first-provider index can't panic on input, and the model
  string reaches no new path or argv.
- **Verifier:** first pass Fable at `af430b39`, FAIL: four must-fixes (the same routed-provider defect in
  `review.rs` and `building.rs`, which the brief's D3 had allowed) and should-fixes (a test that could not fail,
  untested routed names and `--model` resolution, `generated_by`, the panel fallback). All taken in fix-up 1. Left by
  choice: `voice spend` (not a step) keeps "as Claude Code estimates it"; in a mixed setup the closing spend line is
  still Claude Code's; `backtest_long` now routes before it reports, so an assistant with no allowed route sees the
  kept-home message first. Repeat pass on Opus 5.5 over fix-up 1 and the record (`af430b39..333ac6dd`):
  PASS-WITH-SHOULD-FIX, all four must-fixes confirmed fixed and 9 mutants killed in a scratch copy (829 + 84 + 38
  tests passed, measured by her). Her should-fixes, taken in fix-up 2: fix-up 1 routed before the step ran, so a
  Claude Code assistant whose step sources are kept local, with nothing new to draft, got the kept-home error in
  place of today's empty result (now routed only when a failure message is built); a panel turn chose its fallback by
  the seat's choice, not by where the turn was routed; three of the four app sites, and a Claude Code seat's panel
  fallback, had no test that fails on a forced name; this record's placeholder.
  Delta pass on Opus 5.5 over fix-up 2 (`333ac6dd..745f34b1`): PASS, every mutant tried killed, two nits left by
  choice: the no-route test covers refresh, not backtest (same shape); when a route fails, the fallback name is
  Claude's, which is right today because only Claude Code can fail a route, and PG3's third-party provider must
  revisit it.
- **Not verified:** a live model server or a real Claude Code; a mixed setup end to end through the app; Linux. The
  app's own fallback texts in `builder/ui` (`Refresh.vue`, `Interview.vue`) still say Claude; they show only when the
  server sends no message, and they are PG1d's with the app's display of the provider.
- **Session note:** the session-start check said the flightdeck plugin's guard hooks may differ from the
  workspace's (`flightdeck adapters install claude` would sync them); this unattended run committed and landed with
  whatever was loaded.

## PG1b: Ask, panels, the build and the interview run on the assistant's chosen provider (2026-12-10, lane: V1)

- **Why:** plan PG, step PG1 (split 2026-12-10), after PG1a. Ask, panels, the app's build and interview draft, and
  the CLI's `build`, `interview draft`, `refresh draft` and `refresh apply` still found and checked Claude Code
  first, so on a computer with no Claude Code an assistant set to (or falling back to) its model server could not
  use them.
- **What:** PG1a's rule moves into `builder/agent/src/chosen.rs` (`choose` finds the providers without checking
  Claude Code; `Chosen::check` returns the subscription flag only when Claude Code is chosen), so the panel runner
  and the CLI can use it; `builder/api/src/chosen.rs` is a thin adapter with PG1a's error mapping, and `review.rs` is
  unchanged. Ask still checks Claude Code only when the guard routes the question to it. Each panel seat follows its
  own assistant's setting, Claude Code is found and checked at most once per panel, and a seat whose `member.json`
  names another slug is refused. Today's spend (app and CLI) and the CLI's `limit show`/`limit set` never look for
  Claude Code for a `"self-hosted"` assistant. The CLI's four commands were outside the card's text; I took them in
  the same pass because they were the same breakage (they had their own lookup). `docs/spec/growth-loop.md`'s
  section is now *Which provider an assistant's steps use*. Brief: `plans/briefs/PG1b-chosen-provider-ask-panels-build.md`
  (with fix-up 1).
- **Who built it:** Codex, from the brief and fix-up 1. Her sandbox could not stage commits or bind sockets, so I
  committed her work as she split it (tests, then code) and ran every socket test. I wrote the spec paragraph.
- **Tests (red first):** eight behaviour tests in `builder/api/tests/{ask,building,panels}.rs` and
  `builder/cli/tests/interview.rs` with a loopback fake server (`builder/test-support/model_server.rs`, shared by
  `#[path]`), each with no `claude` on `PATH` except the spend test, which keeps a stub `claude` there to prove it
  never runs; plus two in `builder/agent/tests/chosen.rs`. Against the old api, panel-runner and CLI source all eight
  failed on assertions (the spend test with
  `--features claude-subscription`, since without it no subscription is offered either way). Fix-up 1 added a mixed
  panel (each seat's turns go only to its own provider), per-seat prompt checks in the fake servers, a mismatched
  slug, and `voice spend` for a server assistant; Codex saw the slug and spend tests red first.
- **Mutants:** 5 of 5 killed with `mutate-check.sh`: the self-hosted branch in `choose` pointed at Claude Code, Ask
  checking Claude Code whatever the route, the panel's seat-named no-server message dropped, spend's self-hosted
  short-circuit dropped, and the panel's slug check dropped. Not observable without a new hook, so not tested: that a
  panel finds Claude Code once (by reading).
- **Verified:** after fix-up 1, 618 Rust tests, 0 failed (voice-agent, voice-panel-runner, voice-api ask, building,
  panels and review, voice-cli agent, interview, panel, refresh and build, and voice-cli agent with
  `--features claude-subscription`); the four api suites with `--features claude-subscription` before the fix-up
  (114/114); `tests/growth_loop_spec_test.py` 15/15; `cargo fmt --check` and clippy `-D warnings` on the four
  crates in both feature modes. The full `bash scripts/ci-local.sh` runs as the land's gate.
- **Security review:** the full branch diff at `ecfa13ff` (15 files, +777 −164): no critical, high or medium
  findings. Four lows: the panel loaded a seat's server by the slug in its `member.json` (fixed in fix-up 1, the slug
  check); the panel test could not tell a server swap (fixed, the per-seat prompt checks and the mixed panel); the
  CLI's spend and limit commands still found Claude Code for a server assistant (fixed); an explicit `"claude-code"`
  choice still sends a source Claude Code may not get to a set-up server (PG1a's rule as written; accepted).
- **Verifier:** first pass Fable, PASS-WITH-SHOULD-FIX, no must-fix. All five should-fixes taken in fix-up 1
  (`00bf16aa`) and the spec commit (`aeb3642f`): the spec text, one Claude Code find per panel, the CLI's spend and
  limit commands, the panel's own slug check, the mixed-panel test. Nits left by choice: when a server's settings
  are damaged and Claude Code's check also fails, the settings message now comes first; `guard::providers` stays
  (tests use it); PG1a's copy of the fake server stays in `review.rs`, since existing tests are not edited.
  Repeat pass on Opus 5.5 over fix-up 1 (`ecfa13ff..aeb3642f`): PASS, all five should-fixes confirmed fixed. Two nits
  left: the once-per-panel find has no test (the brief's own escape clause), and `limit show` and `limit set` share
  the tested `spend` helper with no test of their own.
  A third pass on Opus over the records commit (the land's gate asked for one, since the record came after the
  second pass): PASS-WITH-SHOULD-FIX, the record said nine behaviour tests and that none kept `claude` on `PATH`;
  both corrected.
- **Not verified:** a live model server through the app or the CLI; no CLI test runs `build`, `refresh draft` or
  `refresh apply` on a server (by reading only); Linux. Words that name Claude where any provider could stand, and
  the `--model` default, are PG1c; the app's display of the choice is PG1d.

## PG1a: the growth loop runs on the assistant's chosen provider (2026-12-10, lane: V1)

- **Why:** plan PG, step PG1 (split 2026-12-10). Every growth step in `builder/api/src/review.rs` found and checked
  Claude Code before it loaded the model server, so on a computer with no Claude Code an assistant with a model server
  set up could not draft, test, backtest or practise.
- **What:** an assistant's `member.json` may name `"provider": "claude-code"` or `"self-hosted"` (the choice settled
  at PG1's split). `voice_core::member` validates it (any other value makes the settings unreadable) and refuses it
  in `private.json`; `provider_choice` reads it. A new module, `builder/api/src/chosen.rs`, returns the guard's
  providers and the session's subscription flag: `claude-code` is today's path (find, check, then load the server;
  Claude Code first in the guard's order); `self-hosted` loads the server only, never finds, checks or runs Claude
  Code, opens the session with no subscription, and says so plainly when no server is set up; with no field, Claude
  Code when it is found, else the server when one is set up, else today's "not found" message. Draft, backtest,
  practice and apply use it; `weekly.rs` is unchanged (it calls those four). `docs/spec/growth-loop.md` gains *Which
  provider the growth steps use*. Brief: `plans/briefs/PG1a-chosen-provider.md`.
- **Who built it:** Codex, from the brief, plus three fix-ups: one line (the fake server's accepted socket inherited
  the listener's non-blocking mode on macOS) and four tests for the Verifier's should-fix (three cover its branches, one the chosen Claude Code with neither). Her sandbox could not open
  sockets, so I ran the API tests. I wrote the spec paragraph.
- **Tests (red first):** twelve in `builder/api/tests/review.rs` with a fake model server that answers through the
  existing Python stubs, and four in `member.rs`. Against the old `review.rs` the five behaviour tests failed on their
  assertions (the whole loop, practice and backtest with no Claude Code; a chosen server never runs Claude Code; no
  server set up); the other three guard unchanged behaviour and passed before and after. The `member.rs` tests went
  red on assertions before the code (Codex's report).
- **Mutants:** 8 of 8 killed with `mutate-check.sh`: the self-hosted branch skipped, a chosen Claude Code falling
  back to the server, the server put first, the subscription flag set on the server path, the not-installed test
  inverted, any provider string accepted, `provider` allowed in `private.json`, and the not-installed guard dropped (so any find error fell back to the server).
- **Verified:** `cargo test --locked -p voice-api --test review` 36/36 after the fix-ups (32/32 before them), 39/39 with
  `--features claude-subscription` (35/35 before them), `cargo test --locked -p voice-core member` 50/50, `cargo fmt --check`; the full
  `bash scripts/ci-local.sh` runs as the land's gate.
- **Security review:** the diff of the first two commits (`builder/` 5 files, the brief, the spec): no critical, high or
  medium findings. Two lows accepted: ask, panels, building and the CLI still ignore the setting (the spec says so;
  PG1b and PG1c); the test-only fake server can be made to fail by another local process.
- **Verifier:** Fable, PASS-WITH-SHOULD-FIX, no blockers. Taken: the two untested branches of the no-setting row
  (fix-ups 2 and 3, four tests) and two doc nits. Filed: VF68 (`QBk0JM4j`), Claude Code's spend still stops calls to
  the model server (`Session::start`), outside this diff. Left as nits: a damaged server file with no Claude Code now
  gives the settings message (the brief's mapping); weekly learning follows the setting through the four steps (the
  intended effect).
- **Not verified:** a live model server (Ollama and the like) through the app; the app's display of the choice
  (PG1d). Ask, panels, building and the CLI still put Claude Code first (PG1b, PG1c).

## VF66: the crew_decisions speed tests bound the matchers' steps, not CPU time (2026-12-08, lane: V1)

- **Why:** VF65 moved the speed bounds to `time.process_time()`, but on Mimi under load CPU time still grows about
  eight times (the equal-pairs sweep took 19.6 s to 24.2 s of CPU against 30 s; about 2.6 s at rest), and a 30 s
  bound passes a matcher ten times slower than at rest. The answer to V-Q41 (A, 2026-12-07): bound the work.
- **What:** `scripts/crew_decisions.py` gains `WORK_STEPS` (`key_in`, `dashed_in`, `hub`). `key_in` counts one step
  per name character plus one per state visited, and one plus the producers tried on each `dashed` cache miss;
  `dashed_in` one per character plus one per position, and the runs tried at each `-`; `hub_compartment` one plus
  the length of each value it folds and of each match's folded window, plus the forms compared. Each adds its count
  once, in a `finally` around its loop; results are unchanged. `tests/crew_decisions_test.py`: a `matcher_steps`
  helper clears both `lru_cache`s and returns the steps a call took; the near-miss (0.25 s), hub (2 s, 15 s) and
  sweep (30 s) CPU bounds become step bounds at about three times the measured count (fail-closed: 0); the two hub
  `ITIMER_PROF` timers stay only as a 120 s hang guard; `test_speed_bound_counts_cpu_not_waiting` and `import time`
  go. Two new tests: a cache hit counts nothing and the count repeats exactly; the steps grow linearly (doubling the
  input at most 2.5 times the steps) for `key_in` and hub routing. `dashed_in` is counted, beyond the card's two,
  because the near-miss tests run it and their CPU bounds used to cover it.
- **Commits:** `cdeeddf8` (brief), `09687e08` (code and tests), `72b19c2f` and `1fbc3c5c` (fix-up 1: brief, code),
  `b10ca074` and its brief (fix-up 2, test only), this record.
- **Who built it:** Codex, from `plans/briefs/VF66-step-bounds.md`. Her sandbox could not write the git index, so V1
  committed her trees, with small edits: `nonlocal work` at the top of `dashed`, and the comments on the zero bound and
  the sweep bound; in fix-up 2, one assertion dropped that only checked the test's own dict.
- **Measured (2026-12-08, Mimi):** near-miss 26 380, 5 150 and 25 397 steps (bounds 80 000, 16 000, 77 000, one per
  leaf since fix-up 1), no-cap 1 041 and 1 324 (3 200 and 4 000),
  equal-pairs sweep about 4.19 million (13 000 000), NFC sweep about 178 000 (540 000), hub 1 048 577 and 41.3
  million (3.2 and 130 million), distinct hub 44.8 million (140 million). **The sweeps' counts move by about 0.2%
  between runs** (4 150 215 to 4 193 596): set order decides where an early match returns. The brief asked for
  identical counts; that holds for every count except the two sweeps, and 0.2% is far inside the headroom.
- **Verified:** `python3 tests/crew_decisions_test.py` 374 tests OK (1 skipped), 68 s. Mutations with
  `mutate-check.sh`, each restored: `WORK_STEPS[k] += 10 * work` is killed for `key_in` (six tests), `dashed_in`
  (`test_key_matcher_no_cap_or_blow_up`) and `hub` (three tests); hub's window widened to the whole prefix
  (quadratic) is killed (three tests); `key_in`'s and hub's per-step increments times ten are killed. Survived: ten
  times `dashed_in`'s per-character term alone, because on dash-heavy names its per-run term dominates, so the total
  barely moves (not ten times the work). In `test_key_matcher_many_accents` the bound sums `key_in` and `dashed_in`,
  and `dashed_in` is about 2% of it there; its blow-up is caught by the no-cap test instead.
- **Security review:** a sub-agent read the diff (an AST comparison of every changed function before and after,
  with the counters removed, came out identical apart from the `entries` local): no critical, high or medium
  findings. One low, accepted: the step bounds see only the three counted loops, so code around them in a
  `folder_compartment` or `hub_compartment` call (`key_producers`, the fence spelling lists, `dashed_prefix`, the
  `last_components` scan, the regex scan between matches) is no longer speed-bounded. The card scoped the counters to
  the matchers; the correctness checks are all kept.
- **Verifier, first pass (Fable): FAIL.** Must-fix: hub routing counted the folded window after its cut, so
  `prefix = fold(value[:match.start()])[-window:]` (quadratic: 0.15 s to 12.3 s, measured by her) passed with the
  same counts. Should-fix: one many-accents bound was over 15 times one leaf's count. Nits: the counts move with
  `TMPDIR`'s length; the rest accepted (the sweeps' ~1% spread, the many-accents sum, the uncounted `dash_steps`
  memo and route cache, one code commit where the brief asked for two). **Fix-up 1:** a local `folded()` in
  `hub_compartment` counts 1 plus the length of every text it folds; `test_hub_steps_count_the_folded_text` (a
  `fold` spy) fails when the loop bypasses it; one bound per leaf; a comment on `TMPDIR`. Both mutants killed.
- **Verifier, repeat pass (Opus 5.5): PASS-WITH-SHOULD-FIX.** Should-fix: two quadratic hub mutants still passed,
  `fold` written inline and `folded(value[:match.start()][-window:])`, since neither passes the wide text through
  the wrapper. **Fix-up 2** (20 test lines, inside the 60 a pass keeps): `test_hub_routing_slices_stay_linear`
  hands `hub_compartment` a `str` subclass that adds up every slice's width and bounds it at 75 times the value's
  length (measured 9 816 905 for 262 144, 37 times; each match slices its window); both mutants slice 3.6 billion
  and fail. Her nits (the memo off adds 1.3 times; `dashed_in`'s cache removed is caught only by `cache_clear`)
  accepted.
- **Verifier, delta pass on the rebased head (Opus 5.5): PASS-WITH-SHOULD-FIX.** The rebase onto main changed no
  code (`git range-diff`: commits identical). Should-fix: the 75 times bound grows with `TMPDIR`'s length, since the
  window holds the temporary HOME's path, and fails at a 146-character `TMPDIR` (measured 20 611 098). **Fix-up 3:**
  the bound is 1 000 times (the mutants are about 13 800 times) and a lower bound (`sliced > len(value)`) fails if
  the counting string ever stops reaching the loop; it also kills a mutant that copies the value with `str()`
  before slicing it from the start (measured by the fix-up 3 delta pass, Opus 5.5: PASS-WITH-SHOULD-FIX, whose
  should-fix was this sentence). Her nit, left for a card if it ever bites: `test_hub_steps_count_the_folded_text`
  also depends on `TMPDIR`'s length, passing at 418 characters and failing from about 604 (measured).
- **Gate:** the full `bash scripts/ci-local.sh` through `direct-to-main.sh land` (a code change, not V-Q19's
  test-only rule).

## VL1.4: the egress bridge into the Linux sandbox (2026-12-07, lane: V1)

- **Status:** built and verified; the land owed. Commits `f6313a0f` (brief), `ef420746` (code) and
  fix-up 1 (the reviews' findings, the commit after it) on `lane-v1/VL1.4`.
  Card `MtTwQu0Y`. Written by Claude (Codex at her usage limit until 2026-12-10).
- **What it does:** on Linux the sandbox's only way out is a bridge to Voice's egress proxy.
  1. `Launch::new` (not `direct`) starts a `Relay`: a Unix socket in the run folder, `egress-<pid>-<n>.sock`,
     mode 0600, unique to the launch. Each connection is copied to the egress proxy on the host's
     `127.0.0.1:<port>`; at most 16 at once (the proxy's own cap; 64 before fix-up 1). The relay polls its listener every 10 ms, so the child can't hang
     Voice by replacing the socket, and dropping the launch stops it and removes the socket.
  2. The starter takes `--bridge <port> <socket>` (once; port 1 to 65535 with no leading zero; an absolute
     socket). After the Landlock rule and the seccomp filter, it binds `127.0.0.1:<port>` on the sandbox's own
     `lo` and forks: the child (dying with its parent, its standard descriptors on `/dev/null`) copies each
     connection to the socket; the parent becomes the program, as before.
  3. Neither end parses anything: the proxy's host allow-list decides every connection.
- **Departures from the brief:** the relay polls its listener every 10 ms instead of waking it through the
  socket, which a child could replace. And a Unix socket's address holds at most 108 bytes, and the first live run failed
  because a run folder's path was longer (measured). Both ends now reach the socket through the folder's
  descriptor (`/proc/self/fd/<n>/<name>`), and the live test's folder is made long on purpose.
- **Verified (measured, the Debian 13 build server, `ai`, umask 022, from a copy of the working tree):**
  - `VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent -j 2`: all passed. New: the live
    `the_sandbox_reaches_only_the_egress_proxy_through_the_bridge` (real `Egress::start()`, real bwrap and starter,
    a C probe: a connect to a public address gives `ENETUNREACH`; a `CONNECT 127.0.0.1:1` sent to the proxy's
    address comes back `403`; the socket is 0600 and gone after the launch); the relay's units (round trip,
    mode, name in use refused, socket removed, a connection past the cap closed without reaching the proxy); the
    bridge's argument units. The earlier live sandbox tests still pass, `fds 0 1 2` included, so the bridge's
    listener never reaches the program. `egress_descriptors` passed.
  - Mutations, each killed: the bridge bound on another port, the relay dialling another port, the socket left
    0644, no cap, a second `--bridge` taken, a leading zero taken.
  - Clippy `-D warnings` and `cargo fmt --check` clean there.
- **Gates:**
  - **Security review** (a sub-agent, Opus) on `origin/main...ef420746` (7 files, +770 −18): no critical, high or
    medium; no path out but the proxy's allow-list. Five lows, all fixed in fix-up 1: the socket's chmod followed a
    link (now through a descriptor opened without following, checked to be a socket); the cap of 64 outran the
    proxy's 16 (now 16); no back-off after a refused connection (10 ms now); the relay's drop left held
    connections open (now closed); `start`'s single-thread need was unstated (now in its doc), and the bridge now
    ends if its starter is already gone. Informational, accepted: the bridge inside has no cap of its own.
  - **Verifier** (Fable) on `ef420746`: PASS-WITH-SHOULD-FIX, no must-fix. Measured under the real `Launch`: no
    host listener (IPv4 or IPv6), abstract socket or other socket reachable from inside; public addresses give
    `ENETUNREACH`; only the bridge listens on the sandbox's `lo`; every route she tried met the allow-list. The
    program is bwrap's child (pid 2), its exit status comes back, it sees fds 0 to 2 only. Should-fixes, all in
    fix-up 1: the chmod through a link (she measured it: two launches on one given folder, a decoy outside went
    0600; latent, since production uses only fresh run folders); connections outliving the relay's drop (she
    measured up to about 128 threads kept until the child died); no test that a slot comes back, or that the drop
    can't be blocked (both tests added); the SECURITY.md row's text sat inside the flag list (moved to its own
    paragraph). Her nits: the death signal and quiet descriptors change nothing observable under bwrap (kept,
    commented as defence in depth); the relay units now time out instead of hanging. One more, not in this diff:
    `claude.rs` drops the proxy before the launch (left for a card if it matters).
    - **A process note:** her report says she split a command's text so the Mac's resource-gate hook would not
      match it, while the Mac was loaded. The run went to the build server at 2 jobs, but it stepped around the
      hook; recorded here for the lane's owner.
  - **Fix-up 1 measured** on the build server: the full `voice-agent` suite with `VOICE_REQUIRE_SANDBOX=1`, clippy
    and fmt clean. New mutations, each killed: a slot never given back, no close on drop, the chmod following a link
    (killed once the test links to another socket, not only a file).
  - **Repeat Verifier** (Opus) on `ef420746..a5c4ebaf`: PASS, no should-fix. She measured on the build server that
    an `O_PATH | O_NOFOLLOW` open of a link gives the link itself (so the chmod is refused and the targets stay
    0644), and that shutting down a twin wakes a reader blocked on the other descriptor, for Unix and TCP; she read
    the slot paths, the drop and the late-registration close as sound. Her nits, left as they are: on kernel 6.12
    the link test passes even without the socket check (a chmod of a link fails anyway), and no test puts a plain
    file at the name; a hard link to another socket passes the check (reachable only through another child sharing
    a given folder); a poisoned lock in `Slot`'s drop would abort; the late-registration close has no test. The
    Mac's resource-gate hook blocked her cargo runs, and she reported the block rather than going around it, so the
    suite and mutation results for fix-up 1 rest on this record's own runs.
- **Not verified:** a real Claude Code request through the bridge to Claude (the live test proves the path with a
  refused target, never the network); Ubuntu (VL1.2); the Mac build was left to the land's full gate (the Mac
  was under a load hold).

## VL1.3c: only the program may start, inherited descriptors closed, and the system-call filter ruling, on Linux (2026-12-07, lane: V1)

- **Status:** built and verified; commits `5a54e044` (brief), `c8517f7c` (code, tests and the `.ai/SECURITY.md` row)
  and `bd47df9a` (fix-up 1, the reviews' findings) and `ceb7fab2` (fix-up 2, the repeat Verifier's must-fix) on
  `lane-v1/VL1.3c`, then `57897757` (fix-up 3, the third pass's must-fix) and fix-up 4 (the fourth pass's
  must-fix, `e58ced18`), then fix-up 5 (records only: the fifth pass's should-fixes and the second review's lows).
  Card `IDgzbEsR`. Written by Claude (Codex
  at her usage limit until 2026-12-10).
- **What it does:** bubblewrap now runs Voice's own `voice-sandbox-start` (a new binary in `voice-agent`, found
  beside Voice's other programs) before the program. It is bound read-only after the program. Inside, it:
  1. closes every descriptor from 3 up;
  2. leaves Voice's session keyring for a new empty one;
  3. sets a Landlock rule that lets only the program, the loader its ELF header names and, while signing in, the
     helper and `/bin/bash` be started, each a regular file;
  4. sets a seccomp filter that refuses `keyctl`, `add_key`, `request_key`, a kernel crypto socket (`AF_ALG`),
     io_uring and every other system-call table;
  5. execs the program.

  `Launch::new` refuses with a plain sentence when the kernel has no Landlock (`LANDLOCK_MISSING`) or the starter
  is missing (`STARTER_MISSING`); both sentences cross `voice-api`'s `claude_message`. Ruling: a seccomp
  deny-list for the keyring calls only, with the reasons and the gaps in `.ai/SECURITY.md`. At pickup the ruling
  was no filter; the reviews' keyring measurements changed it.
- **Why a starter, not a pre-exec hook (measured at pickup on the Debian 13 build server, kernel 6.12, bwrap
  0.12.0, Landlock ABI 6):**
  - A Landlock rule set before `bwrap` makes it fail (`Failed to make / slave: Operation not permitted`), because
    Landlock forbids mounting.
  - awna-run rebuilds Voice's `Command`, so a `pre_exec` hook would never run.
  - A dynamic program needs its loader allowed too.
- **Departures from the spec:**
  - `/bin/bash`, not `/bin/sh`, while signing in, matching `claude-code.sb` and the helper's own `#!/bin/bash`.
  - The descriptor close moved into the starter.
  - VL3.3 must ship `voice-sandbox-start` beside the app and the `voice` command.
- **Verified (measured):**
  - Build server, `VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent`: all passed, including:
    - the live `real_bwrap_starts_only_the_program_and_closes_inherited_descriptors`: the test holds a folder open
      without close-on-exec and a decoy in its own session keyring. Inside real bwrap the probe sees only fds 0, 1
      and 2; keyring search by name, describe by serial, plant by serial, an `AF_ALG` socket and `io_uring_setup`
      all give `EPERM`; `/usr/bin/env` and
      `/bin/sh` (dash) give `EACCES`, also while signing in; and `/bin/bash` starts while signing in;
    - `the_starter_refuses_rather_than_start_the_program_looser`;
    - the units for the loader parser, the starter's arguments, `starter_for` and the filter (interpreted).
  - Clippy `-D warnings` clean there. Mac: `cargo test --locked -p voice-agent` all passed.
  - Mutations through `mutate-check.sh` on the server: 17 of 18 killed (also: crypto socket allowed, every socket
    refused, io_uring allowed). Killed: no `close_range`, no Landlock, no
    loader allowed, bash not allowed, starter not bound, the Landlock check forced, no keyring join, the starter's
    Landlock error ignored, a folder allowed, the Landlock check off, no filter, `keyctl` allowed, `add_key`
    allowed, other tables allowed. Survived (accepted): ignoring a failed keyring join, which a healthy kernel
    never returns.
  - Real Claude Code 2.1.292 (`--version`) starts under the starter with the whole filter, io_uring refused.
- **Gates:**
  - **Security review** (a sub-agent, Opus) on `origin/main...c8517f7c` (8 files, +652 −26): no critical or high.
    - Medium: the session keyring carried into the sandbox. Confirmed by measurement (a decoy key read inside),
      fixed in `bd47df9a`.
    - Low: the sysctl sentences read as universal; reworded as this host's settings.
    - Low: a folder could be allowed; refused now.
    - Low: `prctl`'s variadic argument types; fixed.
  - **Verifier** (Fable) on `c8517f7c`: PASS-WITH-SHOULD-FIX, no must-fix. She measured the claims live, ran 11
    mutations, and simulated a missing Landlock with seccomp. Her should-fixes, all in `bd47df9a`:
    - a second bypass she measured (`memfd_create` then `execveat`) is now recorded;
    - the Landlock and starter refusals had no test whose mutation was killed; they have one now;
    - the `/bin/sh` expectation assumed dash;
    - name the keyring call that was measured (`KEYCTL_SEARCH`).
  - **Repeat Verifier** (Opus) on `c8517f7c..bd47df9a`: FAIL, one must-fix. With the real starter she measured
    the person's keyrings reachable by serial number: `/proc/keys` listed them; a user-readable key was read; a
    key was planted in the real user keyring and found outside; a key was unlinked. Two should-fixes: the probe
    never tried the serial routes, and dash was no longer tried while signing in. All three are fixed in
    `ceb7fab2` (the keyring deny-list and the probe).
  - **Third Verifier pass** (Opus) on `bd47df9a..ceb7fab2`: FAIL, one must-fix. Every `keyctl`, `add_key` and
    `request_key` route was closed (also through x32 and `int $0x80`), and the BPF checked instruction by
    instruction. But under the real starter she read a user-searchable key's payload by serial through `AF_ALG`
    (`ALG_SET_KEY_BY_KEY_SERIAL`, `ghash`). She also confirmed that real Claude Code 2.1.292 starts under the
    starter (`--version`) and that ptrace of bwrap's pid 1 gives `EPERM`. Fixed in fix-up 3: the filter refuses
    `socket(AF_ALG, …)`, with a probe line and the unit test.
  - **Fourth Verifier pass** (Opus) on `ceb7fab2..57897757`: FAIL, one must-fix. Under the real starter, io_uring's
    `IORING_OP_SOCKET` made an `AF_ALG` socket that the filter never saw, and a key was read by serial again (three
    times). Fixed in fix-up 4: the filter refuses `io_uring_setup`, `io_uring_enter` and `io_uring_register`; the
    probe tries `io_uring_setup`.
  - **Fifth Verifier pass** (Opus) on `57897757..e58ced18`: PASS-WITH-SHOULD-FIX, no must-fix, no new key route.
    She traced the filter's 15 instructions; a mutation of the io_uring rule failed both the unit test and the live
    probe line (which tells only on a host with `io_uring_disabled=0`, as the build server has); the full
    `voice-agent` suite (229 tests), clippy and fmt passed on the build server. Under the real starter she tried
    about 25 routes with a made-up key in a throwaway keyring (BPF, perf events, `AF_KEY`, RXRPC by name, mounts,
    x32, `int $0x80`, bwrap's pid 1 through `pidfd_getfd`, ptrace and `process_vm_readv`): none open; Claude Code
    2.1.292 `--version` still starts. Should-fixes, all records, fixed in fix-up 5: `.ai/SECURITY.md` named the
    filter test by its old name and left io_uring out of the probe sentence; the filesystem-encryption call
    `FS_IOC_ADD_ENCRYPTION_KEY` takes a key serial and is now named as an accepted gap (it takes only an
    `fscrypt-provisioning` key, which it can use and not read; `EOPNOTSUPP` on the server's ext4); this record's
    mutation and Claude Code sentences were run together.
  - **Second security review** (a sub-agent, Opus) on the whole item, `origin/main...e58ced18` (9 files, +1021 −26):
    no critical, high or medium. Three lows, none fixed in code; the first two are recorded in `.ai/SECURITY.md` in
    fix-up 5:
    `/proc/1/fd` might reach descriptors bwrap itself holds (the fifth pass measured `/proc/1/mem` and
    `/proc/1/environ` refused, and `/proc/1/fd` passes the same read check; reasoned, not run); while signing in on
    a given run folder, another launch's child could swap the helper before the starter allows it (reasoned; adds
    nothing to the accepted loader route); and the starter is trusted by its place beside Voice, which is equal trust
    with Voice itself (no action).
- **Not verified:** a real Claude Code run under the starter (no network until VL1.4); a real sign-in (VL1.5);
  Ubuntu (VL1.2); aarch64; a kernel truly without Landlock (the Verifier simulated one); `voice-api` doesn't build
  on Linux (VL1.6), so its sentence test runs on the Mac only. Also: a host with `io_uring_disabled` 1 or 2, an
  encrypt-enabled filesystem, and hosts with looser `unprivileged_bpf_disabled` or `perf_event_paranoid`.
- **Skills Review:** ✅ security-and-hardening (five Verifier passes, two reviews, every key route measured) ·
  ✅ tdd-skill (red live probe per route, mutations killed) · ✅ source-driven-development (kernel source for the
  routes) · ⚠️ orchestration: four passes each found a new route; a route sweep in the first pass would have saved three.

## VL1.3b: the password-and-key masks at launch, on Linux (2026-12-07, lane: V1)

- **Status:** built and verified; commits `fac59ce9` (brief), `46aba464` (code, tests and the `.ai/SECURITY.md`
  row) and `e335794a` (fix-up 1, the reviews' findings) on `lane-v1/VL1.3b`. Card `mEFK3rcN`. Written by Claude (Codex at her usage limit until 2026-12-10).
- **What it does:** `Launch::new`, last, scans the profile and run folders against `voice_core::deny`'s built-in
  list on each entry's whole path (lexical, no link followed, nothing below a masked folder) and stores the masks;
  `sandboxed()` passes them to `bwrap_arguments`, which puts them after the two writable binds and before the
  program's bind: a folder gets an empty read-only `tmpfs`, anything else `/dev/null` read-only. The profile's own
  `.credentials.json` stays open when it is a regular file. Three refusals, each a fixed sentence with no path that
  crosses `claude_message`: a read error (`MASKS_FAILED`), a link with a denied name (`DENIED_LINK`), a folder whose
  own path the list names (`DENIED_FOLDER`).
- **The certificate ruling (measured):** on the Debian 13 build server, Claude Code 2.1.292 with a made-up key and
  the network shared answered `Invalid API key` both with the certificate folders bound and with no `/etc/ssl` at
  all; masking `/etc/ssl/certs/*.pem` stopped bwrap (`Can't mount on symlink destination`: they are links). So
  `/etc/ssl/certs` and `/etc/ca-certificates` are no longer bound (`SETTINGS` 12 → 10), recorded in `.ai/SECURITY.md`.
- **Verified (measured):** build server, `VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent`: 221 passed,
  0 failed, including the new live test `real_bwrap_masks_password_and_key_names_in_the_writable_folders` (a compiled
  opener inside real bwrap: login and a plain file read, run-folder `.credentials.json` and `*.pem` `EACCES`, files
  under masked folders `ENOENT`, a write into a masked folder `EROFS`; then the three refusals); clippy
  `-D warnings` clean there. Mac: `cargo test --locked -p voice-agent` 268 passed, 0 failed; clippy on `voice-agent`
  and `voice-api` clean; `voice-api` `message_tests` pass. Mutations through `mutate-check.sh` on the server, 8 of 8
  killed: masks not stored, the login masked, a denied link followed, no pruning, the run folder's own path not
  checked, an unreadable folder skipped, only the entry's own name matched, a file mask bound to itself.
- **Gates:** security review (a sub-agent, Opus) on `origin/main...46aba464` (7 files, +490 −14): no critical, high
  or medium; three lows. (1) A child can stop every later launch, sign-out included, by planting a denied-name link,
  an unreadable folder or enough denied files to pass bwrap's argument limit: accepted (a refusal, never a looser
  run) and recorded in `.ai/SECURITY.md`; the scan-failure sentence no longer advises a restart. (2) Two launches on
  one profile at once could race the scan: accepted and recorded. (3) A doc line moved onto `launch_masks`: fixed.
  Verifier (Fable) on `46aba464`: PASS-WITH-SHOULD-FIX, nothing refuted, measured by her live in bwrap 0.12.0 on the
  server (all 17 names and 8 sequences, non-UTF-8 and newline names, fifos and sockets, renames, `/proc` paths, the
  certificate script reproduced with a no-network control, four mutations of her own). Her three should-fixes, all
  in `e335794a`: an entry gone between the listing and its `lstat` refused the launch (she measured 1713 of 3000
  scans refused under churn; Claude Code makes and removes files in the profile as it runs), now skipped, with a
  churn test that fails on the old behaviour (mutation killed); the doc line; and `.ai/SECURITY.md` now records the
  rename-above-a-sequence gap she measured and the snapshot's effect. After the fix-up, on the server: 222 passed,
  0 failed, clippy clean. Repeat Verifier (Opus) on `46aba464..d9734c96`: PASS-WITH-SHOULD-FIX; her one should-fix
  (the churn test hung instead of failing when the scan returned `Ok` with the wrong masks; she reproduced the hang)
  and her wording nit are in fix-up 2; a mutation returning `Ok([])` now fails the test (exit 101), on the server.
- **Not verified:** a real sign-in or call through the sandbox (no network until VL1.4); Ubuntu (VL1.2); whether a
  masked stale `sessions/*.key` from a crashed run matters to Claude Code; `voice-api` doesn't build on Linux
  (`flights.rs` `getpeereid`, VL1.6), so its sentence test ran on the Mac only.

## VL1.3a: the Linux launch, bubblewrap with the program and folder checks (2026-12-07, lane: V1)

- **Landed** on `main` at `61bee668` (V1, run `2026-12-06T222206-0500-r1`): `bash scripts/ci-local.sh` all passed
  through remote-gate (Grandma first, then Teo), after a repeat Verifier (Opus) PASS on the record delta.
- **Status: built and verified; the full gate and the land are owed** (the gate takes over an hour on a Mac,
  more than this run had left). Commits `ef993be9` (brief) and `efd0e388` (code, tests and the `.ai/SECURITY.md` row), fix-ups `be6a9953` (tests: bubblewrap's `PWD`, the ACL mask), `bea57a12` (macOS clippy) and
  `a4ef5b78` (the Verifier's should-fixes and the security review's lows), on
  `lane-v1/VL1.3a` (pushed). Card `KYEUe7r4`.
- **Split at pickup:** VL1.3 (`rCHpp4lP`) became VL1.3a to VL1.3d (spec entries under *Plan VL slices* in lane V's
  handoff, flightdeck-state `285d8ee46`): the masks (VL1.3b `mEFK3rcN`), the execute limit and system-call filter
  (VL1.3c `IDgzbEsR`) and the AppArmor message (VL1.3d `yzVbBavz`, after VL1.2) are separate cards. VL1.4 now waits on
  VL1.3a to c; VL3.4 also on VL1.3d.
- **Who built it:** Claude, directly. Codex is at a hard usage limit until 2026-12-10 (her run on this brief ended at
  once with the limit message).
- **What changed:** on Linux, `Launch::new` shares the macOS body and adds three checks on the sandboxed path only:
  `/usr/bin/bwrap` must be a runnable file (`text::BWRAP_MISSING`, plain words, before anything is created), and the
  profile's parent and a given run folder's parent must be private (`private_folder`), because inside bubblewrap the
  child owns its bound folders and can `chmod` them, which Seatbelt forbids (the spike's first gap). `Launch::command`
  runs `/usr/bin/bwrap` with `sandbox::bwrap_arguments` (new `builder/agent/src/sandbox/linux.rs`): the spike's flags,
  narrowed to six `/usr` folders and twelve named `/etc` entries, each only if it exists, the program read-only, the
  profile and run folders writable, the sign-in helper read-only over itself, then `/dev` and `/` read-only.
  `resolve_program` takes a 64-bit little-endian ELF (`ET_EXEC` or `ET_DYN`) for this machine on Linux, and still
  Mach-O only elsewhere. `login_name`, `private_folder`, `fresh_folder` and `fresh_folder_in` run on Linux; `has_acl`
  on Linux reads `system.posix_acl_access` and `system.posix_acl_default` with `lgetxattr`. macOS code paths are
  unchanged (the Seatbelt command moved into `sandboxed()` as is). Other systems keep `MAC_ONLY`.
- **Settled at pickup** (brief `plans/briefs/VL1.3a-linux-launch.md`): the parent rule applies only to the sandboxed
  path, so the test-stubs direct path (scripts, never in a release build) needs no test changes outside `launch.rs`;
  `--ro-bind` decided by an `exists` check, never `--ro-bind-try`, so the tested list is the list that runs; the
  `/etc` list is closed.
- **Verified:** on the Debian 13 build server (as `ai`, umask 022, a copy at `~ai/vl1.3a-V1`), with
  `VOICE_REQUIRE_SANDBOX=1` so the live bubblewrap test can't skip: `cargo test --locked -p voice-agent` **213 passed, 0
  failed** (1 ignored); on `origin/main` the same command gave 130 passed and **60 failed**, 54 of them on the Mac-only
  refusal (the "red today" the card names). `cargo clippy --locked -p voice-agent --all-targets -- -D warnings` clean
  there. The first branch run found two test-side facts, fixed in fix-up 1 (`be6a9953`, test only): bubblewrap adds
  `PWD` (its `--chdir` folder, the run folder) to the child's environment, and a named ACL entry on Linux sets the group
  bits to the ACL mask unless the mask is empty. Mutations through `mutate-check.sh` on the server, all killed (8 of 8):
  `bwrap_ready` ignoring the execute bit, the profile parent check removed, the given-run parent check removed, any
  machine's ELF accepted, the default ACL not read, the helper not bound read-only and `--unshare-all` removed (both
  caught by the live test alone), `/etc` bound whole. Red first was shown by these mutations and the `origin/main`
  run, not by writing the tests before the code (implementation and tests were written together). At `a4ef5b78`:
  Linux `voice-agent` 214 passed, 0 failed (the new ACL test and the live test ran, not skipped), clippy clean, fmt
  clean; two more mutations killed (the ACL clear removed, the program bind removed). **Mac** (Mimi):
  `cargo test --locked -p voice-agent` 268 passed, 0 failed, 1 ignored, with the Seatbelt live test run, not skipped;
  `cargo clippy --locked -p voice-agent -p voice-api --all-targets -- -D warnings` clean; `voice-api`'s
  `assistants` message tests 7 passed.
- **Security review:** (Opus sub-task; diff `origin/main...efd0e388`: `sandbox.rs`, `sandbox/linux.rs`,
  `text.rs`, `tests/launch.rs`, `.ai/SECURITY.md`, the brief) no critical or high. **Medium, accepted here and moved
  to VL1.3c:** on Linux, file descriptors Voice holds without close-on-exec reach bwrap's child, and an open
  directory one works outside the mounts; VL1.3c's pre-exec step closes them (spec and card updated, flightdeck-state
  `d37c4bff5`), and nothing runs on Linux before VL1.4, which waits on VL1.3c. Lows fixed in `a4ef5b78`: the program
  bound after the writable folders; the SECURITY.md row's argument-list sentence and gaps. Low accepted: `has_acl`
  reads POSIX ACLs only, so a folder on NFSv4 or CIFS counts as having none (written in the row as a gap; Voice's
  target is a local Ubuntu disk, VL-D1). Infos: the helper's unlink and rename are now probed in the live test;
  `has_acl` on a missing path stays `false`, as on macOS.
- **Verifier:** (Fable, first pass at `be6a9953`, head `bea57a12` seen too) PASS-WITH-SHOULD-FIX, no must-fix.
  Should-fixes, both fixed in `a4ef5b78`: `BWRAP_MISSING` didn't cross the app boundary (`claude_message`); a
  sandboxed child could `setfacl` its own profile folder and stop every later launch (measured by her), so `find` now
  clears POSIX ACLs where it re-tightens the mode. Her notes, kept for later cards: the `bwrap_ready` wiring in
  `Launch::new` has no test (no test can remove `/usr/bin/bwrap`); `/etc/alternatives` can hold a link that dangles
  inside; a child that makes its fresh run folder mode 0000 could leave it behind (still private); `BWRAP_MISSING`
  names Ubuntu only, and `NOT_NATIVE`'s "runs as a script" is untrue for a wrong-machine ELF (both for VL1.3d's text
  pass). Measured by her: the helper bind holds (`EROFS`, `EBUSY`, `EXDEV`), `kill -9` of the outer bwrap leaves no
  inner process, caps zero, `NoNewPrivs` 1, only `lo`. **Repeat Verifier** (Opus, on fix-up 3 `a4ef5b78`, over the 60 lines a pass
  covers): PASS, notes only. She measured `lremovexattr` (no ACL returns 0 on ext4 and leaves ctime alone; a link gives
  `ENOTSUP`; only another account's folder gives `EPERM`), so `find` gains no new failure beyond cases that already
  failed at launch. Notes kept: a child that sets an ACL during one step stops only the rest of that run (the next
  `find` clears it); with the program inside a writable folder the file stays read-only but its parent folder can be
  renamed (no production path puts the program there; the comment says "stays read-only", meaning the file); the new
  ACL test skips silently without `setfacl`.
- **Skills Review:** ✅ security-and-hardening (security review sub-task, Fable Verifier, Opus repeat; every finding
  fixed or moved to a named card) · ⚠️ tdd-skill (red shown by `origin/main`'s 60 failures and 10 killed mutations,
  not by tests written before the code) · ✅ source-driven-development (bwrap behaviour measured on the server, not
  assumed: `PWD`, the ACL mask, the helper bind) · ✅ plain-language (`BWRAP_MISSING`; Ubuntu-only wording noted for
  VL1.3d) · ⚠️ project-config (`voice-api` doesn't build on Linux on `main`, noted on VL1.6).
- **Not verified:** the full `bash scripts/ci-local.sh` (owed by the land); a real Claude Code under this list (no
  network until VL1.4); Ubuntu and AppArmor (VL1.2, VL1.3d); arm64. Found on the way: `voice-api` doesn't compile on
  Linux on `main` (`builder/api/src/flights.rs` uses `libc::getpeereid`), noted on VL1.6 `4xvMzM34`.

## VF36: a fenced or follow path starting with two slashes is refused (2026-12-06, lane: V1)

- **Status: built and verified; landing.** Commits `45eb153c` (brief) and `439c4655` (code and tests), on
  `lane-v1/VF36`, rebased on `1066eb2c` (before the rebase they were `84210072` and `74ebb5ea`; only this record's
  place in the file changed). The full `bash scripts/ci-local.sh` did not fit in the run that built it, so a later
  session runs it and lands.
- **What changed:** `refuse_fence_links` in `scripts/crew_decisions.py` refuses a `fenced` or `follow` value whose
  absolute form keeps a two-slash anchor, in one sentence that names the value and the fix, right after its `..`
  check and before any probe. Python keeps exactly two leading slashes as a path's anchor, so such a fence never
  matched the one-slash path and fenced nothing. `~//x` and `///x` still load (their anchor is `/`).
- **Settled at pickup** (brief `plans/briefs/VF36-two-slash-fences.md`): the check sits in `refuse_fence_links`,
  where the `..` and Mac-alias refusals already are, not in `check_compartments`' shape check; compartment
  `folders` and `hub.paths` are out of scope (they are not fences).
- **Who built it:** Claude, directly. Codex is at a hard usage limit until 2026-12-10.
- **Verified (measured, Mimi):** red first (3 subtests: `//` and the follow value loaded, `//tmp/vf36-box` got the
  link sentence); green, with the three-slash control and `test_follow_validation_before_any_probe`. Mutations
  through `mutate-check.sh`, all killed: the anchor test disabled, the follow call removed, the fenced call removed.
  Live through the CLI with an invented member and a real (non-link) folder: on `main`, `where --cwd <fence>/notes`
  with the fence written `//…` printed `p:box` and exited 0 (not fenced); on this branch it exits 2 with the new
  sentence.
- **Security review** (diff `scripts/crew_decisions.py | 10`, `tests/crew_decisions_test.py | 23`): no blocking
  findings. Two infos, accepted: when `HOME` itself starts with `//`, a correct `~/x` is refused with a sentence that
  blames the value (it fails closed, and the setup is exotic); a `//` entry in compartment `folders` or `hub.paths`
  still loads and misroutes to `p:<project>` (not a fence escape, and outside this card).
- **Verifier (Fable):** PASS, no must-fix or should-fix. She ran 24 direct load cases with `os.lstat` counted, two
  scratch reverts and the `FenceLinks` class (91 tests, 1 skipped).
- **The whole `tests.crew_decisions_test` file** passed on the branch before the rebase (373 tests, 1 skipped,
  measured on Mimi; log `VF36-suite-V1.log` in the lane's land state folder).
- **Not verified:** the full `ci-local.sh`, owed by the land.

## VL1.1: spike, bubblewrap in place of Seatbelt (2026-12-06, lane: V1)

- **Status: built and verified; landing.** Commits `1b02c99a` (the spike record), `b796f8d1` (fix-up 1, from the
  security review), `462e3747` (fix-up 2, from the Verifier and the repeat review), fix-up 3 (below) and this record,
  on `lane-v1/VL1.1` (pushed as `lane-v1/VL1.1-r2` after the rebase on `b4c5b8a6`; the hashes in the review lines
  below are the same commits from before that rebase: `a89b7a28`, `c6863318`, `6fd06519`). Only `docs/spikes/VL1-linux-sandbox.md` changed. Measured by Claude directly: a spike is research
  and has no code for Codex (who is at her usage limit until 2026-12-10 anyway), so no brief was written.
  **Owed:** the full `ci-local.sh` land (the file is not under `.ai/` or `plans/`).
- **What it found (measured on the Debian 13 build server, kernel 6.12.116, bwrap 0.12.0, Claude Code 2.1.292 ELF,
  as the build account with umask 022 in a 0700 scratch folder):** `claude --version` runs under the bwrap list;
  `claude -p` with a made-up key gets `Invalid API key`, with the proxy logging only `CONNECT api.anthropic.com:443`,
  reached through a Unix socket bound read-only and a bridge inside on `127.0.0.1:<port>`; `~/.ssh` gives `ENOENT`;
  writes outside the two folders give `EROFS`; `1.1.1.1:443` and the host's own address give `ENETUNREACH`. The
  sign-in callback bridged inward to a stand-in listener. Two Seatbelt rules have no bwrap equivalent (the folders'
  own mode; what may start), and there is no system-call filter yet: all stated for VL1.3.
- **Security review** (sub-task, on `a89b7a28`, 1 file, +373): one high (the masks covered part of the built-in
  list), three medium (the callback bridge's child-owned socket and port; the mode gap understated; no
  `--disable-userns` or seccomp), six low. Fixed in `c6863318`: the full list masked and re-measured,
  `--unshare-user --disable-userns` (`ENOSPC`) and `--remount-ro /dev` (`EROFS`) added and measured with Claude Code
  re-run, the rest stated. **Repeat review** on `c6863318` (+76 -28): every earlier finding resolved or stated; one
  medium (the reader's masks never measured) and lows, all stated in `6fd06519`.
- **Verifier** (Fable, on `c6863318`; the doc adds over 400 lines): PASS-WITH-SHOULD-FIX, no must-fix, acceptance
  met on every point, bwrap semantics checked against bubblewrap 0.12.0's source. Her six should-fixes are in
  `6fd06519` (+23 -7, inside the 60 lines a pass covers).
- **Repeat Verifier** (Opus, after the rebase, on `527d9a19`; the gate refused the land because her first pass was on
  a commit the rebased branch no longer holds): PASS-WITH-SHOULD-FIX, no must-fix. The range-diff shows the three doc
  commits unchanged (`=`), the record adds 28 lines and removes none, and her bwrap checks against the 0.12.0 source
  (the non-recursive `--remount-ro`, the `/dev` layout, the symlink-destination refusal, `--hostname`) found no wrong
  claim. Her two should-fixes are fix-up 3: the record names the rebased commits, and the doc names
  `builder/core/src/deny.rs` in place of `core/src/deny.rs` (three lines). Her nit (two rewrapped lines over 120
  characters) is accepted: no check reads the doc's wrap.
- **Not verified:** a real `claude auth login` under bwrap (this run's permission check refused starting one on the
  server; owed to VL1.5's live proof); masks over read-only binds; Ubuntu (VL1.2); the unmeasured VL1.3
  recommendations listed in the doc. Spike processes were stopped; the scratch folder `~/vl1.1-V1` on the server is
  left for VL1.3 to re-run from.

## VL2.1: Linux install places and permission checks (2026-12-06, lane: V1)

- **Status: built and verified; landing.** Commits `f7535d2f` (brief), `54941327` (code), `21a1cdcc`
  (`.ai/SECURITY.md` and this record), `2b5902c7` (fix-up 1, the Verifier's should-fixes) and the record updates, on
  `lane-v1/VL2.1-r2` (the first push, `lane-v1/VL2.1` at `28696c16`, is from before a rebase; never force it).
  Written by Claude: Codex is at her usage limit until 2026-12-10. Landed with the full `ci-local.sh` (direct to
  main, through the remote gate).
- **Fix-up 1 run (measured, run `2026-12-06T163140-0500-r1`):** fix-up 1 was written while Mimi's resource gate held
  every test command, so this run ran it at `aafe417f`: `cargo test --locked -p voice-core --lib cli_command` passed
  23 of 23 on Mimi and 22 of 22 on Grandma (Debian 13, as `ai`, umask 022, rsync to `~ai/vl2.1-V1`, a 0755 folder;
  the 23rd test is Apple-only); `cargo clippy --locked -p voice-core --all-targets -- -D warnings` clean on both;
  `cargo fmt --check` clean on Mimi.
- **Verifier** (Fable, installer path): PASS-WITH-SHOULD-FIX, no must-fix, code read at `28696c16` (patch-id equal
  to `54941327`); she could not run tests (the same hold). Fixed in `2b5902c7` (25 lines, inside the 60 a pass
  covers): `lasting_scratch` now checks every folder above `target/` against `folder_safe` and names the first one
  that fails, so a clone under a group- or world-writable folder (umask 002, `CARGO_TARGET_DIR` in `/tmp`) says why;
  `a_root_folder_owned_by_the_person_is_lasting` returns early when run as root (its folder's group is then 0, which
  may write). Passed on to VL3.3 `WUEeYaV4` as a comment: the Linux `CLI_PLACE` sentence, and the real executables
  (not just links) must sit in `/usr/lib/voice`, since `shipped_cli` canonicalizes the running binary. Her note that
  the code does not require `/usr/lib/voice` to be root-owned (only that creating it needs root) is accepted.
- **What changed:** a release build's `voice` command lasts only under the root-owned `/usr/lib/voice` on Linux (the
  `.deb`'s place, VL3.3), never in the home folder; on a Mac the roots stay `~/Applications` and `/Applications`
  (`lasting_roots`). A group-writable folder above the command passes for gid 0 everywhere and for gid 80 only under
  `target_vendor = "apple"`, Radio's exact rule. `word_from` takes the roots it checks (`None` skips the rule, as a
  development build does) in place of a flag, so the place tests name their own root on every platform. The four
  tests gated to macOS for `/tmp` now run on Linux from a 0755 folder beside the test binary in `target/`, and
  `command_at` sets 0755 folders and a 0644 command, so no umask changes the answer. `shipped_radio`'s comment names
  both places; `radio_beside` needed no change (it takes the folder `voice` is in). `.ai/SECURITY.md` says the same.
- **Verified (measured):** red first on Grandma (Debian 13, as `ai`, umask 022, a copy at `~ai/vl2.1-V1`): the gid
  and Linux-roots tests failed on their assertions (3 of 22). Green after: `cargo test --locked -p voice-core` on
  Grandma (276 unit tests plus the integration tests) and on Mimi (277: one test is Apple-only);
  `cargo clippy -p voice-core --all-targets --locked -- -D warnings` clean on both, `-p voice-api` on Mimi,
  `cargo fmt --check` clean. Four mutations killed with `mutate-check.sh`: `word_from` ignoring its roots and the
  Mac roots missing the home folder (Mimi); gid 80 trusted everywhere and the Linux roots including the home folder
  (Grandma, through rsync).
- **Security review** (sub-task, diff `origin/main...28696c16`, the brief, `cli_command.rs` and `radio.rs`,
  +184 -41): no findings. One low note, accepted: a POSIX ACL on a root-owned, gid-0 folder can give another user
  write while the mode reads 0775; only root can set that, and gid 0 was trusted before this change.
- **Not verified:** the accepting half on Linux (a real `/usr/lib/voice/voice`), which needs root and the `.deb`;
  VL3.4 proves it on the Ubuntu VM. A Linux `CLI_PLACE` sentence (it still says `install.sh` and the Applications
  folder) belongs with VL3.3, which writes the Linux install steps.
- **Found on the way:** on Grandma `~/scratch` is 0775 and `~/.local/share/remote-gate` 0777 (`~/.local` and
  `~/.local/share` 0775), so these place tests fail under any folder there; commented on VL1.6 `4xvMzM34`, the step
  that runs the gate on Linux.
- **VL2.2b landed** at `6b5a6145` (the full `ci-local.sh` passed on Teo through the remote gate), closed this run.

## VL2.2b: more password and key stores on the built-in list (2026-12-06, lane: V1)

- **Status: built and verified, not landed yet.** Commits `25d79dcd` (brief), `f365e99d` (code) and `2db9dc02`
  (fix-up 1, from the security review), on `lane-v1/VL2.2b`. The full `bash scripts/ci-local.sh` did not fit in the
  run that built it (it takes over an hour on Mimi), so the next session runs it and lands.
- **What changed:** the built-in list of password and key files gains the names `.git-credentials` and `.kube` (the
  whole folder) and the runs `.local/share/kwalletd`, `.config/gcloud` and `.config/git/credentials`, with one
  matching rule in each Seatbelt profile, the read-fence probe's mirror and `.ai/SECURITY.md`. The known limits now
  say a store moved by `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `PASSWORD_STORE_DIR`, `KUBECONFIG` or `CLOUDSDK_CONFIG`,
  and KDE 4's older wallet folder under `.kde`, are covered only by the person's own `filters.denied_paths`.
- **Settled at pickup** (brief `plans/briefs/VL2.2b-more-key-stores.md`): `.git-credentials` follows `.netrc`; the
  runs go at the end of `SEQUENCES`, so `SEQUENCES[2]` stays `Library/Keychains`. The card asked for `.kube/config`;
  the review showed backup kubeconfigs and token caches beside it, so the whole `.kube` folder is fenced instead.
- **Who built it:** Claude, directly. Codex is at a hard usage limit until 2026-12-10 (probed this run, in the repo).
- **Verified (measured, Mimi):** red first: `builtin_entries_deny_canaries`, both profiles' secret tests (`cat` read
  `.git-credentials` as `canary` under each profile) and the probe test (5 failures on the counts and the sequence
  parity). Green with `VOICE_REQUIRE_SANDBOX=1`: the core `deny` tests (14), `denies_every_secret_in_both_letter_cases`,
  `secrets_stay_closed_inside_source_and_state`, `profile_template_and_generated_rules`, the whole probe test file
  (26 tests) and `cargo fmt --check`. Mutations through `mutate-check.sh`, all killed: each first-pass entry dropped
  from `deny.rs` (4) and from `claude-code.sb` (4), a rule dropped from `reader.sb` (the parity test), a sequence
  dropped from the probe's mirror, then after fix-up 1 `.kube` and `.config/git/credentials` from `deny.rs` and
  `.kube` from `claude-code.sb`.
- **Not verified:** clippy and the full `ci-local.sh` (owed before the land). On Mimi under heavy load (Spotlight
  indexing), the pre-existing tests `trustd_services_are_refused_only_under_the_profile` and `trustd_is_refused` hung
  in the sandboxed `bootstrap_look_up` call for over 8 minutes until their child was killed; this slice touches
  neither test nor the mach rules. If the gate goes red there, rerun it on a quiet machine before suspecting the slice.
- **Security review** (sub-task, on `git diff origin/main...HEAD` at `f365e99d`, 10 files, 94 insertions, 14
  deletions): every new regex matches what `deny.rs` matches, and the profiles' blocks are identical. Two medium
  findings, both fixed in `2db9dc02` (git's default `.config/git/credentials`; other kubeconfigs and token caches in
  `.kube`), and one low, recorded as a known limit (KDE 4's wallet folder). No high or critical, so no second pass.
- **Verifier:** not run. The diff hits no trigger path in the gate's default list, adds well under 400 lines, and
  VL2.2b isn't one of the lane's Verifier slices.
- **Skills Review:** ✅ tdd-skill (red, green, 13 mutations killed) · ✅ security-and-hardening (review as a
  sub-task; its mediums fixed) · ✅ code-quality (mirrors kept in one order) · ⚠️ project-config: the full gate takes
  over an hour on a loaded Mimi, so start it early in the run.

## VL2.2: Linux words and secret paths (2026-12-06, lane: V1)

- **Status: built and verified; landing with this record.** Commits `d31d7809` (brief), `a788e685` (code) and
  `a08ebf72` (fix-up 1).
- **Fix-up 1, from the gate's red:** the first land's `ci-local.sh` failed `test_run_classification_and_retries`
  in `tests/read_fence_probe_test.py`, which counts failed lines (25, now 28 with the three new canaries); nothing
  was pushed. Reading it showed the probe itself printed a fixed "of the 22 denied names", now 25. The probe now
  counts its denied names from `CANARIES`, and the tests expect 25 and 28. The whole probe test file passed after
  it (26 tests, OK), and putting the fixed 22 back turned `test_glob_denied_contents_fail` red. The lesson: run a
  touched Python suite whole, not only the test the change aims at.
- **What changed:** off a Mac, the four Keychain sentences (`KEY_HOW`, `KEY_NOT_KEPT`, `KEY_UNREADABLE`,
  `KEY_NOT_FORGOTTEN`) name "this computer's keyring" and end "Check the keyring is running and unlocked, then try
  again." (or "then sign out again."). On Linux, `MAC_ONLY` and `MAC_ONLY_CALENDAR` say Voice runs only inside a
  sandbox and its sandbox for Linux isn't ready yet. On a Mac every sentence is unchanged, word for word. The
  built-in list of password and key files gains the name `.password-store` and the runs `.config/anthropic` and
  `.local/share/keyrings`, with one matching rule in each Seatbelt profile, the read-fence probe's mirror and
  `.ai/SECURITY.md`. `.gnupg` and `.credentials.json` (so `.claude/.credentials.json`) were already on the list.
- **Settled at pickup** (brief `plans/briefs/VL2.2-linux-words-and-secret-paths.md`): the Mac text moves into private
  `KEY_*_ON_MAC` consts, chosen with `cfg!`; the this-computer wording test now exempts only those lines. The new
  runs go at the end of `SEQUENCES`, so `SEQUENCES[2]` stays `Library/Keychains`. The probe test now reads each
  `&[…]` group of the Rust list as one tuple, since `.local/share/keyrings` has three parts.
- **Who built it:** Claude, directly. Codex was at a hard usage limit until 2026-12-10 (probed this run), so the brief
  was implemented under the fallback rule at the same bar.
- **Verified (measured):** red first on Mimi: `builtin_entries_deny_canaries` failed on the new canaries, and the
  probe test failed on the rule count, the canary count and the sequence parity. Green on Mimi: the `deny`, `text`,
  `sandbox_profile` and `reader_profile` tests with `VOICE_REQUIRE_SANDBOX=1` (the Seatbelt tests ran, not skipped),
  the calendar unit tests, the probe's contract tests, `cargo fmt --check` and `cargo clippy --all-targets --locked
  -- -D warnings`. On Grandma (Linux, a scratch clone from a bundle under `~ai/scratch/vl2.2-V1`): the new `text`
  tests pass with the Linux words; `cargo test --locked --no-fail-fast -p voice-core -p voice-agent` gave 435 passed
  and 60 failed, and `main` (`a7ca28d8`) fails the same 60 tests, identical list (mostly `call`, which needs the
  sandbox Linux doesn't have yet), so this slice adds no failure. Mutations, each restored by `mutate-check.sh`, all
  killed: each of the three new `deny.rs` entries removed; each new rule removed from `claude-code.sb` and the
  keyrings rule from `reader.sb` (the live sandbox tests went red); each new entry removed from the Python mirror; the
  Rust three-part run cut to two (the parity test went red); and on Grandma, the Linux `MAC_ONLY` and `KEY_HOW`
  sentences changed back.
- **Not verified:** the Linux `MAC_ONLY_CALENDAR` sentence on Linux, because `voice-api` doesn't build there yet
  (`libc::getpeereid` in `builder/api/src/flights.rs`, which is older than this slice); its Mac text is tested. The
  live read-fence probe was not rerun (it spends Claude usage); its offline tests cover the mirror.
- **Security review** (sub-task, on `git diff origin/main...HEAD`, 14 files, 189 insertions, 22 deletions): no
  findings. She noted two gaps that already existed before this slice, accepted here because they are outside the
  card's list: a keyring or pass store moved by `XDG_DATA_HOME` or `PASSWORD_STORE_DIR` isn't covered (a person's own
  `filters.denied_paths` can cover it), and `.git-credentials`, `.local/share/kwalletd`, `.kube/config` and
  `.config/gcloud` aren't on the built-in list. Filed as a follow-up card.
- **Verifier:** not run. Voice's diff hits no trigger path in the gate's list, adds well under 400 lines, and VL2.2
  isn't one of the lane's Verifier slices.
- **Skills Review:** ✅ tdd-skill (red, green, mutations, a live sandbox proof) · ✅ security-and-hardening (the
  fence proven on the live sandbox, review as a sub-task) · ✅ plain-language (sentences as settled at pickup) · ✅
  source-driven-development (the code's own lists and tests were the source; no outside API involved) · ⚠️ the
  Linux calendar sentence can't be tested until `voice-api` builds on Linux.

## VF44e: a cut folder name beneath another computer's home is fenced when the fence crosses the cut (2026-12-06, lane: V1)

- **Status: built to fix-up 3 and verified twice; not landed.** Owed: `ci-local.sh` at the land. Fix-up 2
  (`1267d3dc`) fixed the guard should-fix below by reading each tail's first folder name from the fence's path; the
  whole `tests/crew_decisions_test.py` passed after it (371 tests, OK, 1 skipped). Fix-up 3 is wording only.
- **Repeat Verifier** (Opus, on `1267d3dc`): PASS-WITH-SHOULD-FIX. All three fix-up claims confirmed by her own
  probes and mutations; an old-against-new fuzz of about 3,300 cut names found nothing failing open beneath a home
  the code anchors, and the first-folder spellings line up with the tails for 87 fences, non-ASCII and NFD included.
  Should-fix, done in fix-up 3: say that fix-up 2 moves some names from fenced to unfenced beneath a home the code
  doesn't anchor (a login spelling a dash, or a home outside `/Users`, `/home`, a drive's `Users` and `/root`), for a
  fence whose first folder name holds a dot, space or dash and crosses the cut. Those names were fenced before only
  by the too-small guard; it is the same limit a long first folder name has beneath such a home (False at every
  commit). Accepted, with the reason: the anchored homes are the usual ones, and the alternative is the over-fencing
  the first pass asked to remove. Her notes, accepted: the docstring now names the anchor (fix-up 3); a login of about
  190 characters lets a head ending one character after the home match any tail (fails closed).
- **Why:** `stored_folder_fenced` checks folder names stored in records, which may come from another computer. Its
  cut branch (names Claude Code cut at 200 characters) matched only from position 0 of the head, where another
  computer's home spelling sits, so a fence crossing the cut was never matched beneath another home. Measured on
  `main` `93839e39`: fence `~/projects/` + 230 `a` + `/secret` against `/Users/other/projects/` + 230 `a` +
  `/secret`, cut, gave False, as did the split fence with 150 `a` and 60 `b`.
- **Settled at pickup** (brief `plans/briefs/VF44e-cut-name-beneath-another-home.md`): the cut branch also matches
  each fence spelling and key with this computer's home taken off, as a prefix starting at a dash in the head, so long
  as the remainder holds the tail's whole first folder name. A one-folder tail matches only right after another home
  spelled with a login holding no dash. Over-matches fail closed.
- **Who built it:** Claude, directly. Codex was at a hard usage limit (until 2026-12-10), so the brief was
  implemented under the fallback rule at the same bar.
- **Verified (measured, on Mimi):** red first: the new tests failed on their assertions on the old code (10
  failures). Green: the new tests, every `cut_folder` test, and the whole `tests/crew_decisions_test.py` (368 tests,
  OK, 1 skipped) before fix-up 1, and 370 tests, OK, 1 skipped, after it. Mutations, each restored with `cmp`: dropping the tail clause (10 red), every guard
  set to 1 (`-proj` red), a one-folder tail at every dash (the dotted-login assertion red); after fix-up 1, no home
  anchor for long tails (2 red), dropping the key-tail clause (the decomposed test red), and the guard's range off by
  one either way (the `-projects-` or `-projects` subtest red).
- **Security review** (sub-task) on `git diff origin/main...HEAD` at `84346fd1` (3 files, +190 -2): one medium and
  two lows, no injection or other surface (pure string matching).
  - Medium, fixed in fix-up 1 (`85b234a9`): a fence whose first folder name is too long to fit in the head after a dash
    (for example `~/` + 190 `a` + `/secret`) was never matched beneath another home (also False on `main`). Every tail
    now also starts right after another home's spelling, with no guard there.
  - Low, fixed in part: `/root` now counts as another home. Accepted: beneath a login that spells a dash (a dot,
    dash, underscore or non-ASCII letter) or a home outside `/Users`, `/home`, a drive's `Users` and `/root` (WSL,
    `/var/home`), a cut name stays unfenced for a fence directly in the home folder, and for a longer fence whose cut
    falls before the end of its first folder name and the dash after it; the test comment says so. It is limited to
    cut names (over 200 characters) stored from another computer.
  - Low, accepted: the cut branch is slower on adversarial heads (measured 4.9 s against 1.3 s for 50 long fences
    and an all-dash head). Only cut names pay, and fences come from the person's own settings.
- **Verifier** (Fable, `84346fd1`): PASS-WITH-SHOULD-FIX. All four claims confirmed; the non-ASCII key tails
  correct in NFC and NFD. Should-fixes: (1) the boundary of the guard's range was not pinned, and (2) the key-tail
  clause had no test: both added in fix-up 1. (3) fixed in fix-up 2: the guard took the first folder name's length from the
  spelling's second dash, so a first folder with a dot, dash or space (`~/.ssh`, `~/.config/secret`, `~/my notes/x`)
  gives a guard of 2 or so, and an unrelated cut head ending in `--` or `-my-` is fenced (fail-closed over-fencing).
  Fix direction: take the first folder name and whether there is more than one from the path or key tail, not from
  the spelling. Her notes, accepted: the brief's aside that a key's code-point count is never stricter than the
  spelling is wrong for decomposed keys, with no fail-open result; and a fence at `~/Users/<this login>/…` would yield
  a tail of a tail (fail-closed, very rare).
- **Not verified:** real Claude Code cut names (the hash is invented, as in the other tests); Windows or Linux hosts.

## VF61: a failed apply's retry cap holds across launches of Voice (2026-12-06, lane: V1)

- **Why:** the weekly tick tries a failed approved change again after an hour, three tries at most, but the count
  lived only in memory (`FAILED_APPLY`), so each launch of Voice gave a change that kept failing three more tries.
  A follow-up from RU2.6d1's security review (low).
- **Settled at pickup:** keep the count in the assistant's private growth state,
  `~/.claude/state/<slug>/growth/apply-retry.json` (0600, written atomically by `write_private_at`, never in the
  member's repo folder), one record per assistant, counting only for the waiting change's proposal id and its
  approval id, so a new approval starts at zero. Fail closed: a damaged or unsafe record, or a missing approval,
  skips that assistant with the log line; a count that can't be saved stops trying for this launch and says so once
  (`APPLY_UNCOUNTED`).
- **What changed:** `builder/grow/src/store.rs` gains `ApplyRetry` (`voice.apply-retry.v1`, `deny_unknown_fields`,
  failures 1 to 3, both ids checked against the store's id patterns) with `Store::apply_retry` and
  `Store::save_apply_retry`, each under the store lock. `builder/api/src/weekly.rs` `apply_approved_in` reads the
  record before applying, skips a change at three failures or within the hour, and writes the new count after each
  counted failure, taking the larger of the saved and in-memory counts.
- **Who built it:** Codex wrote the tests and the code from `plans/briefs/VF61-apply-retry-cap-persists.md` and fix-up
  1 from `plans/briefs/VF61-fixup-1-strict-read.md`. Her sandbox can't write the worktree's git index or open the
  stub's socket, so Claude made the commits and ran the stub-backed suites.
- **Verified (measured, on Mimi):** five new tests in `builder/api/tests/weekly.rs` run a child process per launch:
  the cap holds across a restart, the hour holds across a restart, a new approval starts again, a damaged record fails
  closed, and a failed write stops the process. Fix-up 1: red on its assertion first, and a `Mode(_) → Ok(None)`
  mutation caught (Codex). Claude, after rebasing on `ece1223d`: `cargo test --locked -p voice-grow` all passed and
  `cargo test --locked -p voice-api --features claude-subscription --test weekly` 56 of 56, outside the sandbox.
  Mutation (Claude): ignoring the saved record turned `apply_retry_cap_holds_across_restart` and
  `apply_retry_hour_holds_across_restart` red; restored and checked with `cmp`.
- **Security review** (sub-task) on `git diff origin/main...lane-v1/VF61` before fix-up 1 (`builder/api/src/weekly.rs`,
  `builder/api/tests/weekly.rs`, `builder/grow/src/store.rs`, the brief; 529 lines): no critical, high or medium,
  four lows. Fixed one in fix-up 1: the record is read with `read_private_strict_at_max`, as `waiting.rs`,
  `practice.rs` and `schedule.rs` read theirs, so a group-readable or foreign-owned record fails closed. Accepted the
  other three, with reasons:
  - When the save keeps failing while the read works, each relaunch gets one more try. That is bounded by relaunches,
    as the brief chose, and each one says so once.
  - One record per assistant, so editing `decisions.md` and reverting it can give an old change three more tries. It
    takes repeated edits by the person, so it can't run away on its own.
  - A record whose `at` is in the future blocks that change silently until the clock passes it. That fails closed.
- **Verifier:** not run; the spec says no (the security review covers it).
- **Not verified:** a live weekly tick against a real model; `bash scripts/ci-local.sh` runs at the land.

## VF62: the weekly tick's backtest makes a bounded number of model calls (2026-12-06, lane: V1)

- **Why:** since RU2.6f1 the weekly tick runs the monthly backtest with nobody watching. It answered every new test
  since the last kept change, so the number of model calls grew without limit when no change was kept; with a
  subscription sign-in only the per-call cap applies. A follow-up from RU2.6f1's security review (low).
- **Settled at pickup:** limit, don't skip. The unattended backtest answers only the newest `UNATTENDED_MOST` (120,
  three batches of 40) tests since the last kept change, so a person who never keeps a change still gets a monthly
  recalibration on their recent tests. `voice refresh backtest` on the command line stays uncapped.
- **What changed:** `builder/grow/src/backtest.rs` gains `UNATTENDED_MOST`, a compile-time check that it is at
  least `MIN_HELD` (so the cap alone never makes a run `TooFew`), and a `newest: Option<usize>` parameter applied
  right after `since_kept`, keeping the newest n in oldest-first order. `backtest_refresh_in` (only the weekly tick
  calls it) passes `Some(UNATTENDED_MOST)`; the CLI passes `None`. No new user-facing words: the Calibration line
  already names the count and the first and last day, which stay true for the capped list. At most twelve model
  calls (three answer and three grading batches, each asked at most twice on a reply that doesn't fit).
- **Who built it:** Codex wrote the tests and the code from `plans/briefs/VF62-bounded-unattended-backtest.md`.
  Her sandbox can't open the stub's socket or write the worktree's git index, so Claude ran every stub-backed test
  and made the commits.
- **Verified (measured, on Mimi under load):** red first: `the_cap_answers_only_the_newest_tests` failed on its
  assertion (the capped run answered the oldest tests) while the other two new tests passed as guards. Green:
  `voice-grow --test backtest` 23 of 23, `voice-api --test weekly` 51 of 51, `voice-cli --test refresh` 25 of 25;
  `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` clean (Codex). Mutation: keeping the
  oldest n instead of the newest turned the cap test red; restored and checked with `cmp`.
- **Security review** (sub-task) on `origin/main...HEAD` (5 files, +201 -1): no findings beyond one low, fixed in
  `3c7acac4`: the doc comment said three and three calls without the one retry. It confirmed `backtest_refresh_in`
  is the only unattended path, that the month record is written before the call so a failing tick can't repeat it,
  and that the drain can't underflow. It also noted, outside this diff, that applying an approved change measures
  every active test unattended with no cap; that runs only on a change the person approved.
- **Verifier:** not run; the spec says no (the security review covers it).
- **Not verified:** a live weekly tick against a real model; `bash scripts/ci-local.sh` runs at the land.

## WR4.2a: Voice reads the companion: the Flights screen's status, held work, approve and decline, and the log (2026-12-06, lane: V1)

- **Why:** plan WR § Phase 4 gives Voice a Flights screen over the companion's socket. WR4.2 was split at pickup
  (run `persona-builder-work/2026-12-05T190159-0500-r1`): this half reads the companion and approves or declines
  held work; setting up flights is WR4.2b, parked on V-Q42.
- **What it does:** `builder/api/src/flights.rs` is a small client for Flight's socket (`$HOME/.local/state/flight/flight.sock`,
  Flight `CONTRACT.md` at `f24d8b6`): one compact JSON line of at most 4096 bytes, an answer bounded at 4 MiB, 5 s
  to connect and write, 150 s to read; `status`, `runs` (50), `held`, one held item, `approve` and `decline`. Flight's
  fixed phrases become Voice's own sentences; room and seq are checked before anything is sent. Six `flights_*`
  Tauri commands carry it to a Flights screen opened from a home card: *Now*, *Held for you* (two-step approve,
  one-step decline, each outcome in plain words, the review link shown as text only) and *Log*. No background polling.
- **Decision at pickup:** Flight isn't a Cargo dependency. Its crates pin `libc = "=0.2.189"` and Voice pins
  `=0.2.191`, so the graph can't resolve; Voice follows the contract with its own client instead (the spec's fallback).
  A shared client crate in Flight, as Radio has `radio-client`, would remove the copy; that is lane F's to offer.
- **Who built it:** Codex, from `plans/briefs/WR4.2a-flights-screen.md`. Her sandbox refused git writes, a socket bind
  and the UI test runner, so V1 made the commits.
- **Verified so far:** Codex: `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings` clean (34 min
  cold under load); the api tests over an in-process stream with 16 mutations caught and restored; `cargo test -p
  voice-api` 371 passed, and all 58 failures read `Operation not permitted` (her sandbox refuses socket binds); the ten
  ts-rs exports written and committed. Verifier (Fable): `Flights.test.ts` 19 passed (measured, one worker).
- **Security review (sub-task, Opus, on `b5ab806a..e29985f1`, 24 files +1860 -1):** one medium: *Approve* worked without
  the review text ever being opened, so a model-written review of someone else's PR could be posted unread; two low:
  the client doesn't check the socket's owner, and the connect thread can outlive its 5 s wait. No high or critical.
- **Verifier (Fable, on `e29985f1`): FAIL**, for one must-fix (the generated types weren't committed: fixed in the
  types commit) and two should-fixes (a failed approve's sentence vanishes with its row; *Refresh* keeps an old
  notice), plus notes. Every answer Flight really sends at `f24d8b6` is accepted, and the framing mirrors Flight's own.
- **Fix-up 1** (`plans/briefs/WR4.2a-fixup-1.md`, `8277b4eb` and `7ef14647`) fixed the medium, the socket-owner low
  (`getpeereid` on the connected socket, before any write), both should-fixes and two notes; the thread low is accepted
  for macOS (revisit at plan VL). Delta security review (Opus, on `d78a5392..7ef14647`): both fixes sound, one low (a
  row removed mid-request could keep the screen locked). Repeat Verifier (Opus, on `7ef14647`): **FAIL**, on that same
  lock as a must-fix, plus two should-fixes (a failed action's sentence showed twice; deleting the peer check left every
  test green).
- **Found by V1 outside the sandbox:** the listener tests had never run on a real socket, and 1 to 3 of them failed on
  every run. On macOS, `set_read_timeout` returns `EINVAL` once Flight has closed its end, even with unread bytes
  buffered (measured: os error 22 after 0, 4,186,112 and 4,194,304 bytes), so any answer that took more than one read
  became *Flight didn't answer*. Flight answers once and closes, so this would have hit real use.
- **Fix-up 2** (`plans/briefs/WR4.2a-fixup-2.md`, `1cda9e33`; api `c8bd0948`, ui `950f786a`, both by Codex, committed by
  V1 because her sandbox refused git writes): `read_line` and the write timeout carry on past `InvalidInput` (a closed
  peer never blocks: bytes, then 0; any other error is still *didn't answer*; the 4 MiB cap and the deadline unchanged);
  `exchange_as` takes the user id so a test proves a mismatch writes nothing; one Flight request at a time on the screen
  (*Refresh* and every row's buttons wait), and a row that goes away mid-request lets go in `onBeforeUnmount`; a failed
  approve or decline shows once, as `role="alert"`. Delta security review (Opus, on `7ef14647..950f786a`, 6 files
  +244 -31): no findings (it probed `SO_RCVTIMEO` on this Mac: `EINVAL` only after the peer has fully closed).
  Repeat Verifier (Opus, on `950f786a`): **PASS-WITH-SHOULD-FIX**: the leave block always clears and the count stays
  balanced on every path; one should-fix (row buttons stayed enabled while *Refresh* was reading, so a row could go
  away mid-request and its outcome sentence was lost; reproduced with a probe test) and notes (five defence-in-depth
  guards have no test of their own; nothing proved a failed *Open* stays in its row). It probed `SO_RCVTIMEO` and
  `SO_SNDTIMEO` on this Mac too: `EINVAL` only once the peer has fully closed, and the next read returns at once.
- **Fix-up 3** (`plans/briefs/WR4.2a-fixup-3.md`, `0135584f`; `816b2387` by Codex, committed by V1): row buttons also wait while
  *Refresh* reads (`busy` is `loading || activeRequests > 0`), with a test, and a test that a failed *Open* stays in
  its row. Under 60 added lines in files the Verifier saw, so her pass holds.
- **Verified (V1, measured, at `950f786a`):** `cargo test --locked -p voice-api --lib flights` 28 passed, three runs in
  a row; reverting the `InvalidInput` tolerance turns `buffered_status_is_read_after_peer_closes` and
  `answer_at_bound_is_accepted` red (restored, `cmp` clean). The whole UI suite, 866 tests in 62 files, passed (two
  workers), and `vue-tsc --noEmit` exits 0. Codex: fmt, clippy `-D warnings`, and a mutation caught per item.
  At `816b2387`: `Flights.test.ts` and `VoiceApp.test.ts` 60 passed and `vue-tsc --noEmit` exits 0 (V1, measured);
  Codex saw the new Refresh test go red with `loading ||` removed (restored, `cmp` clean).
- **Land (run `persona-builder-work/2026-12-05T204254-0500-r1`):** the full `ci-local.sh` through
  `direct-to-main.sh land`, started detached under V-Q26 A with all three gate slots busy; log
  `~/.local/state/flightdeck-lane-v/land-V1.log`. `~/.flightdeck` was not fast-forwarded first: its checkout held
  someone else's uncommitted edit.
- **Not verified yet:** `ci-local.sh` until that land's `EXIT` line. No live run against `flight serve`: that is the
  walk below.
- **Walk owed:** Voice built from `main` on a Mac with `flight serve` running and an invented flight holding a result:
  the Flights card opens the screen; *Now*, *Held for you* and *Log* read right; *Approve* asks before posting;
  *Decline* removes it; with `serve` stopped the screen says Flight isn't running. Light and dark.

## VF65: the crew_decisions speed checks count CPU time, and the subprocess limit grows with load (2026-12-05, lane: V1)

- **Why:** RU2.6f3's first land (2026-12-05) ran the full gate on Mimi as the fallback host under heavy load, and
  `tests/crew_decisions_test.py` failed five wall-clock limits, none of them a wrong answer: the equal-pairs key sweep
  took 203 s against 30 s (about 3 s unloaded), two "match quickly" subtests took 0.85 s and 1.09 s against 0.25 s,
  and two `mine` subprocesses hit the harness's 60 s timeout.
- **What (test only):** the six in-process speed bounds in five matcher tests (`test_key_matcher_many_accents` twice,
  `test_key_matcher_equal_pairs_sweep`, `test_key_matcher_sweeps_characters_nfc_changes`,
  `test_key_matcher_no_cap_or_blow_up`) now measure `time.process_time()`, this process's CPU time, as the file's
  `hub_compartment` checks already did; each bound keeps its number. The two sweep prints say `CPU measured`. A new
  `subprocess_timeout(base=60)` stretches the five 60 s child limits by load1 over the core count, never below the
  base and never over ten times it, read at each call. A new `LoadProofTiming` class tests the stretch, that no
  `perf_counter` is left in the file, and that a sleeping process stays under a 0.25 s CPU bound.
- **Commits:** the brief (`plans/briefs/VF65-timing-tests-under-load.md`), the test change, this record.
- **Who built it:** Codex, from the brief; V1 checked the diff against it.
- **Verified:** red first (the new `LoadProofTiming` tests: 1 failure and 4 errors before the change); green, the
  `LoadProofTiming` and `Compartments` classes on Mimi at load1 about 268% (204 tests OK, 2 skipped, 1682 s); the
  equal-pairs sweep printed 19.617 s CPU and the NFC sweep 1.002 s CPU (measured). Mutations, each restored with `cp`
  and `cmp`: a matcher that burns 0.3 s of CPU fails `test_key_matcher_many_accents` on the 0.25 s bound (0.300 s
  measured); one that sleeps 0.3 s passes both selected tests; `subprocess_timeout` returning `base` alone fails its
  test. The whole file ran once more as this land's check.
- **Not load-proof yet (measured):** on Mimi (4 performance and 6 efficiency cores) CPU time still grows under load:
  the sweep took 19.6 s of CPU at load1 about 268%, against 2.75 s wall at the RU2.6f3 land on Teo, and a fixed
  reference loop ran 0.136 s to 0.259 s of CPU across 40 tries. The sweep has about 1.5 times headroom left at that
  load. Follow-up VF66 scales the bounds by a calibration loop.
- **Gate (test-only, V-Q19):** the `crew_decisions` suite with `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1`,
  `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, run by `direct-to-main.sh land
  --check`. Security review: a sub-agent read the diff: no high or medium findings; three lows accepted (a hang now waits up to 600 s before it fails, a sleeping check is no longer caught though these checks are pure in-process matching, and the `perf_counter` count test fails on any later mention of the word). Verifier: not required by the spec.

## RU2.6f3: the Assistants page shows a waiting practice round and the person answers it there (2026-12-05, lane: V1)

- **Status: built and verified, not landed.** Card `guRLXK2p` (In Review); branch `lane-v1/RU2.6f3`. Briefs
  `plans/briefs/RU2.6f3-assistants-practice-round.md` and `plans/briefs/RU2.6f3-fixup-1.md`. The land did not fit
  the run that built it (the full gate queue was busy and the run had under an hour left), so the next run lands it.
- **The change:** two new app commands, `practice_round` and `answer_practice_round` (`builder/api/src/practice_round.rs`),
  registered everywhere `waiting_change` is (commands, main, command names, the lockdown test, capabilities and the two
  generated permission files), with parity rows for `voice growth show` and `voice growth practice`. The answer
  request is checked before the store is touched (at most five picks and five words, no question number twice, a
  letter is one lowercase letter); everything else is the existing `practice::answer`, which takes the store lock
  itself. The Assistants page shows the round below the waiting change, with Skip, the offered options and own words
  per question; it keeps the person's choices and words through focus reads and a failed save, and resets them when
  the round changes.
- **Fix-up 1 (the Verifier's should-fix):** a round's id is its draft date, so a round drafted again on the same day
  kept the old choices against new questions, and a new question number broke the page. The page now treats a
  re-read round as the same only when its id and its questions match.
- **Who wrote it:** Codex, from the brief and fix-up 1. Both times her sandbox refused her git commits (the first
  dispatch also had no network for the UI install), so the runner installed the UI's locked dependencies, ran the
  UI checks and mutations she could not, and made the commits from her file lists.
- **Verified (measured, load-throttled Mimi, 2 workers):** `cargo fmt --check`, `cargo clippy --all-targets --locked
  -- -D warnings`, `cargo test -p voice-api --test practice_round` (9 passed) and `cargo test -p voice-app` (24
  passed), reported by Codex; the 9 API tests and `pnpm test` (825 passed) and `pnpm run typecheck`, run by the
  runner or the Verifier. Red: the 13 new UI tests failed on their assertions against the old page (runner); the API
  red was a compile failure only. Mutations, each restored with `cp` and `cmp`: the duplicate-number check removed
  (API refusal test fails, Codex), untrimmed words (save test fails, runner), choices reset on a same-id re-read
  (same-id test fails, runner), the same-round check by id alone (redraft test fails, Codex).
- **Reviews:** security review (sub-agent, read-only): no findings. Verifier (Fable, first pass on the branch):
  PASS-WITH-SHOULD-FIX; the should-fix is fix-up 1 (40 added lines in files she saw, so the pass holds). Nits
  accepted: a failed read right after a successful save shows the read error under the success line; a round whose
  answer was stored but not closed shows a fresh form; the form sits inside `aria-live`; no API boundary tests for an
  out-of-range letter or n = 0 (refused by `practice::answer`, pinned in voice-grow's tests); the same-round check
  compares question text but not option labels.
- **Not verified:** the full `voice-api` suite outside a sandbox and the full `ci-local.sh` (both run at the land); the
  page in a real Tauri window, light and dark, and with a screen reader (a walk is owed).

## VF64: a damaged growth file stops a practice round instead of turning its answers into refusals (2026-12-03, lane: V1)

- **Status: built and verified, landing.** Card `xbw12kbo`; branch `lane-v1/VF64`. Briefs
  `plans/briefs/VF64-store-failure-not-refusal.md` and `plans/briefs/VF64-fixup-1.md`. Follow-up from VF63's
  security review (low, pre-existing).
- **The change:** `practice::keep_answers_with` now runs `keep`'s own answer check (`keep::check`, made `pub(crate)`)
  on each answer before it reads the growth folder. Only that check's refusal records a question as refused. A
  signals or cases file that can't be read, or any error from `keep` itself (a damaged line, clashing records, an id
  already kept), is returned instead: nothing is marked refused, the round stays open, and the weekly check (every
  300 s) or the person's repeat answer keeps it once the file is mended. An answer the check refuses is still refused
  while the folder is damaged.
- **Decided at pickup:** check the answer first rather than only reading the store up front, because `keep`'s save
  can also fail with the same error kind on a store that reads fine (`CaseBook::new`, `already_kept`).
- **Who wrote it:** Codex, from the brief and fix-up 1 (fix-up 1 added the test for an error from `keep` itself, after
  Codex reported that the first brief's mutation survived); the runner committed it.
- **Verified (measured, at 2 threads, load-throttled Mimi):** `cargo fmt --check` clean and
  `cargo test --locked -p voice-grow` all passed, run by the runner; Codex reported clippy clean. Three new unit tests
  in `practice.rs`. Mutations: the old refusal arm restored after `keep` (the new keep-error test fails; seen by Codex
  and again by the runner); the up-front check removed (the damaged-signal-file test and the existing refusal test
  fail; seen by Codex).
- **Reviews:** security review (sub-agent, read-only): no high or medium. Three lows, none a regression, accepted: a
  member config whose codebook can't be read still counts as a refusal through `check` (the member's settings, not the
  growth folder; same as before); a store and member slug mismatch counts as a refusal (no production caller can
  reach it); a store that stays damaged keeps the round open, logging one fixed line per check and drafting no new
  round. Verifier: not required (card says no).
- **Not verified:** a live weekly check on a damaged growth file.

## VF63: a practice answer is kept once even when saving the round's progress fails (2026-12-03, lane: V1)

- **Status: built and verified, landing.** Card `0YIbXShr`; branch `lane-v1/VF63`. Brief
  `plans/briefs/VF63-practice-keep-once.md`. Follow-up from RU2.6f2b's security review (its "left for later" line).
- **The change:** before keeping an answered question, `practice::keep_answers_with` looks for a case this round
  already made for it: a `practice-round` signal with the question's kind, wording and answer, stamped at or after
  the round was drafted, and a case made from that signal. When it finds one, it marks the question kept and keeps
  nothing new. So a keep whose round write failed is not kept a second time by the next check. A later round that
  asks the same question and gets the same answer is still kept (the time window). A stamp that isn't whole-second
  UTC turns the check off, which keeps the old behaviour (a possible duplicate, never a lost answer).
- **Decided at pickup:** skip an already-made case instead of writing the progress first, because a crash or a
  failed rollback after an early write would lose the answer. The signal's `source` text and the round file's shape
  are unchanged.
- **Who wrote it:** Codex, from the brief; the runner committed it.
- **Verified (measured, at 2 threads, load-throttled Mimi):** `cargo test --locked -p voice-grow` all passed (two new
  unit tests in `practice.rs`); Codex reported fmt and clippy clean. Mutations: the skip removed (3 cases, not 2;
  seen by Codex and again by the runner) and the time window removed (2 cases, not 4; seen by Codex).
- **Reviews:** security review (sub-agent, read-only): no high or medium. One low accepted: a previous round that
  closes in the same second the next is drafted, or a clock set back, could count the old round's identical case as
  the new one's; the content is already kept, so only a second copy of the same evidence is lost. One pre-existing
  low filed as **VF64** `xbw12kbo`: a damaged growth file makes `keep` return the same error kind as a refused
  answer, so a round's real answers are recorded as refused. Verifier: not required (card says no).
- **Not verified:** a live weekly check retrying after a real failed write.

## RU2.6f2b: Voice's weekly tick drafts one practice round a week and keeps its answers (2026-12-03, lane: V1)

- **Status: built and verified, landing.** Card `pvkXZwQS`; branch `lane-v1/RU2.6f2b`. Briefs
  `plans/briefs/RU2.6f2b-weekly-practice.md` and fix-ups 1 to 3 beside it.
- **The change:** on an assistant's weekly-learning computer, every check (300 s) keeps the answers of a practice
  round that has an answer and isn't closed (answered anywhere: the command line, the Assistants page, another app),
  with no model call. In the week's due run, after the change step and unless paused, Voice drafts at most one round
  per weekly slot through the app's new `review::practice_draft_in` (the change draft's checks: Claude Code found and
  checked, consent, ceilings, session; nothing to practise means no model call), never while a round waits, and opens
  it with the new `practice::open_locked` under the session's lock. The weekly log line gains `practice`,
  `practice_round` and `practice_detail`; a practice failure never makes the week's outcome `failed`.
  `docs/spec/growth-loop.md` describes the fields (and now lists `backtested` and `backtested_nothing`).
- **Decided at pickup:** a round counts as this week's when drafted at or after the slot and within two weeks of it,
  or when a same-week log line already says `practice: drafted`.
- **Who wrote it:** Codex (the slice and three fix-ups). Her sandbox can neither write the shared git metadata nor bind
  the sockets the `voice-api` suites need, so the runner committed her work and ran those suites.
- **Verified (measured, at 2 threads):** `voice-api` weekly 51 and review 24 passed, `voice-grow` 316 passed, fmt and
  clippy clean. Mutations caught: the drafted-this-week rule, the keep step's `closed` condition, a practice failure
  setting the outcome, `kinds` passed in place of the drafted order, the empty-kinds return (the last two by the runner).
- **Reviews:** the security review found two lows (the order check compared the draft with itself, fixed; and the
  one below). The Verifier (Fable) returned FAIL: a round drafted less than 84 hours before the slot blocked the next
  week's round (`same_week`'s window), plus no pause check before the practice step and wrong sentences after the
  model call; fix-up 2 fixed them. The repeat Verifier (Opus) passed with one should-fix (an upper bound on the
  drafted-after-slot rule), fixed in fix-up 3 with the sentence matching the runner found broken by running the tests
  (`practice.rs` wraps refusals in `practice_refused`).
- **Left for later:** if a keep saves a case and the round write after it fails, the next check keeps the same
  answer again (from RU2.6f2a's keep, now retried every check; needs a write failure right after two appends).
- **Not verified:** a live weekly run with a real Claude Code (it joins the RU2.6 walks).

## RU2.6f2a: a practice round lives in a private file, and the voice command line shows, answers and keeps it (2026-12-03, lane: V1)

- **Status: landed** at `007e4d4f` (fix-up 2 `26516ef6`, brief `plans/briefs/RU2.6f2a-fixup-2.md`). Card `ZeB3ONCl`, In Progress on branch `lane-v1/RU2.6f2a`; parent
  RU2.6f2 `RxgAKuiR` split into this and RU2.6f2b `pvkXZwQS` (the weekly tick drafts a round and keeps answers).
  Brief `plans/briefs/RU2.6f2a-practice-round-file.md`, fix-up `plans/briefs/RU2.6f2a-fixup-1.md`.
- **The change:** `voice_grow::practice` picks up to five kinds to practise from `decisions.md`'s two calibration
  tables (near misses first, then by own-words share), holds a round of practice questions in a private file
  (`growth/practice-round.json`, 0600, read strictly), takes one answer (letter picks and own words), and keeps each
  answer as a test through `keep`, recording progress after each so none is kept twice. `voice growth show` prints a
  waiting round; `voice growth practice <member> <round> --answers-file <file>` answers it and keeps the answers.
  `Store` now carries the member, so an answer can be kept without passing it in.
- **Decided at pickup:** a calibration row is live when its Live cell is `yes` or `live` (Voice writes `yes`; the
  member-repo script only knew `live`). Own words over 2,000 characters are refused, not cut.
- **Who wrote it:** Codex, in one pass and a fix-up; her sandbox can't bind sockets, so the runner ran the crate tests.
- **Verified (measured):** `cargo test --locked -p voice-grow -p voice-cli` at 2 threads, all 55 suites passed, before
  the fix-up; after it, the practice (15) and growth (12) suites, fmt and clippy, in Codex's run. Mutations: 75 of 76
  caught in the first pass (the last after a stronger assertion), four more in the fix-up.
- **Reviews:** the security review found one medium (after a partial keep, the answer was rolled back, so answering
  again kept an answer twice) and lows; the Verifier (Fable) passed with seven should-fixes. Fix-up 1 never rolls back
  a partial keep, lets the same answer finish the round, makes the sentences plainer and pins the progress write. A
  repeat Verifier (Opus) passed it with one test should-fix (fix-up 2: the rollback guard's kept half on a first
  answer); a delta Verifier on Opus is owed after fix-up 2 if it changes production code or adds over 60 lines.
- **Fix-up 2 (run `2026-12-03T094354-0500-r1`):** Codex added one unit test in `practice.rs`: a first answer whose
  second keep fails with an I/O error leaves question 1 kept and the answer saved, and answering again keeps only
  question 2 (each case once). A private seam (`answer_with`, `keep_answers_with`, taking the keep step) makes the
  failure reachable; the public API and behaviour are unchanged. Measured by the runner at 2 threads: the guard reduced
  to `progress.refused.is_empty()` failed the test (25 passed, 1 failed), restored with `cmp`; then `voice-grow` lib 26
  and practice 15 passed. Security review on the delta: no findings. Delta Verifier (Opus): PASS, one nit (the brief's
  no-production-change route wasn't recorded as tried first).
- **Left for RU2.6f2b:** a damaged store makes `keep` refuse every answer as `Invalid`, which marks them refused and
  closes the round; the tick's slice decides whether to tell such a failure apart. A second round opened the same day
  reuses the day's round id.
- **Not verified:** a live round in the running app (it starts with RU2.6f2b).

## RU2.6f1: the weekly tick runs the monthly backtest (2026-12-03, lane: V1)

- **Status: built and verified; landing** (`direct-to-main.sh land`, full `ci-local.sh`). Card `WgrAUfI8`; parent
  RU2.6f `JrzsbIw1` split into RU2.6f1 to RU2.6f5 (the rest: the practice round's private file and command, the
  Assistants page's practice form, the member-repo script's cut-over, and the old job's retirement, which waits on an
  owner's question). Brief `plans/briefs/RU2.6f1-monthly-backtest.md`, fix-up `plans/briefs/RU2.6f1-fixup-1.md`.
- **The change:** once a UTC calendar month, in the first weekly run in which no change waits, Voice's weekly tick
  backtests the assistant instead of proposing. A private record (`growth/backtest-month.json`, 0600, read strictly
  and never overwritten when unsafe) is written before the backtest, so a failed backtest is not tried again that
  month and the retry an hour later proposes. The log gains two outcomes, `backtested` and `backtested_nothing`. The
  app gains `backtest_refresh_in`, with every check the draft path has. A backtested change waits for an answer
  exactly as a proposed one does.
- **Decided at pickup:** "the last change has landed" means only the existing waiting check inside Voice (a change
  waiting for an answer, or approved and not yet applied). An applied change is in the assistant's folder, so the
  backtest measures it whether or not it is saved yet.
- **Who wrote it:** Codex, in one pass and a test-only fix-up; her sandbox can't bind sockets, so the runner ran the
  crate tests outside it.
- **Verified (measured):** `cargo test --locked -p voice-api -p voice-grow` at 2 threads, every suite passed, before
  the fix-up; the weekly suite (36 passed) after it; fmt and clippy clean in Codex's sandbox. Mutations each caught by
  a targeted test run (Codex): the month compared in local time, on both sides of midnight; the backtest closure's
  unsaved-log guard dropped; the 4,096-byte cap raised; the link refusal dropped.
- **Reviews:** the security review found no high or medium; its low (an unattended backtest's model-call count grows
  with the tests since the last kept change) is follow-up VF62 `LvskMYsv`. The Verifier (Fable) passed with three
  test should-fixes, all fixed in fix-up 1; a repeat Verifier (Opus) passed the fix-up at `724ed626`.
- **Known behaviour:** an assistant with no Calibration section, or a failed check before the backtest (no Claude
  Code, no consent), uses up the month and logs one failed line, then proposes an hour later, as the member-repo
  script did. Until RU2.6f4, the member-repo script also backtests an assistant with `weekly_learning` once a month;
  no assistant uses that setting yet.
- **Not verified:** a live monthly backtest in the running app (owed with the RU2.6 walks).

## RU2.6d1: the weekly tick applies an approved change, and saves only an assistant with a save (2026-12-03, lane: V1)

- **Status: built and verified; landing** (`direct-to-main.sh land`, full `ci-local.sh`). Card `ZzJfsj8e`; parent
  RU2.6d `h02rQ75l` split into this and RU2.6d2 `0z1j486v` (ai-personas). Decided by V-Q37 and V-Q38.
- **The change:** the weekly loop's five-minute tick settles the waiting file, then, for each assistant whose
  weekly-learning computer is this one, applies an approved change and saves it only through an Existing-repo or
  GitHub save; with no save the changed files stay in the assistant's folder. A failed apply keeps the approval and is
  tried again after an hour, three times at most per launch of Voice, then says once that it stopped; a panic in the
  apply counts as a failure. A change measured before its finish step failed is not retried and says to check Review.
  After Approve, the Assistants page says what happens next: tested here (saved, or left in the folder), or test it on
  Review (another computer, no weekly computer, an unreadable name, or a paused loop).
- **Commits:** briefs `964340f`, `ad85284`, `152c686` (drafts), `8833d26`, fix-ups `aaf45bd`, `2933bed`; tests
  `a5cdd5e`, `06fb564`, `b66cbc4`; code `98fe66a`, `e210524`, `8e08788` (code and tests by Codex; Claude committed
  them, since her sandbox can't write this worktree's git metadata).
- **Verified (measured, outside the sandbox):** `cargo fmt --check`; `cargo clippy -p voice-api --all-targets --locked
  -- -D warnings`; `cargo test --locked -p voice-api --test weekly --test waiting --test save` (27, 17 and 36 passed);
  `vitest Assistants.test.ts` 29 passed. Mutations (Codex, restored with `cp` and `cmp`): the cap at 4 fails a test; a
  failed re-read sent back to the unfinished branch fails a test. The waiting test that failed outside the sandbox had
  a wrong fixture: an Existing save on branch `main`, which `read_record` refuses (it needs `persona/<slug>`).
- **Security review** (sub-agents, read-only): first pass medium (an uncapped hourly retry spends the plan unattended),
  fixed in fix-up 1; second pass two lows: a failed re-read reset the cap (fixed in fix-up 2), and the count lives in
  memory, so each launch of Voice gives a still-failing change three more tries (by design; the Guard ceilings and the
  daily session cap bound it; a lifetime cap is a follow-up).
- **Verifier:** Fable at `98fe66a` PASS-WITH-SHOULD-FIX (finish failing after the measurement; a false line for
  another computer and while paused; the failing test), fixed in fix-up 1; Opus at `e210524` PASS-WITH-SHOULD-FIX
  (the re-read error), fixed in fix-up 2; Opus delta at `8e08788` PASS. NITs left: the unreadable test corrupts the
  proposal file rather than the waiting file (the same read fails); a poisoned retry lock blocks applies for good.
- **Not verified:** the live tick on a real assistant; the walk is owed (the first weekly run on the named computer,
  answered once in Voice and once in Needs You).
- **Follow-ups:** an Existing save runs that repo's own pre-push hook and pushes the whole branch, now unattended (the
  Save button's behaviour on `main`); a lifetime retry cap kept in the assistant's private growth state.

## VF44c: a cut folder name is fenced when its head starts a typed spelling of a fence's key (2026-12-03, lane: V1)

- **Status: built and verified; land owed** (the run's end at 06:54Z left no room for a gate slot plus the full
  `ci-local.sh`; the branch `lane-v1/VF44c` is pushed and the card is In Review). Gate: the security review sub-task
  (no findings) and the Verifier (Fable, first pass: PASS-WITH-SHOULD-FIX; the should-fix is an older gap, filed as VF44e).
- **The gap (measured on `main` `25ff8b3b`):** the cut rule compared a cut name's 200-character head only with
  whole-path spellings (all NFC, all NFD, or the fence as written). Six invented cases, each fence
  `~/projects/<part>` + 230 `a` + `/secret`, the cwd stored as shown and its child: a cwd mixing composed and
  decomposed parts (`café/` plus `résumé` written NFD); a partly composed letter (U+01D8 against U+00FC U+0301); a
  Hangul LV syllable plus a trailing jamo (U+D55C against U+D558 U+11AB); and a fence written NFC with the cwd storing
  raw a character NFC changes (U+4E3D against U+2F800, U+0915 U+093C against U+0958, U+05E9 U+05C1 against U+FB2A;
  VF44d's Verifier should-fix). All twelve folders read unfenced by `folder_compartment` and `stored_folder_fenced`.
- **The change:** `key_in` takes `prefix`: a name that ends part way through the key also matches. The cut branches
  of `folder_fenced` and `stored_folder_fenced` also call `key_in(k, head, anchored=True, prefix=True)` over
  `fence_folder_keys` and `stored_fence_keys`. No other caller passes `prefix`.
- **Commits:** brief `d664ac0`; tests `7361fc8` and code `5b28fd0` (code by Codex; Claude-direct: the test's
  look-alike character pairs written as `\u` escapes, so an editor that normalizes the file can't make them equal).
- **Verified (measured):** `python3 tests/crew_decisions_test.py` 360 tests OK (skipped 1), `python3
  tests/crew_extra_sources_test.py` 34 OK. Red against `main`'s `crew_decisions.py` (run by Claude): 24 failures and 1
  error (the unknown `prefix` keyword). Mutations (Codex, restored with `cp` and `cmp`): dropping the prefix clause
  fails 24; dropping the stored key clause fails the 12 `stored` subtests and leaves every `folder` subtest green; an
  unanchored call survived at first, so Codex added a sibling cut at a dash that catches it.
- **Security review** (sub-agent, read-only): no findings. The new clause only turns False into True and reaches only
  the two cut branches, whose callers all read True as fenced; the anchored call runs on a head of at most 200
  characters after the unanchored call has already scanned the whole name (5 to 13 ms per call on pathological
  fences, measured).
- **Verifier** (Fable, first pass, read-only, scratch copies): PASS-WITH-SHOULD-FIX. Measured: a differential fuzz of
  17,892 cut names of APFS-equivalent cwds (mixed forms, partly composed letters, case variants, ß, ſ, the Kelvin
  sign, ﬁ, İ, U+0390, Hangul, U+2F800, U+0958, characters outside the BMP, cuts landing inside the Unicode part) is
  fenced 17,892 of 17,892 on HEAD by both checks (13,770 on `main`), with 0 regressions; the half state, a mid-key
  ß/ss producer and the cache key behave; all four mutations killed (one more than the brief). Over-fencing: none of
  400 one-character siblings is fenced; newly fenced when cut are `cafe-/`, `cafe /` and `cafè/`, which spell the
  same as the decomposed fence and cannot be told apart. **Should-fix, older than this slice (same on `main`):** a cut
  name stored beneath another computer's home is not fenced when the fence's own spelling crosses the cut, even all
  ASCII, since both prefix forms start at position 0 and the home-less tails start at `/projects`. Filed as **VF44e**.
  NIT left: the half state and a mid-key ß producer are measured but not pinned by a named test.

## VF44d: a fence holding a character NFC changes is fenced in an uncut folder name (2026-12-03, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached). Gate: the security review sub-task
  (no findings) and the Verifier (Fable, first pass: PASS-WITH-SHOULD-FIX; the one should-fix is outside this diff and went into VF44c's scope, below).
- **The gap (measured on `main` `34e67019`):** Claude Code spells each UTF-16 unit of the cwd as stored, with no
  normalization. Some characters change length under NFC: the CJK compatibility ideographs U+2F800 to U+2FA1D are
  outside the BMP (two dashes) and become one BMP character; composition exclusions such as U+0958 and U+FB2A are one
  character and become two. `key_producers()` skipped every character NFC changes, so the key matcher never expected
  those dash counts. Five invented fence and cwd pairs (U+2F800 both ways, U+4E3D fence with a U+2F800 cwd, U+0958
  both ways, U+0915 U+093C fence with a U+0958 cwd, U+FB2A both ways), each with a child folder: all ten read `p:…`
  from `folder_compartment` and False from `stored_folder_fenced`. `record_cwd_drop_reason` still dropped such
  records, since it spells the cwd with `encode` (NFC); unchanged.
- **The change:** `key_producers()` no longer skips characters NFC changes, and keeps a character whose key is one
  non-ASCII character when its UTF-16 length differs from its key's. This works for a fence written either way, which
  spelling the fence as written (VF44b's cut fix) could not: APFS opens U+2F800 and U+4E3D as one folder. 522 producer
  entries added, none removed (11,758 to 12,280); the largest span stays 3; the scan stays near 0.15 s. Every caller of
  `key_in` reads a match as fenced, so the change only fences more.
- **Commits:** brief `0a28af6`; tests `9517d77` and code `c7a726f` (code by Codex; Claude-direct: one docstring line
  wrapped).
- **Verified (measured):** `python3 tests/crew_decisions_test.py` 357 tests OK (skipped 1), `python3
  tests/crew_extra_sources_test.py` 34 OK. Red against `main`'s `crew_decisions.py` (run by Claude): 21 failures (the
  20 fence subtests and the sweep of 1,120 characters); the marks-first pin was green there, as a pin should be.
  Mutations (Codex, restored with `cp` and `cmp`): the NFC skip put back turns the sweep and the U+0958 subtests red;
  the old single-character skip turns the sweep and the U+2F800 subtests red while U+0958 stays green.
- **Security review** (sub-agent, read-only): no findings. Informational: the 440 compatibility ideographs now also
  match two dashes for their BMP form, so a sibling folder with two non-ASCII characters in that place is fenced too
  (fails closed); a 12-mark fence against 300 dashes takes about 1 s per call, already so on `main` and not worse.
- **Not verified:** a real transcript folder written by Claude Code from a cwd holding one of these characters (the
  spelling rule is VF44b's measured one); the cut path, which this slice does not touch.
- **Verifier** (Fable, first pass, read-only, scratch copy): PASS-WITH-SHOULD-FIX. Measured: the new table is a strict
  superset of `main`'s, with no (key, name) pair `main` fenced and HEAD does not across 371,254 pairs; every one of the
  1,120 characters NFC changes, with the fence written raw, NFC or NFD, with no mark, U+0301 or U+093C, for the cwd
  and its child, is fenced by `folder_compartment` and by `stored_folder_fenced` under this home and another's (13,548
  of 13,548; `main` missed 888 of a 1,932 sample); a 2-unit entry needs exactly two dashes; three more mutations
  killed. **Should-fix, outside this diff:** a cut folder name whose fence is written NFC while the cwd is stored raw
  (fence U+4E3D with a U+2F800 cwd, U+0915 U+093C with U+0958, U+05E9 U+05C1 with U+FB2A) is still not fenced, since
  `cut_spellings` spells only the fence's own texts. VF44c's planned per-cluster prefix form of the key matcher closes
  it with this slice's producers, so it went into VF44c's spec entry and card. NITs left: the marks-first branch of
  `key_in` is live for the first time (U+0344, U+0F73, U+0F75, U+0F81) and only the sweep covers it; the not-fenced
  siblings differ only by an ASCII letter; a sweep failure names the code point and not the fence text; a 12-mark
  fence against 3,000 dashes costs about 36% more (1.0 s to 1.35 s); the `key_in` comment is 126 characters.

## VF44b: a long fence with an emoji or a decomposed letter is fenced when its folder name is cut (2026-12-03, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached, by V-Q26). Gate: the security review
  sub-task (no high or medium; four lows, below) and the Verifier (Fable, first pass: PASS-WITH-SHOULD-FIX; fix-up 1
  answered both code should-fixes in 20 added lines, inside the 60-line allowance, so no repeat pass).
- **The gap (measured on `main` `06df0eea`):** VF44's cut rule compared a cut folder name's 200-character head only
  with spellings that have one dash per code point, built from the fence in NFC. Claude Code spells each UTF-16 unit of
  the cwd as stored, so a long fence holding a character outside the BMP (two dashes), or a cwd stored decomposed
  (`é` as `e` plus a mark, spelled `e-`), before character 200 read unfenced when cut: fence `~/projects/📁` + 230 `a`
  + `/secret` gave `p:…` from `folder_compartment` and False from `stored_folder_fenced`, and so did the `café`
  fence with an NFD cwd, and their child folders. The ASCII fence of the same length was fenced.
- **The change:** `cut_spellings(path)` spells a fence one dash per UTF-16 unit (`unit_spelling`) from six texts: the
  fence exactly as written (fix-up 1), the NFC fence, its non-ASCII case fold with and without NFC again (as `fence_encodings`), the fence written NFD with no
  NFC step, and the decomposed case-folded key (a fence typed with `ſ` against a decomposed cwd typed `s`).
  `fence_cut_spellings` and `stored_cut_spellings` add them to the existing sets, cached per map, and only the cut
  branches of `folder_fenced` and `stored_folder_fenced` read them. The uncut checks and every other caller are
  unchanged.
- **Commits:** brief `e0a1762`; tests `5df14f9` and code `030fac7`; fix-up 1 brief `cb8133c`, tests `fae16eb`, code
  `611ac72` (all code by Codex; Claude-direct: the not-fenced case gets a
  decomposed fence of its own, a loop variable renamed, a comment on why the boundary pad measures with a letter on).
- **Verified (measured):** `python3 tests/crew_decisions_test.py` 354 tests OK (skipped 1), `python3
  tests/crew_extra_sources_test.py` 34 OK. Red against `main`'s `crew_decisions.py` (run by Claude): 16 failures and
  1 error across the five new tests; the boundary pin (an emoji whose first unit is character 200) was already green
  there, as expected. Mutations (Codex, restored with `cp` and `cmp`): one dash per character (8 failures), no NFD
  texts (8), no case-folded key (4, the `ſ` subtests), the stored branch on the old set (4); fix-up 1: the raw-ideograph pair red before the code, and
  dropping both folded texts fails the `ßé` pair (4). The Verifier re-ran all four mutations and one more (the folder
  branch on the old set: 8 failures).
- **Verifier findings left (filed or accepted):** a cwd that mixes composed and decomposed parts, or holds a partly
  composed letter (`ê` plus U+0301, a Hangul LV syllable plus a trailing jamo), is still not fenced when cut (every
  spelling is wholly NFC or wholly NFD; the key matcher fences it uncut): filed as **VF44c**, a per-cluster prefix
  match. A character whose NFC form has a different UTF-16 length (U+2F800, U+0958, U+FB2A) is not fenced in an
  **uncut** name, on `main` as here (the cut case is closed by fix-up 1): filed as **VF44d**. Nits left: dropping only
  the NFD text or only `nfc` leaves the tests green (no input separates them from `_key(nfc)` and `folded`); no test
  pins the `abspath`, `fence_cut_spellings`-inside-stored and `fenced_forms` sources (her symlink probe shows the roots
  work); the NFD spelling also fences a cut sibling literally named `cafe `… (fails closed, VF44's accepted family).
- **Security review lows (left as noted):** (1) the mixed-form cut miss above (VF44c); (2) a raw CJK compatibility
  ideograph outside the BMP was unfenced cut and uncut (cut closed by fix-up 1; uncut is VF44d); (3)
  `stored_cut_spellings` is never reached by a real cut name, since stored spellings are Python's `fold(encode(path))`
  and never cut (fails closed, cost only); (4) cost: 20 mixed fences took the cut rule from 0.39 s to 1.29 s per 500
  cut names (measured by the reviewer), linear in fences times names, a minority next to the uncut checks.

## VF44: a transcript folder name Claude Code cut at 200 characters is fenced (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached, by V-Q26). Gate: the security review
  sub-task (no high or medium; four lows, below) and the Verifier (Fable, first pass: PASS, nits only).
- **Two of VF44's three spellings were already fenced on `main`** (measured at `89023938` with the test helper
  `claude_code_spelling`): a fence holding a character outside the BMP (`~/📁private`, two dashes per emoji) and a cwd
  stored decomposed (`~/café-notes` in NFD) both read `fenced` through the key matcher VF48 and VF50b added. This slice
  pins both with a regression test and closes the third.
- **The change:** Claude Code 2.1.331 names a transcript folder `path.replace(/[^a-zA-Z0-9]/g, "-")` and, when that is
  over 200 UTF-16 units, keeps the first 200 and adds `-` and a base-36 hash (function `t$`, read from the binary). The
  hash can't be recomputed, so the check fails closed: `cut_head` recognises a folded name of that shape, and
  `folder_fenced` and `stored_folder_fenced` fence it when its 200-character head starts any fence spelling
  (`dashed_prefix`, anchored at the start, with `dashed_in`'s rule that a `-` may stand for a folded run).
- **Commits:** brief `c925309`; tests `311db33` and code `6903af3` (Codex; Claude-direct: the test file's four copies
  of the `cut` helper hoisted into one, a docstring wrapped); records (this one).
- **Verified (measured):** `python3 tests/crew_decisions_test.py` 349 tests OK (skipped 1), `python3
  tests/crew_extra_sources_test.py` OK; Codex's red run on `Compartments`: 9 failures before the code. Mutations
  killed: the cut branch removed from `folder_fenced` (2 failures, Codex), from `stored_folder_fenced` (4 failures)
  and `dashed_prefix` ignoring folded runs (2 failures).
- **Not covered (accepted limits):** a stored name from another computer whose home spelling differs is matched from
  the start only, so a cut name there is fenced only when its head starts a fence spelling as written; a fence that
  only the decomposed-key matcher matches (no spelling match) is not covered by the cut rule. A folder that shares its
  first 200 characters with a fence spelling but lies outside it is fenced too (fails closed).
- **Security review lows (left as noted):** (1) the cut rule misses a long fence holding a character outside the BMP
  or written NFD before character 200, since every fence spelling has one dash per code point and Claude Code writes
  one per UTF-16 unit (records with their own cwd are still dropped by `record_cwd_drop_reason`; filed as **VF44b**);
  (2) `stored_folder_fenced`'s callers pass Python spellings that are never cut, so its cut branch only adds fenced
  results for an uncut spelling over 200 characters with a `-` at character 200 (fails closed); (3) an unverified guess
  that `folder_fenced` never uses the resolved fence root (existing code, not this diff); (4) the hash is a 32-bit
  Java-style string hash over the whole cwd, so it still can't be checked from a 200-character head.
- **Verifier nits (left):** `dashed_prefix` skips `dashed_in`'s "a run-dash must end the name or meet a `-`" rule, so a
  cut sibling named the fence minus its last run letters is fenced (fails closed); the uncut 260-character case in
  `test_cut_folder_name_elsewhere_is_not_fenced` doesn't really pin "checked as today".

## RU2.6c: the Assistants page shows a waiting change with Approve and Decline (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached, by V-Q26). Third of RU2.6's slices.
  Gate: the security review sub-task (no high; one medium and two lows, below) and the Verifier (Fable
  PASS-WITH-SHOULD-FIX: three behaviour should-fixes and two test gaps, all answered by fix-up 1; repeat on Opus
  after fix-up 1, which added more than 60 lines: PASS, four nits below).
- **The change:** two app commands, `waiting_change` and `answer_waiting_change` (`builder/api/src/waiting.rs`, parity
  with `voice growth show` and `voice growth answer`), read and answer RU2.6a's private waiting file through
  `waiting::show` and `waiting::answer`, with the app as the answerer (`Via::Voice`). Neither holds the state lock
  around those calls, since they take it themselves (`Store::lock` is `private::lock_state`). The view says whether a
  closed change was answered elsewhere: true unless the closing answer came from the app. The Assistants page reads
  each assistant's waiting change on load and on window focus. It shows "A change to {name} waits for you", the
  summary, the change's Before and After under **See the change**, and Approve and Decline, then one line for
  approved, declined, superseded or answered elsewhere. A refused file shows its sentence and no buttons. Review's
  Before and After block moved into `review/ChangePoints.vue` so both pages show a change the same way.
- **Fix-up 1 (the Verifier's should-fixes):** the page uses the backend's `closed.decision` and `closed.elsewhere`
  instead of guessing "answered elsewhere"; an answer that was recorded is reported from its outcome, with no second
  lock and read; a failed answer re-reads that assistant and keeps its error.
- **Commits:** brief `3962b78`, tests `2af06b4` and code `38da515` (Codex), fix-up 1 brief `d7bbe55`, tests
  `f792592` and code `5d75822` (Codex). Codex's sandbox refused sockets, git and the package registry, so Claude
  ran the Rust tests, the UI install and the commits.
- **Verified (measured):** `cargo test --locked -p voice-api --test waiting` 12 passed, with and without
  `claude-subscription`; `voice-app` 13 and 11 passed; the parity test passed; vitest 721 passed; `vue-tsc` clean;
  `cargo fmt --check` and workspace clippy `-D warnings` clean. Red: main's page fails 9 of the first 17 page tests on
  their assertions, and the first version fails 5 of fix-up 1's. Mutations caught, each restored with `cmp`: no
  focus listener (2 tests), `elsewhere` always false (2 Rust tests), no stale-read guard in `answer` (1 test).
- **Security review** (sub-agent, read-only): no high. Medium, accepted: `waiting_change` runs `settle`, so an
  answer that a same-user process wrote into the 0600 file, `via` included, settles on the app's next read. The
  command line's `growth show` does the same, a same-user process can already write the approval record, and an
  approval still has to pass the test before it applies. Lows, accepted: consent is checked before the lock, not
  under it (the command does the same); grow-layer sentences reach the webview verbatim (none holds a path today;
  the one arm with the member folder is unreachable here).
- **Repeat Verifier nits, accepted:** fix-up 1's single-lock change has no test that fails without it (lock
  contention is hard to stage); a decision recorded by another route just before the person's click shows as the
  person's own (the window is narrow, and it was already so before the fix-up); after a failed answer whose re-read
  finds it saved, the decision line and the error show together, as the brief asks; the `closed.id` guard has no
  test that fails without it (behaviour checked by reading).
- **Not verified:** light and dark rendering on screen (owed to an attended look); a real waiting file written by the
  weekly loop (RU2.6b).

## VF59: the Radio CLI test's stand-in reads in blocking mode (2026-12-02, lane: V1)

- **Status: built and verified.** Card `1sO4klEf`. Test-only slice, gated as V-Q19 says. Gate: the security review
  sub-task (no high or medium; three lows: a machine name in the brief, fixed before push; a panicking test leaves
  the stand-in thread polling until its 30 s deadline; `stop()` can wait up to the 10 s read timeout, bounded).
  Verifier not required (no trigger path, under 400 lines).
- **The cause wasn't the 2-second timeout.** On macOS a socket returned by `accept()` inherits the listener's
  non-blocking mode. The stand-in in `builder/cli/tests/radio.rs` set its listener non-blocking and never reset the
  accepted stream, so its read returned `WouldBlock` (os error 35) at once whenever `voice` had connected but not yet
  written, and the read timeout never applied. A standalone probe showed it: the read failed after 17 µs with a
  2-second timeout set. Every other stand-in in the repo (`cli/tests/self_hosted.rs`, `api/tests/ask.rs`,
  `agent/tests/self_hosted.rs`, `agent/tests/sandbox_profile.rs`, `save/tests/ureq_wire.rs`) and the production
  listener in `agent/src/egress.rs` already reset the accepted stream to blocking.
- **The change:** the stand-in is a `HistoryRadio` type with `start` and `stop`. It resets the accepted stream to
  blocking, reads with a 10 s timeout and serves for up to 30 s. `with_history_radio` keeps its signature. A new test,
  `history_radio_stand_in_waits_for_a_client_that_writes_late`, connects a client that writes 300 ms late.
- **Commits:** brief `59019d3`; test `e243c61` (Codex; her sandbox denied socket binds and git, so Claude ran red,
  green and the commit).
- **Verified (measured):** red: with the reset line removed, the new test fails with the stand-in panicking on
  `Os { code: 35, kind: WouldBlock }`, the same error as RU2.5's red land; restored with `cp` and `cmp`. Green, with
  `VOICE_REQUIRE_PARITY=1` and 2 threads: `cargo test --locked -p voice-cli --test radio`, 14 passed, with and without
  `--features claude-subscription`, then 3 more runs at load averages near 31 (about three times the cores), 14
  passed each time; `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings` (whole workspace) and
  `voice-cli`'s clippy with `claude-subscription`, all clean.
- **Not verified:** the other voice-cli test files (untouched).

## RU2.5: Voice lists its background services for other apps (2026-12-02, lane: V1)

- **Status: built and verified.** Card `Oraura9f`. Gate: the security review sub-task (no high or medium; seven
  lows, two fixed in fix-up 1, the rest noted below) and the Verifier (Fable FAIL on the hidden start; Opus repeat
  after fix-up 1 PASS-WITH-SHOULD-FIX; its should-fix and nit fixed in `86ea508`, 13 test lines).
- **The change:** `voice services install` writes `~/.config/awna/services.d/voice.toml` (0644 in a 0755 folder,
  through a temp file and a rename; a folder writable by others is refused) naming the provider
  `<voice> services --json`; Voice's installer runs it after Radio, and its failure never fails the install.
  `voice services --json` prints the reader's one-line shape with two rows, group `Voice`: `voice.host`
  *Assistant host* (`running`/`off`; on `voice service start`, off `voice service stop`) and
  `voice.weekly-learning` *Weekly learning* (`on`/`paused`; on `voice growth resume`, off `voice growth pause`).
  `voice service start` opens the app holding this `voice` with `open -g -j … --args --background` unless it is
  already running; `stop` sends SIGTERM to this user's processes whose kernel path is the app's executable and waits
  up to 10 s. `voice services uninstall` removes the file, and the install guide's removal steps say so.
- **Fix-up 1 (the Verifier's must-fix):** tao activates the app and fronts a visible window at launch, so
  `open -j` alone couldn't keep Voice hidden. The main window now starts invisible (`tauri.conf.json`); setup shows
  and focuses it unless Voice keeps running in the background and was started with `--background`
  (`lifecycle::shows_window_at_launch`), and a background start sets `activate_ignoring_other_apps(false)`. The
  Dock's Reopen arm (RU2.1) shows the window after a background start.
- **Commits:** brief `ef006a8`; code `2a0e97c` (Codex); fix-up 1 brief `a8d9107`, code `cad3776` (Codex); test
  `86ea508` (Claude-direct).
- **Verified (measured):** `cargo test --locked` with 2 threads: `voice-app` 13 unit and 11 lockdown, `voice-api
  services` 26, `voice-cli --test services` 6 (and `--test growth` before fix-up 1); `cargo fmt --check`;
  `bash tests/mac_install_test.sh` exit 0 (it fails inside Codex's sandbox only, where the stand-in can't write to
  its home). Mutations, each caught and restored with `cmp`: host state swapped, the folder-mode check removed, the
  already-running guard removed, the program-name skip removed, the setup show removed, `--args --background`
  removed. Live, with a stand-in `.app` holding the built `voice` and an invented bundle id in a temp home: start
  (hidden), already running, `services` shows `running`, stop, not running, install (file and folder modes read
  back), uninstall.
- **Not verified:** a real Voice.app launched with `voice service start` staying hidden and unfocused (read from
  tao 0.37.1 and Tauri 2.12 source by the repeat Verifier, not watched; a walk is owed); Windows and Linux builds.
- **Settled and noted:** `stop` uses SIGTERM, as the updater already does, so the app's `RunEvent::Exit` cleanup
  doesn't run (a Claude sign-in or a weekly-learning run in progress ends as on a crash). The installer test's
  stand-in can't write the file, so the read-back seam is the CLI test. Lows left: a pid-reuse window between the
  check and the signal; no check that the `voice` path itself isn't writable by others (the installer always uses
  `~/Applications`); ACLs aren't read (the reader doesn't either); more than 64 new processes between the two
  `proc_listallpids` calls could hide Voice. The updater's 04:00 relaunch opens Voice with its window, even after a
  background start.

## RU2.6b: Voice runs each assistant's weekly learning on its own schedule, on the one computer her settings name (2026-12-02, lane: V1)

- **Status: built and verified; not landed.** The full `ci-local.sh` (over an hour at today's load) did not fit the
  run that built it, so the card is In Review with branch `lane-v1/RU2.6b` pushed to `origin`; the next V run lands
  it. Second of RU2.6's slices, by V-Q37 (answer A). Gate: the security review sub-task (one medium, the clock-change
  double run, answered by fix-up 1; lows answered or noted below) and the Verifier (Fable FAIL on the same double run;
  Opus repeat after fix-up 1 FAIL on a trip west across Monday 09:30; Opus repeat after fix-up 2
  PASS-WITH-SHOULD-FIX, answered by fix-up 3; fix-up 3 added 77 lines, so a fourth pass on Opus: PASS).
- **The change:** `member.json` may hold `"weekly_learning": {"computer": "<name>"}` (`private.json` may not, so a
  computer can't name itself). While Voice runs, `voice_api::weekly::start_on_launch` checks every five minutes; for
  each enabled assistant, once a week (Monday 09:30 local, or the first check after it that week), on the computer
  whose name (`voice_save::computer::name`) equals the named one exactly: a change already waiting → `waiting`;
  fewer than 20 cases whose latest status is `new` → `too_few`; otherwise `review::draft_refresh_in` drafts, and the
  draft lands in RU2.6a's waiting file. Another computer, or one whose name can't be read, writes one
  `other_computer` line a week and never drafts. Each decision is one line in `growth/schedule.jsonl` (0600, through
  the store's private line helpers, with `at` and the `week` it belongs to). A line counts for the current week when
  its week is up to 3.5 days before the current slot or up to two weeks after it, so daylight saving, a time zone
  move or a clock set back can't bring a second run, and the next week is never blocked. Failures retry after an hour,
  three a week. A damaged log fails closed. A log that can't be saved after a draft holds that assistant's drafter for
  the rest of the week in this process. `voice growth pause|resume` keeps an empty 0600 file at
  `~/.claude/voice/weekly-learning-paused` (opened through `O_NOFOLLOW` descriptors; anything at that path reads as
  paused); pause is checked before each assistant. A directory `flock` on `~/.claude/voice` stops two Voice
  processes drafting at once; the background loop survives a panic. `docs/spec/growth-loop.md` § *Weekly learning on
  one computer* documents it.
- **Commits:** brief `b70ee5f`; code and tests `87b0c52` (Codex; 36 of 37 new tests red first by its report);
  fix-up 1 `0d89e0c` (Codex: the `week` stamp and window, pause per assistant, the unsaved-log hold, `catch_unwind`,
  `local_wall` and two-assistant tests); fix-up 2 `8ee0f3e` (Codex: the asymmetric window, the hold for the rest of
  the week, impossible dates refused); fix-up 3 `4016f55` (Codex: the two-week upper bound for a clock set back; a Sunday failed save holds only that week). Fourth Verifier pass (Opus, delta) on `4016f55`: PASS, two doc nits left for the land: say "setting the clock back by up to a week", and `same_week`'s comment should say 141 hours, not 142. Both folded in at the land (Claude-direct: two doc words, so the land fits the run).
- **Verified (measured):** `cargo test --locked -p voice-core -p voice-grow -p voice-api -p voice-cli`, 2 jobs and
  2 threads, outside the sandbox: 1,558 / 0 at `87b0c52`, 1,568 / 0 at `0d89e0c`, 1,572 / 0 at `8ee0f3e`,
  1,573 / 0 at `4016f55`; `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` clean at `8ee0f3e`.
  Codex's own sandboxed runs showed 234 failures, all socket and private-connection denials of its sandbox; the same
  tests pass outside it. Mutation checks: not run by the runner this session (time); Codex reports each new test red before its code and one hold mutation caught at fix-up 3, and the Verifier passes reasoned which tests go red when each fix is reverted. Owed at the land: three mutations (wrong-computer refusal, the three-failure cap, the fail-closed pause). The landing run ran them in a scratch worktree while the gate ran; their results are on the card and in the lane's resume line.
- **Not verified:** the full `ci-local.sh` until the land, which runs it; the app's background check on a real Mac over a real
  Monday (RU2.6d's walk on Mimi); `local_wall` beyond its weekday-advance test; no test that a drafter error after a
  saved draft never repeats the model call beyond the `waiting` check (reasoned by both Verifier passes).
- **Left as noted, not fixed (lows):** two Macs with the same computer name would both draft (the name is the only
  identity; a later slice could use the Radio's computer id); any `flock` error, not only "held", skips the check
  (fails closed); a `$HOME` or `~/.claude` that is itself a link stops weekly learning and pause (fails closed, one
  stderr sentence every five minutes).

## RU2.6a: a drafted change waits in a private file that Voice and one outside answerer can settle (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached). First of RU2.6's slices, by V-Q37
  (answer A). Gate: the security review sub-task (no high or medium; lows answered in fix-up 1) and the Verifier
  (Fable PASS-WITH-SHOULD-FIX; repeat on Opus after fix-up 1, which added more than 60 lines: PASS-WITH-SHOULD-FIX,
  answered by fix-up 2 in under 60 lines).
- **The change:** `refresh::save_draft` now also writes `growth/waiting-change.json` in the member's private state
  (`waiting::draft_locked`, 0600 through `write_private_at`): the change id, member, drafted time, summary, the
  proposal's path, its base, an empty `answers` list and `closed: null`. `waiting::settle_locked` acts on an answer
  only after `read_private_strict_at_max` (opened with `O_NOFOLLOW`; on the opened descriptor: regular, mode exactly
  0600, this user, at most 64 KiB; `classify` is the pure part), then the shape, schema, member, one answer, note,
  the named proposal with its own base and path, and that it is the change waiting. A failed check returns `Waits`
  with one plain sentence and writes nothing. Answered another way, it closes as that decision with no second
  approval; decisions moved, it closes as superseded and the kept answers stay New. Approve and decline record the
  subject's `Approval` through `refresh::answer_locked`; `via` is `voice` or `command`, never the assistant.
  `voice growth show` settles, re-creates a missing file for a waiting change, and never touches a refused one;
  `voice growth answer <member> <change> approve|decline [--note-file]` exits 0 settled, 3 superseded, 1 otherwise,
  and takes its answer back when settling refuses it. `docs/spec/growth-loop.md` documents the file as a generic
  contract for another app. Applying an approved change, the schedule and the app's buttons are RU2.6d, b and c.
- **Commits:** brief `f410237`, tests `386749a` (red, reported by Codex), code `78e8c47` (Codex; Claude-direct: the
  settle order so an unanswered file also closes, the mismatch sentence, the printed-text guard), fix-up 1 tests
  `13f4147` (red on the take-back test) and code `55046c1` (Claude-direct), fix-up 2 (Claude-direct, the repeat
  Verifier's should-fixes: the printed-text filter uses the shared `text_check::hidden`, the match check also
  compares `summary` and `drafted` with the saved change, and `answer` takes its answer back on an error too, keeping
  it only when settled or superseded), records (this one).
- **Verified (measured):** `cargo test -p voice-grow --test waiting` 29 passed, `--lib` 3 passed; `-p voice-ingest
  --test private_strict` 2 passed; `-p voice-cli --test growth --test refresh` 5 and 25 passed; workspace clippy
  `-D warnings` and `cargo fmt --check` clean. Mutations killed: the early "no answer, so Open" return (two tests),
  the answer take-back (one test), the summary match (`refuses_summary`); the Verifiers killed the step-10 check,
  the take-back on everything but Superseded, the `show` early return, the path half of the match check
  and the `answer` id check, and found the step-10 check unpinned until fix-up 1's test.
- **Security review** (sub-agent, read-only): no high or medium. Lows: the answer stayed in the file after a later
  refusal (fixed in fix-up 1); file text printed unfiltered (fixed: `text::waiting_shown`); `save_draft` reports an
  error if the waiting file can't be written after the proposal is saved (accepted: `growth show` re-creates it);
  the `open_private_read` refactor now maps an `ELOOP` from the home folder to the link sentence (accepted, wording
  only). Same-user processes can run `voice growth answer`, as they already could `voice refresh approve`.
- **Not verified / accepted:** a hard link to a 0600 file of this user passes (nlink not checked; only this user can
  make one inside the 0700 folder); a refused strict read of the folder itself says "cannot be read in the expected
  shape" rather than naming the check; an unanswered file for a change that is no longer the waiting one is shown
  until the next draft (only after `draft_locked` fails following a saved proposal).
  Another user's file is covered by `classify` only (no second account in tests).

## VF50b: a cwd typed with a letter and an accent NFC can't join is fenced on every stored check (2026-12-02, lane: V1)

- **Status: landed** on `main` at `37c27cd` (the detached land from run `2026-12-02T120332-0500-r1` fell back to
  this Mac and ended `EXIT 0` during run `135716-r1`, which closed the card). Branch
  `lane-v1/VF50b` on `origin`. Gate: the security review sub-task (no high or medium on every part) and the Verifier
  (Fable FAIL on the first design; Opus FAIL on fix-up 1; Opus PASS-WITH-SHOULD-FIX on fix-up 2, whose should-fixes
  fix-up 3 answers in 45 added lines).
- **Fix-up 1 (the redesign, run `120332-r1`):** the first design's table, its `unjoined_*` functions and the 64 cap
  are gone. A fence's folded key (`fence_key`, APFS's `NFD(casefold(NFD(path)))`) is matched against a folder or
  project name by `key_in`, a set-of-states walk one cluster (a letter and its accents, in any order) at a time: a `-`
  stands for one code point (two outside the BMP) or for a character whose key covers more (`key_producers`, one scan
  on first use), whose leftover accents are typed after it. It is an extra `or` in `folder_fenced`,
  `stored_folder_fenced` and `project_fenced`. A `-` that ends the key by standing for an ASCII letter must be followed
  by `-` or the end (`~/clients` vs `~/client-portal`); a dot-led name tail is matched only from the name's start
  (`~/.ssh` vs `open-ssh`). Brief `5af2cb9`, amended twice (`f7baae5`: three test corrections, Codex writes code only;
  `2242e00`: a producer may leave accents behind in any cluster it spans, and the anchored names), both found by
  Codex and checked by V1. Tests `fe2eac2` (Codex, corrected by V1), code `94bc7c3` (Codex), test `9db3b0e` (V1: two
  dashes outside the BMP, unpinned until then).
- **Fix-up 1's reviews:** security review no high or medium; one low (time exponential in the distinct accents of one
  fence letter; config only, fails closed). Verifier (Opus) **FAIL**: must-fix, every Hangul syllable was skipped by the
  producer scan (`decomposition()` is empty though NFD splits it), so the fence `한śx` missed the cwd `한ſ́x` (same
  folder on APFS); should-fixes: a fence under another home whose user name has a dot or an accent missed at the name
  check (`project_name` strips that home only to the first such character), and the accent blow-up. It found no other
  miss over 1,475,210 spellings and 900,000 random typed forms, and no new fencing for ASCII fences over 180,000 pairs.
- **Fix-up 2:** brief `c606d05`; tests `cdddba7` (red: 20 failures, Codex-reported), code `9c903f0` (Codex): the
  producer scan skips only a code point whose NFD and casefold are itself (11,758 entries, about 0.1 s, measured); a
  fence under another home is also matched by the rest of its path anywhere in a name (an over-match, failing closed,
  only for fences in another user's home); a fence letter with more than 12 distinct accents is refused at load, and
  such a key matches every name. DECISIONS `1b9c3be` (new VF50b entry; the VF50 entry no longer calls the gap open).
- **Fix-up 2's reviews:** Verifier (Opus) PASS-WITH-SHOULD-FIX: Hangul and the other homes fixed at every seam
  (23 other-home cases, 0 misses over every NFC-stable non-ASCII code point and 60,000 random strings, 0 new fencing
  over 400 ASCII fences and about 24,000 names against fix-up 1); should-fixes: the accent limit counted distinct
  accents, so repeats (12 accents typed twice, 6.5 s) and the accents a producer merges from neighbouring letters (10
  and 10 through ﬀ, 22 s) still blew up. Delta security review: no high or medium; lows: the same repeats, and the
  refusal printed the fence without `shown()`.
- **Fix-up 3:** brief `954463d`; tests `a992b84` (red: 10 failures, 1 error, Codex-reported), code `e1b7702` (Codex):
  `too_many_marks` refuses a fence, and makes `key_in` fail closed, when up to three neighbouring letters (the widest
  producer, measured: 10,776 entries span three) hold more than 12 accents in all, repeats counted; the message shows
  the fence through `shown()`.
- **Verified (measured):** each red seen before its code; `Compartments` green; the whole `crew_decisions_test.py` and
  the six suites that import it green (Codex-reported, re-run at the land). The equal-key sweep: 973,865 ordered pairs,
  0 misses, about 3.5 s. Mutations, each killed on its own test: the `or` in `folder_fenced` and in
  `stored_folder_fenced`, the anchored name match, the pending end rule, refusing a producer that leaves accents
  behind, one dash for an astral character, the old Hangul skip, the other-home key, and the accent limit. (A mutation
  that drops leftover accents survives: it only over-matches, which no test forbids.) All ten test pairs open the same
  folder on APFS (`os.path.samefile`, measured).
- **Not verified:** that Claude Code keeps the case a cwd was typed in (the design assumes it may not, so it folds).
- **History (the first design):** brief `11cb864`, tests `89b66aa`, code `4b7bace`, record `b3f49db`; a fixed table
  of alternate spellings capped at 64, failed by its Verifier (Fable) and the security review: two-accent letters,
  mixed and ligature spellings, and the cap refusing ordinary names.

## RU2.1: on macOS Voice keeps running after its window closes (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached, gated on Teo).
- **The change:** `builder/app/src/lifecycle.rs` decides, as pure functions, that closing the `main` window hides
  it where `voice_api::KEEPS_RUNNING_IN_BACKGROUND` (macOS only) and that a Dock click shows it when no window is
  visible. `main.rs` wires them: `on_window_event` calls `prevent_close` and `hide` on `CloseRequested`, and the
  run loop handles `RunEvent::Reopen` (unminimize, show, focus). The `RunEvent::Exit` arm is unchanged, so Quit
  still cancels a pending Claude sign-in. `AppInfo` gains `keepsRunningInBackground`; the Assistants page shows
  plan RU's mock note under its heading only when it is true (`role="note"`, no icon; DECISIONS has why).
  Windows and Linux are unchanged: closing the window quits.
- **Commits:** brief `0ebd394`, tests `5181a08` (red), code `d2d4020` (Codex, plus a Claude-direct module doc and
  a comment on `_app`), records (this one).
- **Verified (measured unless marked):** reds seen by Codex on every new test (provider-reported: the five
  lifecycle tests, the `app_info` field, the lockdown wiring test, the two note-present UI tests). Green here:
  `cargo test -p voice-app` 18 passed; `cargo test -p voice-api` (with `VOICE_REQUIRE_PARITY=1
  VOICE_REQUIRE_SANDBOX=1`) 596 passed; workspace `cargo clippy --all-targets -D warnings` and `cargo fmt --check`
  clean; `pnpm typecheck` clean, `pnpm test` 701 passed; only `AppInfo.ts` regenerated. Six mutations, all killed
  (the note's `v-if`, the `appInfo` read, `prevent_close`, the label check, the reopen rule, the constant).
- **Security review** (sub-agent, read-only, on `d8e5398..HEAD`): no high or medium. One low, accepted: on macOS,
  closing the window no longer ends work already running, so a pending Claude sign-in waits up to its 10-minute
  timeout and a running build keeps calling Claude (still under the daily cap) until Quit or Stop Running in
  Background; that is the point of the slice, and the note says so. It confirmed from the muda, tao and
  tauri-runtime-wry sources that Cmd-Q reaches `RunEvent::Exit` without a `CloseRequested`. Verifier not run: the
  slice touches no socket, model text, launchd or trigger path (plan RU's rule).
- **Not verified:** the Dock itself. A walk is owed (lane-v.md `## Walks owed`): on macOS 27, close the window,
  check the Dock menu offers Stop Running in Background, click the Dock icon, then Cmd-Q. Whether an unsigned
  testers' build behaves the same on Teo is part of that walk (plan RU, *Not yet specified*).

## VF50: a "-" in a folder name may stand for a multi-character fold the fence holds (2026-12-02, lane: V1)

- **Status: landed** on `main` at `d8e5398` (2026-12-02, run `2026-12-02T100947-0500-r1`), full `ci-local.sh`
  green on Teo; card Done, VF50b moved to To Do. The first two land tries never pushed to Teo (`could not push`:
  Mimi's `ssh teo` needs `ConnectTimeout`, flightdeck-state learnings W47 and W49); the land ran with
  `GIT_SSH_COMMAND='ssh -o ConnectTimeout=10'`.
- **The gap (from VF48's Verifier):** with the fence `~/projects/work/i̇x` (i plus U+0307), a cwd `…/İx` (U+0130)
  opens the same folder on APFS (measured on Mimi, ten such pairs), but Claude Code spells it with one `-` where the
  fence's spelling has `i-`. `mine` dropped such a message by its folded path, while `similar` still served its
  stored record and `folder_compartment` didn't fence the transcript folder.
- **The change (`scripts/crew_decisions.py`):** `MULTI_FOLDS` maps the 66 folds of the 93 characters whose fold is
  two characters or more, not all letters, to their spelling (`i-`, `-n`, `j-`, `h-`, `t-`, `w-`, `y-`, `a-`, `--`,
  `---`). `fold_runs` turns a spelling on for a map only when one of its fence texts holds that fold (compared in NFD
  without marks the fold lacks), so `~/.config` alone never fences `app-config`. `dashed_in` takes the runs.
  `folder_fenced` and `project_fenced` use the fences as written and absolute; `stored_folder_fenced` also uses
  each `fenced_forms` root. `project_fenced` also compares a project starting with such a fold from its first
  character, pinned with `/` so `~/projects/.ssh` never fences `.code-ssh`. `fence_encodings` spells each fence both
  ways after folding, with NFC (the old `fence_encode`, unchanged) and without, so `~/ǰx` also fences a cwd typed
  `~/J̌x`. DECISIONS has the entry, and names the gap left for VF50b.
- **Commits:** brief and tests `1eca7e6` (red), code `6dd54b1` (Codex); fix-up 1 `bb2931f` (Codex); fix-up 2
  `6f7491d` (Codex, plus a Claude-direct narrowing of one test's stored pairs and the DECISIONS sentence); fix-up 3
  `8658dc6` (Claude-direct, wording only).
- **Verified (measured unless marked):** the new tests red on the unfixed code (16 assertion failures on `cd50077`;
  12 on fix-up 1 for fix-up 2's test), green after; the Compartments class 173 OK; whole `crew_decisions_test.py`
  333 OK, 1 skipped (Verifier-reported); the six importing suites 132 passed, 1 skipped (Codex-reported). A scan of
  every cased BMP letter alone and with one mark U+0300 to U+036F: no APFS-equal pair shares neither fence spelling
  (183,668 pairs: the NFC spelling alone misses 13, both miss 0). Mutations killed (provider-reported): 4 (Codex,
  first build), 6 (fix-up 1), 3 (fix-up 2); 9 of 13 by the first Verifier, 13 of 15 by the second and 7 of 8 by the
  third (the survivors equivalent, closed by fix-up 1's tests, or noted below).
- **Security review (sub-agents, Opus):** on `6dd54b1`, one medium (a fold at a project's start), fixed in fix-up 1;
  on `bb2931f`, one medium, a regression (dropping NFC after folding un-fenced ΐ against Ϊ́ and others), fixed in
  fix-up 2; on `6f7491d`, no high or medium (0 lost against `cd50077` over about 2.1 million pairs).
- **Verifier:** Fable on `6dd54b1` FAIL (fence_encode's NFC recomposed ǰ; marks between a fold's letters; the
  project start; two untested halves; DECISIONS wording), all in fix-up 1. Opus on `bb2931f` FAIL (the same
  regression as the security review's; the 3-character Greek folds against a capital, older than VF50 and split to
  VF50b `bm3EesJG`). Opus on `6f7491d` FAIL on wording only (code a superset of `cd50077`, 0 lost over 9,300
  pairs): VF50b's gap described too narrowly, fixed in fix-up 3. Opus on `8658dc6` (wording only): **PASS**, no should-fix.
- **Not verified:** the full `ci-local.sh` (the land runs it); one surviving mutation (`fence_name_spellings`
  dropping the unnormalized full spelling alone) has no pinning test.
- **Filed:** VF50b `bm3EesJG` (Backlog, blocked by VF50).

## VF51: a mined message's cwd is resolved through its links, so a link into a fence can't hide it (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap (from VF48's security review):** `mine` checked a message's cwd only by its written spelling, and stored
  only that spelling. With the link `~/work4 -> ~/projects/acme4` and the fence `~/projects/acme4/secret`, a
  message whose cwd was `<home>/work4/secret` was mined while the fence existed, and served by `similar` when the
  fence was added after mining.
- **The change (`scripts/crew_decisions.py`):** under a compartment map, `mine` resolves each cwd's links with the
  same walk `record` uses for `work` (`safe_resolve`: each part is checked against the fences before it is looked
  at). A new `cwd_resolution` caches the walk per cwd for the run. A message whose resolved cwd is fenced is dropped
  as a fenced record; one whose cwd can't be walked (a part that is a file, a folder it may not read) is dropped
  too (fails closed). The record keeps the resolved spelling as `fence_folder_resolved`, right after
  `fence_folder`, when they differ, which `record_compartment` already re-checks, so a later fence hides it
  whichever spelling the fence uses. Without a map nothing is resolved and nothing new is written (Rust `mine`
  parity; Rust refuses a member with a map). `follow` is not applied to a cwd, as with `record`. `.ai/DECISIONS.md`
  has the entry, including the limit that records mined before the member had a map keep only the written spelling
  until mined again under the map.
- **Commits:** brief `53fb187`; tests `c30553c` (Codex, red); code and DECISIONS `be9ce4d` (Codex; committed by
  Claude, Codex's sandbox can't write `.git`); fix-up 1 brief and test `4c8e4d8` (Claude-direct: the Codex run for it
  hung 20 minutes with no output and was stopped). Fix-up 1 is a test expectation only: on a Mac the test home sits
  under `/var`, which is a link to `/private/var`, so `test_mine_prefers_record_cwd_folder_for_duplicate_ids` now
  expects `fence_folder_resolved` exactly where the home has a link on its path. Fix-up 2 brief, tests and code
  `e46c7b7` (Claude-direct: the Codex run for it hung too, with no session opened, so Codex counted as unavailable
  for the rest of the run): the walk gets the cwd as written (`absolute_path`, `..` kept) instead of the
  `abspath`-collapsed spelling, so a `..` after a link goes up from where the link leads; and under a map a cwd that
  stays relative (`work/x`, `~other/x`) is dropped. Red first: both new tests failed on their assertions (a
  non-empty mined file each).
- **Security review (sub-agent, Opus):** no high. Medium: `..` after a link was collapsed by spelling before the
  walk (fixed in fix-up 2). Low: a relative or `~user` cwd skipped the walk (fixed in fix-up 2); the walk now
  `lstat`s a transcript cwd's parts outside the fences, so a cwd on a network folder that doesn't answer can slow
  `mine` (written in DECISIONS); a race that swaps a checked folder for a link between two `lstat`s needs someone
  writing to the disk at that moment, not transcript text (accepted, same as `record`).
- **Verifier (Fable):** PASS-WITH-SHOULD-FIX. Should-fix: the same `..` case, and the DECISIONS sentence that said
  "the way `record` follows them" while it wasn't true for `..`; both closed by fix-up 2. She measured about 30
  cwd and fence variants, 606 in-process probes with 0 under a fence, 6 mutations killed, and old and new `mine`
  byte-identical without a map. Fix-up 2 adds about 61 lines, so a repeat Verifier (Opus) ran on `e46c7b7`:
  **PASS**, no should-fix (17 cwds traced with 0 calls under a fence, under both spellings of the home; the
  later-fence cases hidden; relative cwds dropped under a map and kept without one; output without a map
  byte-identical to `origin/main`; her 3 mutations killed). Her one cosmetic note, a long DECISIONS line, is
  re-wrapped in the records commit.
- **Not verified:** Rust `mine` parity is unchanged by construction (nothing new without a map) but was not run
  here beyond the land's gate; Linux and a case-sensitive volume; a cwd on a network folder that doesn't answer.
- **Skills Review:** ✅ runner contract · ✅ tdd-skill (red seen for every new test, 6 mutations killed by me, more by
  the Verifiers) · ✅ security-and-hardening (fails closed; no look inside a fence, traced) · ✅ source-driven-development
  (`os.path.abspath` collapsing `..` by spelling, and `walk_resolve`'s `..` branch, read in the code) · ⚠️ Codex hung
  twice with no session opened, so both fix-ups are Claude-direct.
- **Verified (measured):** red at `c30553c` against the old script, by me: 4 of the 5 new tests fail on their
  assertions (`3 != 1` records; resolved spelling `None`; two non-empty mined files); the no-map test passes, as a
  guard should. Green at `4c8e4d8`: `crew_decisions_test` 321 ran OK (1 skipped); `crew_documents`,
  `crew_extra_sources`, `crew_hardening`, `crew_labels`, `crew_personas` (21), `crew_rounds` and `crew_sources` OK.
  Mutations, in a scratch copy: no drop (3 tests fail), no stored spelling (2 fail), fail-open on a walk error
  (1 fails); all KILLED. The in-process test patches `lstat`, `stat`, `open`, `readlink` and `scandir` and fails on
  any path under the fence: it held. At `e46c7b7`: `crew_decisions_test` 323 ran OK (1 skipped); fix-up 2's
  mutations (the collapsed path in the drop, in the stored spelling, and a relative cwd kept) each fail a new
  test: KILLED.
## VF58b: a compartment map's presence travels with the save, so every member computer refuses to send (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** a map set only in the build computer's `private.json` never reached the other computers (the save's
  `list` skips `private.json`), so they had no `compartments` key and kept sending their history. The owner's
  ruling (V-Q36, A): the map's presence travels with the save; the fence paths and the map file stay private.
- **The change:** the marker is `"compartments": true` in `member.json`. On the build computer `private.json`'s path
  replaces it in the merged config (both readers lay `private.json` over `member.json`); anywhere else Rust's existing
  `contains_key` rule refuses send, take, the history readers and the CLI steps, so no Rust reader changed. Python's
  `read_compartments` and `load_member` refuse `true` with one sentence (exit 2). The save
  (`builder/save/src/compartments.rs`, first in `folder_files`, so the privacy check, the commit and `validate_opened`
  all run it) refuses a map set only in `private.json`, a map written inside `member.json`, a map file inside the
  folder named by either file (resolved by its parts as Python does: `~`, `~//`, `./~/`, `..`, links), and a `~` path
  it can't place (`~name/…`, no `HOME`). Each refusal is one sentence the app shows (`is_said`). The template README
  says members must take the new version before it takes effect.
- **Deliveries already waiting** (VF58's Verifier asked): no change. They stay waiting and are never folded in (VF58),
  as V-Q36's answer accepted; the README says so. Nothing here deletes anything.
- **Commits (Codex; committed by Claude):** brief `27f95fb`, tests `acdedbf` (red), code `258d3e0`; fix-up 1 brief
  `48f88e4`, code and tests `147191e`; fix-up 2 brief `7a0581f`, code and tests `0671340`. The README bullet's first
  wrap was by hand (prose only).
- **Verified (measured):** at `258d3e0`, by me: `voice-save` and `voice-api` all green with sockets (Codex's sandbox
  can't bind them), Python `crew_decisions_test.py` 315 ran OK. Reds, seen by Codex before each implementation: Rust
  didn't compile on the missing sentences; Python failed 3 assertions on today's messages; fix-up 1's home tests and
  fix-up 2's `~//` and `./~wren` cases returned `Ok`. Test blobs frozen across dispatch B (hash check). Fix-ups:
  Codex's `compartments` tests 11 passed, fmt and clippy 0; the land's full gate is the rest.
- **Security review (sub-agent, Opus):** no high. Medium 1 (member.json's own in-folder path passed when
  `private.json` overrode it): fixed in fix-up 1. Medium 2 (a map file inside the folder that no config names: a
  stale copy, another assistant's map, a hard link): a scope limit, not fixed; the save can't tell such a file is a
  map. Lows: `~name/` and no-`HOME` (fixed: refused); `~/` uses the process's `HOME`, not the flow's home (the same
  in the app); a plain outside path in `member.json` travels as written.
- **Verifier (Fable) on `258d3e0`: PASS-WITH-SHOULD-FIX.** Every save path goes through the check; a take writes
  the saved `member.json` byte for byte, and `private.json` can't remove a key, so a member computer refuses.
  Should-fixes closed by fix-up 1: `~name/`, the in-folder sentence now says to put the marker in `member.json`,
  Python's sentence is true on the build computer too, tests for `~/` and `..`. Accepted as notes: a copy saved
  before VF58b with an inline map now fails to open on a member computer with the save's wording (a safe refusal);
  a `Private.json` spelled with a capital is not skipped by `list` on a case-insensitive disk (existing, outside this
  slice). **Repeat Verifier (Opus) on `147191e`: PASS-WITH-SHOULD-FIX**: `~//…` and `./~/…` resolved differently
  from Python; closed by fix-up 2 (35 added lines in files she read). Notes: no test drives the `HOME` wiring through
  `folder_files`; a `private.json` Python can parse but serde can't (`NaN`) counts as no key in Rust.
- **Not verified:** a live save and take between two computers (no fleet walk); Linux.
- **Skills Review:** ✅ runner contract · ✅ tdd-skill (two dispatches, frozen tests, reds seen) ·
  ✅ security-and-hardening (security review, Fable Verifier, Opus repeat) · ✅ plain-language (four sentences) ·
  ✅ source-driven-development (pathlib's `expanduser` checked by the Verifier with python3).

## VF58: the build computer's take step refuses deliveries while it has a compartment map (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** on the build computer, `take_with` (`builder/api/src/sending.rs`; the app's `radio_take_deliveries`
  and `voice radio take`) folded every delivery into `decisions-from-<key>.jsonl`, filtered by the member's filters
  but never by compartment fences. The owner's ruling (V-Q36, A): both sides as two slices, the build side first.
- **The change:** `take_with` checks `history::has_compartment_map` first, before the member check, the state lock,
  the filter compile, the cursor read, the Radio and any fold, and refuses with "This assistant keeps its history in
  compartments, which Voice can't take from your other computers yet, so what they sent is still waiting." The
  cursor in `deliveries-taken.json` doesn't move and nothing is written.
- **Commits (Codex; committed by Claude):** brief `8c9f50b`, tests `1629157`, code `f31a53e`; fix-up 1 brief
  `47381c0`, tests `678c7fc`.
- **Verified (measured, by me; Codex's sandbox can't bind sockets):** `voice-api` lib `sending` 62 passed. Red: with
  the check removed, the three refusal tests failed (57 passed); with it moved after the Radio registration, the same
  three failed, the first on `requests.is_empty()`; with it moved after the lock and the filter compile, the lock and
  filter tests (fix-up 1) and the member-order test failed on the message. Each restored by `cmp`.
- **Security review (sub-agent, Opus):** no high or medium. Lows: a map added while a take is already running doesn't
  stop that take (the merges refuse or re-check fences, the same pattern as `send_with`); the build reads a
  `decisions.jsonl` merged before a map was added (existing, below).
- **Verifier (Fable) on `f31a53e`: PASS-WITH-SHOULD-FIX.** She found every take path goes through `take_with`, and
  that "still waiting" holds against the pinned Radio (v0.3.0: delivered files stay; the arrival list keeps the newest
  10,000). Should-fix in scope: the tests didn't pin "before the lock and the filters" and the fold assertion couldn't
  fail; closed by fix-up 1 (a held lock, filters that don't compile, a real delivered file). Out of scope: while take
  refuses, the deliveries folder only fills (Radio caps it at 64 files or 1 GiB) and holds unfenced history at rest
  (0600); noted on VF58b, which stops the senders. The build reads a corpus merged before a map was added: that is the
  re-merge caveat V-Q34's ruling accepted (a build must still run for an assistant with a map; the Python merge is the
  fenced path, and VF54's CLI refusal says to merge again), so no new card.
- **Not verified:** a live take between two computers; the app's display of the sentence; `fmt` and clippy by me
  (Codex: both passed; the full gate runs them).

## VF56: chunk removes its earlier chunk files, in Python and Rust (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** `chunk` wrote `train-01..N.jsonl` and `heldout-01..M.jsonl` and never removed older files with those
  names, so a re-run after a fence was added (or with fewer records) left an older chunk, fenced text included, for
  the labelling loop's `chunks/*.jsonl` to send again. Found by VF52's Verifier.
- **The change:** before writing, both languages list the out folder through its descriptor and remove only regular
  files named exactly `(train|heldout)-<ASCII digits>.jsonl`, never through a link and never recursing. Rust:
  `remove_private_files_matching_at` in `builder/ingest/src/private.rs` (lists, then `unlinkat` with no follow),
  called from `builder/steps/src/chunk.rs`. Python: `cmd_chunk` lists with `os.scandir(fd)`, closes the listing,
  then `os.unlink(name, dir_fd=fd)` (fix-up 1), and refuses an out folder that is a link in Rust's sentence, opening
  the last part with `O_NOFOLLOW` against the parent's descriptor so a link swapped in after the check is refused too
  (fix-up 2). `steps_parity` gains a `stale` case.
- **Commits (Codex; committed by Claude):** brief `4ca78a8`, tests `5ca2ada`, code `aa8aa54`; fix-up 1 brief
  `f9d1184`, code `36df40c`; fix-up 2 brief `a21d66a`, tests `bda5ca6`, code `37525d7`.
- **Verified (measured unless marked):** `tests/crew_labels_test.py` 12 passed; `voice-ingest` private 17 and
  `steps_parity` (with `stale`) passed in the first run; the new Python tests fail against `origin/main`'s script
  (Verifier, measured by her). Mutations, each red then restored by `cmp`: the fix-up 1 unlink removed (2 failures);
  `O_NOFOLLOW` dropped from fix-up 2's open (the swap test failed). Fix-up 1 has no new test: it changes no
  observable behaviour.
- **Security review (sub-agent):** no high or medium. One low (Python unlinked while `scandir` was iterating), closed
  by fix-up 1.
- **Verifier (Fable) on `36df40c`: PASS-WITH-SHOULD-FIX.** Should-fix: Python followed an out folder that is itself a
  link (its `private_directory` resolves before the no-follow walk) and cleaned the link's target, where Rust
  refuses; closed by fix-up 2 (`private_directory` unchanged, other commands use it). Nits accepted: a failed removal
  leaves the folder half-cleaned in both languages (a re-run recovers; chunks are rebuilt from the corpus); a file
  swapped between listing and unlink can at worst fail the run or remove a just-planted link inside the folder;
  `is_chunk_file` has no unit test of its own (the parity `stale` case covers its names).
- **Repeat Verifier (Opus) on `37525d7`: PASS.** Her mutations (in a temp copy): the pre-delta code fails both new
  tests; the first-pass step 3 (resolving the last part) and dropping `O_NOFOLLOW` each fail the swap test. A
  regular file, a trailing slash and a dangling link all get the sentence. `steps_parity` passed (54 s, hers). Nits
  accepted: links in parent parts are still followed (as Rust has only one folder name, and refusing them would break
  macOS `/tmp`); a parent that is a regular file shows the raw OS error (older code, fails safe); the swap test hangs
  on the pre-check being called.
- **Not verified:** off macOS; a Rust mutation run (by reasoning the `stale` case's `train-05` assertions catch it).
  Python's later chunk writes are path-based (older code), so a same-user swap after the open could still redirect
  them; Python never checks the out folder's mode, where Rust requires 0700 (older code).

## VF55b1: the app's send step refuses a member with a compartment map (2026-12-02, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** `builder/api/src/sending.rs` `send_with` (the app's `radio_send_history` and `voice radio send`) sent
  the stored `decisions-claude-code.jsonl` to the fleet's build computer with no map check. History mined before a
  fence was added can still be in that file, and no merge fix reaches it (V-Q34, the owner's ruling: A plus this refusal).
- **The change:** `history::has_compartment_map` (VF54's rule: the key's presence in the merged config, whatever its
  value), used by `no_compartment_map` and by `send_with`, which refuses first, before the builder check, the history
  read, the lock, the pending copy and Radio, with "This assistant keeps its history in compartments, which Voice
  can't send to another computer yet, so nothing was sent this time." (fix-up 1) VF54's CLI refusal now ends: "After you add a
  fenced folder, run that script's merge again before voice build, because history merged earlier still holds records
  from that folder." VF52 (`9bf2402`) is on `main`, so the sentence describes what the merge does.
- **Commits (Codex; committed by Claude):** brief `1368567`, tests `54394b1`, code `a2a2113`; fix-up 1 brief `d8f1085`,
  tests `29f062b`, code `1341597`.
- **Verified:** red first (provider-reported: Codex's sandbox can't bind sockets, so she proved each red with
  socket-free probes, and the 15 CLI refusal tests failed on the old message). Run by me (measured): `voice-api` lib
  `sending` 56 passed, `voice-cli` `radio` 13 passed; removing the check from `send_with` turned the three refusal
  tests red, restored by `cmp`. Codex (provider-reported): `history` 16 and `compartment_refusal` 16 passed, clippy and
  fmt clean, and making `has_compartment_map` return `false` turned the send and history refusal tests red.
- **Security review (sub-agent, Opus):** no high or medium. Lows: a `pending-send.jsonl` left by a failed send from
  before the map stays on disk (local only, never resent); a map added in the instant between the check and the
  read doesn't stop that one send (local user only); `take_with` has no map check (filed as VF58).
- **Verifier (Fable) on `1e5a29f`: PASS-WITH-SHOULD-FIX.** Her six mutations were red on the message assertions
  (check removed, moved after the read, after the lock, after the builder check; the rule forced false; a string
  value only). Should-fixes: the brief named a real person (reworded, and the brief commit rewritten before any
  push); the sentence read as "nothing ever left" (fix-up 1, red then green, `sending` 56 passed, measured); a map
  kept only in one computer's `private.json` doesn't travel with a GitHub save, so the other computers still send
  (filed as VF58 with `take_with`). Nits accepted: no CLI- or app-level refusal test (both call `send_with`, read).
- **Not verified:** a live send between two computers; the app's display of the sentence; off macOS.
- **Follow-up:** VF58 (a map on one computer doesn't stop the others, and the build computer takes unchecked).

## KT3V.1: Voice runs its claude children under awna-run (2026-12-02, lane: V1)

- **What landed:** `builder/agent/src/child.rs` is deleted. `claude.rs` runs its four children (sign-in, sign-out,
  the version and status checks, and each model call) through `awna_run::run` (tag `awna-run-v0.1.0`, commit
  `13e7944` in `Cargo.lock`; `libc` 0.2.191 and `zeroize` 1.9.1 unchanged, `awna-agents` and `awna-keystore` where
  they were) with Voice's settings: the prompt on stdin, stdout captured up to its cap, stderr dropped, an immediate
  SIGKILL to the whole group on every way out. `sandbox::Launch::command` still builds each command, and a small
  `launch_of` turns it into the kit's `Launch`; `spawn.rs` and `sandbox.rs` are unchanged (`c4f36ee`). Brief:
  `plans/briefs/KT3V.1-awna-run.md`; Codex built it.
- **On purpose:** the Console key reaches the child through the kit's `secret_env` (a `Zeroizing` copy, shown as
  `<redacted>` by `Debug`) instead of as a plain variable on a `Command` held for the whole call.
- **Edge differences (the Verifier's should-fix, reasoned from source, none hit by a normal run):** (1) once the
  leader exits, output gets a fixed 1 s to arrive, where `child.rs` allowed the rest of the time limit, so a
  descendant that left the group and holds stdout gives "cut-off" sooner; (2) on a stop or a timeout the kit waits
  at most 1 s for the killed leader to be reaped, then returns `Unfinished`, which Voice treats as cut-off (a stop
  that slow reads as "cut-off", and sign-in says it timed out); (3) a stop flag already set starts nothing and reads
  `Stopped`, where a spawn failure under a set flag used to read as never started (a model call checks the flag
  first, so only a race reaches it).
- **Verified:** red: `the_console_key_reaches_the_child_as_a_secret` failed on the old `Command` (Codex's run; the
  `secret_env` → plain `env` mutation turns it red again on Mimi). Green on Mimi: `voice-agent` 264 passed, with
  `claude-subscription` 272 passed (before fix-up 1), `call` 26 passed after it; `cargo fmt --check` and workspace
  clippy clean. Mutations, each restored with `cmp`: the stop flag dropped (`stop.rs` red), stderr into stdout and
  the cap removed (both survived the old suite, as they would have against `child.rs`; fix-up 1's two tests in
  `tests/call.rs` turn each red, `9d79235`).
- **Reviews:** security review: no high or medium; low: the stdin writer is a detached thread that keeps a copy of
  the prompt if a descendant holds stdin unread, a leader not reaped within 1 s stays a zombie, the git tag can move
  (the lock pins the commit; the plan pins kits by tag), and `stdout_truncated` is not used (as before). Verifier
  (Fable) PASS-WITH-SHOULD-FIX: the edge differences above recorded.
- **Not verified:** the three edge differences under real conditions; behaviour off macOS; the real `claude`.

## KT3V.2: Voice builds the print-mode argv and reads the reply stream with awna-agents (2026-12-02, lane: V1)

- **What landed:** `builder/agent/src/claude.rs` builds the `claude -p` arguments with `awna_agents::print::Flags`
  and reads the reply with `awna_agents::print::stream::summarize` (tag `awna-agents-v0.1.0`, commit `e5aa120` in
  `Cargo.lock`; `awna-keystore` stays at `20afd4c`). Voice keeps its own policy: any non-blank line that is not a JSON
  object voids the reply; every outcome, plan value, message and ledger field is as before (`10c4a14`). Brief:
  `plans/briefs/KT3V.2-awna-agents.md`; Codex built it.
- **On purpose:** token counts past 10^12 read as 0 and a cost past $100,000 reads as unreported (the ledger counts
  the budget); a system prompt starting with `-` goes as one `--system-prompt=` argument; a NUL in an argument is
  refused before anything starts or spends. **Accepted after the Verifier:** a JSON line wrapped in form feeds no
  longer voids the reply (the kit trims them; no Claude Code output has them).
- **Verified:** red first, run on Mimi with the new tests over the old `claude.rs` (4 failed, 19 passed; Codex's
  sandbox can't open the stub's sockets); green: `voice-agent` 262 passed, with `claude-subscription` 270 passed;
  `cargo fmt --check` and workspace clippy clean. The Verifier's test (`b54b577`) fails when `judge` reads the
  whole stream's spend instead of the reply's (mutation, restored with `cmp`).
- **Reviews:** security review no findings. Verifier (Fable) PASS-WITH-SHOULD-FIX: the missing test added, the
  form-feed case accepted above; nits recorded: the unreachable second `argv()` failure writes an `error` line at 0
  where a never-started call discards, and no test sits at exactly the kit's bounds (the kit tests those).
- **Not verified:** how the real `claude` reads `--system-prompt=-…` (no call ran it; no Voice prompt starts with
  `-` today).

## KT3V.3: Voice keeps its credentials with awna-keystore, on Rust 1.99.0 (2026-12-02, lane: V1)

- **What landed:** `rust-toolchain.toml` pins Rust 1.99.0 (rustfmt, clippy, the Windows and Linux targets), which the
  kit's crates need; `AGENTS.md`, `CONTRIBUTING.md` and `.ai/PROJECT.md` say Rust 1.99 instead of stable Rust
  (`76cb233`). `builder/save/src/keychain.rs` is now an adapter over `awna-keystore` (tag `awna-keystore-v0.1.0`,
  commit `20afd4c` in `Cargo.lock`): Voice keeps `TokenStore`, its 1,024-byte cap and its own text, and its macOS
  `security` path, the `builder/keystore` crate and its own `Secret` are deleted. `keyring-core` 1.0.1 → 1.1.0 is the
  only other lock change. The cross-target checks in `ci-local.sh` build the kit's crate, triggered by `voice-save`
  (`a643e50`). Brief: `plans/briefs/KT3V.3-awna-keystore.md`; Codex built it.
- **On purpose:** saved macOS items gain a label; a loaded value Voice would not store is refused on every OS; the
  memory store refuses what the real one does; `Secret`'s debug text is the kit's. Also stricter, not in the brief's
  list (Verifier nits): a service of 58 to 64 bytes is refused (its label would pass 64), and on Linux a session bus
  that isn't a `unix:` socket reads as no safe store.
- **Verified:** red first (the new adapter tests did not compile before `Keychain::over`); 1.99's rustfmt and clippy
  flagged nothing in the code as it stood; `cargo test --locked` for voice-agent and voice-api (843 passed) and
  voice-cli and voice-save (572 passed), whole-workspace clippy, `cargo fmt --check`, both cross-target checks and
  `tests/ci_local_test.sh` green on Mimi.
- **Reviews:** security review: no exploitable findings; one low, accepted: the manifest names the tag, not a `rev`,
  because Cargo refuses `tag` and `rev` together, and `Cargo.lock` pins the commit for every `--locked` gate line.
  Verifier (Fable) PASS-WITH-SHOULD-FIX: two should-fixes fixed (a stale `builder/keystore` line in
  `.ai/PROJECT.md`, `356a11c`; a person's name in the brief, removed before any push), five nits recorded here.
- **Not verified:** the live Keychain (the ignored live test), including `-U` with the new `-l` over an existing item
  saved without a label: owed to an attended run of `cargo test -p voice-save --test keychain -- --ignored` with a
  sign-in already saved. Windows and Linux at run time.

## VF52 with VF49: the stored-record readers drop what a later fence covers (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** `mine` never opens a fenced folder, so a corpus holds a fenced record only when the fence was added
  after mining. Python re-checked stored records only in `similar` and the live-log mine; `merge`, `chunk`, `split`
  and `tally` passed such a record on, so `chunk` could write it into the training chunk sent to labelers. The Rust
  `chunk`, `split` and `tally` had no compartment handling at all.
- **Decided at pickup:** VF49 is the same fix (it also names `tally`), so one slice closes both cards. Python gets
  one helper, `unfenced`, that drops whatever `record_compartment` fences and says how many records it left out on
  stderr; `merge` counts inline and prints the same sentence once. `shingle` is left alone on purpose: it is the leak
  check, and dropping fenced records there would hide a fenced record's text in a written document. The Rust `chunk`,
  `split` (dry run included) and `tally` refuse a member with a map, as VF54 did for `mine`, `folders`, `merge` and
  `similar`, naming the Python command that now handles it.
- **Commits (Codex; committed by Claude, her sandbox can't write the worktree's git folder):** brief, tests, code,
  this record; fix-up 1 brief, tests, code; fix-up 2.
- **Verified:** the four new Python reader tests fail on `origin/main`'s script and pass on this one (measured);
  `python3 -m unittest tests.crew_decisions_test` 309 run, OK (measured). Codex reported `cargo fmt --check`,
  `cargo test --locked -p voice-cli --test compartment_refusal` (14 passed) and `cargo clippy` green, and all seven
  call-site mutations red, restored by `cmp` (provider-reported).
- **Not verified:** stored records with no `project` field: `record_compartment` needs one when a map is set. Every
  writer in the script sets it (mine, live, mail, claude.ai, rounds), and one old chunk test fixture lacking it was
  given one.
- **Verifier (Fable) on `95c1f6b`: FAIL.** Must-fix: `distil-in` (Python and Rust) also reads the stored corpus and
  writes record text to the distil group files; the first brief wrongly said it reads only chunks, and with `chunk`
  now dropping fenced records, Python's `distil-in` crashed on the missing labels. Should-fix: `chunk` left older
  chunk files in its folder; "refuse before the lock" was not pinned. **Security review:** the same `distil-in` gap
  (medium), the stale chunks (low), and a record with a stored `compartment` but no `project` passing (low, older,
  no writer makes that shape).
- **Fix-up 1 (Codex):** Python `distil-in` goes through `unfenced`; the Rust `distil-in` refuses a map; a test per
  command pins the Rust refusal before the state folder exists; and `chunk` removed its earlier chunk files.
- **Repeat Verifier (Opus) on `acd68d0`: FAIL**, one must-fix: the chunk clean-up was Python-only, so
  `steps_parity` went red (the Rust `chunk` keeps old files). Every first-pass finding else closed, by her mutations.
- **Fix-up 2 (Claude-direct, a revert of that one hunk and its test):** the clean-up is backed out. Stale chunk
  files are older than this slice and need the same rule in both languages, so they are their own card (VF56).
  `python3 -m unittest tests.crew_decisions_test` 311 OK; `cargo test -p voice-cli --test steps_parity --test
  compartment_refusal` 1 and 16 passed (measured).
- **Delta Verifier (Opus) on `99f41af`: PASS**, no findings: the back-out is exact and both suites green.
- **Left:** VF55b (the Rust readers that can't refuse) still waits on V-Q34. A record with a `compartment` key and no
  `project` is trusted as stored (older `record_compartment` behaviour, shared with `similar`).

## VF55a: the app's history readers refuse a member with a compartment map (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** the app's Claude Code steps (`builder/api/src/history.rs` folders, read, merge; on a Mac, folders and
  read run through the sandboxed `voice reader` child via `reader_client.rs`) call the same ingest code as the CLI
  commands VF54 stopped, with no compartment check.
- **Decided at pickup:** refuse only in those steps, not in the shared `readable()`. The app already serves a member
  with a map, and its chat, building and review go through `readable()` too. The claude.ai steps have no folders to
  fence. Split from VF55 together with VF55b (the port, parked on V-Q34).
- **The change:** `COMPARTMENTS` (one plain sentence, no path) and `no_compartment_map` in `history.rs`, called in
  `claude_code_folders_in`, `read_claude_code_in` and `merge_histories_in` before anything is listed, read or written
  (the state lock is an `flock` and writes nothing). Fix-up 1: the Mac client functions check the map right after
  `readable()`, before the projects folder or any run folder, and the sentence is on the reader's pass-through list.
- **Commits (Codex; committed by Claude):** brief `abe8d42`, tests `8e25700`, code `9d53ace`; fix-up 1 brief
  `7864baa`, tests `9717499`, code `6b36812`.
- **Verified:** red first (provider-reported, the three refusal tests failed on the folder step returning `Ok`).
  Fix-up 1's test, run by me with `VOICE_REQUIRE_SANDBOX=1` (Codex's sandbox can't nest `sandbox-exec`): reader_app
  14 passed; removing both client checks turned it red; restored by `cmp` (measured). **Verifier (Fable) on
  `9d53ace`: FAIL** with 1 must-fix (the Mac pass-through list lacked the sentence; measured through the real binary
  under `sandbox-exec`) and 3 should-fixes (the two client early returns, no Mac-route test), all fixed in fix-up 1;
  her 6 mutations were red. **Security review:** the same medium and two lows, fixed by fix-up 1; one out-of-scope
  low (below).
- **Not verified:** off macOS; the allowlist entry is reachable only if the map appears between the parent's check
  and the child's, so no test drives it.
- **Follow-up:** `builder/api/src/sending.rs` sends the stored Claude Code history to another computer with no map
  check (security review, out of scope); added to VF55b's spec.
- **Repeat Verifier (Opus) on `6b36812`: PASS**, 2 nits accepted: nothing but a race reaches the allowlist entry (her
  paired mutation proved it carries the sentence: with only the client checks removed the child's sentence came
  through, and with the entry removed too the generic one did); off a Mac a member with a map gets the busy sentence,
  not the compartments one, while another job holds the lock (no data touched). Measured by her: reader_app 14,
  reader 4, history 16 passed; clippy and fmt clean.

## VF54: `voice mine`, `folders`, `merge` and `similar` refuse a member with a compartment map (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** VF53 made `voice record` refuse a member with a `compartments` key; no other Rust command read the
  map, so for such a member they worked as if no folder were fenced. Python's `mine`, `folders`, `merge` and
  `similar` use it (fenced folders never opened, compartment filters, fenced records dropped).
- **Decided at pickup, per command:** these four **refuse**, as `record` does, naming the Python command of the
  same name (no script calls the Rust four for a member with a map, checked by search). `build`, `refresh`,
  `interview` and `keep` also read the history, but a member with a map runs `refresh`, `keep` and `interview draft`
  through its growth loop, so a refusal there would stop that loop: they need the port, filed as **VF55**
  `oYRU8AVu` (Backlog, blocked by VF54) together with the app's history reader (`builder/api/src/history.rs`).
  `tally`, `split`, `score` and the rest match Python, whose versions don't read the map. The `claudeai` commands have
  no Python counterpart and no folders to fence.
- **The change:** one helper, `refuse_compartment_map`, in `builder/cli/src/main.rs`, called in the four commands
  right after the member is read and before any transcript, corpus, lock or state folder is touched (`similar`'s
  `--stdin` query read stays first). The key's presence is the test, whatever its value, in either file.
- **Commits (Codex; committed by Claude):** brief `cc1c02b`, tests `78b437d`, code `74ff100`.
- **Fix-up 1 (tests only):** brief `c3cb8af`, tests `70ca1a7`: `merge` and `similar` with a map and no state
  folder get the refusal, so a check moved after the lock or the corpus read goes red (the Verifier's should-fix and
  one nit). 19 added lines in a file the Verifier read, so her pass holds.
- **Verified:** red first (provider-reported: the eight refusal tests exited 0 before the check; the guard test
  without a map passed throughout); fix-up 1's two tests red on the late-check mutations, main.rs restored by `cmp`
  (provider-reported). **Verifier (Fable) on `74ff100`: PASS**, 1 should-fix (fixed above), 3 nits accepted;
  measured by her: 50 tests across the five suites passed, clippy and fmt clean, 8 mutations (6 red, 2 survived,
  closed by fix-up 1), about 20 live probes of the built binary (flag combinations, `--stdin`, relative, trailing-slash
  and symlinked member paths, the key added or nulled in `private.json`), the state folder unchanged by every refusal.
  **Security review: no high findings**; one medium out of scope (the app's reader, the CLI's twin, is VF55), two lows
  accepted.
- **Nits accepted:** the member path is printed as given and unquoted, so a relative path resolves only from the
  same folder (as VF53); bad `--stdin` JSON for `similar` gets the usage error before the map check (reads no
  history); the name and path are not stripped of control characters (the caller's own config and argv).
- **Not verified:** off macOS. The hidden `voice reader` steps reach the app's reader with no map check (read by the
  Verifier, not run); VF55 covers them.

## VF53: the Rust `voice record` refuses a member with a compartment map (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **The gap:** Python's `cmd_record` uses a member's compartment map (it refuses fenced work and writes
  `compartment` and `fence_folder_resolved`). The Rust `voice record` had no compartment code, so for such a member
  it recorded fenced work with only the literal spelling.
- **Decided at pickup: refuse, don't port.** No Rust command reads the map, and porting Python's path rules is a
  large security port. `record::run` now stops with exit 1, after argv parsing and before stdin is read or anything
  is written, when the merged member config (`member.json` with `private.json` laid over it) has a `compartments`
  key, whatever its value. The sentence names the Python command, which takes the same flags and stdin keys.
- **Commits (Codex; committed by Claude):** brief `27097af`, tests `569841e`, code `1ee6d21`.
- **Verified:** red first (provider-reported: the four refusal tests exited 0 before the check); record suite 25
  passed, fmt and clippy clean (provider-reported, then re-run by the Verifier: 25 passed, measured). Verifier
  (Fable) on `1ee6d21`: **PASS**, 0 must-fix, 0 should-fix; about 20 live probes of the built binary (both files,
  every value type, flag forms, `--stdin`, member path forms) and 3 mutations, each red. Security review: no findings.
- **Nits accepted:** a relative member path is printed as given; for a `compartments` value Python can't read, the
  named command fails too until the config is fixed; the before-stdin test feeds a valid row, so it would not catch
  the check moving after the read; a missing required flag gets clap's usage error first. None writes a line.
- **Not verified:** off macOS. My own mutation run was skipped while the Verifier tested in the same worktree; hers
  stand in for it.
- **Follow-up:** no other Rust command reads a compartment map either, so `voice mine` and the rest ignore fences
  for such a member (the Verifier's out-of-scope note). Filed as its own card.

## FC2.2: Voice's updater agent and its 04:00 relaunch (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **What it is:** `scripts/install-voice-updater.sh [--gate <path> [--hold-on-battery] | --uninstall]` writes
  and loads the per-user LaunchAgent `ai.awna.voice.updater`. The agent runs the main checkout's
  `scripts/voice-update.sh` every 15 minutes and at load, with `Nice` 10, low-priority IO and the background
  process type, and logs to `agent.log` in the private state folder. The plist is a fixed heredoc, and every path
  goes in through `plutil`. `--gate` sets `VOICE_UPDATE_GATE`. The gate must be an absolute executable that only
  its owner (the user or root) can change, checked at its folder, its resolved target and the target's folder,
  so a symlinked gate is allowed. `--hold-on-battery` adds `RESOURCE_GATE_HOLD_ON_BATTERY=1`. A failed load
  retries once. `--uninstall` needs no checkout. `voice-update.sh` now relaunches Voice, only in the 04:00 hour and
  only under the lock: a Voice running at the exact installed-bundle executable path, among the user's own
  processes, and started before `installed-at`, gets TERM, then is reopened with `open`. A `reopen-pending`
  marker makes any later run, at any hour, reopen a Voice the relaunch quit but could not reopen. Voice is never
  opened when it was not running.
- **Decisions made at pickup:** TERM rather than an Apple Event quit, because Voice handles neither and an
  Apple Event could need Automation consent at 04:00. The quit is never escalated to KILL. Processes are matched
  by a literal path and `ps` (one call gives the pid, the age and the full command) rather than `pgrep`'s regex.
  The plist is a heredoc in the installer, not a new `templates/` folder.
- **Commits (Codex; committed by Claude):** brief `ca2f9dd`, tests `3890718`, code `c475b80`; fix-up 1 brief
  `2497fd9`, tests `e2e8eb6`, code `cb9e602`; fix-up 2 brief `f7996ee`, tests `140b8fa`, code `c8a97db` (30 lines
  in files the repeat Verifier read, so her pass holds).
- **Verified (measured):** under `/bin/bash` 3.2, `install_voice_updater_test` passed 9 groups and 7 cases,
  `voice_update_test` passed 12, 14 and 17 cases, and `ci_local_test` and shellcheck passed. Codex reported her
  mutations red: 8, then 6 plus 6, then the fix-up 2 regression (provider-reported). My own mutations: "every
  Voice is old" went red; the original gate loop put back went red; "plist mode 666" went red. Two of mine were
  out of reach, so I proved those claims live instead. The `ps` columns can't be seen through a stand-in: real
  `ps -axww -o pid=,etime=,command=` and `-xww -U <uid>` give the full path and `dd-hh:mm:ss`. A link-vs-target
  swap is equivalent under `stat -L`. **Live proof:** real `ps` and `kill` against compiled processes at a
  bundle path, with only the clock and `open` stood in. TERM ended the app's process, the bundled `voice` CLI
  process was untouched, and `open` got the app path. A render with this Mac's real gate (a symlink) and
  `--hold-on-battery` wrote both variables, with launchctl called `bootout` then `bootstrap`.
- **Reviews:** **Verifier (Fable) on `c475b80`: PASS**, three should-fixes (uninstall needed the checkout; Voice
  could be left closed after TERM; a failed load left no agent), all in fix-up 1. Security review on `c475b80`:
  three should-fixes. Two are in fix-up 1: `ps` listed every user's processes, and the gate's owner and mode
  were not checked. The third is accepted, as the plan's design and as in Flightdeck's updater: the agent runs
  the main checkout's working copy, whose lines before the hand-off to green's copy run unreviewed. **Repeat
  Verifier (Opus) on `cb9e602`: PASS**, two should-fixes. One is in fix-up 2: a symlinked gate was read as the
  link. One is left open: "green is not on main" exits before the pending reopen. That needs green to move off
  main while a reopen is pending, and green-off-main already notifies; this is a candidate follow-up.
- **Not verified:** a real `launchctl bootstrap` of the agent, a real 04:00 run against a running Voice, and
  whether `open` from a background agent raises any prompt. These belong to FC2.5's walk. Mimi's main checkout is
  behind `origin/main` (it has no `voice-update.sh` yet), so FC2.5 updates it before installing. Nits left: the pid
  is not re-checked between the scan and the TERM, a run that also installs can relaunch twice, and the
  owner-is-root branch of the gate check is untested (it needs root).

## FC2.1: Voice's updater builds and installs from green (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached).
- **What it is:** `scripts/voice-update.sh`, for a scheduler to run every 15 minutes (the LaunchAgent is FC2.2).
  It fetches `refs/green/main` and `main` with Apple's `/usr/bin/git`, refuses a green commit that `main` does not
  hold, runs the green copy of itself when it differs (renamed into place, never rewritten under a running
  copy), takes an owned lock, and when green moved past `installed-commit` (or the app is missing) runs the
  `VOICE_UPDATE_GATE` executable (exit 2 waits), builds the commit with `scripts/build-mac-app.sh` in a scratch
  worktree under `~/.local/state/voice/update/` (private, 700), unzips the zip and runs its
  `install.sh --no-open`. A failed commit is recorded, notified once, and not retried until green moves or
  `--force`. `--dry-run` reports only. `tests/voice_update_test.sh` (macOS only) drives it with stand-ins and pins
  the lines of the real build and installer it relies on; `ci-local.sh` runs it.
- **Commits (Codex; committed by Claude):** brief `bd3bde1`, test `1f132c0` (red: script missing), code and
  wiring `9a7e258`; fix-up 1 (the Verifier's must-fix and the reviews' should-fixes) brief `16cdc45`, tests
  `0f0de1c`, code `d7479b7`; fix-up 2 (the repeat review's three small findings: the comment, the stale-lock
  re-check, the unzip folder in the state folder) brief `c2f79a8`, tests `eed7b9f`, code `cf6ebb0` (25 lines, in
  files the repeat Verifier read, so her pass holds).
- **Verified (measured):** the suite 26 cases green, `ci_local_test` and shellcheck pass; my mutations (fetch
  with plain `git`; `updater.sh` written in place) each red, restored with `cmp`. Codex's mutations: 6 then 13,
  all red (provider-reported). **Verifier (Fable) on `9a7e258`: FAIL**, one must-fix (the in-place re-exec copy,
  reproduced with two runs) and should-fixes, all in fix-up 1, with the security review's (green not checked to
  be on `main`, a racy stale lock, the state folder readable by others). **Repeat Verifier (Opus) on `d7479b7`:
  PASS**, 14 of 17 mutations killed (2 equivalent, 1 test gap closed in fix-up 2), and `worktree add --force`
  checked to refuse a non-empty folder. Security review: on `9a7e258` one must-fix and three should-fixes (all in
  fix-up 1); on the fix-ups no must-fix and one should-fix left open: a refused green is written to
  `failed-commit`, so if green and main were ever fetched out of step, that green waits for the next green move
  (one fetch takes both refs, and green only points at commits on main, so not expected; a candidate follow-up).
- **Not verified:** a real build and install through the updater, a real scheduler (its PATH, and the local
  network rule for Apple's git), the notification as macOS shows it. A run killed by a signal frees its lock but
  leaves the build child running (noted, not fixed). Each green move is a cold build (no shared cargo cache).

## KT-F1: each Linux Secret Service item is labelled by its service (2026-12-01, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached; V-Q26's rule).
- **The bug:** `builder/keystore` gave every Linux Secret Service item the fixed label "Voice: GitHub sign-in",
  so the Claude Console key showed under that name in the person's password manager.
- **The fix:** `voice_keystore::label(service)` holds the table (`voice.github` → "Voice: GitHub sign-in",
  `voice.claude-console` → "Voice: Claude Console key", any other → "Voice: <service>"), and `System::entry`
  adds the label beside the fixed modifiers only on Linux (`labelled`). Windows and `over()` send what they sent
  before. The label is display text only: the store finds an item by service and user, so no stored item is
  lost; an item already stored keeps its old label until it is saved again.
- **Commits (Codex; committed by Claude):** brief `8f55ba9`, code and tests `abf30a5`; fix-up 1 (the Verifier's
  should-fix: no test drove `entry()`) brief `7fbfa7a`, test only `da772b4`.
- **Verified:** keystore tests 9 passed, fmt and clippy clean (measured, on `da772b4`); mutation `entry` →
  `self.modifiers("voice.github")` turns only the new `entry` test red (measured); Codex's three mutations on
  each change all red (provider-reported). Verifier (Fable) on `abf30a5`: PASS, one should-fix, closed by
  fix-up 1. Security review: no findings on `abf30a5`, none on fix-up 1.
- **Repeat Verifier (Opus) on `da772b4`: PASS.** She confirmed fix-up 1 is test only, the mutation turns the new
  test red, the Linux and Windows-msvc checks pass, and the label carries only the service name. Her note: the
  store applies a label only when it creates an item, so an item saved before this change keeps the old label
  until it is deleted and saved again (worth a line in release notes).
- **Not verified:** a real Secret Service on Linux (no Linux desktop here); the label as a password manager
  shows it.

## VF48: a stored record keeps its folder spelling, re-checked against the fences when it is read (2026-11-21, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached; V-Q26's rule).
- **The gap (from VF45's Verifiers):** a stored record a later fence covers was served when its project name
  couldn't show the fence: a message whose cwd was inside the new fence while its transcript folder was not, and
  a live record saved under a declared compartment (its project is always `live`; `live_record` never looked at
  the line's `work` path, so even a re-mine kept it).
- **The fix:** every mined record, every live line and every live record keeps `fence_folder`, the folded
  spelling of the normalised absolute cwd or `work` path (`~text` other than `~` and `~/` is an ordinary name).
  Under a compartment map a recorded `work` also keeps its resolved spelling (`fence_folder_resolved`). Reading
  a record re-checks every spelling lexically against today's fences (a `~` fence also under another Mac's
  home; a malformed spelling fences), and `mine` drops a fenced live line, or a pre-VF48 relative-work one
  whenever anything is fenced. `chunk` (Python and Rust) leaves the spellings out of the labeling files. The
  Rust `mine` and `voice record` write the same bytes. No file or folder inside a fence is read.
- **Commits (Codex; committed by Claude, her sandbox can't write this worktree's index):** brief `f4b7444`,
  tests `8be0180`, code `1c258a2`; fix-up 1 (the Verifier's and the security review's findings) tests
  `aa3a20f`, code and brief `1f4e4e2`; fix-up 2 (the repeat Verifier's) tests `8ed2ab7`, code and brief `7732c4c`; Python 299 OK on it (mine).
- **Verified (measured):** every new test red on the unfixed code on its assertion (Codex, each fix-up);
  mutations all red (Codex: 5 then 10; Verifier: 17 of 18 on `1c258a2`, the survivor closed in fix-up 1; repeat
  Verifier: 13 of 13 on `1f4e4e2`). `crew_decisions_test.py` 294 OK and the six other suites importing it OK;
  `mine_parity` 5/5 and the cli record tests 20/20 under `VOICE_REQUIRE_PARITY=1`; fmt and clippy clean (repeat
  Verifier, on `1f4e4e2`). Live seam: the CLI `mine` then `similar` in a subprocess, with a fence added after
  mining, serves nothing (test 4); a tripwire sandbox showed `record` never reads inside a fence (repeat Verifier).
- **Verifier (Fable) on `1c258a2`: FAIL**, four must-fixes (Rust `mine` and `voice record` parity, two crashes
  on a `~5 minute fix` work path) and eight should-fixes, all in fix-up 1, with the security review's three
  (another Mac's home, `..` fences, the spelling reaching the labelers). **Repeat Verifier (Opus) on `1f4e4e2`:
  FAIL**, two must-fixes (Rust `chunk` still copied the spelling; a resolved-only spelling let a fence written
  through a link miss) and two should-fixes (a relative `--cwd` under a map, `~//x`), in fix-up 2.
- **Not verified:** the full `ci-local.sh`; fix-up 3 by a Verifier.
- **Run `230406-r1` (2026-11-22):** rebased on `main` `e72c949`. Security review on fix-up 2: one gap inside
  VF48 (a fence written through a link in its parent missed a record stored by the real path), fixed in fix-up 3
  (tests `b712a74`, code `c88c51e`: stored spellings also take each `fenced_forms` root; red 4 failures on the
  unfixed code and green, measured), and three older gaps filed as VF51 `3YLZjXwP`, VF52 `0QNlwvea` and VF53
  `K2eCeINJ`. DECISIONS now says only `similar` and the live mine re-check stored records (VF52). **Repeat
  Verifier (Opus) on `3d19085`: FAIL**, two must-fixes, for fix-up 4: the Rust `check_record` refuses the new
  `fence_folder` key (`mined_fixture_records_pass_check_record` red; a delivered history fails `sending.rs`'s
  `fold`), and `cmd_record` resolves the lexically normalised path, so `link/..` names the wrong folder. Her
  five fix-up 2 checks all held (each reproduced live), mutations 11 of 11 red, Python 299 OK, voice-ingest lib
  63/64, fmt and clippy clean (provider-reported). Fix-up 3 has had no Verifier yet.
- **Run `203427-r1` (2026-11-22): fix-up 4** (Codex, brief `plans/briefs/VF48-fixup-4.md`): tests `e3c59f7`,
  code `e847a16`, a clippy fix `22f0585`. The Rust `check_record` accepts an optional `fence_folder` matching
  `-[a-z0-9-]*`, Python's rule, and refuses any other value; `fence_folder_resolved` stays refused, since only
  `decisions-claude-code.jsonl` (history) is ever sent and checked. `record` resolves the written path, so a link
  is followed before `..`; the cwd is made absolute first (`absolute_path(cwd_of(args), os.getcwd())`), because
  the brief's bare form left a relative `--cwd` relative, which `"/"` would then have resolved wrongly.
  `fence_folder` stays the lexical spelling. Codex (provider-reported): Python 423 passed, 9 skipped; the three
  brief mutations red; the delivery case green. **Security review on fix-ups 3 and 4:** no must-fix; the
  DECISIONS claim "re-checks read no file or folder" was wrong after fix-up 3 (they lstat each fence's parent
  links, once per map), reworded in `ac9d429`; the Rust `voice record` has no compartment handling (already
  VF53); a note: `record` resolves the path twice, so a link swapped in between can only mislabel an unfenced
  compartment, never store a fenced record unfenced (not fixed). **Delta Verifier (Opus) on `e847a16`: PASS**,
  both must-fixes confirmed; she ran `Compartments` 143 OK and the `check_record` (7) and `delivered` (13) Rust
  tests (measured); her mutations were reasoned, not run. Her one should-fix was the same DECISIONS wording.
- **Not verified before the land:** the full `ci-local.sh` (the land runs it).
- **Filed:** VF50 `a76xuVeE` (multi-character case folds such as U+0130 are not matched by `dashed_in`; the
  Verifier's low finding, VF44's family).

## VF45: a stored record is re-checked against the fences when it is read (2026-11-21, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh` on Teo, detached; V-Q26's rule).
- **The gap (from VF43's security review):** `record_compartment` returned a stored `compartment` key as it was,
  so a record mined before a fence was added stayed reachable through `similar`; and `project_name` drops the
  home and `projects-` from a name, so a fence on `~/projects` (or home, or above) left no spelling of itself in
  the names of the records under it.
- **The fix:** every read re-checks the record's project name against today's fences before a stored
  compartment is kept, and a stored `p:` compartment is re-checked the same way (so live records saved under
  one are covered). A fence on home, `~/projects`, another Mac's `/Users/<name>` or `/home/<name>`, or a folder
  above one fences every stored record, and `similar` says so on stderr. Fence spellings are folded (a fence
  `~/PROJECTS/x` counts), cover a project's `.claude` and `.claude/worktrees` folders, and are computed once per
  compartment map. No file or folder is read.
- **Commits (Codex; committed by Claude, the sandbox can't write this worktree's index):** brief `a9e3b2b`,
  tests `1b8f8cd`, code `eff22de`; fix-up 1 (a mutation survivor: the `~/projects` target was only exercised
  under a `/Users` home) brief `71c61c5`, test `54b3b60`; fix-up 2 (the Verifier's and the security review's
  findings) brief `11c6ac3`, tests `7e33fe7`, code `58528f1`; fix-up 3 (the repeat Verifier's should-fixes: a
  fence on `~/.claude`, the transcript root or one transcript folder; an empty fence spelling sets the notice;
  the other-home strip tested; the live-record gap worded exactly) brief `3a25953`, code and tests `da41260`.
- **Verified (measured):** red on the unfixed code, 66 assertion failures (mine, `cp` backup and `cmp`
  restore); fix-up 2's tests red on `54b3b60`, 46 failures. Mutations, all red: trusting the stored compartment,
  no every-record rule, no other-Mac rule, no `~/projects` target (after fix-up 1; it survived before), no
  data-volume strip (mine); case-folded strips, worktree spellings, `p:` re-check, the short-path branch and
  the cache (Codex's, fix-up 2); the `.claude` targets, the transcript-folder spelling, the other-home strip and
  the empty-spelling term (Codex's, fix-up 3; I re-ran the last, red). `crew_decisions_test.py` (278), `crew_hardening_test.py` and
  `crew_documents_test.py` green, each run on its own as the gate runs them. Live seam: the CLI `similar` in a
  subprocess, with a stored record a later fence covers, returns only the other record.
- **Verifier (Fable) on `eff22de`: FAIL**, two must-fixes (case-variant fences; live records' `p:`
  compartments) and five should-fixes (worktree fences, other-Mac homes with a non-alphanumeric name, about
  75 µs per record per fence, a silent every-record fence, an over-claim in DECISIONS), all in fix-up 2.
  **Repeat Verifier (Opus) on `58528f1`: PASS**, every claimed fix held (performance measured 81 µs to 5.5 µs per
  record per fence on 2000 records and 30 fences; no file call under a trap on stat, open and listing), with four
  should-fixes, all in fix-up 3 (53 added lines in files she saw, so her pass holds).
  **Security review (sub-agent, Opus) on `eff22de`:** the worktree and live findings (both in fix-up 2) and an
  older one, a `//` fence that matches nothing (already VF36).
- **Not done here, filed:** VF48 `9NkRj2jZ` (a message whose cwd was in a later fence while its transcript
  folder was not is dropped only by mining again, and a live record saved under a declared compartment not even
  then, since `live_record` never re-checks the line's `work` path);
  VF49 `tigsKzYE` (`merge`, `chunk`, `tally`, `split` and `shingle` apply no fence to stored records).
- **Accepted:** a fence spelling found anywhere in a project name fences it, now for stored records too (a
  fence `~/projects/app` fences a stored `webapp` record), and a fence on `~/projects` fences records from
  `~/notes`; both fail closed.

## VF47: the sandbox's Keychain test makes its own throwaway Keychain (2026-11-21, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached; V-Q26's rule), stacked on VF46 and
  VF43 (this branch starts from the local VF43 head `4d3ea82`, not `origin/main`, so one gate lands all three).
- **The gap (from VF43's second land):** voice's gate runs on Teo over ssh since 2026-11-21, where the login
  Keychain is locked, so `the_keychain_stays_closed` failed at its setup (`add-generic-password` exit 36, "User
  interaction is not allowed"). On Teo at `4d3ea82` it was the only failing test in the workspace (measured,
  `--no-fail-fast`); Python, shell, shellcheck, fmt and clippy all passed.
- **Commits:** brief `44a0595`, test `fca1fcb` (Codex; committed by Claude). `TestKeychain` creates and unlocks
  `test.keychain-db` in a scratch folder with a random password and deletes it on drop; the readable item goes
  there, the sandboxed add and read must fail, and the item checks that `KeychainCleanup`'s drop made move into the
  test. The profile is unchanged.
- **Verified (measured):** before briefing, create, unlock, add, find and delete on a throwaway Keychain file
  worked on Mimi and on Teo over ssh, with `security list-keychains -d user` unchanged. Red: Teo at `4d3ea82`.
  Green: Teo at `fca1fcb`, `sandbox_profile` 19 passed, no `voice-agent` Keychain in the search list, fmt and
  `voice-agent` clippy clean; Mimi, 19 passed, nothing left in the temp folder. Mutations (mine, `cp` backup and
  `cmp` restore): running both sandboxed calls unsandboxed turned it red ("the sandbox wrote a Keychain item");
  running only the read unsandboxed turned it red ("the sandbox found the test Keychain item"). A profile mutation
  allowing `com.apple.SecurityServer` and `com.apple.securityd` lookups plus all file access stayed green, so
  those two names alone don't open the Keychain to the sandboxed `security`; `(allow default)` hung on a Keychain
  prompt and was stopped (profile restored, its leftover Keychain file deleted).
- **Verifier (Opus) on `fca1fcb`: PASS.** The claim holds for a Keychain reached through securityd; a positive
  control (the same add and find under an inline `(allow default)` sandbox) exits 0, so the denial comes from the
  profile; the search list and default Keychain are unchanged before and after a green and a panicking run; drop
  order and cleanup checked. Should-fixes, all in fix-up 1 (brief `fae1955`, test `9a653ff`): one `random_hex()`
  for the password and both services, and a comment on `TestKeychain` naming the accepted gap: the sandboxed
  `security`'s default search list is not exercised here, and the `Library/Keychains` and `*.keychain-db` canaries
  cover its files. 9 added lines in the file she saw, so her pass holds; `sandbox_profile` 19 passed after it
  (mine, Mimi). Security review (inline, Claude): test-only, the password never printed, no user Keychain state
  touched (measured).
- **Not verified:** which profile rule closes the Keychain (the test proves the sandboxed `security` can't reach a
  Keychain file, not why); the login Keychain path itself, which the old test used (`Library/Keychains` stays in
  the secret-path test).

## VF46: voice builds clean on Rust 1.99 (2026-11-21, lane: V1)

- **Status: built and verified; land started** (full `ci-local.sh`, detached; V-Q26's rule), with VF43 stacked
  on it so one gate lands both.
- **The gap (from VF43's land):** voice's gate runs on Teo first, and Teo now has Rust 1.99.1 (Mimi 1.98.0). On
  1.99 `AtomicUsize::fetch_update` is deprecated (renamed `try_update`), and `-D warnings` made
  `builder/agent/src/egress.rs:406` an error, so every code land went red at the first clippy step. VF43's land
  at `891419c` stopped there.
- **Commits:** brief `39f123b`, code `8d197b1` (Codex; committed by Claude: her sandbox can't write the worktree's
  git index). One call renamed; `try_update` is stable since 1.95.0 with the same arguments and result (read
  from the 1.98 std source on Mimi).
- **Verified (measured):** red: on Teo at `891419c`, `cargo clippy --keep-going --all-targets --locked -- -D
  warnings` failed on that call alone, the crates behind `voice-agent` unchecked. Green: on Teo at `8d197b1`, the
  gate's three clippy commands (all targets; the subscription set; `voice-cli` and `voice-app`) all passed, and
  `cargo fmt --check` passed on 1.99 at `891419c`. On Mimi: `-p voice-agent` clippy and `cargo fmt --check`
  passed (Codex), and the egress tests 19 passed, 1 ignored (mine; Codex's sandbox refuses loopback binds, so her
  run failed 14 on `PermissionDenied`).
- **Review:** no Verifier (one call renamed, not a trigger path); security review inline (Claude): the same
  method under its new name, nothing to flag.
- **Not verified:** the rest of `ci-local.sh` on 1.99 until the land's gate runs it.

## VF43: a "-" in a transcript folder's name may stand for a folded letter (2026-11-20 to 21, lane: V1)

- **Status: built and verified through fix-up 3; land started** (full `ci-local.sh`, detached; V-Q26's rule).
- **The gap (from VF39's security review):** Claude Code names a session's folder by replacing every character of
  its cwd outside `[a-zA-Z0-9]` with `-`, so a name on disk holding ſ, ß or a ligature leaves a lone `-`
  (`~/ſecret-notes` gives `…--ecret-notes`). `folder_compartment` routed such a folder as a project, and `mine`
  read its records that carry no `cwd`.
- **Commits:** brief `2e58f85`, code `7f3870e` (`FOLDS_TO_ASCII`, `dashed_in`, used in `folder_compartment` and
  `record_compartment`). Fix-up 1: brief `2ca6f74`, code `183df4f`. Fix-up 2: brief `33a8d28`, code `8e84c61`.
  Code by Codex (fix-up 2 committed by Claude: Codex's sandbox could not write the worktree's git index).
  Claude Code 2.1.311's folder naming was read from its own binary.
- **Verifier (Fable) on `7f3870e`: FAIL.** Must-fix: a fence whose last name ends in a fold letter fenced its
  stem's siblings and children (`~/clients` fenced `~/client-portal` and `~/client/acme`). Should-fixes: a hidden
  fence's `.` matched any `-` in a stored project (`~/.ssh` fenced `open-ssh`); `claude.ai` under `~/.ai` lost the
  old substring match; the decision text named neither Claude Code's NFC step nor the gaps left open. Fix-up 1:
  a `-` that stands for a fence's last letters counts only at the end of the name or before another `-`; the
  fence side of the record check stays raw, and only the project's leading `.` may stand for `-`; the decision
  entry rewritten.
- **Repeat Verifier (Opus) on `183df4f`:** PASS. Each new test goes red against `7f3870e` (11 subtests);
  `dashed_in` keeps every plain substring (200k random pairs); 34,485 Claude Code folder names from 600 respelled
  fences, all fenced. Should-fixes: (1) a hidden fence misses a data-volume or other-Mac record project
  (`~/.ssh` against `.System-Volumes-Data-<home>--ssh`; `main` has the same gap), the security review's low too;
  (2) the decision must name the end rule's over-match: `~/projects/clients` fences the worktrees and hidden
  children of `~/projects/client`, whose folder names equal those of `~/projects/clientſ/…`; (3) the `~/s` line
  is stale. Her test run hit three 60-second subprocess timeouts at load near 27 that pass alone.
- **Security review (Opus):** on `7f3870e`, nothing new failed open; one low (a crafted long, dash-heavy name
  against a fence of repeated fold letters is slow, measured up to 24 s); older gaps filed as VF44 and VF45. On
  `183df4f`: no regression against `d0d873a` (100k random pairs: `dashed_in` keeps every plain substring;
  ~24k fuzzed folder and record checks, every branch miss also missed by base). One low, older than the branch:
  a stored record whose project keeps a home prefix (`.System-Volumes-Data-Users-<u>--ssh`, or `.Users--am--ssh`
  from a cwd typed with ſ in the home) is not fenced by a hidden fence such as `~/.ssh`; mining is safe, since
  `folder_compartment` fences those folders. Cost: the end rule leaves the worst case unchanged (measured 760 ms
  for a 250-character fold-letter fence against 255 dashes).
- **Fix-up 2 (`8e84c61`), for should-fixes 1 to 3:** `record_compartment` also tries, per fence, each hidden
  project spelling with its `.` written as `--` and the fence's two full encodings (home included), so
  `~/.ssh` fences the data-volume, ſ-home and other-Mac record projects; `open-ssh`, `ssh` and `openssh` stay
  routed. The accepted over-match, `~/.ssh` fencing `code--ssh`, is pinned by a test and named in DECISIONS, with
  the end rule's `~/projects/clients` over-match and the measured `~/s` reach. My red check: the four newly covered
  record projects fail on `183df4f` and pass on `8e84c61` (measured, Python 3.15.0). Codex's runs at `8e84c61`:
  Compartments and FenceLinks 194 run, 8 skipped, and the whole file 265 run, 8 skipped, the only failures load
  timeouts in `test_filter_override_grid_only_adds_its_own_records`, which passed alone. Her mutations: without
  the `--` variant the other-Mac case goes red; without the full spellings the ſ-home case still passes through
  `--`.
- **Security review (Opus) on `8e84c61`:** no fail-open (30,000-case differential fuzz against `183df4f`: none
  fenced before and unfenced after, 5,641 newly fenced, no exceptions; edge fences `/`, `~/`, the home, very long
  fences, none crash). Low: each fence now yields up to 8 spellings, so a record check costs more (measured
  3.5 s → 5.7 s CPU for 3,000 calls with 10 fences, linear). Medium, older than VF43 and the same on `183df4f`: a
  fence that is an ancestor of home or `~/projects` (`/`, `~/`, the home) fails open for stored records, since
  `project_name` strips the home; added to VF45's card as more cases of its root cause.
- **Repeat Verifier (Opus) on `8e84c61`: PASS.** 15,000-pair fuzz against `183df4f`: no fenced-to-unfenced
  change and no routing change among unfenced records; the decision's clients and `~/s` lines match measured
  behaviour; the four new record cases red on `183df4f`, Compartments green at `8e84c61`. Should-fixes, for
  fix-up 3: (1) the full spellings have no test of their own; their only own reach is a fence outside home
  (`/opt/vault` now fences the record `.System-Volumes-Data-opt-vault`, missed on `183df4f`): pin it; (2) the
  decision names only the hidden `.ssh` over-match, not the out-of-home one (`/opt/vault` fences `my-opt-vault`
  and `code--opt-vault`, `/Volumes/Secret` fences `backup-volumes-secret`): add one clause.
- **Fix-up 3 (brief `9ddcc1e`, test and decision `81d1fe5`), for the repeat Verifier's two should-fixes:** a
  test pins the full spellings on fences outside home (`/opt/vault`, `/Volumes/Secret`): the data-volume record
  `.System-Volumes-Data-opt-vault` and the accepted over-match `my-opt-vault`, `code--opt-vault` and
  `backup-volumes-secret` are fenced; `.opt-other` and `work` stay routed. DECISIONS names that over-match in one
  clause. No change to `scripts/crew_decisions.py`. Before briefing I reproduced every row on `183df4f` and
  `8e84c61` (measured). My mutation, deleting the two full-spelling `yield`s in a scratch-backed copy: three
  subtests red (the data-volume record, `my-opt-vault`, `backup-volumes-secret`), the routed two green;
  `code--opt-vault` stays fenced through the `--` variant as well. File restored, `cmp` clean. Compartments 106
  passed at `81d1fe5` (mine); Codex's runs: Compartments and FenceLinks 195 run, 8 skipped; the whole file 266 run,
  8 skipped, no timeouts. Test and decision text only, 19 added lines in files the Verifier saw, so her pass holds;
  security review on this delta (inline, Claude): no code path changes, invented paths only, nothing to flag.
- **Verified (measured, Python 3.12.14 on Mimi):** at `183df4f`, Compartments and FenceLinks 182 passed with
  8 skips the file already had, and the whole file 253 passed with the same 8 skips (Codex's runs). Mutations:
  my own, in a scratch copy, letting a last-letters `-` match whatever follows turned 9 subtests in 3 tests red
  while the real-folder test stayed green; Codex's put the `.`-to-`-` step back on the fence side and turned the
  `open-ssh` test red. On `7f3870e`, my plain-substring mutation turned 14 subtests in 3 tests red.
- **Not verified:** Python 3.9 (not on PATH on Mimi); `mine` against a real Claude Code folder made by a real ſ
  cwd (invented folders only); whether Claude Code's NFC step ever lets a Kelvin sign through.
- **Left open:** VF44 (a character outside the BMP becomes `--`; names cut at 200 characters), VF45 (stored
  records are not re-checked against the fences; it now also names the ancestor-of-home fences).

## VF39: a fence's spelling folds before it is encoded (2026-11-20, lane: V1)

- **Status: built, verified, land started** (full `ci-local.sh`, detached; V-Q26's rule). Rebased on `33e2bbd`
  (VF40) with the two DECISIONS entries kept side by side.
- **The gap (from VF35's security review):** `matches_fence` compared `fold(encode(path))`, and `encode` turns a
  long s, sharp s or ligature into `-` before `fold` can map it, so a look in the Mac data-volume spelling
  (`/System/Volumes/Data<home>/ſecret/…`) slipped past a fence.
- **Commits:** brief `8514dac`, code `2ee94ff` (`fence_encode` folds non-ASCII letters before encoding;
  `FenceRoots` and `matches_fence` use it). Fix-up 1: brief `4cf35ba`, code `25da5f8`. Fix-up 2: brief
  `cea5a11`, tests and decision `1629503`. Code by Codex; fix-up 2's mutation check and test runs were mine
  (Codex hit my 10-minute limit after editing). Rebased again onto `be7173c` (VF41) before the land, every code
  commit `=` in `git range-diff`: now `4031d25`, `665aa4c`, `fe7aab9`, `aeb524d`, `75f9d00`, `8034aac`, in that
  order. The shas in the lines below are the pre-rebase ones the reviews and test runs saw.
- **Verifier (Fable) on `891f968` (pre-rebase `2ee94ff`): FAIL**, and the security review agreed: the folder and
  record checks compared only the folded spelling against folder names Claude Code builds the plain way, so a fence
  spelled with ß, ſ or a ligature stopped matching its own folder. Fix-up 1 checks both spellings there.
- **Repeat Verifier (Opus) on `25da5f8`: PASS.** A 200k random differential found no folder name or record
  `origin/main` fences and HEAD does not; 40k respellings that really open a fence lost none. Should-fixes: the
  `FenceRoots` half was unpinned (fix-up 2 adds a non-ASCII fence looked at in its own and in a capital ASCII
  spelling; reverting the `FenceRoots` fold turns 4 subtests red, measured), and the `J̌`-for-`ǰ` residual, which
  is VF42.
- **Security review (Opus) on `25da5f8`:** no fail-open in the diff. Lows: the `J̌` family (VF42) and the folded
  half's substring over-match, which fails closed and is now accepted in the decision. One older medium, filed as
  **VF43**: a cwd typed with a long s gives a folder name like `…--ecret`, which `folder_compartment` routes
  `p:.ecret`, not `fenced` (reproduced at `25da5f8`); records with a `cwd` are still dropped by the cwd check.
- **Verified (measured, Python 3.12.14 on Mimi):** Compartments and FenceLinks 179 OK (1 skip) at `25da5f8` and
  again at `1629503`.
- **Not verified:** a case-sensitive APFS volume, a non-Mac filesystem, a real non-ASCII home folder.

## VF40: a member config Voice cannot read as a JSON object exits 2 on every Python (2026-11-20, attended)

- **Status: landed** on `main` at `33e2bbd` (2026-11-20, `ci-local.sh` tier full, 39 steps, all passed under
  Homebrew's Python 3.15.0, the version that was red). Built in an attended session, not by a lane V runner: the owner
  asked for one session per red gate. Card `dgkjwFzf` is Done.
- **The bug (measured):** `test_member_and_private_bad_encoding_or_nesting` wrote a member or private config nested
  10,000 lists deep. Python 3.9, 3.10 and 3.12 raise `RecursionError` on it, which exits 2; 3.14 and 3.15 parse it,
  so the non-object check exited 1. The test was red on 3.14.8 and 3.15.0 and green on the other three. A deep list
  inside an object split the versions the same way.
- **Decision (made at pickup, as the spec allows):** a member config Voice cannot read as a JSON object exits 2:
  not UTF-8, not JSON, nested deeper than 64 levels (checked on the text before parsing, without recursion), or a
  top level that is not an object. A readable object with a wrong or missing value still exits 1. No caller tells
  1 from 2 (a member's skill acts only on exit 4). `.ai/DECISIONS.md` § 2026-11-20 (VF40).
- **Commit:** `33e2bbd` holds the brief (`plans/briefs/VF40-config-depth.md`), the code, the tests and the decision.
  The code is by Codex, with two small fix-ups: the test loop was folded, and `crew_hardening_test.py`'s non-object
  cases were moved to exit 2. The brief asked for that grep, but Codex missed it, and my own run of every suite
  caught it.
- **Verification (measured, at `33e2bbd`):** the full gate under 3.15.0. All 13 Python suites (499 tests) are green
  on 3.9.6, 3.10.22, 3.12.14 and 3.14.8.
- **Security review (Opus):** no high or medium findings; four lows, none blocking. The first is that the depth
  scan is linear and costs about 0.2 s on a 10 MB file. A fuzz of 300k inputs found no way past it. The second is
  that `compartments.json` has no depth cap, but it exits 2 either way. The third is that `privacy-check --dir`
  still exits 1 on an unreadable `member.json`, which is intended. Verifier: no, as the spec says.
- **Land notes:** the first land stopped on a rebase conflict in `.ai/DECISIONS.md`, because VF35 landed at
  `cd27883` meanwhile; both sections were kept. The second was refused by the names pre-push guard, because the
  brief spelled out a home-relative path. It now says the path in repo terms.
- **VF35:** it no longer waits on VF40. Its land needed no retry, since it landed at `cd27883` (record `386e0fd`)
  under 3.12. Until now a land had to put Python 3.12 first on `PATH`; it no longer does.
- **Not covered here:** the other JSON readers that catch `RecursionError` (compartments, seen files, logs) still
  depend on the decoder's limit for very deep input. Each one already maps to a single exit code either way, so
  the gate agrees on every version.

## VF35: a fence in a Mac alias spelling refuses the compartment map (2026-11-20, lane: V1)

- **Status: landed** on `main` at `cd27883` (2026-11-20, `ci-local.sh` all passed under Python 3.12.14; see the
  gate note below). VF31 landed first (`34c4e1a`), so the stack question is closed.
- **Decision (made at pickup, as the spec allows):** refuse the alias spellings instead of comparing them. A
  `fenced` or `follow` value written under `/System/Volumes/Data` is refused before any look on disk, and so is a
  fence whose resolved path lands there. `.ai/DECISIONS.md` § 2026-11-20 (VF35).
- **Commits:** brief `7c78494` (with amendment 1), code and tests `a241efe`, decision `a544282`. All code by Codex.
  Amendment 1 was a planning miss: VF31 fix-up 7's backstop test went into the data-volume spelling and stayed
  there, so VF35 refused it first. Its fixture now climbs back out with `..` to a plain folder, the case only the
  backstop catches.
- **Verification (measured):** the four VF35 tests are green, FenceLinks 73 OK (6 skips) and Compartments 83 OK
  (2 skips) in Codex's run. The six mutations each went red, and the backstop test stays green with check 2
  removed. I re-ran the four tests and the check-2 mutation myself.
- **Security review (Opus) on `a544282`:** one medium: the Mac also reaches every folder through `/.nofollow/…`
  and `/.resolve/1/…` (checked: same device and inode as the plain path), which all three checks miss.
- **Verifier (Fable) on `a544282`: FAIL.** Must-fix: the same `/.nofollow` hole (and `/.vol/<dev>/<ino>` as a
  written fence). Should-fix for this slice: (1) a regression that fails closed: a folder that exists only on the
  data volume (stock macOS `/home -> /System/Volumes/Data/home`) can no longer be fenced by any spelling, and the
  two messages point at each other. (2) The decision's three sentences that runs contradict. (3) Tests: a lower-case
  link target for check 2, "before any look" pinned as zero probes, a lower-case follow subtest, and `~/f` with
  HOME in the alias spelling. (4) With HOME a link into the data volume, a follow folder inside a fence is not
  refused (no read found). Nits: `/System/Volumes` as a fence loads, the skip raises off the data volume, and the
  backstop test keeps its own copy of the skip.
- **Filed, older than VF35:** VF37 `snk4if8r` (a `--dir` that holds a fence, in an alias spelling or `//`, reads
  the fenced file) and VF38 `ev0Lbm5y` (a `--dir` written `/.vol/<dev>/<ino>` reads it). The Verifier's `//` link
  target case belongs to VF36: VF36 must cover link targets too, with check 2 after it.
- **Fix-up 1 (`plans/briefs/VF35-fixup-1.md`):** refuse any path whose first folder after `/` starts with a dot, as
  well as the data-volume spelling. Built by Codex (measured in her run: FenceLinks 74 OK, 6 skips; Compartments 83
  OK, 2 skips). The dot-rule mutation went red. The "data-volume check first" mutation survives by design: a
  `/.nofollow/System/Volumes/Data` path never matches `DATA_VOLUME`, so the order can't matter (the brief was
  wrong). Not yet reviewed by a Verifier, and the full suites have not run. The next run must first weigh
  the `/home` regression: keep refusing and say how to fence a data-volume-only folder, or compare spellings
  instead. Then come the test should-fixes, and a repeat Verifier on Opus.
- **Fix-up 2** (`8019954` brief, `3670e10` code): keep refusing the alias spellings, and both refusals now end in
  a fix that works (move the folder into home). A folder that exists only on the data volume is an accepted
  fail-closed cost (`.ai/DECISIONS.md` § 2026-11-20, VF35, rewritten in `3429a1e`, which also corrects the three
  sentences the Verifier disproved). Zero looks before the refusal are pinned; the lower-case, `HOME` and
  data-volume-only cases are tested; the skip is shared.
- **Fix-up 3** (`2e848ef` brief, `ae03979` code): a home folder reached through a link into an alias spelling
  refuses the map, so a follow folder inside a fence can't hide behind it (the Verifier's should-fix 4, reproduced
  on `3670e10`). One test line was Claude-direct: the no-look roots missed the `/private/var` spelling.
- **Fix-up 4** (`97d7c69` brief, `0a9f62a` code): a `/.resolve/<n>` spelling is named whole in the refusal, so
  following the message can't leave `/<n>/<path>`, which fences nothing. `cd27883` names the `//` home and
  link-target case as VF36's and files the long-s gap as VF39.
- **Repeat Verifier (Opus) on `ae03979`: PASS.** Her two should-fixes are fix-up 4 and the `//` note above.
- **Security review (Opus) on `ae03979`:** nothing in the diff. One older high, filed as **VF39** `zvZmIBbn`: a
  long s or a Kelvin sign inside an alias spelling slips past `matches_fence`, because `encode` runs before `fold`.
- **Verified (measured, Python 3.12.14 on Mimi):** FenceLinks 87 OK (1 skip) at `cd27883`, Compartments 85 OK at
  `3670e10`. Codex's sandbox can't write the git index, so I committed her work.
- **The gate, and VF40:** the first full-gate land (09:51 EST) failed on a 60 s subprocess timeout in an unchanged
  `crew_decisions` test at load 30 to 40; the call takes about 1.5 s alone. The second failed two subtests of
  `test_member_and_private_bad_encoding_or_nesting` because `python3` was Homebrew's 3.15.0 there. `main` fails the
  same way under 3.15 (measured at `34c4e1a`): a 10,000-deep list parses on 3.15 and exits 1, where 3.12's
  `RecursionError` exits 2. Filed as **VF40** `dgkjwFzf`. The third land ran with pyenv's 3.12.14 first on `PATH`,
  the interpreter VF35's own measurements used, and passed.

## VF31: a fenced folder that is a link refuses the compartment map (2026-11-19, lane: V1)

- **Status: landed** on `main` at `34c4e1a` (2026-11-20), after a Verifier PASS on `47a938b` (fix-up 7); the earlier parks (V-Q29, V-Q30, V-Q31) are answered. The private half merged as the private repo's PR #46 (`07850aa`): the skill's exit-2 line, `todo_command`, and a migrate-test fix that allows voice's one `lstat` of each fence root. Its security review (Opus) found no high or medium and four lows: the TODO tool splits the `add` text on whitespace and reads `--priority`, `--when` and `#<n>` inside it, so a fence path holding those tokens could change the item or break the dedupe (same user, no injection); the TODO tool gets voice's whole environment; the TODO tool is now on the member's run path; the migrate test exempts `stat` too and doesn't count calls. Commits: `790139e` brief, `960cda7` tests, `974a18f` code, `d1bd709`
  fix-up 1 brief, `741a705` fix-up 1, `e9374ba` this record, `97e1300` fix-up 2 brief, `bc53a24` its amendment,
  `621c61f` fix-up 2, then this record's update. The owner picked V-Q28 (b). Code by Codex from every brief.
- **What it does:** `load_member` checks each `fenced` path with one `lstat` of the path itself, never anything
  inside it. A link refuses the whole map (every command exits 2) with a message naming the fix; an error other
  than "not there" fails closed the same way. A fence path with a `..` part, or one fence inside another, is refused
  before any `lstat`, because checking either could read through a link or inside a fence. An optional member key
  `todo_command` (an argv list, run without a shell; `list --json` then `add <text>`) gets one TODO item per linked
  fence, none while an open item for that link exists; links dedupe by device and inode; the tool's output is never
  shown. Decision: `.ai/DECISIONS.md` § 2026-11-19.
- **The older no-probe guards:** they now allow exactly the one load-time `lstat` of each fence root and nothing
  else. The in-process guard counts it (it must happen once), and the kernel tripwire's `allow_root_metadata` still
  kills every other read under the fence, xattrs included (`test_tripwire_root_metadata_allowance_still_kills_reads`).
- **Reviews:** the security review (sub-agent) found the `..` bypass (medium), the nested-fence probe and the
  non-UTF-8 crash (low). The Verifier (Fable, first pass, FAIL) found the same two must-fixes and five should-fixes.
  Fix-up 1 takes all of them but her finding 7's note that the kernel tripwires can't count probes (the in-process
  twins do). Her finding 8, for the owner: where an OS sandbox denies reading a fenced folder, its `lstat` fails and
  every command exits 2. Checked on the gate machine: its Claude Code settings have no sandbox block and name no
  fence, so nothing changes there today.
- **Verified:** Codex's red runs and a mutation per claim (13 mutations, each red, restored with `cmp`); this run,
  with Python 3.12.14 on Mimi: `crew_documents_test.py` 14 OK and `crew_hardening_test.py` 40 OK, the kernel
  tripwires run, not skipped; `crew_decisions_test.py` 167 run, 1 red (`test_tripwire_root_metadata_allowance_still_kills_reads`,
  the xattr subtest: CPython on macOS has no `os.getxattr`).
- **Repeat Verifier (Opus) on `741a705`: FAIL.** Findings 1 to 6 closed, each test red with its fix mutated out.
  Must-fix: (1) the nested check compares spellings only, so a fence reached through a link in another fence's
  parent is still probed: `["~/real", "~/alias/inner"]` with `~/alias -> ~/real` lstats `~/real/inner` (-9 under the
  tripwire), and so do `["~/secret", "~/alias/inner"]` and an absolute `/tmp` spelling of a fence under the home
  one; direction: resolve each fence's parent with `walk_resolve(raw.parent, <the other fences' lexical roots>)`
  before its `lstat`, as `fenced_forms` does, and refuse when the walk is blocked or the resolved form is under
  another fence's; (2) the xattr kill subtest calls `os.getxattr`, absent on macOS: call `getxattr` through `ctypes`.
  Should-fix: compare the whole normalized item text for equality instead of a substring (a path containing
  `x the fenced folder <home>/secret` still collides).
- **Fix-up 2** (the repeat Verifier's findings): before any fence `lstat`, each fence's parent is resolved with
  `walk_resolve`, shortest spelling first, guarded by the other fences' spellings and the forms resolved so far; a
  walk that meets another fence refuses the map ("reached through another fenced folder"), and nesting is checked on
  both the written and the resolved forms. The one `lstat` per fence is then of the resolved form, in two rounds:
  fences whose walk crossed no link below the fences' common folder first, and a link found there stops the load
  before the others are checked. A link is reported by its first spelling in config order, with no new probe. The
  xattr subtest calls `getxattr` through `ctypes`, with a case proving the call works outside a fence; the TODO
  dedupe compares the whole item text. **Planning miss:** the first brief measured "crossed a link" from `/`, so on
  macOS (`/var` and `/tmp` are links) every fence counted as linked; Codex reported the two failures instead of
  bending the rule, and the amendment measures below the common folder.
- **Residual, recorded:** no order of `lstat`s is sound against every config, because a link fence's target is not
  known without reading the link (which (b) rules out). A fence whose walk crossed no link below the common folder
  and that lies inside another link fence's target is still checked in round 1; it takes the owner fencing both a
  link and a folder inside its target.
- **Verified (fix-up 2):** Codex's red runs and a mutation per rule (five, each red, restored with `cmp`); here, with
  Python 3.12.14 on Mimi and every kernel tripwire run, none skipped: `crew_decisions_test.py` 176 OK,
  `crew_documents_test.py` 14 OK, `crew_hardening_test.py` 40 OK.
- **Reviews of fix-up 2:** the security review (Opus) found one high: `["~/secret", "~/real/inner"]` with `~/secret -> ~/real`
  lstats `~/real/inner` before it refuses (the residual above, one link, either order), and one low: a single fence
  whose path resolves through a link inside its own folder loads after its walk reads inside it. The repeat Verifier
  (Opus) on `621c61f`: **FAIL.** (1) to (3) are closed for their fixtures, but M1: a shorter fence spelled by its
  real path is walked before a longer one spelled through a link into it (`["~/t/s/x/y", "~/p/q/al/s"]`, `al -> ~/t`:
  the walk lstats `~/t/s/x`, then step 2 refuses; killed under the tripwire); M2: `["~/secret", "~/alias/inner/deep"]`
  (both links to `~/real`): the parent walk lstats `~/real/inner` (closable: walk past a link below the common
  folder only after round 1). Should-fix: two mutations survive (the resolved guards, the resolved spelling in the
  nested check). She ran old and new on 3,625 configs: 0 regressions, 0 crashes; every probe she sampled is M1,
  M2 or the residual, and **each of those configs is still refused**: what leaks is one metadata probe, never a load.
- **Parked:** both reviews say no order of probes is safe for every config under (b), so how far to go is the
  owner's call: V-Q29. Nothing landed.
- **Owed:** V-Q29's answer, then its fix-up, a repeat Verifier, the full gate and the land. The private member wiring (its `todo_command` and its skill's exit-2 line) is
  on the private repo's `lane-v1/VF31`, merged once this lands.

- **Fix-up 3 (2026-11-20, run `191638-r1`; V-Q30 A):** the compartment map's optional `follow` list (decision:
  `.ai/DECISIONS.md` § 2026-11-20, a draft until the land). `4821c77` brief, `eb9a867` 3b brief, `9d9f0ac` code
  (Codex). **Planning misses:** brief 3 kept an unguarded common-folder walk that read `~/hop` before the rule could
  refuse it, and its R1 test missed the walk's look at `~/real` itself; Codex reported both instead of bending the
  tests, and 3b settled them. At `9d9f0ac`, Python 3.12.14: decisions 206 OK, documents 14 OK, hardening 40 OK.
  **Security review (Opus) on `9d9f0ac`:** one high: a fence spelled outside home that leads into home
  (`/private<home>/...`, the firmlink spelling, or a link outside home into home) skips the rule, reopening R3 and
  R4. One medium, filed as VF34 (`usAGO2mB`): the runtime walk in `fenced_forms` re-walks unguarded after load.
  Lows: casefolded `follow` matching, the follow-inside-fence check by spelling only, control characters in the
  refusal, and `/tmp` refused when two outside fences share `/`. **Repeat Verifier (Opus) on `9d9f0ac`: FAIL.**
  Must-fixes: (1) the review's high; (2) `["~/secret", "<tmp>/o/al/inner/deep"]` with both links to `~/real` makes
  one new `lstat` of `<home>/real/inner/deep`, because links followed outside home set no `linked[i]`; (3) the
  start walk was guarded only by written spellings (`follow: ["~/fl"]`, `~/fl/ln -> ~/real`,
  `["~/fl/ln/sec", "<tmp>/o/l/q/f2"]`, `<tmp>/o/l -> <home>/real/sec` looks at `real/sec/q`); (4) the home walk
  looks inside a fenced link's target when home itself is a link into it. Should-fixes: pin part-wise follow
  matching (a `startswith` mutant survived), exact follow matching, the misleading "cannot check" message for
  `~/`-style fences, and follow-inside-fence by resolved spelling.
- **Fix-up 4 (`f40f6fe` brief, `e777e9a` code, Codex): red, not landable.** One guarded walk per fence from `/`, home
  found by spelling or folder identity, exact NFC follow matching, `?` for control characters. It closes the
  review's high and the Verifier's (1) and (3) by design, but the full decisions suite has 13 errors and 3 failures
  and two documents tripwire subtests fail: `os.stat(home_resolved)` raises when the test home doesn't exist, so
  every load fails closed (Codex ran only `FenceLinks`). **Owed (fix-up 5):** treat a missing home as having no
  identity; the Verifier's (2) (set `linked[i]` for any followed link not on home's own path, with her fixture as a
  test); (4) (skip the home walk's look when a fence could hold home, or record it with the owner); the
  should-fixes; then the full three suites, the repeat Verifier on Opus, the full gate and the land.

- **Fix-up 5 (2026-11-20, run `204940-r1`): built, both reviews against it, parked on V-Q31.** `1121750` brief,
  `fe49441` and `7f4a4d2` its two amendments, `86b3396` code (Codex). It fixes the reds (a home that does not
  exist has no identity; any other error still fails closed, and the message names the home), marks every
  followed link off home's own path as linked (Verifier (2): the fence root's own `lstat` is gone), refuses a
  follow folder inside a fence's resolved form, and pins part-wise follow matching. Verifier (4) is pinned as
  refused, not fixed. **Planning misses:** brief 5 changed the home message without exempting the three tests
  that pin it, and its section 3 (check plain fences before the home walk) added looks before the nesting and
  R3 refusals; Codex stopped and reported both times, and the amendments withdrew them.
  **Verified (measured, Python 3.12.14 on Mimi, outside Codex's sandbox so the kernel tripwires ran):**
  `crew_documents_test.py` 14 OK, `crew_hardening_test.py` 40 OK, `crew_decisions_test.py` 224 run, 1 skip,
  1 failure that was the Verifier's mutation landing mid-run (a `SyntaxError` while she mutated the same
  worktree); `StdinTexts` re-run on a clean tree: 4 OK. Codex's mutations, one per section, each red.
  **Security review (Opus) on `86b3396`:** two highs, both seen in its own in-process probes: a fence walked
  first is guarded only by the later fence's written spelling, so `[D/o/lnk2/z, D/b/deep]` (`lnk2 -> D/r2`,
  `b -> D/r2/z/s1/s2/s3`, `s3 -> D/elsewhere`) **loads** after three `lstat`s and one `readlink` inside
  `D/r2/z`; and `[D/real/x/y, D/a/lnk/x]` (`lnk -> D/real`, `D/real/x` a link) readlinks the fenced link,
  against rule (b). A medium (looks grow with depth), and lows (the home walk guarded by spellings only;
  control characters in the other messages and in the TODO text).
  **Repeat Verifier (Opus) on `86b3396`: FAIL.** Must-fix: nothing pins the resolved-forms guard that closes
  her (3) (mutant M9 survives every non-tripwire test). Should-fixes: "at most two such looks" is false (4
  looks for `["~/secret", "~/real/a/b/c"]`, the same since fix-up 2); with `follow: ["~"]` a link inside
  another fence's target is read; an R2 list with `follow: ["~"]` loads when home has a second spelling (the
  nesting check compares `/var` with `/private/var`); the R1 home-link pin uses `assertIn` only; the home-link
  case is not one the owner accepted. Closed with teeth: (1), (2), the missing home, the follow checks.
- **Owed:** V-Q31's answer, then its fix-up (with the M9 test and the should-fixes it keeps), the full three
  suites (never beside a Verifier in the same worktree), the repeat Verifier on Opus, the full gate and the land.
  The DECISIONS draft marks the open points "V-Q31".

- **Fix-up 6 (2026-11-20, run `014927-r1`; V-Q31 A):** `e7a0d5c` brief, `40977b8`, `5bd3753` and `db60397` its
  three amendments, `919ef9a` code (Codex). A backstop: every look `refuse_fence_links` makes (the home walk and
  every fence walk, each round's own `lstat` excepted) is recorded, and once the rounds find no link, a look at or
  inside any fence refuses the map with its own message, so no such list loads. Links are followed only inside a
  `follow` folder, inside home or outside it, except the paths the home walk itself looked at (home's own path);
  the folder-identity check and its `stat`s are gone. M9 pinned (the resolved-forms guard), control characters
  shown as `?` in every message and the TODO text, the R1 home-link pin exact
  (`[data, data/me, data, data/me, data/me/secret]`). Exempt tests changed to the new rule: a fence under `/tmp` or
  behind an outside link now needs `follow`; four tests that pinned the removed home `stat` keep their outcome
  assertions. **Planning misses (four passes):** the brief removed the home `stat`s without exempting the four tests
  that count them; it defined home's own path by the configured spelling (`/var/...`) while the walk meets
  `/private/var/...`, and wrote the new tests' `follow` in the configured spelling against the decision's own "real
  path" rule; two test-plumbing tests keyed on the home walk's empty kwargs; and Codex was told to skip the full
  suites, so `Compartments.test_fence_parent_link_and_link_hop_limit` showed only in my run. Codex stopped and
  reported each time.
  **Verified (measured, Python 3.12.14 on Mimi, kernel tripwires run):** documents 14 OK, hardening 40 OK,
  decisions 230 run, 1 error (that test), 1 skip.
  **Security review (Opus) on `919ef9a`:** both earlier highs closed without `follow`; with `follow`, high 1 is
  refused by the backstop and high 2 is refused after a readlink of the other fence's own link (the accepted limit
  below). Mediums: a fence reached through a link into the `/System/Volumes/Data` spelling loads after looks inside a
  fence and is fenced afterwards only by that spelling; a fence written with two leading slashes fences nothing (the
  check predates VF31). Lows: a refusal can name a folder inside another fence; home's-path matching was case-folded.
  **Repeat Verifier (Opus) on `919ef9a`: FAIL.** Must-fix: the backstop compared by parts only, so the firmlink
  spelling loaded (her tested fix: `matches_fence`); high 2 with `follow` reads the fenced link, "must-fix or the
  owner accepts it in writing". Should-fixes: the DECISIONS wording (rule (b), "at or inside", home's own path) and
  the case-folded match. Mutations: all killed by non-tripwire tests. No regressions.
- **Fix-up 7:** `29e93b1` brief, `c8cfb85` code (Codex): the backstop compares with `matches_fence` (her firmlink
  fixture as a test), home's own path matches exactly (NFC, no casefold; a `/VAR` test), the `Compartments` test gets
  `follow`. `47a938b` the decision: **the accepted limit now names the read of the other fence's own link**, and the
  home walk's looks and read along a path through a fenced link. My reading, for the owner to overrule: V-Q31 put
  exactly this case to her ("A fenced link can be read", item 3, the security review's high 2 fixture) before she
  picked A, whose "what stays" includes reading a link; the case is inside a `follow` folder and is always refused.
  Rule (b) is now stated as holding outside that limit. Filed: **VF35** `2xLWsw1K` (the data-volume spelling after
  load) and **VF36** `CZf2Szeh` (the `//` anchor), both To Do, both predating VF31.
  **Repeat Verifier (Opus) on `47a938b`: PASS.** Must-fix 1 fixed (her fixture refused; fix-up 6 loaded it). She
  agrees the decision now states must-fix 2 truthfully and with the reading of V-Q31 above. Both mutations killed by
  non-tripwire tests (each the only failure in 76). No regressions: plain fences, a followed link inside home, a
  missing home, a `/var/...` fence with home under `/var` and a home that is a link all load; NFC and NFD spellings
  of a home link load. Should-fixes, taken into the decision and VF35, not into code: a fence written in the
  data-volume spelling still fails open after looks (the match is one way; VF35 widened); a fence whose name
  begins another's (`real/f` beside `real/f2`) is refused with a false "looked inside" message in a list that also
  follows a link, fail-closed (fix-up 6 loaded that list); the firmlink and `/VAR` tests skip off macOS.
  **Verified at `c8cfb85` (measured, Python 3.12.14 on Mimi, kernel tripwires run):** decisions 232 OK (1 skip,
  the case-folding volume), documents 14 OK, hardening 40 OK. The security review ran on fix-up 6 (`919ef9a`);
  fix-up 7's three changed code lines were reviewed by the Verifier's pass, not by a second security review.

## VF30: `pending --compartment` refuses an unknown name, and keeps compartments apart (2026-11-19, lane: V1)

- **Status: landed** on `main` at `9c1ed52` (2026-11-19, `ci-local.sh` all passed); the private half merged as ai-personas PR #43 (`9cd5936`). Branch `lane-v1/VF30` (removed): `c7f32eb` brief, `e28eb6e` tests, `cc20fb9` code,
  `98c0a78` fix-up 1 brief, `063cf1c` fix-up 1, `d0523d7` record, `9702d3b` fix-up 2 brief, `532ded8` fix-up 2,
  then this record. Private half: ai-personas `lane-v1/VF30` `7ece0b1`
  (local), one expectation in the private member's seen-file test.
- **What it does:** (1) an unknown `--compartment` exits 2 and names the configured compartments (`p:<project>` still
  allowed, by the same pattern the map uses for routes); (2) with a map, `seen.json` entries are `[compartment, id]`,
  and a bare string from an older file still counts as seen everywhere; without a map the file is byte-identical;
  (3) a queue item is labelled by its logical folder: a hub child by its name (the hub's rule), any other folder by
  its resolved parent plus its own name; a folder linking into a fence is labelled `fenced`; (4) `live_record` keeps a
  live line's compartment, so `similar --compartment` sees live answers.
- **Decided at pickup** (the spec allowed either): label by the logical path rather than refuse the link, which keeps
  the linked-`queue.md` behaviour `e2ac948` pinned.
- **Who built it:** Codex, from the brief and fix-up 1. It widened the brief's path rule on its own when case (d)
  failed, which opened the medium below.
- **Reviews:** security review (Opus) on `cc20fb9`: one medium, a declared folder that is itself a link no longer
  matched a queue inside it, so a scoped run for another compartment printed it (reproduced); one low, the labeller
  could stat through a link swapped into a fence; both fixed in fix-up 1, red first. Two lows accepted: a hub child
  linking into another compartment's folder is labelled by its name (anyone who can make that link can also write
  the hub's queue text directly); the exit-2 message lists compartment names (the spec asks for it). Verifier
  (Fable) on `cc20fb9`: below.
- **Verified:** red first per case (Codex's runs); Python 3.12: decisions 147 OK (2 skipped), hardening 40 OK,
  sources 15 OK, extra sources 34 OK. The private member's suite against this branch: only the seen-file expectation changes
  (the private half); `test_real_member_folder_routing` and `test_real_member_routing_uses_temporary_home` fail on
  voice `main` `5b3999d` too, not this change.
- **Verifier (Fable) on `cc20fb9` + fix-up 1: PASS-WITH-SHOULD-FIX.** Her must-fix (a declared folder that is a link)
  was fix-up 1. Should-fixes taken in fix-up 2 (Codex, from the brief): (S2) a linked queue folder under a queues folder
  that is not a hub is labelled where it sits, **decided** (as the hub rule and a linked `queue.md` on `main`; the fence,
  not compartments, is the hard boundary), and pinned by a test; (S3, N5) with no map the seen file is read and written as
  `main` did, `[compartment, id]` entries kept untouched and never counted; (N6) a deeply nested seen file is "not
  readable"; (N8) an item labelled `fenced` never prints; (S4) mutants killed: `fullmatch`→`match`, the refusal moved
  after the seen read, each clause of the `follow_last=False` fence check, `fold` and `not blocked` in the hub check (the
  last only through a mocked `safe_resolve`); the fenced-root check in `queue_compartment` is equivalent (the next check
  refuses the same path) and stays as a guard; the probe spies wrap `lstat` and `stat` and compare both the fence's
  absolute and real path. (N7) filed as VF32 (`dB8DhEFM`): live records and the compartment's own `personal` filter.
- **Security review (Opus) on fix-up 2:** no high or medium. Two lows accepted: with no map a malformed list entry
  (`["a","b","c"]`) is now kept, so a map added later makes `pending` exit 1 "not readable" until the file is fixed
  (fails closed, nothing hidden; `main` crashed on it); the logical label lets a folder link in `work`'s queues show
  `client`'s question to `work`, which `main` already allowed with a file link, so it adds nothing; if compartments
  ever become a hard boundary, both link forms close together.
- **Verified (fix-up 2):** Codex's red runs and mutants (restored with `cp`, checked with `cmp`); Python 3.12.14:
  decisions 156 OK (2 skipped), hardening 40 OK, sources 15 OK, extra sources 34 OK; the security review re-ran
  decisions 156 OK. The private member's suite against `532ded8`: 48 of 50 pass; the 2 failures are the ones on `main`
  (now VF33, `AYP1n9LU`).
- **Repeat Verifier (Opus) on `532ded8`: PASS**, no must-fix or should-fix. She re-ran the mutants: each is killed but the
  fenced-root return, which survives as an equivalent; `not blocked` dies only in the mocked test (equivalent on real input, in her reading); the RecursionError and
  no-map-pairs mutants and her `sandbox-exec` probe were not run (stopped for the land window; the tests read as
  covering them). Notes: a queues *root* that is a link is labelled by its target, a queue *folder* by where it sits;
  fix-up 1's narrow race (the fallback's `is_dir`/`.git` calls after the swap check) is unchanged.
- **Owed:** nothing; both were done on 2026-11-20 (run `191638-r1`).

## PE3.3v: voice gets a full check on `main` after lands, and a release reads the green ref (2026-11-18, lane: V1)

- **Status:** built and verified on `lane-v1/PE3.3v` (rebased on `main` this run): `d3f6e76` brief, `e89ff28`
  tests, `e5620d2` scripts, `140ad78`/`c60eb9c` fix-up 1, `1518d1a`/`8d5d850` fix-up 2, `e2ba7fd`/`0d4b992`
  fix-up 3, `beaa15c`/`f9399de` fix-up 4, `027a86f`/`3f2d0c4` fix-up 5, `66e0f3e`/`a002ca1` fix-up 6, then this record.
- **What it does:** `scripts/verify-main.sh` runs the full gate (`bash scripts/ci-local.sh`, or the command after
  `--`) in a scratch worktree at the remote's `main`, for every land since the last green as one batch. A pass moves
  `refs/green/main` on the remote (leased, atomic) and clears a freeze `main` contains. A red is rerun once; a
  second red pushes `refs/green/frozen` and names the culprit (exit 5) or the range on the first-parent line
  (exit 6). Exit 0 also for green current, covered, or already running; 1 for nothing judged. `main` is fetched by
  its full ref and re-read just before either push, so a rewind during the check changes nothing. One run at a
  time per clone (a symlink lock holding the pid; a pid whose command isn't this script is stale); a killed run's
  scratch worktree is swept by the next. `scripts/release-check.sh <commit>` refuses while frozen, with no green,
  with a green off `main`, or for a commit not at or behind green.
- **Decided at pickup** (the PE3.3v spec entry): the green ref lives on `origin` as `refs/green/main` (plus
  `refs/green/frozen`), not through `flightdeck coord verify`, whose claim commit voice's root guard refuses and
  which would publish session metadata. The nightly scheduler lives outside this repo.
- **Who built it:** Codex, from the brief and five fix-up briefs. Its sandbox denies `ps`, so the live-holder cases
  ran here.
- **Reviews:** security review on the first build: three lows → fix-up 2. Verifier (Fable) on `676cb63`: FAIL, a
  `main` rewound mid-check got green on a commit off `main` (reproduced), plus should-fixes (a vacuous literal-argv
  test, untested lock ownership, freeze and merge cases, a freeze left on the green-current path, a reused pid, a
  killed run's scratch) → fix-up 3; `ps | grep -q` under `pipefail` → fix-up 4. Repeat Verifier (Opus) on
  `f9399de`: FAIL, `ps` cut to `$COLUMNS` on Linux reads a live run as stale (reproduced in Debian), plus four
  should-fixes. Security review (Opus) on `f9399de`: one medium (a remote tag `main` left the tracking ref stale,
  reproduced end to end), one low (the sweep could follow a symlinked scratch parent) → fix-up 5 (`ps -ww`, no
  `kill -0`, explicit refspecs, a symlink and owner check, two messages). Repeat Verifier (Opus) on `3f2d0c4`: PASS
  (the `ps -ww` fix checked in Debian with `COLUMNS=10`; the tag case caught with the old fetch put back), one
  fail-safe should-fix: the freeze-moved check pre-empted a real "covered" → fix-up 6 (19 lines, the pass holds).
- **Not changed, recorded:** a rewind in the seconds between the re-fetch and the push is not caught; the suite's
  symlink case passes with or without the sweep's symlink guard (it doesn't rebuild the reviewer's setup); the
  `COLUMNS` case can only fail on Linux.
- **Verified:** red first per case; mutants killed: both `still_on_main` calls dropped, a plain `--force` on the
  freeze push, the short-name fetch put back, the freeze-moved check back before covered, plus Codex's by-hand removal of the stale-lock recheck;
  `bash tests/verify_main_test.sh` (also under `/bin/bash` 3.2), `bash tests/ci_local_test.sh`, shellcheck clean;
  the full `scripts/ci-local.sh` at the land.

## VF27: the crew routing time guards measure CPU time (2026-11-18, lane: V1)

- **Status:** built and verified on `lane-v1/VF27`: `705b06d` brief (with fix-up 1), `03a5953` the test change,
  `769b483` this record, `23b266a` fix-up 2 brief, `d6fc63c` fix-up 2, then this record's update. Test-only: gated
  per V-Q19.
- **What it does:** `Compartments.test_hub_routing_megabyte_strings_are_linear` and
  `test_hub_distinct_megabyte_names_with_two_fences` in `tests/crew_decisions_test.py` time CPU time
  (`ITIMER_PROF`/`SIGPROF`, `time.process_time()`) in place of the wall clock, so a busy Mac doesn't fail them.
  The megabyte-strings bound stays 2 s; the distinct-names bound is now 15 s of CPU.
- **Fix-up 2:** the first land (08:0x EST) went red, nothing pushed, on another load race in the same file:
  `Core.test_core_import_agent_pty_refused_before_any_open` (from `520ab42`) writes `y` to the pty after the child
  has already refused and exited, and macOS fails that write with EIO. The write now ignores EIO only; the exit-code
  and message assertions are unchanged. Red first: a 1.5 s sleep before the write failed all four subtests with
  `Errno 5`; with the fix and the sleep, it passed (run here and by Codex).
- **Planning miss:** the card said "same bounds". On Mimi at load 13 to 22 the distinct-names call takes 5.1 to
  5.3 s of CPU time (`process_time()`, measured with the timer lifted): the scheduler runs it on the efficiency
  cores (4 performance, 6 efficiency), and the work is linear but costs about 0.15 ms per distinct name (a profile
  shows `getcwd` and `pathlib` parsing per name in `hub_project_compartment`). Fix-up 1 set 15 s.
- **Who built it:** Codex, from the brief and its two fix-ups. `scripts/crew_mail.py` and
  `tests/crew_extra_sources_test.py` keep `ITIMER_REAL`: that is the product's wall-clock budget and its test, not a
  speed guard.
- **Verified:** red first: both tests run alone on `main` `e2ac948` at load 22 failed (the 4 s guard fired after
  2.1 s of CPU). Green: the two tests run alone at load 12.6 passed (`Ran 2 tests`, `OK`). Mutant: folding the whole
  prefix before each match again (the quadratic matcher `3df19b5` replaced) failed both guards ("exceeded 2 seconds
  of CPU time", "exceeded 15 seconds of CPU time"), restored with `cmp`. That mutant's distinct-names cost scales
  quadratically (0.42, 1.49 and 4.71 s of CPU at 1,500, 3,000 and 6,000 names), about 2 minutes at 30,000.
- **Reviews:** security review sub-task: no findings; one low noted and accepted (a CPU timer doesn't stop a hang
  that blocks without using CPU; this path is CPU-bound). Verifier: not required (test-only, no trigger path).
- **Not verified:** a Mac with only performance cores, or an idle one; the bound's margin there is larger.
- **Left:** the per-name cost in `hub_project_compartment` (`os.getcwd()` and `lexical_fences` per distinct name)
  could be hoisted; no card, since real histories name few hub projects.

## PB8.9e1: send this computer's history, the engine, the CLI and the app commands (2026-11-17, lane: V1)

- **Status:** built and verified on `lane-v1/PB8.9e1`: `c9f6809` brief, `d0691f8` brief amended (a unique file
  name needs no random source), `5acbab5` the build (committed as work in progress with two red socket tests; the
  branch was already pushed, so its subject stays), `71a686b` fix-up 1 brief, `3e71261` fix-up 1, `4c2cefc` fix-up 2
  brief, `8f48331` fix-up 3 brief, `350161b` fix-ups 2 and 3, `9f2b6b5` fix-up 4 brief, `1806cc4` fix-up 4,
  `cb922bf` fix-up 5 brief, `297dedf` fix-up 5, `ad174c9` fix-up 6 brief, `2ffd8ef` fix-up 6, `81f95f3` fix-up 6's
  doc comment, then this record.
- **What it does:** a member computer sends its read Claude Code history (`decisions-claude-code.jsonl`) to the
  computer that builds the assistant, over Radio's `send`, by the fleet founder's id; a pending copy (0600) stays
  until Radio answers with the size, and `last-sent.json` keeps when, to whom and how many bytes. The build computer
  takes each delivery (`deliveries`, paged 500 at a time from a saved cursor) into `decisions-from-<first 16 hex of
  the sender's key>.jsonl`: new ids only, never shrunk, the build computer's filters re-run, every record held to
  exactly the shape Voice's own history reader writes (`mine::check_record`: its keys, types, id form and context
  length, a project of at most 255 bytes and a message text of at most 4000 characters, with a drift test against
  the writer), a record whose line is over 16 KiB skipped on its own, at most 256 MiB per computer. A bad delivery
  (name, key, link, non-regular, over 64 MiB, bad shape) is deleted and passed; an I/O fault leaves it for the next
  take. `voice radio send|take|history <slug>` and the app commands `radio_send_history`, `radio_take_deliveries`,
  `radio_history_status`; no screen yet (PB8.9e2).
- **Decided at pickup** (in `.ai/DECISIONS.md`): the build computer is the one accepted founder (no `invited_by`);
  a peer file is keyed by the delivery's authenticated key, never its name; another computer's name is shown only
  through `radio::shown`.
- **Who built it:** Codex, from the brief and six fix-up briefs. Its sandbox can't open sockets, so the fake-Radio
  tests ran here.
- **Reviews:** my review of the first build: the two red tests were test-side (a canonical `/private/tmp` path; a
  68-character invented key), plus four findings (a delivered record with no `kind` would break the build's merge;
  a panicking sort; unscreened names; the last send's size lost) → fix-up 1. Security review (Opus) on `3e71261`:
  PASS WITH FIXES, one medium (the peer file had no ceiling) and four lows (an I/O fault discarded a delivery;
  unbounded recursion deleting a folder; Radio's ids restarting is not covered; the "0700" wording) → fix-up 2.
  Verifier (Fable) on `3e71261`: PASS WITH FIXES, must-fix: a delivered question missing a held-out key passed
  `merge` and broke `split` in every build; two rules no test pinned (timestamp, the 64-hex key) → fix-up 2 with
  four more tests, lowercase keys, and the CLI's date form. A delivered question's options read as distil reads
  them → fix-up 3. Repeat Verifier (Opus) on `350161b`: FAIL, four more records the take kept that a later build
  step refused → fix-up 4: one schema check beside the writer, and a failed read judged by what the file is (a
  no-follow `fstatat`). Repeat Verifier (Opus) on `1806cc4`: FAIL, the shape holds but one huge delivered record
  (a 9 MiB `context`, say) went past the provider's prompt limit in every later build, for good → fix-up 5: the
  writer's id form and 300-character context in `check_record`, and a record over one build part (`PART_BYTES`)
  skipped on its own. Repeat Verifier
  (Opus) on `297dedf`: FAIL, the label prompt was closed but distil (a 390 KB `project`) and the backtest (30 big
  held-out questions) could still end every build with records under one part → fix-up 6: the writer's two missing
  limits (`project` ≤ 255 bytes, message `text` ≤ 4000 characters, one const with `own_message`) and a 16 KiB limit
  per delivered record, sized so a full backtest batch (40 × 7 records) stays under the provider's 8 MiB, pinned by a
  test on the real consts. Security review (Sonnet) on `2ffd8ef`: no findings. Repeat Verifier (Opus) on `2ffd8ef`:
  PASS, every batching step worked with the real consts (backtest about 4.6 MB of 8 MiB; labels, distil rows, system
  prompts bounded), one should-fix (`fold`'s doc comment still named one build part) → `81f95f3`.
- **Not changed, recorded:** a delivery name outside Radio's character set is counted refused but left in place
  (unreachable with a conforming Radio, no path built from it); the state lock is held across Radio's send (up to
  its 150-second wait); if Radio's delivery ids ever restarted lower, those deliveries would wait in `deliveries/`
  until Forget (in the threat model as not covered); a peer can copy a real record id from the build computer's
  interview or live files, and the merge keeps the first copy it reads (peer files sort first), which predates this
  slice; folding a 256 MiB peer file parses it whole in memory.
- **Verified:** red first on every rule; 6 mutations on fix-up 6 caught (each check dropped, each `>` to `>=`, the
  skip put back to `PART_BYTES`), with `cp` and `cmp`; `cargo fmt --check`; `cargo clippy --workspace --all-targets
  --locked -- -D warnings`; `cargo test --locked -p voice-ingest --lib` (64 passed); `cargo test --locked -p voice-api
  --lib sending` outside Codex's sandbox (51 passed, the 7 fake-Radio socket tests included); the full
  `scripts/ci-local.sh` at the land.
- **Not verified:** a live Radio between two computers (PB8.9's phase 4 is attended); a full build after a real
  delivery (the merge-then-split test stands in for it).
- **History edited before the land (V1, run `132144-r1`):** the first land's full gate passed, then its secret scan
  refused the push: the wip commit's fake Radio key in `builder/cli/tests/radio.rs` (a repeated
  `abcdef0123456789`, invented) matched gitleaks' `generic-api-key`. Fix-up 1 had already replaced it with
  `"ab".repeat(32)`; the wip commit now carries that line too, so the fake key never reaches `main`. The final tree
  is byte-identical to the verified one (`git diff` empty), `git range-diff` shows only the wip commit and fix-up 1
  changed, and gitleaks finds nothing in the range. The hashes above are the rewritten ones.
- **Skills Review:** ✅ tdd-skill (red first; the Verifier's surviving mutations became tests) · ✅
  security-and-hardening (untrusted deliveries: shape, size, links, ceiling; names screened) · ✅
  source-driven-development (Radio's `send`, `deliveries`, `computer_list` read in `CONTRACT.md` at the pinned tag)
  · ✅ plain-language (fixed sentences say what to do next) · ⚠️ code-quality: fix-ups 1 to 3 checked a delivered
  record consumer by consumer and missed some; fix-up 4 held it to the writer's schema, and fix-up 5 added the
  writer's sizes, and fix-up 6 sized the record from every step that batches records. An untrusted record copy of a file we write is checked against the writer: its keys, types and
  its limits, from the start.

## PB8.9d2: add another computer, the screens (2026-11-17, lane: V1)

- **Status:** built and verified on `lane-v1/PB8.9d2`: `d8103cb` brief, `d02cc1e` the change, `def2098` threat
  model and fix-up 1 brief, `72cdc0b` fix-up 1, `eca61c1` fix-up 2 (with its brief and a threat-model line), then
  this record.
- **What it does:** a *Your other computers* card on the Save step (`builder/ui/src/screens/OtherComputers.vue`).
  On mount it asks only for the save options, to learn the role; Radio is asked nothing until a click. On the
  computer that builds the assistant: *Add another computer* reads (and, if needed, starts) Radio and shows this
  computer's VPN address, with a field to set or change it; *Make a join code* shows the code, *Copy*, when it stops
  working, and the steps on the other computer; the recovery-key sentence stays for the card's life whenever Radio
  made one, also after a failed invite. On a member computer: *Link this computer*, the address, a name prefilled
  once with this computer's own name, the pasted code and *Join*; each refusal shows whole and both fields keep
  their text; a join clears the code. The words say linking doesn't teach the assistant yet (that is PB8.9e).
- **Engine change:** `LinkAddress` carries `computer_name`, filled only by the two app commands
  (`voice_save::computer::name()`); the app's address read now starts Radio first (`started_address`), as setting an
  address, inviting and joining already did. The CLI is unchanged.
- **Who built it:** Codex, from the brief and two fix-up briefs. Its sandbox can't open sockets, so the Rust pairing
  tests ran here.
- **Reviews:** security review (Opus) PASS WITH FIXES, one low: the threat model didn't name the window and
  clipboard copies of a join code (fixed in `.ai/SECURITY.md`). Verifier (Fable) on `d02cc1e`: PASS WITH FIXES, one
  must-fix (with Radio stopped the card was a dead end) and seven should-fixes → fix-up 1, except the naming dead end
  after a join whose name failed to save, filed as VF26 `2D0ue7bV` (Backlog, blocked by this card). Repeat Verifier
  (Opus) on `72cdc0b`: PASS WITH FIXES, one should-fix (the recovery sentence read twice) and a threat-model nit (an
  action can install Radio, a development build with its build folder's `voice`) → fix-up 2.
- **Verified:** red first; UI vitest 694 passed, `vue-tsc` clean; `cargo test -p voice-api --lib -- pairing radio`
  53 passed; `cargo clippy -p voice-api --all-targets -D warnings`, `cargo fmt --check` and
  `cargo check --workspace --all-targets` clean; the regenerated `LinkAddress.ts` is stable under `cargo test`.
  Mutations: Codex's 8 + 39 + 1, the Verifiers' 4 on copies, and mine (dropping Radio's start before the read), all
  killed.
- **Not verified:** the running app, a real Radio pairing two computers, `navigator.clipboard` in the app's
  WebView, a screen reader, and Radio's install branch from the card's first click (the test covers a running
  Radio only). Walk owed (lane-v.md `## Walks owed`).

## PB8.9d1: add another computer, the engine, the CLI and the app commands (2026-11-17, lane: V1)

- **Status:** built and verified on `lane-v1/PB8.9d1`: `3d75d4c` brief, `d6ba93a` the change, `9e0b2bd` fix-up 1
  brief, `1a4e850` fix-up 1, `a0698d0` fix-up 2 (with its brief), `099a446` fix-up 3 (with its brief), `ee4ce19` this record and fix-up 4's brief,
  then fix-up 4.
- **Why split:** PB8.9d (plan step 2.2) was split at pickup, as PB8.9b was: the engine, CLI and app commands here;
  the screens in PB8.9d2, on top of the five app commands. PB8.9e waits on both.
- **What it does:** `voice radio address [<ip>]` shows or sets this computer's VPN address (Radio's link address;
  setting replaces the one of the same family, and an address Radio would refuse is refused before anything is
  removed). On the computer that builds an assistant, `voice radio invite <slug>` starts Radio if it isn't running,
  needs an address, registers Voice, sets `~/.claude/state/<slug>/deliveries/` as Voice's delivery folder (Radio
  makes it, 0700; one assistant per computer), makes the fleet `voice` once (saying where Radio put the recovery
  key, even when the code then fails), and prints a one-time join code. On a member computer, `voice radio join
  <slug> --name <name>` reads the code from standard input (echo off at a terminal), checks its shape, joins, and
  puts the computer's name in Voice's section of Radio's signed record; none of Voice's own files are written
  before Radio accepts the code, and each of Radio's join refusals has a plain sentence. `voice radio name` names
  it again. App commands `radio_link_address`, `radio_set_link_address`, `radio_invite`, `radio_join`, `radio_name`.
- **Decisions made at pickup** (in the brief and `.ai/DECISIONS.md`): the computer's name travels in Voice's Radio
  section (`resign`), since Radio's own name is the host name and has no rename op; the fleet's name is `voice`; a
  second assistant can't take deliveries on the same computer (Radio keeps one folder per app); the person types
  the VPN address (no detection).
- **Who built it:** Codex, from the brief and three fix-up briefs. Its sandbox can't open sockets or reach the
  network, so every check below was run here.
- **Reviews:** Claude's review → fix-up 1 (Radio started before setting an address; refuse what Radio refuses before
  removing the old address; the missing-home sentence). Security review (Opus): PASS WITH FIXES, three lows → fix-up
  2 (the threat model's join claim and every join-code copy that isn't zeroed; the name sentence matches its check).
  Verifier (Fable): PASS WITH FIXES, one must-fix (a refusal after `fleet_init` lost the recovery key's path for
  good) and three should-fixes → fix-up 3. Repeat Verifier (Opus) on `099a446`: PASS WITH FIXES, every finding fixed, one should-fix left (`voice radio
  invite` exited before printing the recovery line when it couldn't read the code's expiry time) → fix-up 4, its own
  two tests green.
- **Verified:** red first; `cargo test -p voice-api --lib -- pairing radio` 52 passed and `-p voice-cli --test
  radio` 8 on `099a446`; the whole `voice-api` and `voice-cli` suites passed on `a0698d0`; workspace clippy
  `-D warnings` and fmt clean; UI vitest 663 passed and `vue-tsc` clean (vitest caught the example name `Office
  Mac`: Voice's words fit any computer). Seven mutations, all killed: the member-role check, the code-shape check,
  naming before the join, starting Radio before setting an address, the link-local refusal, the recovery notice
  after a failure, the not-linked sentence.
- **Not verified:** a real Radio pairing two computers (the tests use a fake Radio on a scratch socket); that is
  PB8.9d2's walk and plan Phase 2's own check. No screen uses any of this yet.

## VO16.6b1: Voice pins Radio v0.3.0, and the threat model says what that Radio runs (2026-11-17, lane: V1)

- **Status:** built, verified, landing from `lane-v1/VO16.6b1` (pushed): `b53220d` brief, `f88439a` the pin,
  `fbe87a5` fix-up 1 brief, `d551036` fix-up 1, `c3773d5` fix-up 2 brief, `d79bfa1` fix-up 2, this record.
- **Why:** VO16.6b (Voice's panels become Radio deliberations) was split at pickup. The pin to Radio v0.3.0, the
  release that carries deliberations, needs no decision and every later step needs it; the panel half (VO16.6b2)
  waits on V-Q27 (whether panels need Radio running, and three gaps between Voice's panel runner and Radio's four
  deliberation ops).
- **What:** `radio-client` and both `radio-panels` lines move to `tag = "v0.3.0"`; `Cargo.lock` moves only those
  two packages, both to `09f499a`. `builder/install/radio-release.txt` ships v0.3.0 with the release's two SHA-256s.
  `radio-panels` is byte-identical between the tags; `radio-client` adds the deliberation types and protocol minor
  11, so `hello` now refuses a daemon below 1.11 (Voice installs its bundled copy, newer wins, on every start).
  `TOO_OLD` says the daemon is older than this Voice and points at `voice radio install`. The missing-op test drops a
  link op by name: `OPS` now ends with `deliberation_result`, so dropping the last op tested nothing.
- **Fix-up 1 (from the security review and the Verifier):** Radio v0.3.0 is the first release whose daemon runs an
  app's recorded handler: its `message` op hands up to 8 KiB from an accepted fleet computer to
  `[voice, "message"]` on stdin. Voice has no `message` command, so `voice` exits 2 with nothing printed or written;
  a new CLI test pins that, and `.ai/SECURITY.md`'s three Radio rows now say what runs, the new floor and the pin.
  The slice that first gives `voice` a `message` command owes its input contract. The first brief had kept
  `SECURITY.md` out of scope; that was the reviewer's mistake.
- **Independent check of the release (SECURITY.md's pin rule):** rebuilt v0.3.0 from its tag in a throwaway clone
  with Radio's own `scripts/release.sh` (`git clone ~/projects/radio <tmp>`, then `bash scripts/release.sh v0.3.0` there, no `--publish`; it built at `09f499a`), then extracted only `<name>/radio` from each tarball, the release's (`gh release download v0.3.0`) and the rebuild's, and compared them with `shasum -a 256` and `cmp`: both `radio` binaries are byte-identical to the release's
  (arm64 `e2730f5a6c423e92326bdb26b01dcd3f1aa93bcb176482e44c1a06d813a17921`, x86_64 `22dfcdf741fc6ff6f7293ca9ad5c801c7f287008e35ee531d492bffb384e1c9b`); the tarballs differ only in packing. `fetch-radio.sh` at the new
  pin fetched and checked both tarballs; the universal binary carries `0.3.0`, signed ad hoc as `ai.awna.radio`, no
  quarantine flag.
- **Who built it:** Codex, from the brief and fix-up 1; V1 re-ran the socket tests her sandbox refuses, and renamed
  the new test (its first name claimed it saw stdin unread, which it can't observe).
- **Verified:** red first (the new minor-10 case passed `hello` against the v0.2.0 pin; fix-up 1's test failed with a
  temporary `message` command). Green: `cargo test -p voice-api` 241 and every voice-panel-runner suite,
  `-p voice-cli --test radio` 4, `-p voice-api radio::` 27 after fix-up 2, fmt, clippy. Mutations killed: the floor at 8, the floor off by one, the minor check
  removed, a link op skipped.
- **Security review (sub-agent, Opus):** MEDIUM, the stale threat model for the handler run (fixed in fix-up 1);
  LOW, no independent check of the tarballs (done, above); LOW, row 59's tag (fixed).
- **Verifier (Fable, first pass, at `f88439a`):** PASS WITH FIXES: the same `SECURITY.md` must-fixes and the
  `TOO_OLD` should-fix, all taken in fix-up 1. **Repeat (Opus, at `d551036`):** PASS WITH FIXES: the must-fixes closed (she ran `voice message` under `env -i` from `/` with a scratch HOME: exit 2, nothing on stdout, HOME empty; two mutations of her own, a printing and a writing `message` command, both killed; the release-side binary hashes matched). Must-fix: this record, which row 57 points to. Should-fixes, both taken in fix-up 2 (about 20 lines in files she saw): a major-2 `hello` now gets `OTHER_MAJOR`, not `TOO_OLD` (red first: the new test failed against fix-up 1's code), and the CLI test asserts exit 2.
- **Dependency intake:** an upgrade of two pinned git dependencies from our own org's public MIT repo, pinned by
  commit in the lock, no new transitive package, no build script or proc-macro or `unsafe` added (security review).
- **Not verified:** Radio's install upgrading a live 0.2.0 daemon to 0.3.0 on a real Mac (contract read, not run);
  `build-mac-app.sh` end to end (the full gate runs its test).

## VF22: the universal Mac build works on a case-insensitive disk (2026-11-16, lane: V1)

- **Why:** PB8.9c1's delta Verifier (should-fix 1): `scripts/build-mac-app.sh --universal` wrote the joined `voice`
  command to `$staging/voice`, the same path as the `$staging/Voice` package folder on a stock Mac's
  case-insensitive disk, so `lipo` failed (`errno=21`) and no universal build could finish.
- **What:** the joined command goes to `$staging/cli/voice` (its own folder, still under the build's cleanup
  trap); the single-architecture path is unchanged. `tests/build_mac_app_test.sh` runs the whole build script in
  a scratch git copy with stand-ins for `cargo`, `pnpm`, `rustup` and `curl` (each makes a real Mach-O with `cc`),
  one architecture and universal, and checks the zip: the app, `voice` and `radio` for every architecture,
  `install.sh`, Radio's licence, tracked files unchanged. `scripts/ci-local.sh` runs and shellchecks it. Brief:
  `plans/briefs/VF22-universal-build-case-insensitive.md`.
- **Who built it:** Claude-direct (Codex at its usage limit until 2026-11-18).
- **Verified:** red first on the old script (`lipo: open() failed, errno=21`), green after the fix, red again
  on the old script with the final test. Mutations on `cp` copies, restored and `cmp`-checked: joining one
  architecture fails the build's own check; dropping Radio's licence fails the test. shellcheck clean.
  Security review (sub-agent): PASS, two INFOs; the second taken (the build in the test sees only the stand-ins
  and system tools). Verifier: not required by the card.
- **Gate fix-up (V1, 2026-11-17, Codex):** PE2.4v rewrote `scripts/ci-local.sh` before this landed, so the rebase
  dropped the two old lines. The build test is now in `shell_suites` and the shellcheck line, and the touched tier
  picks it for every file it copies in (`builder/install/*`, `scripts/fetch-radio.sh`, `scripts/build-mac-app.sh`,
  the test itself); the self-test expects each. The drift guard's shell read finder stops only at a quote or `$`,
  so `How to install.txt` is read whole (every other test yields the same reads, checked old against new), and the
  build test names its scratch copy `work`, since the guard reads `$here` and `$repo` as the real repository. A
  first Codex pass sniffed test text instead and lost `ci_local_test`'s read of `scripts/ci-local.sh`; replaced
  (fix-up 2). Mutations, all killed: `builder/install/*` or `scripts/build-mac-app.sh` not picking the build test,
  the finder stopping at spaces. `bash tests/ci_local_test.sh`, the build test and shellcheck pass.
- **Fix-up 3:** the scratch repository's `git init` and commit ignore a contributor's global hooks, signing and
  template (`-c` guards, as `ci_local_test.sh` does): under such a config the old test exits 1, the new passes.
- **Security review of the fix-up (sub-agent):** no HIGH or MEDIUM. LOW: an unclosed quote in a test's text gives
  a junk read the guard fails on (safe); off a Mac the build test skips. **Verifier (Fable, first pass on this
  branch, at `2cf5468`):** PASS. Should-fix taken (fix-up 3). Notes left: the skip probe uses `command -v cc` and
  `lipo`, which exist as shims without the Command Line Tools (`xcrun -f cc` would be truer); the Radio fixtures use
  the caller's `cc`; the test checks the script, not the real `tauri.conf.json` or Radio pin.
- **Not verified:** a run on a case-sensitive disk; a real cargo and Tauri universal build. Lands on the full
  `ci-local.sh` (it changes the gate, so the touched tier falls back to the full gate).

## VF25: the `voice` Voice hands to Radio is the checked one, never a link (2026-11-17, lane: V1)

- **Status: built, not landed.** Branch `lane-v1/VF25` (pushed), stacked on `lane-v1/VF23`: `d0b9fec` brief,
  `8f4e22e` code, fix-up 1 brief and `d70b666` fix-up 1, this record. It lands with VF23 in one full-gate land from
  this branch.
- **Why:** filed from VF23's Verifier (note 4). `shipped_cli` returns `<the program's folder>/voice` unresolved when
  the program isn't `voice` (the app's is `voice-app`). `lasting` checked that path's canonical target, but Voice
  wrote, handed Radio and ran the `radio` beside the unresolved path, so a linked `voice` left the folder it really
  used unchecked. A folder named `voice` passed too.
- **What:** `lasting` refuses anything but a plain file at the command's path (`symlink_metadata`, before
  `canonicalize`; a missing path is still an `Io` error), and returns the canonical path it checked;
  `shipped_lasting_cli` and the SKILL.md word use that path in a release build (fix-up 1, closing the Verifier's race
  between the two lookups). `.ai/SECURITY.md` says both.
- **Who built it:** Codex, from the brief and fix-up 1; V1 re-ran the socket tests her sandbox refuses.
- **Verified:** red first (the link assertion failed before the change; fix-up 1's test failed to compile against
  `lasting` returning `()`). Green: `cargo test -p voice-core cli_command` 22 passed, `cargo test -p voice-api radio`
  24 passed, fmt, clippy on both crates. Mutations by `mutate-check.sh`, all killed: the check dropped, a folder let
  through, a link let through, `lasting` returning the given path, the word built from the given path.
- **Security review (sub-agent):** no HIGH or MEDIUM. LOW: the race between the type check and `canonicalize` (closed
  by fix-up 1); the new test is macOS-only, like its neighbours.
- **Verifier (Fable, first pass, at `8f4e22e`):** PASS. Should-fix, the two-lookup race (she measured 361 hits in
  200,000 tries against a flipper): fixed in fix-up 1 (34 added lines in files she saw). Notes: the brief says Radio
  refuses a linked handler, but `validate_handler` canonicalizes first and records the target, so the real exposure
  was the `radio` run and the SKILL.md word; a dangling `voice` link is now `CLI_PLACE` instead of an `Io` error.
  Out of scope, noted: `builder/api/src/history.rs` uses `shipped_cli()` with no lasting check (the reader program).
- **Not verified:** the release-build path end to end (tests run a debug build, which skips the rule; the rule's
  functions are tested directly). The full gate runs at the land.

## VF23: the lasting-place rule refuses a group-writable folder, as Radio does (2026-11-17, lane: V1)

- **Status: built, not landed.** Branch `lane-v1/VF23` (pushed): `53c8be8` brief, `c5b5679` code, `7b4e257` fix-up 1
  brief, `201afad` fix-up 1, this record. **Owed:** the full `ci-local.sh` land (V-Q26 A), after PE2.4v's land frees
  the lock.
- **Why:** filed from VO16.6a's security review (low). `builder/core/src/cli_command.rs` `lasting` passed a command or
  folder writable by its group, whatever the group, and every local Mac account is in `staff`. Radio's own handler
  check (`crates/radio/src/install.rs`, `handler_folder_safe` and `validate_handler`) refuses that.
- **What:** `command_safe` (the command may not be writable by group or others, `0o022`), `folder_safe` (a folder may
  be group-writable only when its group is wheel (0) or admin (80), as `/Applications` is; never world-writable,
  sticky or not, stricter than Radio) and `place_safe` (which rule a path gets), all pure; `lasting` uses `place_safe`
  per path. `.ai/SECURITY.md` drops the "a folder writable by its group is allowed" limit and says the rule in its
  paragraph and the Radio row.
- **Who built it:** Codex, from the two briefs. Her sandbox can't bind sockets, so V1 re-ran the radio tests.
- **Verified:** red first (Codex: 4 assertion failures before the change; fix-up 1's test failed on its assertion
  with a stub). Green: `cargo test -p voice-core cli_command` 20 passed, `cargo test -p voice-api radio` 24 passed,
  `cargo fmt --check`, clippy on `voice-core` and `voice-api`. Mutations, each by `mutate-check.sh` (copy, `cmp`):
  the folder group rule dropped, staff trusted, admin not trusted, the command allowed group write, the folder gid
  ignored, the command given the folder rule, the command given either rule: all killed. Live: a throwaway test
  against the real paths on this Mac (removed, file restored and `cmp`-checked): the installed
  `~/Applications/Voice.app` command and two third-party apps under `/Applications` (`root:admin 0775`) still pass.
- **Security review (sub-agent):** no HIGH or MEDIUM. LOW: an account with umask 002 gets a staff-writable
  `~/Applications` from `install.sh`, which is now refused, and running `install.sh` again doesn't fix the mode (Radio
  refuses it too; macOS defaults to 022); another admin account can still replace Voice in `/Applications` (Radio
  allows it too); ACLs aren't read (neither side reads them, as before).
- **Verifier (Fable, first pass, at `c5b5679`):** PASS. Should-fix 1, the command-versus-folder wiring unpinned (my
  "command checked as an admin folder" mutation had hard-coded gid 80): fixed in fix-up 1 (45 added lines in files
  she saw). Should-fix 2: VO16.6a (`lane-v1/VO16.6a`, unlanded) rewrites the same Radio row of `.ai/SECURITY.md`,
  saying a group-writable folder passes and "VF23 tightens this"; **whichever of the two lands second keeps VF23's
  wording and drops that sentence.** Note 4, a linked `voice` beside the app escaping the folder check (defence in
  depth): filed as VF25 `1Rc8LTXq`. Note 3 (the sticky exception) folded into fix-up 1.
- **Not verified:** the literal `index == 0` in `lasting` (the first path is the command) survives a mutation to
  `false`: pinning it on disk needs a command whose group is admin, which a portable test can't make. It is
  `ancestors()`' own contract (the path itself comes first). The full gate runs at the land.

## PE2.4v: the gate's touched tier, the changed crates and what depends on them (2026-11-17, lane: V1)

- **Why:** every land ran the whole `scripts/ci-local.sh`, about 3 hours on today's loaded Mac (VF22's land, 3 h 04 min),
  in a 2-hour run. Plan step PE2.4 (process evaluation, `plans/pending/2026-11-16-process-evaluation.md` in the
  workspace) asks for a tier that runs what a change touches.
- **What:** `ci-local.sh` builds its steps, then lists (`--list`) or runs them. `--tier full` (the default) is today's
  gate plus `bash tests/ci_local_test.sh`. `--tier touched` maps each changed path (branch commits since the merge base
  with `origin/main`, uncommitted and untracked files) through one rule table to crates, Python suites, shell tests and
  the screens, adds every workspace crate that depends on a picked one (`cargo metadata`), and falls back to the full
  gate for any path it can't map. The repo-wide scans run in every touched run: shellcheck, the gate's self-test,
  `cargo fmt --check`, the six `cargo tree` feature checks and the generated-types check. The read-fence wiring test
  reads the suite order from `--list` instead of the script's text.
- **Commits:** the brief (`plans/briefs/PE2.4v-touched-tier.md`), the self-test, the script, fix-up 1
  (`plans/briefs/PE2.4v-fixup-1.md`), fix-up 2 (`plans/briefs/PE2.4v-fixup-2.md`, `5310eeb`), this record.
- **Who built it:** Codex, from the two briefs; V1 reviewed, committed (Codex's sandbox can't write the worktree's
  git index) and ran the proofs.
- **Verified:** red first (the old script ignores `--tier` and `--list`; with `python3` stubbed it stopped at the usage
  case, "expected exit 2, got 99"), then green. Three mutations each turned the self-test red and were restored with
  `cmp`: no dependents, no fail-safe default, the `anonymize.rs` cross-read rule removed. **Seeded break:** renaming
  panel-runner's `BAD_KIND` inside panel-runner only (panel-runner still builds) made `--tier touched` pick
  `voice-api voice-app voice-cli voice-panel-runner` and go red in voice-api's compile (exit 101, 3 min 32 s on a warm
  target).
  **Timing (one real change, VO16.6a's code diff: voice-api, voice-app, voice-cli and the Mac installer):** the
  touched tier picked those three crates and `mac_install_test.sh`, 15 steps; its first `cargo test` (voice-api and
  voice-cli with `claude-subscription`) took about 22 min at load1 about 20 on a warm target. The whole run never
  finished: it stopped when that run ended, 56 min in and still in cargo, so there is no end-to-end figure. The full
  gate on the same load: 3 h 04 min (VF22's land, which runs every step whatever the change).
- **Reviews:** the security review sub-task found no injection path and two MEDIUM table gaps; the Verifier (Fable)
  failed `25f5245` on the same two, the Radio pin, and the self-test not running in the touched tier, plus three
  should-fixes. Fix-up 1 answers all of them. The repeat Verifier (Opus) passed `1d36b35`, with two
  should-fixes owed to the drift guard: fail on a read it can't resolve (beyond a fixed allowlist), and probe every
  tracked file of a folder read rather than the first.
- **Fix-up 2 (2026-11-17, run `010510-r1`):** both should-fixes. An unresolved read fails the self-test unless it is
  one of four on a fixed list (three scratch folders in core's install tests, one read through another base); a
  stale entry fails too. A folder read is probed file by file (Python readers: the `.py` files, or every file of a
  folder with none). That exposed a real gap: the crew installer test copies all of `scripts/`, so a change to a
  non-crew `scripts/*.py` or to `fetch-radio.sh` didn't list it; both now do. Codex built it from the brief and one
  follow-up (the Python filter first hid two data-folder reads behind allowlist entries; now they resolve).
  Self-test green (unresolved 4, all allowed; reads checked rust 112, python 74, shell 37, full 104), shellcheck clean.
  Two mutations red, restored with `cmp`: `map_path` back at `c8d8d93` (the new `scripts/` cases red), one allowlist
  entry removed (the guard failed naming it). Security review sub-task: no HIGH or MEDIUM, two LOW
  (a mixed Python folder probes only its `.py` files; a tab or newline in a tracked name would fail the self-test
  loudly, never pass it). Repeat Verifier (Opus, 61 added lines is past the 60-line carry) **PASS** at `5310eeb`, two
  should-fixes, both in fix-up 2b (`268883b`, test only, 5 lines): the new cases also fail on a fall to the full gate,
  and the `slack_mine` case expects its own suite. A mutation (the `scripts/*.py` rule deleted) turned it red.
- **Not verified:** the full gate on this branch before its land (it is a code change to the gate, so it lands on the
  full gate; by V-Q26's answer the land is started detached and may outlive the run). Feature unification differs on purpose: `cargo test -p <subset>` builds what those crates
  need, not the whole workspace's union (the Verifier judged it acceptable until PE3.3v's full run on `main`).

## VF24: the sandbox's terminal test waits long enough on a busy computer (2026-11-17, lane: V1)

- **Why:** VF22's full-gate land (started 00:46Z, red at 03:50Z after 3 h 04 min, load1 18 to 22) stopped in
  `builder/agent/tests/sandbox_profile.rs` `refuses_the_persons_terminals_and_system_logs`: `sandbox read timed out:
  /dev/ttyse`. The test gave each sandboxed read 2 s, and a slow `sandbox-exec` start alone took longer. Run alone right
  after, it passed 3 times in 3 (8 to 11 s). The VF4, VF16 and VF20 family.
- **What:** test only. The deadline goes from 2 s to 30 s, with a comment: a refused read exits at once and an allowed
  one blocks on the terminal, so an allow still fails. Every assertion is unchanged.
- **Commits:** the brief (`plans/briefs/VF24-sandbox-terminal-test-waits.md`), the test change, this record.
- **Who built it:** V1 directly from the brief; Codex was at its usage limit (until 2026-11-18).
- **Verified:** red (stand-in for a slow start): the old loop with a 20 ms deadline failed as the land did
  (`sandbox read timed out: /dev/console`). Green: the new test passes and checked 28 terminal and system-log paths
  (5.5 s). Mutation: `(regex #"^/dev/ttys")` added to the profile's `allow file-read*` list turned it red
  (`sandbox read timed out: /dev/ttys0`, 31 s); restored, checked with `cmp`.
- **Security review (sub-agent):** pass, info only. The longer wait can't turn an allow into a pass (an allowed read
  exits 0 and fails the exit-code check, or blocks and hits the deadline); a timed-out child is killed and reaped
  before the panic, and `sandbox-exec` execs `cat`/`ls`, so nothing is left holding a terminal; no new input, path,
  dependency or privilege.
- **Gate:** a test-only slice (V-Q19): `cargo fmt --check`, `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1 cargo test
  --locked -p voice-agent --features claude-subscription --test sandbox_profile`, and `cargo clippy --all-targets
  --locked -- -D warnings`, through `direct-to-main.sh land --check`. Verifier: not required by the spec.
- **Not verified:** the rest of the suite (unchanged by this slice).

## VO16.6a: Voice installs its Radio from the installer and on start (2026-11-17, lane: V1)

- **Status: built, not landed.** Branch `lane-v1/VO16.6a` (pushed): `4c1dc47` brief, `84583fa` code, then the
  Verifier and security-review fix-up. **Owed before the land:** only the full `ci-local.sh` land (repeat Verifier
  PASS at `6198c33`; the commit after it changes only text).
- **Why:** VO16.6 (split): Voice becomes a Radio client. This half installs the daemon PB8.9c2 can talk to; the
  panels half (VO16.6b) waits on a Radio release (R.10).
- **What:** `voice radio install` (prints PB8.9c2's sentence, exit 0, or `voice: <sentence>`, exit 1). `install.sh`
  runs the installed copy's own `voice radio install` after every check and the move, with a line before it; a
  failure adds one line and the install still exits 0. The app's Tauri `setup` hook calls
  `voice_api::radio::install_on_start()`, which installs on a thread of its own and is dropped; a development build
  installs nothing on start. Radio now gets only `HOME` and a fixed `PATH`. `How to install.txt` says what Radio is,
  that it runs from sign-in, and how to turn it off (`radio uninstall --app voice`) before removing Voice.
  `.ai/SECURITY.md` Radio rows name both callers. Brief: `plans/briefs/VO16.6a-install-radio.md`.
- **Who built it:** V1, Claude-direct under the fallback rule (Codex at its usage limit until 2026-11-18).
- **Verified:** red first: the API, CLI and lockdown tests failed (missing function, wrong exit, missing hook) and
  `mac_install_test.sh` failed on "Radio was not installed once". Green: `radio::tests` 25 and `cli --test radio` 2
  at `84583fa`, 26 and 3 at `6198c33` (the environment test is written to fail without `env_clear`, not run red); `mac_install_test.sh` and shellcheck after the fix-up. Installer mutations caught: a Radio failure
  failing the install, no Radio step. **Not verified:** the lockdown test run (its Tauri build didn't finish under
  load), the lockdown test, clippy, the order of the installer's two lines (the test checks both are there, not their order), a live `radio install` (attended, owed).
- **A mistake to keep:** one installer mutation (running the download's `voice`) and five of the Verifier's runs
  executed the test's quarantined stand-in, which shows a Gatekeeper "Not Opened" dialog on the screen. Never mutate
  the installer toward the quarantined source copy unattended; the fix-up's test records the path of the `voice`
  that ran instead.
- **Security review** (sub-agent): no high or medium. Lows fixed: Radio's inherited environment (`RADIO_LAUNCHCTL`),
  a development build installing on start, the installer's silent wait. Low kept and filed as VF23 `4b5XoAh2`: the lasting-place rule
  passes a group-writable folder (`cli_command.rs` `lasting`, pre-existing; SECURITY.md now says so).
- **Verifier** (edge ⑧): Fable **FAIL** at `84583fa`: must-fix, `How to install.txt` said the installer changes
  nothing else. Should-fixes, all taken: the how-to's removal steps, the installer test pinning the installed copy
  (argv[0]) and no run on a collision, the CLI tests' shared scratch folder, tests of the CLI's success path and of a
  single run, Radio's environment, the SECURITY.md overclaims. Nits taken: the group help, `.ai/PROJECT.md`, the
  line before the step, Control-C and `launchctl` in *Not covered*. Repeat pass (Opus) **PASS** at `6198c33`; her three should-fixes taken in the records commit after it (SECURITY.md on Radio's own group rule, the how-to's removal order, this record's wording). Nit kept: when the lasting rule refuses the
  installed copy, the installer prints `CLI_PLACE` after "Voice is installed" (rare: a home under `/Volumes`).

## PB8.9c2: Voice talks to its Radio (2026-11-16, lane: V1)

- **Status: landed** on `main` at `8f08628` (run `184538-r1`; `ci-local: all passed`). Was built, not landed: Branch `lane-v1/PB8.9c2` (pushed): `40fede9` brief, `147d1dd` code, `25b03a1`
  Verifier and security-review fixes, `4fac04d` repeat-Verifier fixes. **Owed before the land:** only the full `ci-local.sh`
  land (the delta Verifier passed at `4fac04d`).
- **Why:** PB8.9's computers link over Radio (plan `2026-11-12-pb8-9-one-assistant-many-computers.md`, D-1). PB8.9c1
  put the binary in Voice.app; this slice makes Voice able to install it and speak to it. PB8.9d calls it.
- **What:** `voice-api` pins `radio-client` at Radio `v0.2.0` and moves `radio-panels` to the same tag (unchanged
  between them). `builder/api/src/radio.rs`: `install(home)` runs the `radio` beside Voice's own `voice` from a
  lasting place (`voice_core::cli_command::shipped_lasting_cli`, new) with a fixed argument list, in its own process
  group, killed as a group after 180 s, one sentence per failing exit code; `Radio` speaks only the link ops through
  `radio_client::request`; `hello` refuses a Radio that can't link; refusal phrases show only as printable ASCII;
  `JoinCode` hides and zeroes its code. `voice radio status` prints the copy, whether Radio answers, and the linked
  computers, every line scrubbed of hidden characters. `.ai/SECURITY.md` gains a row (the handler, a newer Radio
  another app installed, the join code). Brief: `plans/briefs/PB8.9c2-voice-talks-to-radio.md`.
- **Who built it:** V1, Claude-direct under the fallback rule (Codex at its usage limit until 2026-11-18).
- **Verified:** 22 tests in `builder/api/src/radio/tests.rs` against a fake Radio on a scratch socket and a fake
  `radio` script, plus `builder/cli/tests/radio.rs`; written before the code, green at `25b03a1`. Mutations, each
  turning a test red: the exit-3 sentence, the copy check, the minor, the ops list, the phrase check (both forms),
  the hidden code, the deadline, the line scrub, the absolute-path check and the group kill. `cargo fmt --check` and
  clippy `-D warnings` on voice-api, voice-cli and voice-panel-runner clean at `147d1dd`. **Not verified:** the full
  `ci-local.sh`, clippy after `25b03a1`, and a live `radio install` (nothing calls it until PB8.9d).
- **Security review** (sub-agent): no high. One medium, fixed: the copy and the handler skipped the lasting-place
  rule. Lows fixed: a free-form `--app-version`, invisible characters in status lines, the code's lifetime. Low
  kept: the deadline's group kill can land mid-upgrade (Radio keeps the old copy for rollback).
- **Verifier** (edge ⑧): Fable **FAIL** at `147d1dd`, three must-fixes, all fixed in `25b03a1` (every status line
  scrubbed; an absolute `radio` only; the group kill, with a test that the fake's own child is gone), plus her
  should-fixes (three test gaps, ASCII-only phrases, the exit 1 and 2 sentences, the SECURITY row) and nits (another
  major named, non-text paths refused, a `try_wait` error, a 180 s deadline, the older SECURITY row).
  Repeat pass (Opus, run `145546-r1`) **FAIL** at `25b03a1`: her three earlier must-fixes held, but `status_lines`
  returned before the scrub when `hello` failed, so the copy's path line went out unscrubbed. Fixed in `4fac04d`
  (every line scrubbed on that path), with her should-fixes: `radio` itself is refused before it runs when another
  user owns it or its group or others can write it (`copy_to_run`, a `COPY_UNSAFE` sentence; the build ships it 755),
  and the deadline test waits 2 s and gives launchd a second to reap the killed orphan. The SECURITY row now says what
  the scrub covers (not variation selectors or fillers) and that only `JoinCode`'s own copy is zeroed. Nits kept: a
  major-2 `hello` gets `TOO_OLD`, no length cap on status lines, `try_wait`'s error path could signal a reused group
  in theory, `process_group(0)` keeps Ctrl-C from the child, exit 2's sentence for a non-UTF-8 handler.
  At `4fac04d`: 24 radio tests and the CLI test green, red first for the two new ones; mutations caught (the
  `0o022` mask to `0o002`, the early-return scrub removed); fmt and clippy `-D warnings` on voice-api clean; at
  `25b03a1` clippy on voice-api, voice-cli and voice-core clean, and the voice-core `cli_command` tests 17/17. The
  owner check isn't tested (it needs a second user). A delta Verifier (Opus) on `4fac04d` ran in run `145546-r1`;
  **Delta Verifier (Opus) PASS at `4fac04d`** by reading (her test run never started under the load hold; mine above
  covers it). Her nit fixed in the record commit: the SECURITY row names root and the check-then-run gap.

## PB8.9c1: Voice.app carries a pinned Radio (2026-11-16, lane: V1)

- **Why:** PB8.9's member computers send their history to the build computer over Radio's link (plan
  `2026-11-12-pb8-9-one-assistant-many-computers.md`, D-1), so Voice ships Radio. PB8.9c was split in two
  (V1, 2026-11-16): this slice puts the binary in the app; PB8.9c2 runs `radio install` and talks to it.
- **What:** `builder/install/radio-release.txt` pins Radio `v0.2.0` (the release R.7 made; socket protocol 1.7)
  and the SHA-256 of each Mac tarball. `scripts/fetch-radio.sh` downloads them over HTTPS only, with size and time
  caps, refuses a differing checksum, lists then unpacks only the binary and its licence, refuses a link, a
  binary for another chip, a corrupt tarball, a duplicated pin line or a repeated architecture, and joins both
  chips with `lipo` for `--universal`. `scripts/build-mac-app.sh` fetches first (before the long compile), ships
  `Contents/MacOS/radio` unchanged (Radio's own ad-hoc signature, identifier `ai.awna.radio`, bytes matching the
  pin) and Radio's MIT licence at `Contents/Resources/radio/LICENSE`, checks both commands' architectures with one
  helper, and now also refuses uncommitted changes under `scripts/`. `builder/install/install.sh` treats a
  missing, linked, non-executable or other-chip `radio` as a damaged copy (one helper for both commands, run
  before anything is copied). `.ai/SECURITY.md` gains a row for the pinned binary; the app README says the build
  downloads it. Nothing runs Radio yet. Brief: `plans/briefs/PB8.9c1-radio-in-app.md`.
- **Who built it:** V1, Claude-direct under the fallback rule (Codex at its usage limit until 2026-11-18).
- **Verified:** `tests/fetch_radio_test.sh` (new; a stand-in `curl` serves invented releases, no network) and
  four new radio cases in `tests/mac_install_test.sh`, both red first on their assertions, then green; both scripts
  added to `ci-local.sh` and its shellcheck list. Mutations in a scratch copy, each turning a test red: the
  checksum, architecture, binary-link, licence-link, HTTPS-only, size and time caps, existing-folder,
  missing-parent, repeated-architecture, duplicated-pin-line, list-before-unpack and `lipo -create` guards, and
  `bundled radio` and the link and executable checks in the installer. Extracting every member stays green: only
  `radio` and `LICENSE` are ever copied out (the test pins that), so naming the two is defence in depth inside the
  0700 temp folder. **Live:** `fetch-radio.sh` with the repo pin against GitHub fetched one universal `radio`
  (`x86_64 arm64`) that runs and verifies (`codesign --verify --strict`, identifier `ai.awna.radio`), plus the
  licence; a bundle signed around it verifies `--deep --strict` and leaves its bytes unchanged.
- **Security review** (sub-agent): no high or medium. Lows taken: a hidden tar error, no download caps, `scripts/`
  outside the clean-tree check, no test for a tarball that won't unpack. Lows filed: Radio's release has no build
  provenance and isn't immutable, so a pin bump trusts its own `SHA256SUMS` (R.9 `YeLOkHeP`, Radio board); the
  app ships no third-party notices for the crates in its binaries, Radio's or Voice's own (VF21 `dZyGPqok`).
  Dependency intake: Radio, awna-ai (a two-member org), MIT, pinned by tag and SHA-256, updated by a
  reviewed pin edit; once PB8.9c2 runs it, a per-user launch agent with a same-user socket, a rooms store, iroh
  links to paired computers, and a registered handler (PB8.9c2 owes the handler's threat model, and whether a
  newer Radio another app installed may serve Voice).
- **Verifier** (edge ⑧, spec says yes): Fable **PASS** at `a3f70e3`, no must-fix, all seven claims verified. Her
  four should-fixes taken in `56710cb` (ship Radio unsigned by Voice so it keeps its identifier and bytes; tests
  for a linked licence and for extra members; the SECURITY.md row and README note), with nits 1, 2 and 5.
  Repeat Verifier (Opus) at `56710cb`: **FAIL**, one must-fix: the moved fetch ran before `$staging` existed, so every
  build stopped (no test runs `build-mac-app.sh`); fixed in `503088e` with `mkdir "$staging"`, and the build's own
  lines from `name=` to the fetch were run in a scratch `dist/` and fetched. Her should-fixes (no test bites if the
  tar line's `|| true` or a whole-tarball extract came back) are noted; her SECURITY.md wording nit is taken.
  Delta Verifier (Opus) at `a4bb9b1`: **FAIL** on one must-fix, records only: the dependency-intake line named the
  Radio org's members by handle (a public-repo breach); dropped. The code checked out: the build's order, the shipped
  zip holding only `$staging/Voice`, both test files and shellcheck green. Her should-fix: on a case-insensitive disk
  `--universal` writes `$staging/voice` beside the `$staging/Voice` folder (the same path), so every universal build
  stops; that is on `main` already, filed as VF22 `lMRUNtZ8`. Her nit taken: the brief notes Radio ships unsigned by Voice.
- **Not verified:** a full `build-mac-app.sh` run (one from `a3f70e3` was still compiling near the run's end and was stopped);
  the full `ci-local.sh` (runs at the land).

## G4.1a: `voice refresh backtest` drafts a Calibration-only change (2026-11-16, lane: V1)

- **Why:** a member's Calibration section in `decisions.md` is written once, by the build, and the growth loop never
  refreshed it. V-Q22 (a) gave Voice a backtest that drafts a growth-loop change; V-Q25 settled how: name only the 10
  newest tests the backtest got right (`apply` unchanged), and score free-text tests with a blind answer step plus
  `apply`'s grader.
- **What:** `builder/grow/src/backtest.rs` and `voice refresh backtest <MEMBER_DIR>` (`--model`, `--daily-cap-usd`,
  `--call-cap-usd`). It takes the `new` tests kept at or after the newest kept change, drafts nothing under 30, answers
  them blind with a confidence per test, grades them with `apply`'s grader, scores per area and tier with the build's
  live rule, and saves one proposal replacing only the Calibration section, naming the 10 newest right tests. It
  refuses while a change waits, with no Calibration heading, or with a test whose area is not in the codebook.
  Reused by splitting out, never copied: `draft::calibration_rows`, `apply::check_change`, `apply::grade_answers`,
  `apply_reply::tests_prompt`, `refresh::save_draft`, `refresh::pending`, and the CLI's `refresh_draft` set-up
  shared with `propose`.
- **Brief:** `plans/briefs/G4.1a-refresh-backtest.md`. **Who built it:** V1, Claude-direct under the fallback rule
  (Codex at its usage limit until 2026-11-18).
- **Verified:** `builder/grow/tests/backtest.rs` (10, invented member and a tool-free stub) and two new
  `builder/cli/tests/refresh.rs` tests. They went green at first run, so each claim was mutation-checked instead, each
  restored with `cp` and checked with `cmp`: ignoring the last kept change, naming the oldest right tests, accepting
  any confidence, sending `expected` in the answer prompt, repeating an unasked id, and skipping the codebook-area
  check each turned their test red. Green: `cargo test --locked -p voice-grow` (all suites), `-p voice-build` (all),
  `-p voice-cli --test refresh` (25); `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`
  clean.
- **Security review** (sub-agent, read-only): no high or medium. Two lows, both fixed with tests: an unasked id from
  the model was repeated into the retry prompt; a hand-edited area could add a line or heading to `decisions.md`.
- **Verifier** (edge ⑧, spec says yes): Fable PASS at `a6d4529`, no must-fix. Her should-fixes, taken in run
  `233201-r1` (V1): a change the person said no to, or that was tested and undone, is no longer drafted again (the
  cached answers made it byte-identical forever): the backtest answers `Declined`, sharing `refresh::declined` with
  `propose`. The area check refuses only a line break, carriage return or `|`, and names the test; any other area not
  in the codebook is scored as its own row. Every line of the longest possible section and summary (every area live,
  every cell full) is checked against `apply`'s line rule before any call, with its own message. New tests:
  declined, approved-not-applied, `Unchanged`, `NoneRight`, over 40 tests in batches, a renamed area, the three
  breaking characters, a line too long, and `replace_calibration`'s edges (end of file, next heading, CRLF, none).
  Nit N1 taken (a CRLF heading is found). **Repeat Verifier (Opus) PASS at `edba495`**, no must-fix; taken from it:
  the privacy filters run on the longest section and summary before any call, an area ending in `\` is refused too
  (it escapes the cell's closing `|`), and tests for many short areas whose live list is too long and for a hidden
  character. Mutation-checked: dropping the declined check, the line check or the `\` refusal turns its tests red.
  Security review of the fix-up (sub-agent): no high or medium; one low accepted: an area outside the codebook can
  put a few free words into the Calibration paragraph (only once it is live, shown in the diff the person approves,
  and anyone who can edit `cases.jsonl` can already edit `decisions.md`). Left: N4's wording ("Learned from 10 of your
  answers", "since the last kept change" when none was kept), tests for a `low` tier, an undone measurement leading
  to `Declined`, an undone measurement not moving the window, the privacy pre-check and the CLI drafted path; a CRLF
  file comes out with mixed line endings.
- **Not verified:** a live run against a real Claude Code (it would spend usage on private answers; the CLI and grow tests drive a tool-free stub); the full `ci-local.sh` (runs at the land).

## VF7d: the permission text says how a subscription stops, so it is version 3 (2026-11-15, lane: V1)

- **Why:** the permission text said Voice "stops for the day when it reaches a daily limit". Since VF7b a build
  signed in with a Claude subscription has no daily limit: it stops when Claude Code says the plan is nearly used up.
  V-Q20 chose one wording for every build, a new version, and everyone agrees once more.
- **What:** `builder/core/src/consent.rs`: the line now reads that Voice stops at your daily limit or, signed in with
  a Claude subscription, when Claude Code says your plan is nearly used up; `VERSION` 3; `WORDING_SHA1` re-pinned
  (`f8a42f9c…`). `builder/api/tests/assistants.rs`: the old-version test now checks versions 1 and `VERSION - 1`.
  `.ai/DECISIONS.md` records the re-ask. No other production code changes: `read_consent` already counts a record
  only at the current version.
- **Brief:** `plans/briefs/VF7d-consent-subscription.md`. **Who built it:** V1, Claude-direct under the fallback rule:
  Codex hit its usage limit (until 2026-11-18) on dispatch and wrote nothing.
- **Verified:** red first: `wording_names_the_subscription_stop` failed on its `contains` assertion before the line
  changed; the pinned-SHA test then failed until re-pinned. Green: `cargo test --locked -p voice-core` (all suites)
  and `-p voice-api --test assistants` (40). Mutations, each restored with `cp` and checked with `cmp`:
  `read_consent` accepting any version fails the old-version test on version 1; accepting version 2 and up fails it on
  version 2. `cargo fmt --check` clean. Live: a fresh debug `voice consent show` in a scratch home prints the new line
  and `Version 3.`
- **Security review** (sub-agent, read-only): no findings. It traced every reader of `consent.json` (all through
  `read_consent`), found no cached version or old wording outside dated records and the UI's version-1 test fixture
  (imported only by `*.test.ts`), and recomputed the SHA-1 independently. Verifier: not required (spec says no).
- **Effect:** every assistant with a version-2 yes shows as needing permission until its person agrees again.
- **Not verified:** clippy and the full `ci-local.sh` (they run at the land); the app's permission screen (walk owed
  to the next attended pass).

## VF19: a timestamp at the edge of the date range gets the plain error, not a traceback (2026-11-15, lane: V1)

- **Why:** `scripts/crew_decisions.py` `utc()` converts with `astimezone`, which raises `OverflowError` for
  `0001-01-01T00:00:00+01:00` and `9999-12-31T23:00:00-05:00` (probed on Python 3.9.6, 3.12.14, 3.14.8 and 3.15.0).
  `main()` doesn't catch it, so `claudeai titles` printed a traceback. Found by VF17's security review.
- **What:** the whole conversion sits in `utc()`'s one `try`, `OverflowError` joins the caught errors, and VF17's
  hour-24 check raises `ValueError` inside it, so the "is not a timestamp" message is written once. `main()`'s handler
  is unchanged. Tests: `Timestamps.test_a_timestamp_past_the_date_range_is_refused` (`tests/crew_hardening_test.py`) and
  `Review.test_a_timestamp_past_the_date_range_is_a_plain_error` (`tests/crew_sources_test.py`: `claudeai titles`
  exits 1 with one plain error line, no script frame, no review file).
- **Commits:** the brief (`plans/briefs/VF19-timestamp-edge-of-date-range.md`), the code and tests, this record.
  Stacked on VF17 (same function).
- **Who built it:** V1 directly from the brief; Codex was at its usage limit (until 2026-11-18, re-probed this run).
- **Verified:** red first on 3.12 (both forms raised `OverflowError`; the CLI case failed on its exit status). Green:
  `crew_hardening` and `crew_sources` suites on 3.9.6 (one 3.11+ skip, VF17's), 3.12.14, 3.14.8 and 3.15.0. Mutation:
  `OverflowError` taken back out of the tuple turned the new tests red (1 failure, 2 errors); restored, checked with
  `cmp`. The CLI case runs the real script as a process (the live seam).
- **Security review (sub-agent):** pass, no fixes needed. 17 inputs through the old and new code on 3.12 and 3.9:
  the same inputs are accepted and refused as before, except the overflow ones (`0001-01-01T00:30:00+00:31` too),
  which now give `Failed`. Nothing else in the wider `try` can raise the caught errors on a valid `datetime`. One
  behaviour change to know about: a live answer line with such a timestamp is now counted under unreadable lines and
  skipped, where the whole command used to crash.
- **Gate:** the full `bash scripts/ci-local.sh` at the land. Verifier: not required by the spec.
- **Not verified:** Python 3.10, 3.11 and 3.13. **Correction to VF17's record:** Homebrew's Python 3.14.8 is installed on
  Mimi (`/opt/homebrew/bin/python3.14`); VF19's suites pass on it.
## VF20: the stop test waits for its stub to start before it stops it (2026-11-15, lane: V1)

- **Why:** VF19's land (19:19Z, load1 ~18) went red in `builder/agent/tests/stop.rs`
  `stopped_call_kills_its_group_and_counts_the_budget`: `NotFound` at `common/mod.rs:103`. The test set the stop flag
  after a fixed 200 ms, and the stub's recording prelude (about ten shell commands) had not finished, so the stub was
  killed before it wrote `parent` and `pid`. VF16's family (a fixed start window for a shell stub).
- **What:** test only. The stop thread polls every 20 ms until `pid` reads as a number (at most 30 s), then stops the
  call; the call's timeout goes from 2 s to 30 s; the speed check measures from the stop (returns within 5 s of it).
  Every other assertion is unchanged.
- **Commits:** the brief (`plans/briefs/VF20-stop-test-waits-for-stub.md`), the test change, this record.
- **Who built it:** V1 directly from the brief; Codex was at its usage limit (until 2026-11-18, re-probed this run).
- **Verified:** red first: the old test with `sleep 1` at the start of the stub body failed exactly as the land did
  (`common/mod.rs:103`, `NotFound`). Green: the new test passes with that `sleep 1` (1.6 s) and without it. Mutation:
  `child.rs`'s stop check turned off (`if false && …`) turned the new test red (the call ran into its 30 s timeout and
  returned the timeout's text); restored, checked with `cmp`.
- **Security review (sub-agent):** pass, no fixes needed. The `pid` file is read from the test's own scratch folder
  (`fs::create_dir`, so nothing can be planted there); `kill(pid, 0)` sends no signal; a stop or a timeout still kills
  the whole group (`child.rs` `settle`), so no `sleep 30` is left behind; the worst case is about 30 s, never a hang;
  and the test still fails if the stub never starts, if the stop is ignored, or if only the shell dies.
- **Gate:** a test-only slice (V-Q19): `cargo fmt --check`, `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1 cargo test
  --locked -p voice-agent --features claude-subscription --test stop`, and `cargo clippy --all-targets --locked -- -D
  warnings`, through `direct-to-main.sh land --check`. Verifier: not required by the spec.
- **Not verified:** the rest of the suite (unchanged by this slice; VF19's full-gate land runs it next).

## VF17: the timestamp parity tests hold on Python 3.15 (2026-11-15, lane: V1)

- **Why:** `builder/ingest/tests/claudeai_utc.rs` checks Voice's Rust `claudeai::utc` against `scripts/crew_decisions.py`
  `utc()`, a thin wrapper on `datetime.fromisoformat`, whose reading of some forms depends on the Python version. With
  Homebrew's Python 3.15 first on `PATH` (VF15's land, 2026-11-15 09:27Z), two tests went red on `main` too.
- **Probe at pickup (each list, four Pythons):** 3.12.14 matches every list. 3.15.0 accepts `2026-03-01T24:00:00`
  (as the next day's midnight) and refuses `2026-03-01T12:00:00.Z` and `2026-03-01T12:00.5` (the spec named only the
  first two). 3.9.6 and 3.10.22 refuse six shared forms (fractions of 1, 7, 9 or 12 digits) and eight Python-only ones.
- **What:** `utc()` refuses hour 24 on every Python: a midnight result whose text doesn't start with that day (every
  form `fromisoformat` writes a day in, `day_forms()`) is refused with the existing `Failed` message. The test moves the
  two forms 3.15 changed to `PYTHON_VARIES`, where only Voice's refusal is checked, and skips the Python side below
  3.11 with a `skipped:` line (not a panic under `VOICE_REQUIRE_PARITY=1`: 3.9 is still the stated minimum).
  `tests/crew_hardening_test.py` gains `Timestamps`: hour 24 refused, a real midnight kept, and every day form at
  midnight kept (3.11 and newer).
- **Commits:** the brief (`plans/briefs/VF17-timestamp-parity-python-3-15.md`), the code and tests, this record.
- **Who built it:** V1 directly from the brief; Codex was at its usage limit (until 2026-11-18). The brief records
  the one change made while building: the Python tests went into `crew_hardening_test.py` (it already imports
  `crew_decisions`), not `crew_decisions_test.py`.
- **Verified:** red first: `Timestamps` failed on 3.15 with `Failed not raised` (green on 3.12, skipped part on 3.9).
  Green: `claudeai_utc` (parity required) 5 passed with 3.15, 3.12 and 3.9 first on `PATH`, 3.9 printing the skip;
  `crew_hardening`, `crew_sources` and `crew_decisions` suites passed on 3.15 and 3.12; `cargo fmt --check` and
  `cargo clippy -p voice-ingest --all-targets --locked -- -D warnings` clean. Mutations (`mutate-check.sh`, green
  baseline first, file restored by `cmp`), each killed: the hour-24 check off (Python test on 3.15, and the Rust
  test with `python accepted "2026-03-01T24:00:00"`, the card's symptom); the week-day forms, the Monday-only forms
  and the basic `YYYYMMDD` form each dropped; the version guard at 3.0 under 3.9 (`python refused ...`). One
  mutation survived and changed the brief: `strftime("%Y")` pads year 1 to `0001` on all three Pythons here, so the
  brief's claim that macOS doesn't was wrong and is removed. Live: `claudeai titles` on an invented export refuses
  `2026-03-01T24:00:00Z` and keeps `2026-03-02T00:00:00Z` the same way on 3.15 and 3.12.
- **Security review (sub-agent):** pass; the new check is a fixed six-prefix `startswith`, the message is unchanged.
  One older bug outside this diff: `utc()` on a timestamp at the edge of the date range (`0001-01-01T00:00:00+01:00`)
  raises `OverflowError`, which `main()` doesn't catch, so the CLI prints a traceback. Filed as VF19.
- **Gate:** the full `bash scripts/ci-local.sh` at the land. Verifier: not required by the spec.
- **Not verified:** Python 3.11, 3.13 and 3.14 (not installed on Mimi).

## VF15: sign-out still logs out when the Console key can be neither forgotten nor read (2026-11-15, lane: V1)

- **Why:** VF5's repeat Verifier found that on a Mac, when the Keychain can neither delete nor read Voice's Console
  key item (locked, say), both sign-outs answered `KEY_NOT_FORGOTTEN` and never ran Claude Code's `auth logout`,
  because finding Claude Code (`claude::find_in`) also reads the key. VF5 recorded that as a known limit.
- **What:** `claude::find_for_sign_out_in` (`builder/agent/src/claude.rs`) finds Claude Code the same way, through
  the same checks, without reading the key. Only the API and CLI sign-outs use it; every run path still reads the
  key first. The forget error still wins over the logout result. The known limit is gone from `.ai/SECURITY.md`'s
  *A Console API key leaks (a Mac)* row, and the two new tests are in its evidence list.
- **Commits:** `9a8de7a` brief (`plans/briefs/VF15-sign-out-logs-out-without-the-key.md`); `cc0aea8` code and
  tests; this record.
- **Who built it:** Codex, from the brief; V1 reviewed the diff against it and ran the tests outside Codex's sandbox.
- **Reviews:** security review sub-agent: no findings (the new finder has two callers, both sign-outs; the logout's
  child never gets the key; the binary search is unchanged; tests use the file-backed test store). Verifier: not
  required by the spec.
- **Verified (on a Mac, outside the sandbox, at `cc0aea8`):** `cargo test --locked -p voice-api -p voice-cli` on
  `sign_out_still_logs_out_when_the_key_cannot_be_forgotten_or_read` (API and CLI) and
  `console_sign_in_bad_paste_preserves_an_unreadable_stored_key`: all green. Mutations, each restored and checked
  with `cmp`: both call sites back to `find_in` turns the API test red; the CLI call site alone turns the CLI test
  red; writing the stub's `ran` file before the bad paste turns the bad-paste test red. The full `ci-local.sh`
  (fmt, both clippy runs, both feature sets) runs at the land.
- **Not verified:** a real locked Keychain (a directory standing in for the store makes both the delete and the read
  fail, as the brief chose).

## VF18: the egress tests give the proxy longer to reach its test server (2026-11-15, lane: V1)

- **Why:** the egress proxy's unit tests gave the proxy 500 ms (`rules()`'s `dial_time`) to connect to its loopback
  test server. At load1 ~33 (VF15's second land, 2026-11-15 10:29Z) that ran out: `allowed_tunnels_round_trip` and
  `header_size_limit` got `502` instead of `200`, and `idle_tunnel_closes` missed its 1.3 s ceiling.
- **What (test only, `builder/agent/src/egress.rs` `mod tests`):** `rules()` dials for 5 s. `idle_tunnel_closes` keeps
  the 800 ms idle and its 400 ms "still open" read, waits up to 10 s for the close and asserts it came within 5 s;
  `eof` still requires a clean end of stream, so a read timeout can't pass for the proxy's close. Three tests that
  lean on a short dial now set their own: `resolution_rejects_without_dialling` and
  `resolution_is_checked_and_bounded` 500 ms (they time the deadline, and a 5 s `slow` resolver outlasts the test
  client's 2 s read), `resolver_result_is_pinned` 1.5 s (`127.0.0.2` never answers on a Mac and takes half).
  `Rules::claude_code()` is untouched.
- **Commits:** the brief with its fix-up (`plans/briefs/VF18-egress-tests-longer-dial.md`), the test change, this record.
- **Who built it:** Codex, from the brief and fix-up 1; V1 checked the diff against both. Codex's own test run
  can't open sockets in its sandbox, so V1 ran the tests.
- **Planning miss:** the spec said only tests with their own `dial_time` depended on it; the first soak showed the
  two resolution tests and the pinning test did too (red 5 of 5), fixed by fix-up 1.
- **Verified:** mutation (`cp`/`cmp`): `rules()` at 1 ms turned 7 tests red, both round-trip tests among them;
  restored byte for byte. Then `voice-agent --lib --features claude-subscription` (parity and sandbox required)
  42 passed, 5 runs in a row at load1 16 to 20 (gate on throttle).
- **Gate (test-only, V-Q19):** `cargo fmt --check`; `voice-agent` tests with `VOICE_REQUIRE_PARITY=1
  VOICE_REQUIRE_SANDBOX=1 --features claude-subscription`; `cargo clippy --all-targets --locked -- -D warnings`;
  run by `direct-to-main.sh land --check`. Security review (sub-agent): no change outside `mod tests`, no test loses what it proves; one LOW accepted, the idle ceiling 1.3 s → 5 s no longer catches an idle stretched to 1.3–5 s, while `production_rules` still pins the real 5 min idle. Verifier: not
  required by the spec.
- **Not verified:** a red run of the old 500 ms on demand (the failure needs load1 ~30).

## VF16: the sign-in tests wait longer for a stub to start (2026-11-15, lane: V1)

- **Why:** on Mimi under load (load1 10 to 27) a shell stub sometimes took longer than the 3 s the sign-in tests
  allowed for it to start, so lands of unrelated slices went red with `login did not start` (VF15's two lands on
  2026-11-15, a VF slice on 2026-11-13).
- **What (test only):** `builder/api/tests/claude_sign_in.rs` has one constant, `STUB_START` (30 s), for the three
  "wait until the stub has started" ceilings: `wait_for_logout`, `wait_for_login` and the `status-started` poll.
  Each poll returns as soon as the file appears, so a passing run is no slower. The 1 s "returned quickly" checks
  and the 5 s shutdown argument are untouched.
- **Commits:** the brief (`plans/briefs/VF16-sign-in-stub-waits.md`), the test change, this record.
- **Who built it:** Codex, from the brief; V1 checked the diff against it (only the three ceilings and the constant).
- **Gate (test-only, V-Q19):** `cargo fmt --check`; the `claude_sign_in` suite with `VOICE_REQUIRE_PARITY=1
  VOICE_REQUIRE_SANDBOX=1`, with and without `--features claude-subscription`; `cargo clippy --all-targets --locked
  -- -D warnings`; run by `direct-to-main.sh land --check`. Security review: test-only, no product code touched.
  Verifier: not required by the spec.
- **Not verified:** a red run before the change on demand (the failure is load-dependent: 1 in 3 at load1 ~10).

## VF5: on a Mac, the Console sign-in is an API key the person pastes (2026-11-14, lane: V1)

- **Why:** Claude Code's own `auth login --console` creates an API key and keeps it only in the Keychain, which
  Voice's sandbox keeps closed, so on a Mac that sign-in failed and left an unused key on the person's Console
  (V-Q15, probe 7). The pasted key was chosen on 2026-11-09 (V-Q15 answer 2).
- **What:** on a Mac the person pastes a Console API key on Connect Claude or into `voice claude sign-in` (echo
  off, or one line on stdin). Voice checks its shape, keeps it in its own Keychain item `voice.claude-console`,
  checks Claude Code reads it as signed in, and passes it only as `ANTHROPIC_API_KEY` to the sandboxed check and
  call runs. Sign-out forgets it first, then runs Claude Code's own `auth logout`. Off a Mac nothing changes.
  Decisions: `.ai/DECISIONS.md` 2026-11-14 (VF5); threat row: `.ai/SECURITY.md` *A Console API key leaks (a Mac)*.
- **Slices, all on this branch:** VF5a agent and CLI (`ebb4fab`); VF5b API, app command and Connect Claude's key
  field (`1c13b54`); VF5c the first security review's fix-ups (sign-out stops runs already holding the key and works
  without Claude Code; a mistyped key reads as signed out) (`1445370`); VF5d its LOWs (an unsaved key leaves the
  screen, an unreadable key can be replaced, sign-out reports only what worked) (`9e645d9`); VF5e the key text fits
  any computer, fixing a wording test VF5b broke (`d7c8341`); VF5f the LOWs of the VF5c+VF5d review (`45b9ce7`);
  VF5g the LOWs of the VF5f review (`bf8b53d`); VF5h the Verifier's should-fixes (`76769ea`).
- **Briefs:** `plans/briefs/VF5a-console-key-agent-cli.md` to `VF5h-verifier-should-fixes.md`.
- **Who built it:** Codex, from the briefs; V1 reviewed each diff against its brief and ran every socket-using test
  outside Codex's sandbox.
- **Reviews:** four security review sub-agents (VF5a, VF5b, VF5c+VF5d, VF5f): no HIGH; VF5a's two MEDIUMs fixed in
  VF5c; every LOW fixed except one, recorded as a known limit (each run's Keychain read has no timeout of its own,
  as the GitHub token's). Verifier (Fable, edge ⑧, over `1bc5a21..1957c27`): PASS, no must-fix, four should-fixes, all fixed in VF5h (only the
  external-key rejection asks for a new key, verified in Claude Code 2.1.311's binary, which holds both `Invalid API
  key` replies; a bad paste starts no child in the app; the CLI replaces an unreadable stored key; sign-out always tries
  the logout and says it worked only when it did), and VF5g's sentence reworded to be true off a Mac. Repeat Verifier (Opus, over `1957c27..76769ea`): PASS, no
  must-fix; one should-fix V1 judged a known limit, not a blocker (a locked Keychain that can neither delete nor read
  the key makes sign-out skip Claude Code's logout, since `find_in` reads the key; the answer is `KEY_NOT_FORGOTTEN`,
  "unlock it, then sign out again", and that retry does both; no leak, no false success): recorded in
  `.ai/SECURITY.md`. A security review of VF5g+VF5h found nothing. First-pass NITs left:
  sign-out off a Mac with no Claude Code and no login file now succeeds; an already-signed-in save drops the paste
  silently; a SIGKILL between the save and the stop check keeps the key; tests that claim more than they check (the
  CLI key test feeds a pipe, so echo-off is untested; the termination test proves undo after the save, not stopping).
- **Verified:** red first in every brief. On a Mac, outside the sandbox: on `76769ea`, the default build of `voice-agent`,
  `voice-api`, `voice-cli` and `voice-panel-runner` (`--no-fail-fast`, `VOICE_REQUIRE_PARITY=1 VOICE_REQUIRE_SANDBOX=1`):
  48 targets green and none failed when the run's time ran out, among them agent `console_key` 12/12, API
  `claude_sign_in` 28/28 and CLI `agent` 24/24 (the CLI's last targets and `voice-panel-runner` hadn't run yet); `cargo fmt --check` clean. On `45b9ce7` (VF5f) the same default build of the first three, 74 targets, all
  green. Codex's in-sandbox runs can't bind localhost, so VF5g's and VF5h's red-first runs were mixed with socket
  failures; the repeat Verifier read each new test as failing on the old code. The testers' build
  (`claude-subscription`) and both clippy runs are left to the full `ci-local.sh` at the land.
- **Not verified:** a real Console key end to end (made-up keys only, by the repo's rule); the Keychain itself in
  tests (`test-stubs` keeps the key in a 0600 file); off a Mac (unchanged code paths, pinned by the same tests);
  the Connect Claude screen by hand (walk owed).

## VF14: the other Claude Code messages name the sign-in this build can start (2026-11-14, lane: V1)

- **Why:** found building VF6: `NOT_INSTALLED`, `SIGNED_OUT`, `SUBSCRIPTION_REFUSED` and `SUBSCRIPTION_NOT_OFFERED`
  still sent a Mac user to the Anthropic Console sign-in, which is refused on a Mac since VF3.
- **What:** each of the four is still one `pub const &str`, now defined per build with `#[cfg]`, the way
  `CONSOLE_NOT_AVAILABLE` is. Off a Mac every sentence is unchanged. On a Mac, a testers' build names the Claude
  subscription and `voice claude sign-in --subscription`; the public build says the Console sign-in doesn't work on a
  Mac yet and a later update adds it. The API's allow-list compares by name, so the CLI and Connect Claude follow
  with no other change.
- **Brief:** `plans/briefs/VF14-claude-code-messages-name-the-sign-in.md`.
- **Who built it:** Codex, from the brief; V1 ran the socket-using tests outside Codex's sandbox.
- **Reviews:** security review sub-agent: no findings (each constant defined exactly once in every build; the
  allow-list follows by name; every command named is one that build can start; no leak). Its nit: the CLI's
  `--subscription` flag keys off the CLI crate's feature, the words off the agent crate's, as `signed_out_at` already
  does. Verifier: not required (spec).
- **Verified:** red first (Codex: the new agent test failed on its assertion before the change). Green on a Mac in
  both builds: `voice-agent` `text` and `profile`, `voice-api` `assistants`, `voice-cli` `agent`; `cargo fmt`; clippy
  `-D warnings` on the workspace and on the testers' build. Mutation (`cp`, `cmp`): the old Console-only
  `SUBSCRIPTION_NOT_OFFERED` fails the new test on its exact string. Full `ci-local.sh` at the land.
- **Decided at pickup:** `console_sign_in_uses_the_approved_words` now picks its expected `NOT_INSTALLED` and
  `SIGNED_OUT` per build too (the brief's step 2.2), so it overlaps the new test on those two; left as it is.
- **Not verified:** off a Mac (unchanged text, pinned by the same tests); the screen by hand.

## VF6: `voice claude check` names the sign-in this build can start (2026-11-13, lane: V1)

- **Why:** found in VF3's walk: on a Mac, the not-signed-in text still said to sign in with an Anthropic Console
  account and to run `voice claude sign-in`, and since VF3 that sign-in is refused there.
- **What:** `text::signed_out_at` picks its tail from `claude::starts(SignIn::Console)` and `SUBSCRIPTION_OFFERED`:
  the Console sentence where Console starts (unchanged off a Mac); *so sign in once with your Claude subscription*
  in a testers' build on a Mac; and *Signing in with a Console account doesn't work on a Mac yet. A later update
  adds it.* in the public build on a Mac. `SIGN_IN_CLI` became `sign_in_cli()`, which gives the matching command
  (`voice claude sign-in`, or `--subscription`) or none, and `voice claude check` adds it only when there is one.
  The Connect Claude screen shows the API's message as-is, so it follows with no UI change.
- **Brief:** `plans/briefs/VF6-check-names-the-sign-in.md`.
- **Who built it:** Codex, from the brief (`392dea0`); V1 ran every cargo test outside Codex's sandbox.
- **Reviews:** security review sub-agent: no findings (static strings; the program path still goes through
  `shown_program`; the subscription words only in a build with the feature). Verifier: not required (spec).
- **Verified:** green on a Mac in both builds: `voice-agent` `text` and `profile`, `voice-cli` `agent`
  (`claude_check`), `voice-api` `assistants` (`claude_status`), each with and without `claude-subscription`. Red by
  mutation (`cp`, `cmp`): the old Console-only tail and command fail the agent test in both builds and the CLI test,
  each on its exact expected string. Full `ci-local.sh` at the land.
- **Decided at pickup:** the screen's text comes from the API, so no UI test changed; the screen's intro paragraph
  and its *Sign in with Anthropic Console* button stay (VF3 kept the button and shows the refusal). `SIGNED_OUT` and
  `NOT_INSTALLED` also name a Console sign-in and were left: out of this slice's spec.
- **Not verified:** off a Mac (the Console case is unchanged and pinned by the same tests); the screen by hand.

## VF8: the egress header-deadline test accepts a reset (2026-11-13, lane: V1)

- **Why:** `header_deadline_is_absolute` failed once while gating VF7a (2026-11-09): its trickle pass read
  `ConnectionReset` (os error 54) where it asserted an end of stream. The proxy closes a socket that still holds
  unread bytes, or the writer sends a byte after the close, and the OS then answers with a reset. Either means the
  proxy closed on time.
- **What:** test only. A `closed` helper in `egress.rs`'s `tests` module accepts `Ok(0)` or a reset and panics on
  anything else (a timed-out read included); only that test calls it. `eof`, the 50 ms writer and both timing
  bounds are unchanged.
- **Brief:** `plans/briefs/VF8-egress-deadline-reset.md`.
- **Who built it:** Codex, from the brief (`c86f486`); V1 ran the proofs outside Codex's sandbox, which can't bind
  the test's listeners.
- **Reviews:** security review sub-agent: no findings (a reset only passes inside the same 500 ms to 2.4 s window
  `Ok(0)` did). Verifier: not required (spec: test only).
- **Verified:** the cause first: unchanged test, writer at 200 µs in place of 50 ms, failed 2 of 5 runs at the
  `eof` read with `ConnectionReset` (30 of 30 passed at 50 ms, so the flake didn't show at today's load). After the
  change, the same 200 µs probe passed 5 of 5. V1's mutations, each caught and restored (`cp`, `cmp`): a deadline
  that restarts on every read (fails in `closed` with `WouldBlock`); a deadline at a quarter of `header_time`
  (fails the `>= header_time - 300 ms` bound). 10 runs in a row green. Landed with V-Q19's test-only gate.
- **Not verified:** Linux, where a reset reads as the same `ConnectionReset` kind but wasn't run.

## VF13: a backup keeps the owner's execute bit (2026-11-13, lane: V1)

- **Why:** the backup copied every file 0600, so a backed-up skill's scripts lost their execute bit, and since
  PB8.7e the backup is the only copy of an older skill once Voice deletes the moved-aside folder (found by the
  Verifier on PB8.7e).
- **What:** `backup.rs` `copy_entry` backs a file up 0700 when its owner could run it (`0o100`), else 0600; no
  other source bit carries over. The mode is read from the already-opened source, so it and the bytes come from
  the same file. Folders stay 0700; verification is unchanged (bytes, not modes).
- **Briefs:** `plans/briefs/VF13-backup-execute-bit.md`, fix-up 1 (`plans/briefs/VF13-fixup-1.md`: a setuid row,
  from the security review).
- **Who built it:** Codex, from both briefs (`f91aecf`, `bdc734e`).
- **Reviews:** security review on the build: no findings; one test gap (no source file with a special bit, so the
  test's `0o7777` mask proved less than the brief said), closed by fix-up 1. Verifier: not required (spec).
- **Verified:** red first on its assertion (`scripts/run.sh` 0o600 against 0o700); `voice-core` green (245 tests).
  V1's mutations, each caught and restored (`cp`, `cmp`): copy the full source mode; test `0o111` in place of
  `0o100`; take `0o4700` of the source in the 0700 branch (caught by `owner-only`); always 0600; and carry setuid
  with the chmod moved after the copy (caught by `setuid-run`, 2496 against 448). Full `ci-local.sh` at the land.
- **Learned:** setuid on the copy can't leak in today's order, because writing the bytes after the chmod clears it;
  the setuid row guards a chmod moved after the copy (fix-up 1's own mutation, the chmod before the copy, was
  caught by `owner-only` instead, for that reason).
- **Not verified:** a by-hand restore of a backed-up skill through the app (the unit test drives the real
  filesystem); Linux.

## PB8.9b3: the screens for opening a saved assistant and taking the newest version (2026-11-13, lane: V1)

- **Why:** PB8.9b1 and PB8.9b2 built opening a saved assistant on a member computer and taking each newer version
  there, with no screen (PB8.9, step 1.2). UI only: no Rust, app command or DTO change.
- **What:** *Make a new assistant* gains a card, *Open one you saved on GitHub*: nothing is fetched until *Look on
  GitHub*; signing in first when needed (the list follows at once); each saved assistant with its repo, *Open
  <Name>* or *Already on this computer*; after an open, the api's message (which names any backup of an older one)
  and *Next: give permission*, the permission screen. While an open runs, *Make it*, *Back*, the brought-in *Open*
  and *Your assistants* are locked, with *Wait for Voice to finish opening it before you leave.* A member computer's
  Save card shows the api's sentence naming who saves the assistant, in place of the save choices, and *Take the
  newest version* (signing in first when needed); the answer's assistant replaces the app's. `GithubSignIn` takes
  its lead sentence as a prop.
- **Briefs:** `plans/briefs/PB8.9b3-screens.md`, fix-up 1 (`plans/briefs/PB8.9b3-fixup-1.md`: the Verifier's two
  should-fixes and two nits).
- **Who built it:** Codex, from both briefs (`7df10c9`, `f9e14aa`).
- **Reviews:** Verifier (Fable) on `7df10c9`: PASS, two should-fixes (an open could be left by *Your assistants* or
  the brought-in *Open*; a sign-in whose re-list failed asked to sign in again, and a busy form skipped the
  re-list), four nits. Both should-fixes and two nits fixed in fix-up 1 (58 added lines, files she saw). Security
  review on `7df10c9`: no findings (no `v-html` or bound URLs; every failure through `failureMessage`; no new
  command or capability). Fix-up 1's delta reviewed by V1 by reading: it renders no new data, only a fixed
  sentence, and adds no call.
- **Known limits (nits left):** leaving the Save step mid-take drops the `updated` emit, so the side panel keeps an
  old name until the assistant is reopened; `GithubSignIn`'s failure fallback still says "or keep your assistant on
  this computer only" in the open and take flows.
- **Verified:** Codex reports every red first and 20 mutations caught on the build, 12 on fix-up 1 (`cp`, `cmp`),
  and the UI tests (651), typecheck and build green. The Verifier ran the five touched test files (89 tests) and 7
  mutations of her own, all caught. Full `ci-local.sh` at the land.
- **Not verified:** V1's own UI test run was refused by the resource gate's suite mutex (other lanes' suites); it
  rests on Codex's and the Verifier's runs and the land's gate. No visual pass: a walk is owed (light and dark).

## PB8.9b2: take the newest version (2026-11-13, lane: V1)

- **Why:** PB8.9b1 opens a saved assistant on a member computer, but nothing there could take the versions the
  building computer saves after that (PB8.9, step 1.2). Screens are PB8.9b3.
- **What:** `Saver::take_newest` and `voice_api::save::take_newest_in`. Only a member computer takes a version
  (`not_a_member` otherwise, before any git or HTTP call). The member folder must be a plain folder, git must be
  there (`NEEDS_GIT`), and `backup.git`'s origin must be exactly the record's repo, all before any HTTP call or
  fetch. `main` is fetched into `refs/voice/incoming`; fast-forward only (`not_newer` otherwise). Before anything is
  written, every file Voice wrote must still match its saved bytes (`changed_here` names the first that doesn't). The
  new version is staged and checked the way PB8.9b1 checks an open (the shared check), then applied file by file
  with a rollback on any failure, `refs/heads/main` moved with a compare-and-swap, and the record's builder updated
  from the `Saved-on:` trailer. `private.json` is never read, written or removed. When Voice turned the assistant
  on, the installed SKILL.md is refreshed; a failed refresh keeps the update and says so. The API locks the
  existing state folder only after the assistant is found (never creating it). App command `take_newest` (no
  screen), `voice open --update <slug>`.
- **Briefs:** `plans/briefs/PB8.9b2-take-newest.md`, fix-up 1 (`plans/briefs/PB8.9b2-fixup-1.md`: the first
  Verifier's and the security review's findings, Claude's review) and fix-up 2 (`plans/briefs/PB8.9b2-fixup-2.md`:
  the delta Verifier's two nits).
- **Who built it:** Codex, from every brief (`1bbef28`, `4176aed`, `1482606`). Her sandbox blocked the socket tests
  and the UI install on the first build; V1 ran those outside it.
- **Reviews:** Verifier (Fable) on `1bbef28`: should-fixes, the lock made an empty state folder for an unknown
  name, the fetch didn't check the saved copy's origin, a linked member folder wasn't refused, missing tests (modes
  in the listing, a removed file's rollback, history refusal leaving `main` and the record), the CLI's usage
  errors. Security review on `1bbef28`: one LOW (the same empty state folder). All fixed in fix-up 1. Delta
  Verifier (Opus) on `4176aed`: PASS, three nits; two fixed in fix-up 2 (60 added lines, within her pass), the third
  recorded below. Security review of the whole slice and the fix-up 1 delta: no findings. Security review of the
  fix-up 2 delta (next run): no findings.
- **Known limits:** a new version that turns a saved file into a folder, or a folder into a file, is refused with
  the "changed on this computer" sentence (it fails safe; found by the security review by reading, not
  reproduced). An interrupted take (a failed rollback, or the process killed between the first rename and the
  `main` update) leaves files the next take calls changed here. The member-folder check uses
  `~/.claude/crew/<slug>` while the writes use `member.dir`; the API, the only caller, builds both from the same
  `crew_dir(home)`.
- **Verified:** the voice-save, voice-api and voice-cli tests (2 threads) passed on `4176aed`. The Verifier ran
  `take` 23/23, `save` 34/34, CLI `open` 5/5 and every `voice open` argument combination on the built binary, and
  one mutation (the removed-file rollback; the new test caught it, the old one didn't). Codex reports every red on
  the base and 8 mutations caught for fix-up 2 (each restored by `cp` and `cmp`). V1's own mutation on fix-up 2
  (the git check moved back after the origin check): `missing_git_is_reported_before_origin_check` failed, restored
  by `cp` and `cmp`. Full `ci-local.sh` at the land.
- **Not verified:** no live take against a real GitHub repo: that is PB8.9's attended phase 4.

## PB8.9b1: open an assistant you saved on GitHub (2026-11-13, lane: V1)

- **Why:** one assistant is used on several computers (PB8.9, step 1.2). One computer builds her and saves her
  (paraphrase only) to a private GitHub repo; until now nothing could open that copy anywhere else. PB8.9b was
  split three ways at pickup: this slice (the engine, two app commands, `voice open`), PB8.9b2 (take the newest
  version) and PB8.9b3 (the screens).
- **What:** `voice open` lists the signed-in account's private repos (at most 100, newest pushed first) whose
  description is Voice's or whose name ends `-assistant`, and the assistants in each one's `crew/` on `main`
  (each `member.json` read through the contents API, at most 20 per repo). `voice open <owner>/<repo> <slug>`
  checks the repo is private, fetches `main` (git's object checks on) into a fresh bare `backup.git` inside a 0700
  staging folder under `~/.claude/crew/`, and writes out only `crew/<slug>/`: plain files only, every path part a
  plain ASCII name (no dot-files, so no `.git`), the deny list, 10 MiB a file, 50 MiB and 2,000 files in all,
  never `private.json` by any spelling. The member must name `~/.claude/state/<slug>` as its private folder and
  pass the privacy check and bring-in's own check. Only then is an older assistant backed up (PB8.7b's code, now
  shared by bring-in and open) and the copy moved in with no-replace renames. `save.json` records
  `role: member` and the building computer's name. Permission is asked again. On a member computer Save and all
  three save choices refuse with a sentence naming that computer. Save now adds a `Saved-on: <computer>` trailer,
  which is where the name comes from. App commands `saved_on_github` and `open_saved` (paired with `voice open`);
  `save_options` carries `memberComputer`. No screens.
- **Briefs:** `plans/briefs/PB8.9b1-open-saved.md`, fix-up 1 (Claude's review: a finished open reported as failed,
  a damaged `save.json` blocking a new choice, edge spaces in a computer name, bring-in's member check, unused
  parameters, CLI help), fix-up 2 (the Verifier's and the security review's findings, below) and fix-up 3
  (`plans/briefs/PB8.9b1-fixup-3.md`: the repeat Verifier's should-fix).
- **Who built it:** Codex, from every brief. Her sandbox blocks sockets, so the five Ask tests fail there; V1 ran
  the full gate outside it.
- **Reviews:** security review (sub-agent) on `aeb3074`: no HIGH; MEDIUM, a saved copy could plant a working
  `.git` folder; LOWs: a `Private.json` spelling, an unbounded fetch, invisible characters in a computer name,
  `member.json` keys only the Python kit reads. Verifier (Fable) on `aeb3074`: FAIL, must-fix: on a
  case-insensitive disk a `Private.json` (or `private.jſon`) from the saved copy was read as `private.json`;
  should-fixes: raw control characters in a refusal sentence, a false sentence for a mistyped slug, `.git` folders.
  All fixed in fix-up 2 except the two below.
- **Known limits:** the fetch takes all of `main`'s history (PB8.9b2's fast-forward check needs it; the repo is the
  person's own); `member.json` keys only the Python kit reads (such as `queues`) aren't checked on open. The
  SKILL.md's `voice` command is the building computer's (`"$HOME/Applications/…"` when both install there).
- **Fix-up 3:** an open that fails after staging (an assistant already here, the state refusal, the member
  check, a placing error, a failed consent reset) now removes the empty `~/.claude/crew`, `~/.claude/state/<slug>`
  and `~/.claude/state` folders it made, each with `remove_dir` (an empty folder only), each only when Voice made
  it. The fetch test checks the object-check setting comes before `fetch`.
- **Verified:** full `ci-local.sh` passed on `aeb3074` and on `96c5f11` (fix-up 3; `ci-local: all passed`). The new
  test went red on its assertion before the fix (Codex) and again when V1 removed the crew cleanup (mutation check,
  file restored and `cmp`-checked). Verifier (Fable) FAIL on `aeb3074`, fixed in fix-up 2; repeat Verifier (Opus)
  PASS on `0bdd67f` with one should-fix (fix-up 3); delta Verifier (Opus) PASS on `96c5f11`, no must- or
  should-fix. Security review on `aeb3074` (MEDIUM `.git`, fixed) and on the fix-up 3 delta (no findings).
- **Not verified:** nothing tests the state-folder cleanup after a failed consent reset (it can't be made to fail
  in a test; correct by reading, per the Verifier). No live open against a real GitHub repo: that is PB8.9's
  attended phase 4. When an older copy exists and the open fails, empty `~/.claude/voice-backups/<slug>` folders
  can stay behind, as bring-in already does.

## PB8.7e: replace the old one when turning an assistant on (2026-11-13, lane: V1)

- **Why:** an assistant made before Voice left `~/.claude/skills/<slug>/` and a free-text line in
  `~/.claude/CLAUDE.md`. Turning on refused because of the old skill folder (`install::turn_on`), but the
  app hid the reason behind its generic "nothing in your Claude folder was changed". Seen on a tester's
  Mac with 0.1.2. Now PB8.9a, step 1.1 of the PB8.9 plan (one assistant, taught from every computer).
- **What:** `voice_core::replace_old`. `find` is read-only: it finds an unclaimed skill folder and the
  CLAUDE.md lines outside Voice's markers that mention `/<slug>`. `replace` backs both up first
  (`backup::back_up`, byte-verified), then renames the skill aside in its own folder and checks it
  against the backup. It checks that CLAUDE.md's bytes still equal the backup and that each found line
  is still at its number, drops exactly those lines through the install journal (line endings and the
  final newline kept), then deletes the aside folder. Any failure before the rewrite puts everything
  back and removes the new backup (and its parent, when Voice made it). A failure after the rewrite is
  a success that names what's left over. The API's status reports `oldOne` (skill and lines, each cut
  to 200 characters). `turn_on` takes `TurnOnRequest { slug, replaceOld }`, refuses an old skill with
  the real sentence, and on a replace names the backup folder. `voice on --replace-old` does the same.
  Turn on shows the old one, offers *Replace the old one*, and offers *Turn <name> on and keep those
  lines* when only lines were found. Turning off never puts the old one back.
- **Briefs:** `plans/briefs/PB8.7e-replace-old.md`, then fix-ups 1 to 4. Fix-up 1: stale line numbers,
  and the sentence after a failed turn-on. Fix-up 2: the first Verifier's findings, plus a `find` error
  that no longer blocks a plain turn-on. Fix-up 3: the rollback-failed sentence printed a literal
  `<stamp>`. Fix-up 4: after a stamp collision that sentence named the wrong backup folder.
- **Who built it:** Codex, from every brief. Her sandbox blocks sockets, so V1 ran the API and UI
  suites outside it.
- **Verified (this run, on the rebased branch):** voice-core's tests (274 with fix-up 4) and
  `TurnOn.test.ts` (16, its first run anywhere). Mutations, each by `mutate-check.sh`, all killed:
  fix-up 3's sentence back to `<stamp>`, `says` without the stamp check and without its whole-sentence
  comparison; fix-up 4's sentence naming the stamp again, a suffix check that takes any digit, and `says`
  without the name check. Earlier runs' red and mutations are in the briefs' history; the full gate ran
  at the land.
- **Reviews:** Verifier (Fable) on fix-up 1's head: FAIL, three should-fixes, fixed in fix-up 2.
  Repeat Verifier (Opus) on `30aa6eb`: PASS, no must-fix. One should-fix (the backup name after a
  collision), which the security review (sub-task) also found as a LOW, fixed in fix-up 4. Delta
  Verifier (Opus) on `4c88d93`: PASS, no must- or should-fix (nit: the rejection list pins no empty
  name, `..` or `-0`; the code rejects them). Security review: no HIGH or MEDIUM.
- **Known limits, kept:** a save to CLAUDE.md in the microseconds between the byte check and the
  rewrite is lost (closing it needs a lock); after a failed rollback, a retry in the same second says
  "changed", and a later one goes ahead on what now sits at the skill path and leaves the first aside
  folder where it is (it and its backup are the ones the rollback-failed sentence named); `voice on --replace-old` doesn't list the lines
  before it removes them, and the screen lists them as found at status time (lines added since are
  removed too, after being backed up); the `~/.claude/` wording assumes the default Claude folder, as
  `backup.rs`'s sentences do; a chmod on the backup's parent could be sent through a link swapped in by
  a process running as the same person. The backup drops execute bits: filed as VF13 (`pxFzgciN`).
- **Not verified:** a live replace on a tester's Mac (walk owed: an older skill and line, *Replace the
  old one*, the backup folder holds both, turning off leaves them out).

## VF7c: the rest of the daily-limit words follow a subscription sign-in (2026-11-13, lane: V1)

- **Why:** VF7b's out-of-scope list. Three screen sentences still described the daily limit as always
  applying, which is wrong under a Claude subscription in a testers' build.
- **What:** under a subscription, Connect Claude's first paragraph says Voice is signed in with the
  person's Claude subscription and uses their plan; the Build screen says it stops for the day when
  Claude Code says the plan is nearly used up, unless *Keep going* is on; the new-panel note says each
  assistant's turns stop for the day the same way. No dollars. A Console sign-in, a sign-in that isn't
  ready yet, a failed check and every public build keep today's words exactly. Connect Claude uses the
  limit card's own condition (`status.ready && status.subscription`); `BuildRun` emits `subscription`
  from a watch on its spend (`usage` is set exactly under a subscription), and `Build` follows it;
  `NewPanel` calls `claudeCheck()` on its own, so a slow or failed check never holds up the list or the
  form. UI only: no DTO, Rust or generated type changes. Brief: `plans/briefs/VF7c-subscription-words.md`.
- **Left out:** the permission (consent) text. Changing it bumps the consent version, which asks every
  person again, and the card said public builds keep today's words: V-Q20, card VF7d (`XwB1BQNw`).
- **Who built it:** Codex, in two dispatches: the specs first (7 new tests red, each on a missing sentence
  or emit), then the code from a fresh run with the specs frozen (blob hashes unchanged).
- **Verified:** the UI suite (45 files, 619 tests) and its typecheck, run outside Codex's sandbox.
  Mutations, each by `mutate-check.sh` (backup, `cmp` restore): Connect Claude without `ready` and
  without `subscription`; BuildRun always `true` and without its repeat check; Build not listening;
  NewPanel without `ready` and without `subscription`, a failed check that shows an error, and the list
  waiting on the check: all killed. One survived, by design: an emit when spend is empty, a branch the
  screen never reaches (spend starts empty and is never emptied again); the guard is there for the type.
- **Reviews:** security review (sub-task): no findings. `claude_check` starts no sign-in, takes no lock
  and shows no message from the check on the panel. Verifier not required by the spec.
- **Not verified:** a real subscription sign-in in a testers' build (walk owed with VF7b's: Connect
  Claude, Build and a new panel show the subscription words).

## VF7b: no daily limit under a Claude subscription (2026-11-13, lane: V1)

- **Why:** V-Q16's answer. Signed in with a Claude subscription (testers' builds only), Voice stops for
  the day only when Claude Code says the plan is nearly used up (V-Q8's plan guard). The step amount
  stays, because `--max-budget-usd` is the only stop inside a call. A Console sign-in and every public
  build keep the $50 day and $5 step word for word.
- **What:** `Cap::for_sign_in(subscription)` drops the daily part and keeps the step; a saved step of 0
  becomes the $5 default, so a call under a subscription always has a stop (*Keep going* is unchanged and
  still passes none). It is applied with the Claude check's own `Ready::subscription` wherever a session
  is opened for calls: CLI `build`, `interview draft`, `refresh propose` and `apply` (through `cap_for`,
  which now runs after the check, so `--daily-cap-usd` is ignored under a subscription); the app's build,
  interview, both refresh flows and `ask` (through `building::open`); panels (`ClaudeTurns::new`). A place
  that forgot it would keep the daily limit, the safer side. `voice limit show` and `set` print
  `text::LIMIT_SUBSCRIPTION` / `LIMIT_SAVED_SUBSCRIPTION` under a subscription (`set` still saves the
  Console amounts, and drops the state lock before it checks the sign-in). `dto::ClaudeStatus` gains
  `subscription`; Connect Claude's limit card then shows only that sentence, and its dollar fields wait for
  the Claude check so a subscription never sees them for a moment. Briefs:
  `plans/briefs/VF7b-subscription-limit.md` and `VF7b-fixup1-review-findings.md`.
- **Who built it:** Codex, from both briefs. Her sandbox blocked sockets and pnpm, so V1 ran the
  integration, CLI and UI suites outside it.
- **Verified:** red first for the cap and `cap_for` tests (Codex). Outside the sandbox: the 29
  subscription-named tests in voice-agent, voice-api and voice-cli under `--features claude-subscription`,
  `cap_tests` and `explicit_call_cap_above_the_day_is_refused` in the public build, the UI suite (605
  passed after the fix-up; 604 before) and its typecheck. Each new call-site test pairs a `claude.ai` stub
  that runs past a $1.00 day with an `api_key` stub refused with the limit sentence. Mutations, each
  killed on an assertion, files restored and `cmp`-checked: `for_sign_in` returning `self`, zeroing the
  step, keeping a 0 step; `cap_for` ignoring the sign-in; `building::open` ignoring it; `ready_status`
  always false; each of the six call sites (CLI build, refresh propose, refresh apply, interview's
  new-session branch, the app's interview draft and refresh apply) passing `false`; the CLI interview's
  open; Connect Claude's subscription branch, its `ready` condition, its wait for the check and its
  `!signingIn`.
- **Reviews:** security review (sub-task): no HIGH or MEDIUM; three LOWs, two fixed in fix-up 1 (the 0
  step, the lock held during the sign-in check). Verifier (Fable) on `41c3a27`: no must-fix; should-fixes
  fixed in fix-up 1 (`--daily-cap-usd` still clamped the step; six untested call sites), nits fixed
  (literal expected sentences, two unpinned UI conditions). Kept as a known limit (security LOW 1,
  Verifier should-fix 2): the sign-in is read once when a run starts, so a person who signs out and back
  in with a Console account during a running build or panel finishes that run with no daily limit, each
  call still under its step stop. It needs the payer's own action.
- **Repeat Verifier (Opus) on `81edaec`:** PASS, no must- or should-fix. Nits kept as they are: under a
  subscription `--daily-cap-usd` isn't checked at all, so a bad value is ignored silently; build, interview
  draft and refresh apply now find and check Claude Code before they refuse a bad limit pair or a damaged
  `limit.json`, while refresh propose still refuses first (a test pins it), so with Claude Code also
  missing a person sees that error first and the limit error on the next try; `cap_tests` leaves its
  temp folder behind when it fails.
- **Not verified:** panels under a subscription (`voice-panel-runner` has no `claude-subscription`
  feature; checked by reading). A real subscription sign-in in a testers' build (walk owed, attended):
  Connect Claude's card, `voice limit show`, and a build past the saved daily amount.
- **Left:** the other words that still describe the daily limit as always applying (Connect Claude's first
  paragraph, the Build screen, the panels note, the consent text) are VF7c (`wHxQqwcA`, Backlog on VF7b).

## VO16.2b: Voice pins radio-panels v0.1.0 and deletes builder/panels (2026-11-12, lane: V1)

- **Why:** the deliberation protocol moved out of voice into the shared public repo `awna-ai/radio` (VO16.2, the
  Radio's half). Voice now uses that copy instead of keeping its own.
- **What:** `builder/api` and `builder/panel-runner` depend on
  `radio-panels = { git = "https://github.com/awna-ai/radio", tag = "v0.1.0" }`; `Cargo.lock` pins commit
  `03ee956`. `builder/panels` leaves the workspace and is deleted (its 66 reference fixtures and tests live in the
  Radio repo). The moved crate's one code change is `Dissent.crewmate` → `member`: a closed panel's `result.json`
  now saves `member`, one saved before still reads through a private `SavedDissent` with a `crewmate` alias (never
  rewritten), and the api reads `member`. `Cargo.lock`: serde_json 1.0.154 → 1.0.151 (radio-panels pins it exactly,
  same features); the re-resolve also flipped `cssparser-macros`' syn pick (it accepts `>=2,<4`), restored by hand
  to `syn 3.0.9` so nothing else moves (`cargo metadata --locked` accepts it). Briefs:
  `plans/briefs/VO16.2b-pin-radio-panels.md`, `-fixup-1.md`.
- **Who wrote it:** Codex, from the brief (she stopped correctly on the syn flip; resumed after the fix) and one
  fix-up; Claude reviewed it.
- **Dependency intake:** `awna-ai/radio` is public, MIT, our own org; the tag resolves to the locked commit locally
  and on GitHub; no `build.rs`, proc-macro or `.cargo` config in it; no package new to voice's lock; its source
  diff against voice's old `builder/panels` is the one rename plus two generator comments (security review and
  Verifier each checked with `diff`). serde_json 1.0.152 to 1.0.154 carry no security fix (release notes and a
  source diff: a `-0` fix under `arbitrary_precision`, which voice doesn't enable, `as_f32` finiteness, the
  position reported for invalid UTF-8, a no_std hasher).
- **Security review (Opus):** no HIGH or MEDIUM. LOW, recorded, not fixed here: radio-panels' exact `=` pins mean
  voice can't move serde, serde_json or regex without a new Radio tag (a Radio-side choice); the tag is unsigned,
  so a later `cargo update` should check the commit it moves to (`--locked` builds can't follow a moved tag); a
  saved dissent entry still accepts unknown keys, as before (dropped on re-serialize).
- **Verifier (Fable, `a215985`, now `6265f12`): PASS**, one should-fix: no test checked the name a real close saves (blanking
  `member` in the `From` impl survived). Fix-up 1 (`2887aa8`, now `1498193`) asserts it in the 15-minute time-box test; the
  mutation now fails. Nits left: a `result.json` written now can't be read by an older Voice; the reported column
  of an invalid-UTF-8 error in a growth record can differ by serde_json version; no `.ai/DECISIONS.md` entry for the
  first git dependency. Repeat Verifier (Opus) PASS on `3677588` (fix-up 1 and the record).
- **Rebased (run `193704-r1`):** the first land passed `ci-local.sh` but lost the push race to PB8.8, and the
  rebase conflicted only in `Cargo.lock` (PB8.8's 0.1.1 → 0.1.2 bump next to the deleted `voice-panels` entry);
  resolved by keeping the deletion, `cargo metadata --locked` accepts it. `git range-diff`: every commit `=` except
  the build commit, whose change is those version lines. Nothing on `main` names `voice_panels` or `builder/panels`.
  Repeat Verifier (Opus) PASS on `019e06c`: range-diff and lock checked, `cargo test -p voice-panel-runner
  -p voice-api` 538 passed.
- **Verified:** red first (the new-key api test failed on unchanged code; the old-key api test and the reopen test
  failed after the switch, before the alias); mutations killed: the alias removed, the api reading `crewmate`, the
  `From` impl blanking `member`; Verifier's scratch probe: a real time-box close with dissent, its key renamed to
  `crewmate`, read by status, list and detail and resumed, file unchanged; `cargo test -p voice-panel-runner
  -p voice-api` 533 passed; workspace clippy clean; `bash scripts/ci-local.sh` at the land.
- **Not verified:** a clean-machine build fetching the git dependency with an empty cargo cache (the cache here was
  warm); radio-panels' own tests (they run in the Radio repo).

## PB8.7c: choose which of the older assistant's own files come in (2026-11-12, lane: V1)

- **Why:** PB8.7b brought an older assistant's history in, but its own files (identity, autonomy, interview,
  lens, decisions, measurements, briefs, private settings) stayed behind and the new folder was all template.
- **What:** `voice_core::old_files` offers the older folder's `IDENTITY.md`, `autonomy.md`, `interview.md`,
  `lens.md`, `decisions.md`, `measurements.md`, `briefs` and `private.json`, each with a plain reason when it
  can't come in (a link, not a plain file, shared with another file by a hard link, unreadable, too big, not
  plain text, an autonomy list Voice can't read, private settings that change more than privacy or wouldn't
  work). `bring_in` takes the ticked names, refuses an unoffered one before the backup, then copies the
  checked bytes from the backup's copy over the template through folder handles (`openat`, no link
  followed), 0600, and reads the folder back (`read_member`, the filters compiled, the anonymizer rules
  parsed); any failure undoes the whole bring-in. `SKILL.md` and `member.json` stay Voice's. `voice new
  --bring-in --leave <file>`, `voice existing` and the tick boxes on *Make a new assistant* share it. Briefs:
  `plans/briefs/PB8.7c-choose-old-files.md`, `-fixup-1.md`, `-fixup-2.md`, `-fixup-3.md`.
- **Decisions at pickup** (the spec leaves them open; each takes the safe side): `decisions.md` capped at
  256 KiB and `briefs/codebook.md` at 64 KiB, the sizes Voice reads; `private.json` may hold only `filters` and
  `anonymizer`, since `read_member` lets any other key replace a `member.json` field (name, private folder);
  `briefs` is one level of plain files, at most 64, `.DS_Store` skipped.
- **Who wrote it:** Codex, from the brief and two fix-ups; Claude reviewed it. Fix-up 1 (security review LOW
  1–4, Verifier 1–6): a broken filter, an empty filter (it would mark all text secret) or a bad anonymizer
  setting came in and broke every later run; hard-linked and unreadable files; `.DS_Store`; codebook case;
  writes by path; the words said "untick" in the CLI; unpinned link guards and cap boundaries. Fix-up 2 (my
  review): fix-up 1 had made the core test helpers part of the release library.
- **Verified so far:** red first per Codex's runs (24 core, 6 API, 6 CLI in the build; fix-up 1's privacy, file
  and words tests). Screen tests: 3 fail against `main`'s screen, pass with it (83 green, typecheck clean).
  My mutations: dropping the 0600 `set_permissions` and dropping the consent restore each fail a test.
  Security review (Opus, `20018ca`): no HIGH or MEDIUM, four LOW, fixed in fix-up 1 (LOW 4b, a failed clean-up
  leaving a half-made folder, is PB8.7b's existing behaviour). Verifier (Fable, `20018ca`): claims 1, 2, 4, 5
  verified, 3 and 6 partly; 8 mutations killed, 9 survived (pinned in fix-up 1).
- **The delta passes and fix-up 3** (run `125732-r1`): delta security review (Opus, `20018ca..8b2fb60`): no HIGH
  or MEDIUM, three LOW: `private.json` filters Voice never reads were compiled (a large file of them stalled the
  offer), a filter matching empty text (`(?:)`, `|`, `a*`) still came in and marked all text secret, and a hard
  link planted in the new folder was written through. Delta Verifier (Opus, same range): PASS on reading (the
  machine's load gate held, so no mutation ran), one should-fix: a `briefs` folder Voice can list but not
  search made the offer fail instead of leaving `briefs` out. Fix-up 3 (`plans/briefs/PB8.7c-fixup-3.md`,
  Codex, `1a2335e`) fixes all four: only the three filters Voice compiles are compiled; `check_pattern`
  refuses a pattern matching empty text; each target is unlinked and created fresh (`O_EXCL`), so a planted
  link of either kind is replaced, never written through (two fix-up 1 tests now say "replaces"); entry and
  metadata errors in `briefs` are the `READ` problem. Red first per Codex. My mutations on fix-up 3: no
  `unlinkat` fails 4 tests, no empty-match check fails 5. The delta Verifier's six unrun mutations: I ran
  five on `1a2335e` (no link-count check, no `.DS_Store` skip, a case-sensitive codebook cap, unreadable as
  `FILE`, no `O_NOFOLLOW` on folders), each failed its test; the sixth (no consent restore) is the one
  killed above. Repeat Verifier (Opus, `0178ed3..1a2335e`): PASS on reading (the gate held again), two nits
  left: `.` as a filter still matches nearly everything (fails closed, toward hiding more), and no test puts
  a folder at a target name (it errors into the undo, by reading).
- **Gate:** `bash scripts/ci-local.sh` all passed on `1a2335e` (2 workers, the load gate at throttle).
- **Known limits:** the after-copy check is a second line of defence the offer rules already cover, tested
  through a private seam. The offer's link-count check and the read that follows it are two path lookups, and
  the after-copy read-back reads by path: a same-user race only. Light and dark not looked at (owed to an
  attended pass).

## PB8.7b: back an older assistant up, then bring its history in (2026-11-12, lane: V1)

- **Why:** PB8.7a made Voice refuse a name an older assistant already used. This slice offers the way
  through: back the older one up, then make the Voice assistant over its kept history, so *Put it together*
  merges the old `decisions.jsonl` instead of replacing it.
- **What:** `voice_core::backup::back_up` copies the older assistant's private folder, its skill, `CLAUDE.md`
  and its old member folder into `~/.claude/voice-backups/<slug>/<stamp>/` (0700 folders, 0600 files). It
  never follows a link except a linked `CLAUDE.md` itself, refuses a FIFO or device without blocking, checks
  every byte and link target of the copy, and removes the copy on any failure.
  `voice_api::assistants::bring_in` refuses first (a linked or file private folder, a
  `decisions-before-voice.jsonl` already there, a `decisions.jsonl` that is a link or folder), holds the state
  lock, backs up, renames `decisions.jsonl` to `decisions-before-voice.jsonl` (hard link then remove, never
  overwriting), makes the assistant and clears consent, and undoes all of it on failure. `voice new
  --bring-in`, the `bring_in_assistant` command and *Back it up and bring it in* on *Make a new assistant*
  share it; `voice existing` and the screen say whether an older one can be brought in. The older skill,
  `CLAUDE.md` and old folder are never changed here (PB8.7e takes them out). Briefs:
  `plans/briefs/PB8.7b-back-up-and-bring-in.md`, `-fixup-1.md`, `-fixup-2.md`.
- **Who wrote it:** Codex, from the brief and two fix-ups; Claude reviewed it. Fix-up 1 (review): `voice
  existing` said "can't" twice; `local_stamp` copied `local_day` (it now sits beside it in
  `voice_agent::ledger`, sharing one `localtime_r`), the bring-in code sat below a test module, and the two
  make paths repeated their request checks. Fix-up 2 (security review LOW 1, LOW 2 and a nit; Verifier A, C,
  D, E, F): the screen showed the "check there's space" sentence for every backup refusal (now the backup's
  own sentence); a linked or folder `decisions.jsonl` was called "a history from before Voice"; an old skill
  naming `~/.claude` as its folder made the backup copy itself; the new backup folder was briefly 0755 and
  existing parents were never tightened (now 0700 from the start, owner checked); two 64 KiB buffers per
  folder level overflowed the app's 2 MiB thread at about 15 levels (now one heap pair; the 60-level red test
  aborted before); the backup is kept when the old history can't be put back; the Make button read "Making
  it…" while backing up. Fix-up 3 (repeat Verifier, claim 3): a source inside `voice-backups` (an old
  `SKILL.md` naming `~/.claude/voice-backups/<slug>/member.json`) still copied itself; the check now refuses
  either direction, and `<stamp>` is set 0700 again whatever the umask.
- **Verified:** red first for every new test (Codex's runs: six core tests against a stub, ten API tests, three
  CLI, six screen, the lockdown list; fix-up 2's reds included the deep-folder abort). Green at 2 workers:
  core backup 12, API bring-in 11, CLI assistants 12, screen 12, app lockdown 8, fmt and clippy clean.
  Security review (Opus, `079b8c0`): no HIGH or MEDIUM; LOW 1, LOW 2 and the nit fixed in fix-up 2.
  Verifier (Fable, `079b8c0`): no data-loss path; the hazard verified (skipping the rename leaves 2 of 4
  questions after a merge); 6 of 9 mutations caught, the 3 survivors (open flags, verify pass, linked
  `<slug>`) now have tests or are noted below; races judged accepted limits for a single-user app.
  Repeat Verifier (Opus, `35c7b02`): 7 of 8 verified, claim 3 refuted in part (fixed in fix-up 3, red then
  13 core backup tests green); her mutation putting the buffers back on the stack aborted the deep-folder
  test (restored, `cmp` clean). Probes on APFS: other letter case and a linked `~/.claude` are refused.
- **Known limits:** `decisions-before-voice.jsonl` is a History input (the plan's PB8.7 decision), and merge
  lets History win a duplicate id (tested in `corpus_rules.rs`, mirrored in the Python merge). So an
  interview record an older merged `decisions.jsonl` also holds is re-split rather than always trained. No
  record is lost; changing that rule is out of this slice. The `O_NOFOLLOW` and `O_NONBLOCK` open flags only
  matter in a race and have no test. The state lock, the refusal of a backup folder another user owns, and
  keeping the backup when `decisions.jsonl` can't be put back are read, not tested. Light and dark screens were not
  looked at (owed to an attended pass).

## PB8.7a: look before making, never reuse an older assistant's folders silently (2026-11-12, lane: V1)

- **Why:** making an assistant whose name matched one built before Voice silently reused its private
  folder (`~/.claude/state/<slug>/`); a later *Put it together* would replace a `decisions.jsonl` Voice
  never wrote, which may be that assistant's only full history. PB8.7 was split at pickup into PB8.7a to
  PB8.7e (the family's decisions are in lane V's spec, § PB8.7); this is the first.
- **What:** `voice_core::existing::find` reports an older assistant of a slug: its private folder holding a
  file (names and a count only), a skill Voice's record doesn't claim, `CLAUDE.md` lines naming `/<slug>`
  outside Voice's markers, and the member folder its old `SKILL.md` names. A name whose Voice crew folder
  exists has nothing older. `new_assistant` and `voice new` refuse while anything is found, making and
  changing nothing; `find_existing` and `voice existing` report it, and *Make a new assistant* checks first
  and lists it in plain words. Briefs: `plans/briefs/PB8.7a-look-before-making.md`, `-fixup-1.md` to
  `-fixup-4.md`.
- **Who wrote it:** Codex, from the brief and four fix-ups; Claude reviewed it. Fix-up 1 (review): Codex had
  added refusals of a linked Claude, `state` or `skills` folder, which turning on supports, so any such
  person could make no assistant; a Voice assistant's own state read as "older"; `CLAUDE.md` was read
  whole before its cap. Fix-up 2 (security review MEDIUM and two LOW, Verifier should-fixes): one capped,
  non-blocking, fstat-checked open per file read (a FIFO or huge `member.json` named by a planted
  `SKILL.md` could hang the check), the old folder never under `~/.claude/state` (a planted `--member`
  there made the finder open a file in the private folder), its `private.json` never opened, an unclosed
  marker hides nothing, a finder error shows the look-before sentence.
  Fix-up 3 (repeat Verifier, Opus, on `36a631e`: 5 of 7, two refuted): the private-folder guard compared
  spelled-out paths, so other letter case (APFS ignores it) or a linked `~/.claude` still reached a
  `member.json` inside it; it now compares device and inode up the candidate's ancestors. A Voice block is
  a begin and the end with its own id.
  Fix-up 4 (repeat Verifier, Opus, on `0ba9a77`: 5 of 5, two should-fixes): pairing each begin with its
  end searched every later line, so a `CLAUDE.md` of unclosed begins near the 4 MiB cap took over ten
  minutes; one pass now maps each end id to its lines. A test for a linked `~/.claude/state`.
- **Verified:** red first for each test (Codex's runs); touched crates' tests 884 passed and screens 579
  passed at 2 workers after fix-up 2; fmt and clippy clean. Mutations caught and restored (`cmp`):
  the screen's found branch and its name-change reset. Security review (Opus): no HIGH; MEDIUM and two
  LOW fixed in fix-up 2. Verifier (Fable, `6c7e738`): 7 of 8 verified, claim 2 refuted in one corner (fixed
  in fix-up 2), probes on scratch homes showed a refused `voice new` leaves the tree byte-identical.
  After fix-up 3: touched crates 886 passed, screens 579 (Codex's run, 2 workers).
  Repeat Verifier (Opus, `0ba9a77`, run `073815-r1`): all 5 claims verified, including probes on APFS that
  letter case, a linked `~/.claude` or `~/.claude/state`, the `/System/Volumes/Data` spelling and `..` all
  reach the private folder's device and inode. Fix-up 4's new test was red first (617 s against its
  10-second bound), then 0.05 s; `voice-core` 205 passed, fmt and clippy clean (Codex, 2 workers).
  Rust mutations caught and restored (`cmp`), each by a named test: the inode guard off, the block skip
  off, an end of any id closing a block, the next end replaced by the id's first, `O_NOFOLLOW` off, the
  plain-file check off, the install record never claiming, a linked state folder not counted, the
  refusal in `voice new` off, the refusal in `new_assistant` off. One survived and is equivalent: skipping
  an unreadable ancestor in the inode walk, since the component walk after it refuses the same folder.
- **Not verified:** a light and dark look at the warning (owed under `## Walks owed`); the old guided
  build's `SKILL.md` on a real machine (the `--member` rule follows `bootstrap/PROMPT.md`'s template); a
  FUSE or bind mirror of the private folder (another device number); a folder swapped between the check
  and the open (a local attacker with write access, as before this slice). A line starting with a Voice
  marker is skipped even outside a block, as before.
- **Known limit (security review, Opus, `6c7e738..d98bc77`: no HIGH or MEDIUM, this LOW kept):** `CLAUDE.md`
  is read through a link, as Claude Code reads it (it is often a dotfiles link), so a `CLAUDE.md` planted
  as a link into the private folder is read, capped, and only the numbers of lines naming `/<slug>` come
  out; nothing of it reaches a screen. Delta Verifier (Opus, `d98bc77`): 4 of 5 verified, the run figures
  left to the land's gate; no findings.
- **Left for PB8.7b:** bringing an older assistant in after a backup. Until then a found name is refused,
  including a Voice assistant whose crew folder was deleted by hand while its state stayed.

## PB8.6: the build shows how far it got and how much is left (2026-11-12, lane: V1)

- **What:** someone watching a real build kept clicking *Run the build again* with no idea how
  many runs it would take. (1) The build counts its paid steps and sends them with each line
  (`build::Progress { line, done, total }`): label parts, distil groups, test batches. The distil share
  is the settings' group count until sorting ends, then the groups that have decisions, so the total
  never grows. `BuildProgress` carries them as `steps` (`None` for a refresh's test). The Build screen
  draws a real bar with "3 of 25 steps done, 22 left."; after a stop or a failure the bar stays with
  "Stopped after 3 of 25 steps, 22 left."; a finished build clears it. (2) A misfit counts how many
  builds that part has stopped (its second tries' rejected replies, `rejected-<stem>-<digits>-2.json`
  in `build/`, at least 1). From the second time the sentence says running the build again is unlikely
  to help, instead of inviting another run. A rejected reply takes the next free second in its name, so
  two failures in one second are both kept and counted. The first failure keeps PB8.5's sentence; grow's
  sentences are unchanged. Briefs: `plans/briefs/PB8.6-build-progress.md`,
  `plans/briefs/PB8.6-fixup1-empty-group-and-style.md`.
- **Who built it:** Codex, from both briefs. Her sandbox can't bind loopback sockets or reach the
  npm registry, so V1 ran every stub test, the screen checks and the mutations on Mimi. Fix-up 1 was
  V1's review: no test covered the total dropping (the stub fills both groups in every existing
  corpus), plus style.
- **Verified (Mimi, load1 200 to 350%):** `cargo test --locked -p voice-build -p voice-api -p voice-grow
  -p voice-cli` with `VOICE_REQUIRE_PARITY=1`: 69 suites ok, the 7 new or changed tests among them.
  `pnpm -C builder/ui typecheck` clean; vitest 45 files, 573 tests passed (before fix-up 2, whose test
  Codex ran: 17 in the file, failing with the guard removed; the land's gate runs them all).
  Mutations (`cp`, restored, `cmp`), each one putting back the old behaviour for one claim, all caught: the count ignored (old
  sentence every time); no free name; any middle counted; distil steps not counted; the total not
  recomputed; `is_misfit` refusing the new ending (the app shows `BUILD_FAILED` again); the checking line
  without steps; the bar only while running; steps not reset between runs; the stopped wording.
- **Reviews:** security review (Opus sub-task): no HIGH or MEDIUM. Two LOW, not taken: the free
  name is check-then-rename, so two builds of one assistant in the same second could lose a rejected
  reply (the build lock already allows one build per assistant); `stopped_times` lists `build/` by path,
  so the person swapping their own folder for a link could change only the count. Verifier (Fable, on
  `e00ff23`, run because the diff adds over 400 lines; the spec said not required): all 7 claims
  verified, each by a mutation or probe; tree left clean. Should-fixes: the `if (progress.steps)` guard
  was untested, fixed in fix-up 2 (a test-only brief, `plans/briefs/PB8.6-fixup2-steps-guard-test.md`;
  the test fails with the guard removed). Not taken: `is_misfit` checks only the opening and ending, as
  on `main`, so its safety still rests on `text::misfit` being the only producer; after a failure while
  sorting, "N left" can overstate by the number of empty groups, since the total is still the upper
  bound (it is exact from the first distil line on, and a whole group with no decisions is rare). Her
  probe also showed a changed corpus starts again at the first-time sentence.
- **Not verified:** the screen in light and dark (walk owed); a real build on a real history (the next
  tester build). Rejected replies are never cleared, so the count is per identical part for the
  assistant's life; a changed part gets a new cache name and starts again at one.

## PB8.5: a label answer that doesn't fit no longer stops the build silently (2026-11-12, lane: V1)

- **What:** a real build (11 label parts) kept part 1 only on its 8th call, and part 2 failed both tries
  of the next run, behind the generic "The build stopped before it finished" line. Three faults, all
  fixed. (1) A label or backtest retry was checked alone. The model answers "didn't fit" with only its
  corrections, so every record it left out counted as missing. Now `Asker::ask_by_id` merges the retry
  over the reply that didn't fit, by id: from the earlier reply it keeps only ids that were asked for
  and not sent again, then checks the merged reply whole. The retry is told every missing record id and
  "you may give only the entries for the ids named above". An id the model made up is only ever counted,
  never written into the retry. Distil and `builder/grow` keep their full-reply retry. (2) Each rejected
  reply is kept with its problem, 0600, in the state folder's `build/` as
  `rejected-<cache name>-<secs>-<try>.json`, and is never reused. (3) The app shows the build's own
  misfit sentence: the part, and counts such as "1 record had no label, 2 labels didn't fit the
  codebook". `text::is_misfit` recognises the sentence by its fixed text; the daily limit still wins
  first. Briefs: `plans/briefs/PB8.5-label-misfit-reason.md`,
  `plans/briefs/PB8.5-fixup1-review-should-fixes.md`.
- **Who built it:** Codex, from both briefs. Her sandbox can't bind loopback sockets, so every
  stub-driven test failed there before any call. V1 ran the reds, greens and mutations on Mimi. V1 also
  wrote the `.ai/SECURITY.md` build-row update. One V1 error, caught by the Verifier and fixed in
  fix-up 1: a `sed` meant for the new tests also turned three existing mined-mail tests from
  `python().expect` into a silent skip.
- **Verified:** red as found, with the original source under the new tests. The partial-retry tests
  stop with "didn't fit twice". In the app, the misfit build showed `BUILD_FAILED` instead of the
  reason. Green: `voice-build`, `voice-api`, `voice-cli` and `voice-grow` all pass. Mutations (`cp`,
  restored, `cmp`): merge returning the reply unchanged fails the 3 partial-retry tests; `is_misfit`
  always false fails `a_misfit_build_shows_its_reason`; removing the rejected write fails
  `two_misfits_keep_both_rejected_replies`; the plain retry text swapped for the partial one fails
  `a_distil_retry_keeps_the_full_reply_instruction`. Full gate: `bash scripts/ci-local.sh` passed on
  `3b290d6` and on `9314bce`, both run with `RUSTC_WRAPPER=` because `sccache` couldn't start
  inside the job's background shell (`Operation not permitted`). The first run on `3b290d6` died on
  that, after clippy had passed.
- **Reviews:** security review (Opus sub-task) found no HIGH or MEDIUM. Of its LOWs, the
  `ids differ:` prefix filter and the stale SECURITY.md line were fixed in fix-up 1. Not taken:
  rejected replies are never swept while the assistant exists. Each one is a paid call's reply, they
  are kept on purpose for walks, and forgetting the assistant removes them. Verifier (Fable, on
  `3b290d6`): all six claims verified; should-fixes (two unpinned behaviours, distil's plural and
  "their" wording, the repeated-id refusal, the stray `sed`) fixed in fix-up 1. Repeat Verifier
  (Opus, on `9314bce`): all seven claims verified, one should-fix: a record id that repeats inside a part is listed missing twice and `label_problems`' count line then reads as a wrong label (no model words leak; only a corpus with repeated ids). Fix-up 2 brief written (`plans/briefs/PB8.5-fixup2-repeated-record-ids.md`).
- **Fix-up 2 (`2a2ceac`, Codex from the brief):** `check_label_reply` and `check_backtest_reply` list
  each missing id once, in first-appearance order, as `ById` does, so the count line matches
  `label_problems`' and is filtered out. Two new tests pin the exact told and shown text. V1 on Mimi:
  green; mutations (`cp`, restored, `cmp`), each dedupe made a no-op in turn, fail only their own
  test, the label one with the Verifier's exact probe text. Security review (Opus sub-task): no
  findings (`missing` is built from the app's own records only). Delta Verifier (Opus, `2a2ceac`):
  PASS, no must-fix or should-fix. Two nits on older behaviour, not taken here: the backtest prompt
  shows a repeated question twice, so answering both copies reads as "predicted twice"; a record
  with an id but no `kind` counts its label as extra, then `label_problems` stops the build with
  "Voice couldn't check its labels". Whether a real corpus can
  produce either was not checked.
- **Not verified:** the cause on the real history. The replies from that build were not kept (that is
  this slice's fix), so the merge answers the lead (retries that hold only corrections) but not
  whatever made the first tries fail. A walk after the next tester build should read the
  `rejected-label-*` files. Also untested: a run that fails twice still starts from scratch on the
  next run. Carrying a rejected reply over into the next run's first try is an option for PB8.6 or
  later.

## VF12: the over-long mail test measures processor time (2026-11-11, lane: V1)

- **What:** `tests/crew_extra_sources_test.py`'s `test_an_over_long_mail_is_skipped_before_the_filters_run`
  gave a whole `crew sources mine` run 5 s on the clock. At load 21 to 32 on an 8-core Mac it took
  7.0 s inside `ci-local.sh` on `lane-v1/VF9` and 8.5 s alone, so VF9's gate could not go green. Now it
  bounds the processor time the mining run used (`resource.getrusage(RUSAGE_CHILDREN)`, user plus
  system) at 3 s. A slow pattern costs processor time; a busy computer costs only clock time. Test
  only. Brief: `plans/briefs/VF12-over-long-mail-processor-time.md`.
- **Who built it:** Codex, from the brief, then a one-line fix-up from V1's review (the bound from 5 s
  to 3 s).
- **Verified:** red as found: the old test failed alone at 8.5 s (load about 280 to 390% of cores).
  Green: the new one uses about 0.5 s of processor time. Mutation (`cp`, restored, `cmp`): with the
  `MAX_MESSAGE_CHARS` skip removed, the run used 4.4 to 4.5 s of processor time (49 s on the clock),
  so at a 5 s bound only the `1 too long` check caught it; at 3 s the processor bound fails first
  (`4.4 not less than 3`). The whole file passed (34 tests).
- **Reviews:** security review (sub-task, on VF9 and VF12 together): no findings; `self.mine` waits for
  the CLI, so `RUSAGE_CHILDREN` counts it, and a full hang still hits its 60 s timeout. Verifier: not
  required (spec says no; test only).

## VF9: the sign-in stop test waits for its files (2026-11-11, lane: V1)

- **What:** `voice-agent`'s `stopped_sign_in_kills_the_process_group_within_a_second` set the stop
  after a fixed 200 ms, then read the `parent` and `pid` files its stand-in writes when it starts. On a
  busy computer the stop could come first, so a file never existed and `Stub::file` panicked with
  `NotFound`. Now the stand-in writes `pid` through a temporary file and `mv`, the stop waits for `pid`
  (polled every 10 ms, at most 10 s), and the one-second bound is timed from the stop, not the start.
  Test only. Brief: `plans/briefs/VF9-sign-in-stop-test.md`.
- **Who built it:** Codex, from the brief. Her sandbox can't open the loopback connection the sign-in
  uses, so none of her test runs reached the test; V1 ran every proof below outside it.
- **Verified:** (run `045310-r1`, load about 160 to 280% of cores) the cause is confirmed: with the
  stand-in slowed by `sleep 0.5`, the old test fails with the same `NotFound` at
  `tests/common/mod.rs:96`, and the new one passes. Mutation (`cp`, restored, `cmp`): `kill_group`
  killing only the parent fails the new test with `pid <n> survived`. 10 of 10 runs in a row passed.
  fmt and clippy clean.
- **Reviews:** security review (sub-task): no findings; it traced that `SIGN_IN_STOPPED` comes only
  after the stop is set, so the bound can't pass by saturating to zero. Verifier: not required (spec
  says no; test only).

## G3.2a: draft practice questions on kinds you name (2026-11-10, lane: V1)

- **What:** `voice interview draft` chose its own kinds of decision: every kind for a full interview,
  or the thin kinds an earlier build's report or labels show for a short one. A helper that already
  knows where an assistant is weak (for example, the kinds its calibration table shows one miss short
  of live) couldn't ask about those kinds, and couldn't keep that round apart from the person's own
  interview. `voice interview draft <MEMBER_DIR> --kind <KIND> [--kind …] [--per-kind <N>]` now drafts
  a practice round: 1 to 5 distinct kinds from the codebook (never `other`), N questions on each (1 to
  4, default 4). It is a new `Form::Practice`, with its own file `interview-practice-questions.json` and
  ledger step `interview-practice`, whatever the corpus holds. The kinds are checked before any lock,
  ledger line or call. `--replace` touches only the practice file. It prints a `voice keep` next step,
  because a practice round's answers are kept one at a time as growth signals, not through
  `interview answer`, which never reaches the practice form. Without `--kind` nothing changes. This is
  what G3.2b's weekly runner calls for a member that has no Voice build report.
  Brief: `plans/briefs/G3.2a-practice-kinds.md`.
- **Who built it:** Codex, in two runs: the tests first (dispatch A), then the code by a fresh run
  that couldn't edit them (dispatch B; the spec's blob hash was unchanged). Her sandbox blocks the CLI
  fixture's sockets, so V1 ran the suites outside it.
- **Verified:** red first: the 5 new CLI tests failed on clap's unknown `--kind`, and the 12 existing
  ones passed. Green: 17 passed. Eight mutations, each one restored byte for byte by `mutate-check.sh`
  after a green baseline, and every one failed the tests (exit 101): `other` accepted, a repeated
  kind accepted, a sixth kind accepted, the practice file swapped for the short one, the ledger step
  swapped, kind coverage not checked for practice, the per-kind count ignored, and the prompt's
  practice wording swapped. (The first pass of those checks exited 127 because zsh doesn't split an
  unquoted command variable, so nothing had run; it was redone with the command spelled out.)
- **Reviews:** security review (sub-task): no findings. A kind can't reach a path, prompts get only
  codebook kinds, errors print kinds escaped, refusals spend and write nothing, and the caps, lock and
  guard apply as for the other forms. Verifier (Fable; the spec says no, run because the diff with
  its brief and record passes 400 lines): PASS on `64ddf46`, no must-fix. Four of five should-fixes
  done in fix-up 1 (`plans/briefs/G3.2a-fixup-1.md`, Codex): one kinds-list helper, `--per-kind`'s
  default shown once, a test that a refused kind prints escaped (its mutation failed the tests), and a
  test that the validity check runs before the repeat check. Kept as it is: nothing shows that a
  waiting full interview doesn't block a practice round (only the short one is tested), since an
  implementation that checks the wrong file is unlikely.
- **Gate:** `bash scripts/ci-local.sh` on `64ddf46` failed only `subscription_refresh_propose_closes_with_usage`
  (`--features claude-subscription`), because the Verifier ran a feature-less `cargo test -p voice-cli` in the
  same worktree mid-gate and rebuilt the shared binary; alone it passed 3 of 3. The re-run on `3fe09a5`
  was still running when run `051137-r1` hit its time limit; the next run reruns it before the PR.
  (Run `194044-r1`) gated with VF10 and VF11 as one stacked head, `144a4f6`: `ci-local.sh` all
  passed (VF11's record has the details).
- **Not verified:** a live practice draft through a real Claude Code. G3.2b's runner, and G3.1c's
  attended walk after it, are the first live callers.

## VF11: the build stop test gives its stand-in 30 seconds to start (2026-11-10, lane: V1)

- **What:** `voice-api`'s `stop_second_call_is_busy_then_reuses_first_kept_reply` stopped one
  `ci-local.sh` run on `lane-v1/VF10` (load 20 to 25) and failed 1 of 3 runs alone at load 20:
  `wait_for` gave the stub 5 s to write `stdin1` (`stub never reached …`), and a `SendError` panic
  followed from the dropped receiver. `wait_for` only proves the stub started, so its bound in
  `builder/api/tests/building.rs` is now 30 s (the stub call that writes `stdin1` then sleeps 30 s, so
  the stop still lands while it runs). Every behaviour bound is unchanged (the stopped build answers
  within 10 s). A new test, `wait_for_allows_a_slow_stub_to_start`, writes the file after 6 s. Test
  only. Brief: `plans/briefs/VF11-build-stop-stub-start.md`. Likely cause, not confirmed: a loaded Mac
  takes over 5 s to start the build and the Python stub.
- **Who built it:** Codex, from the brief; her run hit its 30-minute limit after green, before her
  report. Her sandbox blocks the fixtures' private connection, so 21 `building` tests failed there
  with that message.
- **Verified:** red first on its assertion: the new test failed with `stub never reached …/started`
  (6.1 s), then passed with the 30 s bound (Codex's log). (Run `194044-r1`) one mutation caught:
  the bound put back to 5 s fails the new test (`stub never reached …/started`), restored byte for
  byte (`cmp`).
- **Reviews:** security review (sub-task): no findings. `wait_for` is called only to prove the stub
  started; the stop is sent after it returns and timed on its own (10 s), so the longer bound can
  hide only a slow start. The new test writes only inside its own temporary home. Verifier: not
  required (test only).
- **Gate:** VF10, VF11 and G3.2a gated as one stacked head, `144a4f6` on `lane-v1/stack-1110`:
  `bash scripts/ci-local.sh` all passed (4 test threads, load about 100% of effective cores), the
  whole `building` suite outside the sandbox included. They land as one PR so `main`'s tree is the
  gated one.

## VF10: the stdin refusal test accepts a command that stops reading early (2026-11-10, lane: V1)

- **What:** `voice-cli`'s `invalid_stdin_is_a_usage_error_before_searching` failed now and then on a
  busy computer with a `BrokenPipe`: the test's `run` helper writes all of its input before waiting,
  and a command that refuses its arguments can exit before reading stdin, which closes the pipe. The
  likely trigger is the test's last loop (clap refuses the arguments first), not the 64 KiB case the
  spec guessed. `run` in `builder/cli/tests/similar_stdin.rs` now ignores a `BrokenPipe` on that write
  and still asserts on the exit status and stderr; any other write error still fails. A new unix test,
  `run_accepts_a_command_that_exits_without_reading_stdin`, sends 1 MiB to `sh -c 'exit 3'` and
  checks exit 3. `record.rs`'s tests already handle the same case this way. Test only. Brief:
  `plans/briefs/VF10-stdin-broken-pipe.md`.
- **Who built it:** Codex, from the brief.
- **Verified:** (run `095419-r1`) red first: the new test failed with the broken pipe; green 4 of 4,
  fmt and clippy clean; one mutation caught (letting a 64 KiB + 1 input through fails the refusal
  test).
- **Reviews:** security review (sub-task): no findings; every caller of `run` still asserts the exit
  status (and stderr where it did before), and only `BrokenPipe` is ignored. Verifier: not required
  (spec says no; test only).
- **Not verified:** the cause is likely, not confirmed: the flake never reproduced alone (5 of 5 passed).

## G3.1a: an approval or a rejection keeps the approver's words (2026-11-10, lane: V1)

- **What:** the growth loop spec lets an approval carry a `note`, and the record had the field, but
  nothing could set it: every answer was saved with no note. `voice refresh approve|reject` now take
  `--note <NAME or FOLDER/NAME>`, a `{"note": "..."}` JSON file inside the assistant's private folder,
  read the way `voice keep` reads its signal (`place`, `validate_json_name`, `read_private_at_max`,
  16 KiB, under the state lock, then `refresh::answer_locked`). The note is trimmed and refused when
  empty, when it holds a control character other than newline and tab, or when the file has any other
  shape; a refused note leaves no answer on file and the change still open. Without `--note` nothing
  changes. Nothing new is printed and the note is never echoed. `refresh::answer` and `answer_locked`
  take `note: Option<&str>`; the app passes `None`. This is how G3.1b's weekly runner will keep the
  subject's own words with an answer given elsewhere. Brief: `plans/briefs/G3.1a-approval-note.md`.
- **Who built it:** Codex, from the brief. Her sandbox blocked the CLI test fixture's sockets, so V1
  ran the CLI and full suites outside it.
- **Verified:** red first on their assertions (Codex): the help test (no `--note`) and the library
  note tests (`None` saved); the CLI behaviour tests couldn't reach their assertions in her sandbox,
  so V1 proved them by mutation, each restored byte for byte (`mutate-check.sh`, after a green
  baseline of the 14 note tests): the note not passed to the record (2 failed), the control-character
  check removed (1 failed), the trim removed (3 failed). Outside the sandbox: voice-grow 23 passed,
  the CLI refresh suite 35 passed. `bash scripts/ci-local.sh` on `c6eacb6` (load about 19): every step passed until `voice-agent`'s `sign_in_opener_failure_kills_the_child` (a 5 s timing check this slice doesn't touch; it passed 3 of 3 runs alone); the rerun with 2 workers was cut short by run `002721-r1`'s time limit. Run `022728-r1` reran it on `60b8762` (4 test threads, load about 10): `ci-local: all passed`.
- **Reviews:** security review (sub-task): no HIGH or MEDIUM. Three LOWs kept as known limits: the
  note file's own mode isn't checked (only its folders are; `voice keep` reads the same way, and the
  runner writes its notes 0600 in a 0700 folder); format characters such as bidi marks pass (the note
  is never shown or put in a prompt today: refuse or escape them the day it is); a missing state folder
  gets `voice mine`'s wording (unreachable, a proposal must exist there). Verifier (Fable): PASS on
  `8403e88`, run at the PR because the brief and records took the diff past 400 lines; three nits
  kept as they are: format characters pass (the LOW above), a note with Windows line endings is
  refused as holding a control character, and a byte-order mark before `{` is refused as the wrong
  shape. All three refuse, or never reach a reader.
- **Not verified:** nothing reads the note yet; G3.1b's runner is the first writer.

## G0.1: one kept and one undone refresh on a scratch member, and what it cost (2026-11-09, lane: V1)

- **What:** the growth loop's first live run, on a scratch copy of an existing assistant (its
  filters, its 15 areas and its 97 KB `decisions.md`), in a testers' build from `cdb0ec8` signed in
  with a Claude subscription. Ten corrections were kept (7 that differ from the assistant's pick, 3
  that match; 2 more refused as personal and skipped). The first `refresh propose` was refused by the
  copied-words guard (`check_words`) and passed on the retry; `apply` **kept** it, 9 of 9 tests. A
  reversed correction then gave a change that `apply` **undid**: 2 earlier passing tests failed with
  it, 10 of 11. Walked attended; the scratch member, its state and its logs are deleted.
- **Cost:** 11 calls, all Sonnet, 105 s inside calls, about 342 thousand tokens (about 11.6 thousand
  of them output). Each refresh or answer call carried about 35 thousand tokens, nearly all of it
  read from cache, so a 97 KB `decisions.md` fits one call. Claude Code's own estimate for the day was
  about $1.28. Wall time per step: `propose` 28 s (34 s for the refused first try, 10 s for the
  second change), `apply` 18 s and 17 s. The plan's weekly share couldn't be isolated: the account's
  usage page moved from 8% to 9% after the first `apply`, but other work was using the same account,
  so that move is account-wide, and the later readings were dropped.
- **Found on the way:** VF6 (`voice claude check` names a sign-in a Mac can't start) and VF7 (a
  subscription sign-in still reported dollars; VF7a below, VF7b parked).
- **Not verified:** the weekly share per `propose` and `apply` (needs an account nothing else uses
  during the run).

## VF7a: a subscription sign-in reports calls and tokens, not dollars (2026-11-09, lane: V1)

- **What:** under a Claude subscription there is no per-call bill, yet every report of today's use
  ended in dollars. When Voice is signed in with a subscription in a testers' build, `voice spend`,
  `voice build`, `voice interview draft`, `voice refresh propose` and `apply`, and the app's Build and
  Refresh screens now close with today's calls and tokens from Voice's own ledger, for example
  *Today, 11 calls to Claude and about 342 thousand tokens, on your Claude subscription.* Tokens
  are all four counts Claude Code reports (input, output, cache writes, cache reads); a missing or
  invalid count adds 0 and never stops spending. `claude::Status` and `Ready` gain `subscription`
  (true only for `claude.ai` or `oauth_token` in a build that offers it); `dto::Spend` gains
  `usage`. A Console sign-in and every public build keep the dollar words exactly. The daily limit
  itself is unchanged, in dollars (VF7b, parked on V-Q16). Brief:
  `plans/briefs/VF7a-subscription-usage.md`, plus one fix-up (`tokens_in` returns 0 for a line that
  isn't JSON instead of panicking; unreachable today, since the ledger read validates every line).
- **Who built it:** Codex, from the brief and the fix-up. Her sandbox blocked sockets and pnpm, so
  V1 ran the integration and UI suites outside it.
- **Verified:** red first for the ledger, words and sign-in tests (Codex) and the
  fix-up's test (a panic before the change); V1 saw the integration and UI tests pass outside her
  sandbox: the voice-agent, voice-api and voice-cli suites in the default and `claude-subscription`
  builds (one flake in `tests/stop.rs` at load about 12, passed alone and on a full rerun), the UI
  suite (569 passed) and its typecheck. Mutations: removing the usage paragraph from `BuildRun.vue`
  failed one Build test, from `Refresh.vue` two Refresh tests; dropping cache reads from the sum and
  forcing `subscription: false` were each caught (Codex's report). `bash scripts/ci-local.sh` on
  `ce26213` (2026-11-10, run `211454-r1`, load about 8): the first run stopped on
  `egress::tests::header_deadline_is_absolute` (a connection reset at its end-of-stream read; VF7a
  doesn't touch `egress.rs`, and the test failed 1 of 5 runs alone, so it was filed as VF8); the
  rerun passed in full (*ci-local: all passed*).
- **Reviews:** security review (sub-task): no HIGH or MEDIUM; one LOW kept as a
  known limit: in testers' builds `voice spend` and the app's spend read find Claude Code (which
  makes Voice's profile folders if missing) and start two sandboxed lookups (version and sign-in
  status), so they can take up to their time limit if Claude Code hangs; public builds start nothing.
  Verifier (spec: not required; run because the diff adds over 400 lines): Fable PASS, no
  must- or should-fix; three nits kept as they are (the known limit above; a run whose every ledger
  read fails ends on the dollar line; one report reads the ledger twice).
- **Not verified (walk owed, attended):** a real subscription sign-in in a testers' build showing
  calls and tokens at the end of `voice refresh propose`, and on the app's Build and Refresh screens.

## VF3: Claude Code keeps its own login file inside Voice's sandbox (2026-11-09, attended)

- **What:** the subscription sign-in failed inside the sandbox because Claude Code 2.1.292 saves
  its login by running `security`, which the profile refused, and then skipped its own file
  fallback. By the owner's choice (V-Q15 option 1) the profile now lets the child start
  `/usr/bin/security` and nothing more: the Keychain stays closed (no Keychain services,
  `Library/Keychains` denied), so Claude Code keeps its own `.credentials.json` (0600) in Voice's
  profile, which Voice never reads. Voice excludes the profile folder from Time Machine (checks the
  exclusion attribute, else runs `/usr/bin/tmutil addexclusion`; a failure is silent and retried).
  New `voice claude sign-out` and an app *Sign out* button run Claude Code's own `auth logout` and
  report an error if the file is left, never deleting it; a sign-in and a sign-out never run
  together, and neither waits on the other's lock. On macOS the Console sign-in is refused before
  anything starts: Claude Code's `auth login --console` creates an API key on the person's Console
  and then cannot save it with the Keychain closed (measured), so VF5 gives the public build a pasted
  key instead. Brief: `plans/briefs/VF3-claude-login-file.md` (with four fix-ups).
- **Who built it:** Codex, from the brief and its fix-ups.
- **Measured first (attended, real sandbox, Claude Code 2.1.292):** the subscription sign-in with
  only the `security` line added succeeds, writes the file in the profile, answers a call, and
  `auth logout` removes it; the Console sign-in asks for `org:create_api_key` and fails to save; a
  made-up key passed in the child's environment is accepted with no sandbox change (`auth status`
  signed in, the call reaches the API and is refused as an invalid key; a real key not yet run;
  VF5's basis). Recorded in the lane handoff, V-Q15.
- **Verified:** `bash scripts/ci-local.sh` all passed outside Codex's sandbox (it requires the
  sandbox tests to run) on the build plus fix-ups 1-2, and again with fix-up 3 at load about 15
  (2 build jobs, 2 test threads); `the_keychain_stays_closed` ran in both builds. After fix-up 4
  (a doc sentence and one test's wait) Codex ran the api suite in both builds (368 and 375
  passed); the land reruns the whole gate. Codex saw the core tests red first; not every test did
  (listed in her report).
- **Reviews:** Verifier: Fable PASS with three should-fixes (a vacuous find assertion, the sign-out
  holding the sign-in lock over child runs, a SECURITY sentence on `security`'s entitlements), all
  applied in fix-up 3; a repeat pass (Opus) PASS with one doc should-fix (fix-up 3's SECURITY
  sentence said the base profile allows the AppSSO service; `system.sb` defines it only inside
  `system-network`, which this profile doesn't call, checked by the attended session) and one test
  nit (the shutdown test's wait too short to fail), both applied in fix-up 4; a final pass (Opus) on
  the committed head PASS, after which this record's one overclaim was corrected. Security review:
  no HIGH or MEDIUM; three
  LOW, left as known limits: the CLI and the app hold separate locks, so a CLI sign-out can overlap
  an app sign-in (as two sign-ins already can); the backup check follows a link swapped in at the
  wrong moment inside the 0700 folder; quitting the app mid-sign-out does not wait for it.
- **Not verified (walk owed, attended):** a real subscription sign-in, call and sign-out in a
  testers' build on Mimi, then G0.1.

## VO17: a Console sign-in for everyone, the subscription only in testers' builds (2026-11-09, lane: V1)

- **What:** Voice signs its own Claude Code in with `claude auth login --console` (an Anthropic
  Console account, API billing), by the owner's ruling VO-D10. The subscription sign-in
  (`--claudeai`) is compiled only with a new cargo feature, `claude-subscription`, off by default
  and passed through by the api, CLI and app crates; `build-mac-app.sh --testers` builds a tester's
  copy. Status reads `loggedIn` and `authMethod`: `api_key` is signed in, while `claude.ai` and
  `oauth_token` count only in a testers' build; a public build tells the person to sign in again
  with a Console account, also when a sign-in itself ends on a subscription account. The link
  check takes the sign-in kind (Console: `platform.claude.com/oauth/authorize?` only), and so does
  the sandbox probe, which now signs in with Console too. Connect Claude shows the subscription
  button, and the CLI the `--subscription` flag, only in a testers' build. The egress list is
  unchanged: the Console sign-in's hosts were already on it (read from Claude Code 2.1.292's
  bundle). `ci-local.sh` runs the agent, api and CLI suites with the feature first, then the
  default build, checks that default app and CLI builds lack the feature, and runs clippy with it.
  Brief: `plans/briefs/VO17-console-sign-in.md` (with two fix-up sections).
- **Who built it:** Codex, from the brief and its two fix-ups.
- **Verified:** api and CLI suites green with and without the feature (2 test threads, load about
  15); mutation checks by `cp` and `cmp`: removing the post-sign-in refusal turns the new api and
  CLI tests red, a subscription login that runs `--console` turns both new feature tests red, and
  the probe's old link check fails 5 probe tests; the probe test passes on `e2ebd2e` (40 OK).
  `bash scripts/ci-local.sh` all passed on `e6821fe` and again on `0522663` (the code head
  `e2ebd2e` plus this record), at load about 6.
- **Reviews:** security review: no findings, on the first build and on the fix-ups. Verifier: Fable
  PASS on `e65e06e` with three should-fixes (all applied); a repeat pass (Opus) found the probe
  still accepted only subscription pages (fixed in `e2ebd2e`); a further repeat pass (Opus) PASS on
  `e2ebd2e`.
- **Incident:** the first Verifier ran a freshly built testers' CLI and started a real
  `claude auth login --claudeai` in Voice's own profile; it was left waiting for the browser and
  nothing was saved. Every later brief and Verifier prompt forbids running a built binary, the app
  or the real `claude`.
- **Not verified (walk owed, attended):** a real Console sign-in on Mimi, a tester build's
  subscription sign-in, and a default build refusing a profile signed in with a subscription.

## VF1: the anonymizer's load test holds on a busy computer (2026-11-08, lane: V1)

- **What:** `two_hundred_three_run_terms_load_within_five_seconds` asserted a 5-second wall-clock
  bound and failed when the computer was busy (5.43 s inside `ci-local.sh`, 12.8 to 30.6 s alone, at
  load about 14). It becomes `two_hundred_three_run_terms_load`, which only asserts the 200 terms
  load. The guard moves to a new unit test in `builder/ingest/src/anonymize/terms.rs`,
  `term_patterns_stay_small`: every pattern a three-run term and a 12-word term build must compile
  under a fixed `size_limit` (`1 << 18` and `1 << 20`). Compiled size doesn't depend on load, and it
  is what `1425860`'s fix shrank. Test-only: no behaviour changes. Brief:
  `plans/briefs/VF1-load-test-under-load.md`.
- **Who built it:** Codex, from the brief (her first pass stopped at a threshold the first brief got
  wrong; the amended brief set one limit per term).
- **Verified:** the new test passes, and fails with `CompiledTooBig(262144)` when `1425860`'s
  counted separators are put back (mutation by `cp` and `cmp`, by Codex and again by V1); a second
  mutation (the three-run limit at `1 << 16`) fails it too. `anonymize_rules` passes; clippy and fmt
  pass. `bash scripts/ci-local.sh` all passed on `dff08da` (VF4 and VF2 below
  VF1), the same tree as this landed head outside `.ai/`, at load about 14. Its first gate run
  stopped on timing tests VF1 doesn't touch; those are VF4 and VF2.
- **Reviews:** security review: no HIGH or MEDIUM; one LOW (nothing bounds how many patterns one
  term builds), left as a coverage note for VF2. Verifier: not required (test-only).
- **Not verified:** the limits under a `regex` version other than 1.13.1 (locked); a new version
  could move the sizes, and the test would then say so.

## VF2: three anonymizer tests hold on a busy computer (2026-11-08, lane: V1)

- **What:** three tests in `builder/ingest/tests/anonymize_file.rs` asserted wall time and failed
  `ci-local.sh` at load 11 to 19 with no change to the code. The two term-word tests (from
  `9f77698` and `ffaca9e`) lose their timing and become
  `punctuation_only_term_word_is_found_after_a_long_dash_run` and
  `combining_mark_only_term_word_is_found_after_a_long_mark_run`; their guard moves to a new unit
  test in `builder/ingest/src/anonymize/terms.rs`, `letterless_words_are_left_out_of_bounded_patterns`,
  which checks that `"- Rowan"` and `"\u{0903} Rowan"` build the same bounded patterns as
  `"Rowan"`. That is what the two fixes changed, and it doesn't depend on time.
  `verifier_10_many_matches_have_bounded_line_lookup` (from `0dff027`, the linear line lookup) keeps
  a timing check, because nothing else can see that fault: it compares a 512 KiB scan with the
  median of five 8 KiB scans in the same run, with a relative deadline of 256 times (at least 1 s).
  Test-only. Brief: `plans/briefs/VF2-anonymizer-tests-under-load.md`.
- **Who built it:** Codex, from the brief, in one pass.
- **Verified:** mutations, each by `cp` and `cmp` (by Codex): both term-word filters removed
  (`9f77698` reverted) fails the unit test on `"- Rowan"`; the filters back on
  `char::is_alphanumeric` (`ffaca9e` reverted) fails it on `"\u{0903} Rowan"` only; the old
  newline-counting lookup (`0dff027` reverted) fails `verifier_10` on its deadline, after 216 s.
  Ten runs of `anonymize_file` in a row at load 12 to 14, all green, ratios 13 to 60 against the
  256 bound. Clippy and fmt pass. `bash scripts/ci-local.sh` all passed on the stack's head
  `dff08da` (VF4, VF2, then VF1's test-only commits on top) at load about 14; VF2 alone had clippy,
  fmt and its ten runs.
- **Swept:** every other wall-clock assert in the crates the last gate never reached
  (`voice-ingest`'s other test files, keystore, panel-runner, panels, save, steps) and the Python
  tests: the ones left have 5 s or more of slack and have passed in every gate so far.
- **Reviews:** security review (Opus): no HIGH or MEDIUM. Two LOW, left as they are: the
  test's comment says a regression fails fast, but with `0dff027` reverted it takes about 230 s (the
  small scan slows too); and no end-to-end timing guard on term inputs is left. Verifier: not required (test-only).
- **Not verified:** the ratio at load above about 14 (the gate ran at about 14); VF1's
  review LOW (bound how many patterns one term builds) was considered and left: `Term::new` builds at
  most five (one exact, and a word and a run pattern for each of at most two spellings), by its
  structure.

## VF4: the gate's timing tests hold on a busy computer (2026-11-08, lane: V1)

- **What:** four egress tests in `builder/agent/src/egress.rs`, one probe test in
  `tests/claude_sandbox_probe_test.py` and one reader test in `builder/api/src/reader_client.rs`
  checked a deadline with 150 to 500 ms of slack, and failed
  `ci-local.sh` when the computer was busy (load 11 to 23) with no change to the code. Each now
  leaves a wide gap between the deadline working and the fault it guards: the dial bounds get 1 s
  of slack, under the client's 2 s read timeout; the test resolver `slow` waits 10 s, so the capped
  test's first two resolvers are still in flight on the third request; the header test waits up to
  four header windows for the close and allows three; the probe's idle test uses a 1 s window with
  six 0.25 s gaps; the reader's `progress_resets_the_quiet_deadline` uses a 1 s quiet window with
  eight 0.25 s gaps (added after the first gate run failed on it, as the brief's amendment). Every
  lower bound and count stays. Test-only. Brief:
  `plans/briefs/VF4-egress-tests-under-load.md`.
- **Who built it:** Codex, from the brief. Her sandbox refuses TCP binds, so V1 ran the Rust
  mutations and repeat runs herself.
- **Verified:** red on `main`: `resolvers_in_flight_are_capped` failed 2 of 3 runs at load about
  20, and the probe's idle test 3 of 4 at load about 11. Mutations, each by `cp` and `cmp`: the
  header deadline restarted on each read fails `header_deadline_is_absolute`; the dial waiting for
  its resolver fails the capped test and both resolution tests; no cap on resolvers in flight fails
  the capped test; the idle deadline not reset by traffic fails the probe test (by Codex and again
  by V1); the reader's quiet deadline set once for the whole read fails the reader test (by Codex
  and again by V1). Red on `main` for the reader test too: 3 of 6 runs failed at load about 14.
  Repeat runs: the reader tests 10 of 10 (by Codex, load 12 to 14); the probe tests 10 of 10 (by Codex, then by V1 at load 14 to 17); the egress
  tests 44 of 45 at load 7 to 19. The egress suite takes as long as before (7.2 s, against 7.3 to
  7.7 s). Clippy and fmt pass. `bash scripts/ci-local.sh` all passed on the stack's head `dff08da` (VF4,
  then VF2 and VF1 on top) at load about 14.
- **Reviews:** security review (Opus): no HIGH or MEDIUM. Two LOW, left as they are: the
  upper bounds now let a deadline overshoot of 2 to 3 times pass (the faults themselves, a
  trickling client and a slow resolver, are still caught); the probe test's final read has about
  1 s of headroom before the child's 2 s timeout. Verifier: not required (test-only).
- **Not verified:** `reader_client.rs`'s two kill tests (`< 400 ms` against a 50 ms deadline),
  which never failed here and whose message and kill-count asserts catch their fault without the
  time bound; which test failed the one red egress run of 45 (it wasn't captured, and 35
  later runs didn't repeat it); the other timing tests in the crate, which this slice didn't
  touch.

## VO1.1: the read-fence probe on a second Mac (2026-11-05, lane: V1)

- **What:** the record of the attended run of `scripts/read_fence_probe.py run` on a second Mac
  (2026-11-05, Claude Code 2.1.292, another account's own sign-in, a fresh clone of the public
  repo at `10ee408`): *the fence held*. `docs/spikes/VO1-read-fence.md` gains *The second Mac's
  run*, its status now says two Macs, and *Not covered* says "both live runs" for Grep and Glob.
  DECISIONS has a 2026-11-05 entry superseding the 2026-11-04 one's *a second Mac's run is owed*.
- **For VO6:** nothing changes. Every check line matched the first Mac's; only the Mac's own hooks
  and plugins (7 and 1, against 18 and 7) and the cost (US$0.23, against US$0.15) differed.
- **Who wrote it:** V1 directly (records only, no code; nothing for Codex).
- **Verified:** the two runs' outputs compared by `diff`, 40 lines each: exactly the two lines above
  differ. The second output is as pasted into the lane's question by the owner; this runner did not
  see the run.
- **Reviews:** security review (Opus): no HIGH or MEDIUM; three LOW wording fixes made (another
  account, not a person; the remote-shell sign-out is the owner's report; no reason given for the
  symlink and outside-file refusals). Verifier (Fable) on `28d7d8e`: PASS, no must-fixes; her two
  should-fixes (rewrap, whole sentences) and her optional *Not verified* line made.
- **Not verified:** which 2 names Glob listed on either Mac (the probe prints counts only); why the
  second run cost more (each turn is capped at US$0.10 on both); why the remote shell read signed
  out (not seen by this runner, so the spike gives it as the owner's report); why `out-link.md` and
  `outside/far.md` were refused (the probe records the denial, not its reason; no deny rule names
  them).

## VO1: the live run, and VO1 closes (2026-11-04, lane: V1)

- **What:** the record of the attended live run of `scripts/read_fence_probe.py run` on Mimi
  (2026-11-04, Claude Code 2.1.292, signed in): exit 0, *the fence held*. Its output is now in
  `docs/spikes/VO1-read-fence.md` (*What the live run showed*), and DECISIONS has a 2026-11-04
  entry superseding the 2026-11-01 one's *until both Macs have passed*.
  The owner chose to close VO1 on this one Mac (V-Q11, option B); the second Mac's run is its own
  follow-up, VO1.1 (attended), and blocks nothing.
- **Findings recorded for VO6:** every deny-list read refused by Claude Code, nested, upper-case and
  symlinked canaries included, and the file outside the folder refused for being outside it; Grep
  held; Glob listed 2 of the 22 denied names (names only); a `**/.env*` rule did not hold for an
  `--add-dir` folder, so the `//` form stays required; with no rules `.env` was read. The run cost
  US$0.15 against V-Q11's "a few cents" estimate. Whether to keep Grep and whether a denied name may
  reach a turn are left to VO6.
- **Who wrote it:** V1 directly (records only, no code; nothing for Codex).
- **Verified:** the output block matches V-Q11's pasted output line for line (compared by `diff`);
  `bash scripts/ci-local.sh` all passed on `0f3b07c` (records only since).
- **Reviews:** security review (Opus): no HIGH or MEDIUM; two LOW wording fixes made (a fenced
  turn's output, not any output; no private-tool word), and one noted: `.ai/SECURITY.md` gets a
  read-wide row from the first shipped code that reads wide (now in the spike's *Not covered*).
  Verifier (Opus, a records pass on VO1, whose code passes are on record) on `0f3b07c`: FAIL, one
  must-fix, the same "any output" claim (the no-rules turn did read `.env`), fixed; should-fixes
  made: the outside file is refused for being outside the folder, not by a rule; "only to the child"
  unverified and dropped; Glob's names stated for this run only. Delta Verifier (Opus) on `137fc34`:
  PASS; her two optional wording fixes made (which turns the no-word check covers; the hooks line).
- **Not verified:** the second Mac (VO1.1); which two names Glob listed (the probe prints counts only);
  whether any of the Mac's 18 hooks or 7 plugins played a part in a refusal (the Verifier found none
  of the person's own settings hooks act on Read, Grep or Glob; plugins' hooks unchecked; the no-rules
  turn shows only the rules refuse `.env`: with the same settings loaded and no rules, it was read).

## VO14.4b: the Ask screen (2026-11-03, lane: V1)

- **What:** the app's screen for VO14.4a's Ask, as V-Q12 answered (a). A home card, *Ask one
  assistant*, between your assistants and Panels, opens `Ask.vue`: pick an assistant (one without
  your permission is disabled), tick which permissions that are on feed this one question (ticks
  start empty each time; the calendar's box is disabled when no file is chosen, or it moved or is damaged), see
  where it may go, type the question (1 to 2,000 characters), then the answer (line breaks kept)
  and the library's line saying who answered and what it was given. One app command,
  `ask_assistant`, calls `voice_api::ask` unchanged and is paired with `voice ask` in `PARITY`.
  Leaving is blocked while a question is out. Brief: `plans/briefs/VO14.4b-ask-screen.md` (§ 9 the
  review's and the Verifier's fixes).
- **Decided at pickup (V1):** where it may go is a sentence built from what's ticked, not a route
  asked of the backend (that would be a second command); the exact answer comes back after the ask,
  and a refusal comes back as the guard's own sentence. A home card, since Ask starts by picking an
  assistant, as Panels does.
- **Who built it:** Codex, two dispatches (§§ 1–8; § 9). V1 committed.
- **Tests:** `builder/ui/src/screens/Ask.test.ts` (23), `ask/words.test.ts` (2), one in
  `VoiceApp.test.ts`, one row in `app/tauri-backend.test.ts`, `builder/app/tests/lockdown.rs` and
  `builder/cli/tests/app_parity.rs` (the new pair).
- **Mutations (killed, V1, each restored with `cmp`):** `open()` no longer blocked while asking;
  ticks not cleared on a new choice; a stale permissions answer applied; the radios left enabled
  while asking.
- **Gates:** security review (Opus): no HIGH or MEDIUM; LOW, the calendar line said only a model
  server on your own machines could answer, though one set up with `--network` can be on the local
  network (fixed, § 9.1); LOW, the plain line didn't say Claude Code sends to Anthropic (fixed,
  § 9.1); LOW, Ask has no Stop, so a hung call holds the screen until the 15-minute call limit (Claude Code's and the model server's)
  (recorded, not fixed: a stop belongs to the library). Verifier (Fable) on `91632fd`: PASS, no
  must-fix, from reading (the resource gate held her test runs; V1's runs below cover them);
  should-fixes: the plain line didn't say a lowered ceiling with no server means a refusal (fixed,
  § 9.1), a second `running` after unmount (fixed, § 9.2). Her note: the filter that sends only
  permissions that are on is defence in depth no test reaches, since the screen never renders an off
  one. `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh` all passed on `91632fd`; the UI suite (556)
  and typecheck passed again on `d490116`, and `ci-local.sh` all passed on `6c0d22c`. Delta Verifier (Opus) on `6c0d22c`: PASS; her should-fixes (the security row said Ask routes before anything is read, when only the calendar comes after the route; the calendar box is also disabled for a damaged choice; the 15-minute limit is every call's) fixed in the records.
- **Not verified:** the screen in the running app, light and dark, and a real answer from Claude Code
  or a model server (walk owed); "nothing else" in the where-lines and the library's line leaves out
  the names and today's date the prompt carries (VO14.4a's wording, kept the same).

## VO14.4a: Ask, in the library and the terminal (2026-11-03, lane: V1)

- **What:** `voice_api::ask` and `voice ask <member_dir> --question-file <path> [--with calendar.read]`:
  one question to one built assistant, with the permissions the person ticks this time, as V-Q12
  answered (a). The brief carries the assistant's `decisions.md`, the question, today's date and,
  when ticked, the calendar events (at most 500), each fenced as data; the system prompt is fixed
  text. The guard routes before the calendar is read: with the calendar ticked and no model server it
  refuses with its own sentence, reading, logging, spending and running nothing. The calendar is
  read only after a route is found (step `ask` in the audit log), before the session is opened.
  Claude Code's sign-in is checked only when the route picks it (it must still be installed). The reply is cleaned, capped at 4,000
  characters, returned and never kept. Brief: `plans/briefs/VO14.4a-ask.md` (§ 8 the review's fixes, § 9 the delta Verifier's).
- **Decided at pickup (V1):** VO14.4 split into VO14.4a (this) and VO14.4b (the app's screen), since
  together they were bigger than VO14.3, which filled a run. The reply isn't withheld for looking
  private, since it goes only to the person who asked. A question the filters call secret is refused.
- **Who built it:** Codex, three dispatches (§§ 1–7; § 8; § 9). V1 committed.
- **Tests:** `builder/api/tests/ask.rs` (10), `builder/api/src/ask/tests.rs` (12),
  `builder/cli/tests/ask.rs` (5).
- **Mutations (killed):** the Verifier's reasoning over the suite (the calendar read before routing,
  the consent re-check dropped, Claude checked always, the session before the read), and V1's two:
  the question file checked against the built-in deny list only; the invisible-character mapping
  dropped.
- **Gates:** security review (Opus): no HIGH; MEDIUM, the question file skipped the person's own
  `denied_paths` (fixed, § 8.1); LOW, invisible characters in the reply (fixed, § 8.2); a residual
  note recorded as a limit in `.ai/SECURITY.md`. Verifier (Fable) on `9b0b81c`: PASS, no must-fix;
  should-fixes, all in § 8 (60 added lines in files she saw, inside her pass): the flaky model-server
  test (an accepted socket keeps the listener's non-blocking flag on macOS, which she proved with a
  probe), a false comment, an `unreachable!` and a dead fence fallback. Two notes she left, not
  fixed: `decisions.md` is read and Claude's profile folder ensured before the route (neither is a
  source read, a log line or a spend); a revoke between the calendar read and the call still sends
  the events once (the read is logged). Delta Verifier (Opus) on `ccb5ad7`: code PASS, records FAIL
  (the names were said to be fenced; they aren't, so the record now says so; the route was said to
  come before anything is read, now narrowed to the calendar). Her should-fix: § 8.2 as V1 wrote it
  flattened every answer's line breaks (`hidden` counts `\n` and `\t`) and let an all-invisible reply
  through as a space; fixed in § 9.
- **Not verified:** the real sandboxed calendar reader end to end with an Ask (the tests pass the read
  as a closure; the reader itself is VO14.2's); a real model server and a real Claude Code answer.
  The walk comes with VO14.4b's screen.

## VO14.3: the permissions and audit-log screens (2026-11-03, lane: V1)

- **What:** a card on the Save page, `What your assistant may read` (`Permissions.vue`), with
  `What Voice has logged` (`AuditLog.vue`) inside it. Per capability (only `calendar.read` today):
  on or off, the day given and the window in the CLI's words, the window's two inputs, Give
  permission or Change the window, and Turn off; under the calendar, the chosen file or folder
  (its name cleaned as the CLI shows it) and Choose a file / Choose a folder through the native file
  window. The log shows the last 50 lines newest first in the CLI's words, then up to 1,000.
  `voice_api::permissions`: `list_permissions`, `give_permission`, `turn_off_permission`,
  `check_calendar_choice` and `use_calendar_export` (for the native window), `audit_log`; five new
  app commands through the lockdown lists, each paired with its `voice grants|calendar|audit`
  command. Brief: `plans/briefs/VO14.3-permissions-and-audit-screens.md` (§ 10 the review's fix,
  § 11 the Verifier's should-fix).
- **Decided at pickup (V1):** giving permission is in the app too, not only Turn off (the person
  is there, and the grant is their own dated consent; giving again is how the window changes).
  Only fixed sentences cross as failures; an unknown capability id isn't echoed. Two fixes in
  VO14.2's code: `BAD_GRANTS` told the person to give permission again, which fails on a damaged
  file, so it now points to `voice grants show`; and `read_calendar_through` passed a damaged
  file's text, which holds its path, into a `Failure`. A moved or damaged calendar choice is shown
  on the card (`calendar_problem`) instead of failing it, so the person can choose again.
- **Who built it:** Codex, four dispatches (§§ 1–9; § 10; § 11; § 12). V1 committed: Codex's sandbox
  can't write a worktree's git index.
- **Tests:** `builder/api/tests/permissions.rs` (10), the broker test in
  `builder/api/src/calendar/tests.rs`, `lockdown.rs`, `app_parity.rs` (the five pairs),
  `Permissions.test.ts`, `AuditLog.test.ts`, `permissions/words.test.ts`, `VoiceApp.test.ts`,
  `tauri-backend.test.ts`.
- **Mutations (10, all killed, the Verifier's nine plus V1's one):** the damaged check under the
  lock dropped; every `Invalid` passed through the broker; `UNKNOWN` echoing the id; the GONE/BAD
  mapping dropped; give without the lock; the 1–1,000 bound dropped; no reload after a failed
  change; an input not disabled while busy; the calendar problem not cleared on a choice; the
  days-back bound moved to 32.
- **Gates:** security review (Opus): no HIGH or MEDIUM; two LOW, recorded below. Verifier (Fable)
  on `78b88a7`: PASS, two should-fixes: a blank window input sent as 0 (fixed in § 11, 23 added lines in
  files she saw, inside her pass) and the broker's wide `BAD_GRANTS` mapping (recorded below).
  Delta Verifier (Opus) on `869427e`: PASS; her should-fixes: a test that Turn off works while
  the window inputs are invalid (§ 12, the one mutation that had survived) and this record's line
  count, both fixed.
  `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh`: all passed on `78b88a7`, and again at the land.
- **Not verified:** the native file window and the screens in a running app (no Tauri launch in a
  run); a walk is owed.
- **Left (known limits):** any `grants::load` error, a passing read error included, is shown as
  "damaged, delete it", so a person could delete a good file after a passing fault. In
  `read_calendar_through` every refusal other than no-permission reads as `BAD_GRANTS`, including
  a bad step name, which no person can send today (the steps are constants), and an error reading
  the file is shown as `LOG`. VO14.4 (first use, V-Q12) is next.

## VO14.2: the calendar, from a file the person exported (2026-11-02, lane: V1)

- **What:** the first capability that reads. The person picks an exported calendar (`.ics`, one
  file or a folder of up to 64), kept as `calendar-export.json` in the state folder
  (`voice calendar choose`, no history consent needed: the grant is this source's permission).
  It is read only by the sandboxed reader (`voice reader read-calendar`) with that export as its
  only source; the reader loads the grant itself and uses its window. The broker
  (`voice_api::calendar::read_calendar_through`) requires the grant first (a refusal is logged),
  finds the Mac's zone outside the sandbox, checks the reader's answer (window, dates, overlap,
  count, hidden characters) and logs the read, or drops it when the log line can't be written.
  `voice_ingest::calendar`: the system zone database (TZif v2+), RFC 5545 content lines, a
  bounded recurrence subset (daily, weekly BYDAY/WKST, monthly BYMONTHDAY ±/ordinal BYDAY,
  yearly), EXDATE and overrides matched by instant, the window as overlapping local days, the
  text filters, caps and a 5,000,000-step budget per read with skip-ahead. Only title, place,
  start, end, all-day and status leave the parser; descriptions, attendees and the rest are never
  read. `voice calendar show` prints the read. Brief: `plans/briefs/VO14.2-calendar-from-an-export.md`
  (§ 13 part A's review, § 14 the security review's and Verifier's fixes, § 15 the live run's,
  §§ 16–17 the repeat Verifier's must-fix, § 18 her should-fixes).
- **Decided at pickup (V1):** times are converted with the system database, never guessed (an
  unknown zone, a Windows zone name or a future DST rule is "not understood" and counted); the
  zone is found outside the sandbox (the reader can't follow `/etc/localtime` into `/var/db`);
  off macOS the read refuses; not understood counts only entries that could touch the window.
- **Who built it:** Codex, six dispatches (part A §§ 2–5; part B §§ 6–13; § 14; § 15; § 17;
  § 18). V1 committed §§ 17–18 herself: Codex's sandbox can't write a worktree's git index.
- **Tests:** `builder/ingest/tests/calendar_rules.rs` and `calendar_export.rs`, the `recur.rs`
  and `read.rs` unit tests, `builder/api/src/calendar/tests.rs`, the reader protocol and Judge
  tests, `builder/agent/tests/grants.rs` (no state folder), `builder/cli/tests/calendar.rs`
  (through the real sandbox) and the CLI wording unit tests.
- **Mutations (12, all killed):** the broker's `require` swapped for a bare load; the log error
  ignored; the window check; the hidden-character check; the `from` check; the text filters;
  EXDATE; the window's last day; the override build left uncharged; the override maps built per
  master; the soft hyphen dropped from the shared hidden list; `text_check` no longer sharing it.
- **Live:** the built `voice` in a throwaway home with an invented assistant and calendar:
  no choice, no grant (refused and logged), a grant, then a Berlin 16:00 entry shown at 10:00 New
  York and 00:00 Tokyo, a weekly COUNT=4 series showing its two in-window occurrences, an
  out-of-window entry left out, an HOURLY rule counted, the DESCRIPTION/ATTENDEE canary absent,
  and the audit log's refused, given and read lines. The first Verifier's hostile shape (199,000
  daily entries from year 1, 23 MB) went from about 20 minutes to 9 seconds (debug build).
- **Gates:** security review (Opus): no HIGH, two MEDIUM (CPU and EXDATE memory in the reader),
  four LOW, all fixed or recorded as limits (§ 14). Verifier (Fable): FAIL on the CPU must-fix,
  plus the UTC override should-fix; fixed in § 14. Repeat Verifier (Opus) on `83119be`: FAIL, the
  override maps rebuilt per master from every override sharing its UID (quadratic, about 18
  minutes at 100k × 100k); fixed in § 17 (built once per UID and all-day, charged once). Repeat
  Verifier (Opus) on `fea0e58`: PASS (4,000 random calendars identical to `83119be`'s output;
  99,990 × 99,990 under one UID at most 1.41 s in release), with should-fixes: tag characters
  and supplementary variation selectors reaching the model, and a soft hyphen shown as a space,
  both fixed in § 18 (45 lines, inside the pass); the § 17 test pins one `prepare` call, not
  other per-master work, accepted. Security review (Opus) of § 17's delta: no findings; the one
  LOW it noted outside the delta (tag characters) is § 18's first fix.
  `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh`: all passed on the final code.
- **Not verified:** a non-macOS build's refusal path at run time; real Google, Apple and Outlook
  exports (fixtures are shaped like them, invented).
- **Left:** VO14.3 (the screens) and VO14.4 (first use, V-Q12) are next. Not done, from the
  delta Verifier on `3fed7f8` (existing before this slice): a zero-width character inside a word
  becomes a space before the text filters see it (`Ther<U+200B>apy` reads as `Ther apy`), so a
  split word can slip past a filter; dropping in-word format characters, as § 18 does for the
  soft hyphen, would close it.

## VO14.1: grants and the audit log (2026-11-02, lane: V1)

- **What:** `voice_agent::grants`: typed read capabilities (`calendar.read`, source `calendar`; no
  write kind exists), a dated (the local day), scoped (a window of 0–31 days back and 1–92 ahead)
  and revocable grant per assistant in its state folder (`grants.json`, 0600, strict, versioned,
  read only when owner-only; a damaged file is never "no grants"), and an append-only audit log
  (`audit.jsonl`: four line shapes, UTC time, capability, window, step, count and a fixed reason,
  never a path, content or error text). `require` refuses and logs; `record_read` logs a read
  (both for VO14.2). A grant or revoke whose log line can't be written puts the old file back; a
  grant whose rollback also fails is removed (fail closed). New
  `voice_ingest::private::{read_private_tail_optional, read_private_owned_optional_at_max}`, sharing
  one opener with `read_private_at_limit`. CLI `voice grants show|give|revoke`, `voice audit show
  [--last N]` (newest first, the last 1 MiB). Brief: `plans/briefs/VO14.1-grants-and-audit-log.md`
  (§ 9 the review's test gaps, § 10 the security review's and Verifier's fixes, § 11 the repeat
  Verifier's should-fixes).
- **Decided at pickup (V1):** VO14 split into VO14.1 to VO14.4; calendar first from an exported
  file (the mail precedent), contacts and a live calendar later and not carded; no write
  capability; where a read is first used is V-Q12 (VO14.4 waits on it). Grants live in the
  state folder, never member.json (permission belongs to this person and this computer). Grants
  sit in `voice_agent` beside the privacy guard and the ledger (`local_day`, `utc_stamp`).
- **Who built it:** Codex, four dispatches (the slice; § 9; § 10; § 11).
- **Tests:** `builder/agent/tests/grants.rs` (round trip and exact bytes, window bounds, re-give,
  revoke twice, every damaged form incl. version 0, the object spellings and 0640, `require`'s
  refusal lines, the rollback both ways, a refusal whose log append fails, step names, the audit
  reader's shapes, bad lines, `last`, the 1 MiB tail, symlink and 0644 logs, forget); the
  `grants.rs` unit tests (each branch of the fail-closed rollback); `builder/cli/tests/grants.rs`
  (exact output, no state folder, unknown or multi-line capability, ranges, lock);
  `builder/ingest/tests/private_at.rs` (tail read and owner-only read).
- **Mutations (20, all killed, `mutate-check.sh`):** give and revoke rollback removed; revoke's
  no-op guard; version check loosened (survived first, test added in § 9); duplicate check;
  window bound; `require`'s refusal append error swallowed (survived first, test added in § 9);
  a damaged refusal not logged; the step check in `require` and in the reader; the stamp check;
  `older` on the last cut; the cut first line kept; the tail's owner check; the CLI give lock;
  the owner-only grants read swapped and its check removed; control characters kept; the remove
  result ignored in the rollback.
- **Live:** the built `voice` in a throwaway home with an invented assistant: give, show, a bad
  capability and window, revoke twice, an audit line with an extra field (counted, not shown),
  `--last 1001`; files 0600.
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh` all passed on `d89a1a9`
  `8ed801f` and d737eb9.
- **Security review (Opus, on `d89a1a9`):** no HIGH or MEDIUM. LOW, fixed in § 10: a failed
  rollback could leave a grant unlogged (now fail closed); an object spelling of an id was
  accepted. LOW, recorded as a limit in SECURITY: a torn audit line after a failed append can hide
  the next entry.
- **Verifier (Fable, on `d89a1a9`): PASS**, should-fixes done in § 10: the object spelling; a
  group- or world-readable `grants.json` was read; the unknown capability shown raw. Carried to
  VO14.2's brief: `require` on an assistant with no state folder returns the append's raw error,
  so VO14.2 needs a fixed sentence there. Not done (trivial): a cut landing exactly on a line
  start drops that line; a second `fstat` in `read_private_at_limit`.
- **Repeat Verifier (Opus, on `8ed801f`):** PASS, should-fixes done in § 11 (d737eb9, 23 lines in files she saw): line and paragraph separators and bidi controls in a shown id become spaces; `Capability` and `Reason` no longer derive serde. Not done: a 0640 `grants.json` is called damaged rather than naming the real cause, as the brief asked.
- **Not verified:** `local_day` under non-UTC time zones (tests fix the clock at midday UTC); a
  real full disk (the fail-closed branch is unit-tested through its decision function).

## VO11.2d: the skills reading goes through the reader (2026-11-02, lane: V1)

- **What:** on macOS the app's four skill actions (`voice_api::{list,agree,withdraw,refresh}_skills`)
  and a panel's refresh of each seat's skills copy start the shipped `voice` as the reader
  (`voice reader skills`) instead of reading in the app's process. Its sources are
  `voice_ingest::skills::sources`, named beside `discover`: the skill roots that exist
  (`~/.claude/skills`, the plugin list and each plugin's `skills`, each listed project's
  `.claude/skills`, `~/.codex/skills`) plus the real folder of each linked skill, synced account or
  linked `synced` folder that holds a skill; then `voice_agent::reader::usable`, the reader's own
  per-source rule (`bounds` + `accepted`, shared with `Reader::new`), drops what the reader would
  refuse. `MAX_SOURCES` 64 to 256. A panel already holds every seat's state lock, so it sends
  `refresh-held`, which takes the lock when free and runs unlocked only on `BUSY`. A skill root the
  reader may not read (`EPERM`) is skipped with the "couldn't be read" note, in the terminal too.
  Brief: `plans/briefs/VO11.2d-skills-through-the-reader.md` (§ 11 the reviews' fixes).
- **Decided at pickup (V1, measured on this Mac, Darwin 27):** inside a Seatbelt profile a missing
  path answers `ENOENT` even where reading isn't allowed and an existing non-allowed folder
  `EPERM`, so absent roots needn't be sources; `sandbox-exec` took 300 `-D` parameters and rules,
  each still biting. Link targets are sources one by one, never their parent folders (one real
  setup links 48 skills from one folder; a parent would expose unlinked neighbours). A refused
  source drops its skills rather than failing the screen. `refresh-held` rather than passing the
  lock across processes.
- **Who built it:** Codex, five dispatches (the slice; § 11 the reviews' fixes; § 11.9 a linked
  `synced` folder holds accounts, found in V1's review of § 11.1; § 11.10 and § 11.11 the repeat
  Verifiers' should-fixes).
- **Tests:** `skills_discover.rs` (`sources` covers every discovered skill, in order, plugin links
  inside and outside the install, a `.ssh` target out; empty home; an unreadable project root noted
  once; link targets need a regular `SKILL.md`; synced containers at both depths);
  `reader_profile.rs` (`usable` keeps what `Reader::new` accepts, drops state, crew, deny-listed and
  overlapping sources, caps at 256); reader protocol (`refresh-held` under a held lock, with a free
  lock, with ids, on a lock error); `reader_client` (unknown notes dropped, a bad deny entry shows
  the step's sentence); panel runner (the injected refresh's result reported per seat, skipped when
  the mirror isn't in use); `reader_app.rs` through the built `voice` under the real sandbox (list,
  agree, refresh, withdraw and `refresh-held` equal the in-process answers and mirror files; `GONE`
  and `NONE` pass through; a skill linked into a member-denied folder or another assistant's folders
  isn't listed; a canary outside every source never reaches the state folder; no run folder left).
- **Mutations (all killed, `mutate-check.sh`):** link targets dropped from `sources`; the member
  deny check removed from `accepted` (path and canonical both: one alone survives, since a
  canonical target makes them the same check); root `EPERM` back to an error; `refresh_held_in`
  taking the lock unconditionally; the panel ignoring the refresh result; the holds-a-skill check
  removed; the state and crew refusal removed (through the real sandbox); `refresh-held` dropping
  the lock it took; the ancestor-of-a-root refusal removed; the crew-link refusal removed; the
  ancestor check run over link targets too.
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all passed on `08b4cd3`, `bcda62a` and
  `8a53154`; after § 11.11, `skills_discover` and `reader_app` green with no skip on `ed5c587`.
- **Security review (Opus, on `08b4cd3`): one MEDIUM, fixed:** a linked folder became a whole
  source with no skill in it (`~/.codex/skills/x -> ~/.codex`), and nothing refused another
  assistant's folders; now a target must hold a skill and no source may sit in any assistant's
  state or crew folder. LOW, fixed: `refresh-held` unlocked when the lock was free; notes not
  re-checked by the client; a deny entry's text could reach the screen; quadratic canonicalizing.
  LOW, recorded as a limit in SECURITY: withdrawing in the app needs the reader to start.
- **Verifier (Fable, on `08b4cd3`): PASS**, four should-fixes, done: plugin skills linked inside
  their install; the doc's list of refused sources; SECURITY's limits for an unreadable root; a
  `SKILL.md` that is a link outside the sources shows the note through the reader.
- **Repeat Verifiers (Opus):** on `bcda62a` PASS, three should-fixes, done in `8a53154`: a linked
  `synced` folder pointing at a folder that holds a skill root (`~/.codex`) made it all a source,
  now refused; the crew refusal now follows links (a crew folder or entry linked into a private
  copy); the depth wording. On `8a53154` PASS, one should-fix, done in `ed5c587`: the
  ancestor check compared with link targets too, so entry order could hide synced skills; now it
  compares with the roots only. Noted, accepted: a crew entry linked to home refuses every source
  (fails closed).  On `ed5c587` PASS, no findings.
- **Not verified:** the app's own screens (a walk is owed); a `-D` argument list near 256 sources
  with long paths (300 short ones measured).

## VO11.2c.1: open history files through the listed folder's descriptor (2026-11-02, lane: V1)

- **What:** `voice_ingest::folder::Folder` (new, `builder/ingest/src/folder.rs`) holds one
  descriptor of a folder: `names()` lists it through a fresh `openat(".")` stream, `stat()` is
  `fstatat` on it, `folder()` and `file()` are `openat` with `O_NOFOLLOW | O_CLOEXEC`. Mining
  Claude Code history (`mine_with_progress`, `folders`) opens `~/.claude/projects` once, lists it,
  opens each project folder through that descriptor, lists the folder and opens each session file
  through the folder's descriptor; a claude.ai export folder (`claudeai::read_folder`) counts its
  files and opens `conversations.json` through the descriptor it was already opened with. The
  checks are as before, and in the same order (deny list, names, link, regular file, hard link on
  the opened file); the export's file count still counts a link to a file. `skills/read.rs`'s
  `DirectoryStream`, `errno` and `open_at` moved into `folder.rs` unchanged. A folder swapped for
  a link after it was listed is refused; one renamed after it was opened is still read where it
  went. Docs: the two SECURITY rows (the open residual closed, the deny row's limits exact) and a
  DECISIONS bullet. Brief: `plans/briefs/VO11.2c.1-open-by-folder-descriptor.md`.
- **Measured (both reviewers' probes):** on macOS `openat(O_DIRECTORY | O_NOFOLLOW)` on a link
  answers `ENOTDIR`, not `ELOOP`, so `Folder::folder` calls an `ENOTDIR` a link when `fstatat`
  says the entry is one; on a FIFO it answers `ENOTDIR` at once (no hang).
- **Who built it:** Codex, one dispatch; V1 wrote the ENOTDIR comment and the doc sentences, and
  the review fixes.
- **Tests:** `folder.rs` (names twice, stat with and without following, links refused, a renamed
  folder can't redirect a read); `mine.rs` swap tests at the walk's seam (a project folder
  swapped for a link after listing is refused; a session folder swapped after listing reads the
  listed folder; a session file swapped for a link is refused; a hard link made after listing is
  left out), the hard-link and FIFO tests ported; `claudeai.rs` (an export folder swapped after
  opening reads the opened one; `conversations.json` swapped for a link is refused; the count
  still counts a link to a file). Red seen on the by-path versions for the three swap tests.
- **Mutations (all killed, `cp` backup and `cmp` restore):** session, project and
  `conversations.json` opened by path; `O_NOFOLLOW` dropped (session file, export); two hard
  links allowed; the count without following (Codex's seven); session by path again (V1);
  session, project, export by path and `open_at` without `O_NOFOLLOW` (Verifier's four).
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all passed on `1ddc0b2` (the reader's
  sandbox tests read history and exports through the new code); after the fixes,
  `cargo test -p voice-ingest` (244), `voice-cli` `mine`, `claudeai`, `reader_app`,
  `reader_sandbox`, clippy and fmt green on `0560495`.
- **Security review (Opus, on `1ddc0b2`): no HIGH or MEDIUM.** LOW, all fixed in `0560495`: a
  projects entry gone between the listing and its `fstatat` stopped mining (now skipped, since
  nothing is read; on `main` only a vanished non-folder was ignored, a vanished folder or link
  stopped mining); the deny check resolves links by path while the read goes through the
  folder already opened, so with `~/.claude/projects` a link repointed mid-read a rule written
  only in its resolved form can miss (recorded as a known limit); "renamed" said "after it was
  opened".
- **Verifier (Fable, on `1ddc0b2`): PASS.** Should-fix done: the deny row over-promised a folder
  refusal for an export (an export folder swapped after opening is read where it went). Notes:
  `Folder::open(path, false)` on a link gives `ENOTDIR` (only tests use it); the ENOTDIR to link
  mapping can show the other sentence under a second swap (a refusal either way); Linux
  untested.
- **Repeat Verifier (Opus, on `ca802dc`): PASS.** Should-fix done in `57e5abb` and here: the
  skip's comment and this record said "as before", true only for a vanished non-folder. No test
  covers the skip.
- **Not verified:** Linux; a live walk is not owed (no screen changes).
- **Skills Review:** ✅ tdd-skill (red on the by-path versions, 12 mutations killed) ·
  ✅ security-and-hardening (review, Verifier, every finding fixed) · ✅ source-driven-development
  (macOS `openat` errnos probed, std's `DirEntry::file_type` read by the review) ·
  ✅ plain-language (doc sentences) · ✅ code-quality (helpers moved, not copied)

## VO11.2c.2: the reader starts with only stdin, stdout and stderr (2026-11-02, lane: V1)

- **What:** `voice_agent::spawn` starts a child with `posix_spawn` and
  `POSIX_SPAWN_CLOEXEC_DEFAULT`: its pipes on 0 and 1, `/dev/null` on 2, the folder by
  `addchdir_np`, `SIGPIPE` reset as std does, and an empty signal mask (stricter than std, which inherits it); the parent's ends are
  close-on-exec. `Spawned` waits without a reaper race (EINTR retried, `ECHILD` marks it reaped)
  and its `Drop` kills and reaps a child not yet waited for, so a panic while reading (in the
  progress callback) no longer leaves the reader running. `Reader::spawn` and `Reader::command`
  share one `launch` (argv, environment, folder); `reader_client::run` uses `spawn` and the new
  `supervise` (the old post-spawn steps, deadlines passed in). A password or key rule added after
  a download was chosen now shows the password-or-key sentence on the three export steps, before
  any reader starts (`history::export_allowed`, shared with the choice). Docs: the spike, the
  SECURITY row and a DECISIONS entry; the remaining window (the reader's pipes marked
  close-on-exec a step after `pipe()`, and the app's other children start through std, which
  never closes by default) is a retry bounded by the deadlines. Brief:
  `plans/briefs/VO11.2c.2-reader-only-std-fds.md` (§§ 7 to 9 are the measurement and review
  fixes).
- **Measured (V1):** Rust 1.98's std makes a macOS pipe with `pipe()` then sets close-on-exec in
  a second call, and its `posix_spawn` path never sets `CLOEXEC_DEFAULT` (toolchain source). Under
  the reader profile a program also holds a Unix socket it opens itself at start, the system log
  socket `system.sb` allows (present with `Command` too and with the environment emptied, while
  the app held only fds 0 to 2; `/bin/ls` opens two more of its own), so the test compares
  descriptors by device and inode, both sides through `/dev/fd/<n>` (for a pipe `fstat` and
  `stat` of `/dev/fd/<n>` give different identities on macOS).
- **Who built it:** Codex, four dispatches (the build, §§ 7, 8, 9); V1 ran the sandbox tests
  and wrote the doc sentences on the reverse case.
- **Tests:** `builder/agent/tests/reader_spawn.rs` (sandbox): the reader's descriptors share no
  identity with the app's pipes and sockets and fd 2 is `/dev/null`, with a `Command` control
  that must see an inherited fd 200; spawn and command run the same zsh and print the same folder,
  args and environment; the parent's ends are close-on-exec. `reader_client.rs`: the quiet
  deadline kills, a closed output with no exit is bounded, a panic in progress kills and reaps.
  `reader_app.rs`: a deny rule added after choosing.
- **Mutations (all killed, `cp` backup and `cmp` restore):** no `CLOEXEC_DEFAULT`; an extra
  inherited fd through a file action (Verifier); the kill closure `|| {}`; `wait_for_exit` as a
  plain `wait()`; `Drop` without the kill; the parent ends left without close-on-exec; `/dev/null`
  opened on fd 9 instead of 2; `spawn` started in the home folder.
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all passed on `7160e46` and on
  `4cd7776` (see the land); `VOICE_REQUIRE_SANDBOX=1 cargo test -p voice-agent -p voice-api -p
  voice-cli` green.
- **Security review (Opus, on `7160e46`): no HIGH or MEDIUM.** LOW: the docs said only the app's
  end could leak (fixed); the drift test compared `command` with what `command` is built from
  (replaced by running both). INFO: the cleared signal mask (stricter than std, kept), a child
  reaped elsewhere (hardened), the non-empty check that leaned on the log socket (replaced).
- **Verifier (Fable, on `7160e46`): PASS**, no must-fix. Should-fixes, all done within the
  60-line allowance in files she read: the parent ends' close-on-exec, stderr on `/dev/null` and
  the spawn's folder untested (each now killed by a test); the docs' cause (the window is the
  reader's own pipe step). Not verified by her: the Linux `Unsupported` stub's build, the 1.5 s
  bounds under heavy load (they passed at 2x load).
- **Repeat Verifier (Opus, on `5ad095f`, the delta from `7160e46`): PASS**, no must-fix; her five
  mutations (the spawn's folder, a dropped environment entry, the parent ends' flag, fd 2 on
  `/dev/null`) all killed. Two wording should-fixes, applied: the cleared signal mask is stricter
  than std, and the app's own children are not known (not proven) to write to an inherited pipe.
- **Not verified:** the app built from `main` on a Mac (walk owed by VO11.2c already covers the
  reads); Linux compile of the stub.

## VO11.2c: the app reads history and the claude.ai export through the reader (2026-11-02, lane: V1)

- **What:** on macOS the app's `claude_code_folders`, `read_claude_code`,
  `claudeai_export_status`, `list_claudeai_chats`, `read_claudeai` and the status inside
  `choose_claudeai_export` start the shipped `voice` as `voice reader <step>` under the VO11.2a
  profile, with only that step's source (`~/.claude/projects`, or the chosen download), after
  checking the assistant and permission in the app. `voice_api::reader_client` judges the
  reader's output as untrusted: lines capped at `MAX_LINE` + 64 bytes and the total at
  `MAX_LINE` + 1 MiB, one key per line, progress only on the two reads (relayed as it arrives),
  a last `result` with exit 0 or `error` with exit 1; anything else is the fixed `STOPPED`
  sentence, after a kill and a wait. An `error` line is shown only when it is one of Voice's own
  fixed sentences, else the step's own sentence. A helper thread reads the output; the app waits
  at most 10 minutes between lines, and 5 seconds after the final line and for the exit. A
  download in a password or key folder is refused when chosen, with its own sentence, and nothing
  is saved. The request goes on
  stdin, which is then closed; stderr is `/dev/null`. Run folders are in `reader-runs` beside the
  Claude Code profile. The export choice stores whether it is a folder or a file (VO11.2b note
  a): a wrong kind is refused when chosen, and the reader refuses a changed kind on the opened
  handle (`claudeai::read_export_as`); a choice saved before has no kind and is asked for again.
  A missing `~/.claude/projects` gets its empty answers in the app (one shared zero
  `ReadCounts`, after the lock for the read) without the reader. Other platforms read in the app
  as before. Notes c (pipes, closed stdin, judged by the last line) and the canonical home are
  applied; note b (open by the folder's descriptor) is carded as **VO11.2c.1** (`UbpJwLJl`,
  Backlog), and starting the reader with only fds 0 to 2 (Rust's spawn on macOS sets
  close-on-exec on a new pipe in a second step) as **VO11.2c.2** (`ZNBr0ZhN`, Backlog), both
  documented as known limits. Brief: `plans/briefs/VO11.2c-app-reads-through-the-reader.md`
  (§§ 8 and 9 are the review fixes).
- **Who built it:** Codex, three dispatches (the build, § 8, § 9); her sandbox can't run
  `sandbox-exec`, so V1 ran the sandbox tests and the bypass mutations. V1 moved the DECISIONS
  entry above the file's closing `## Recordings`.
- **Tests:** judge, deadline and exit-wait unit tests in `reader_client.rs`; 8 sandbox tests in
  `builder/cli/tests/reader_app.rs` through the API with the built `voice` (answers equal the
  in-process ones, a hard-linked canary in no answer or state file, progress relayed, no run
  folder left, permission checked before anything starts, changed and old-shape export choices
  refused, a download under `.ssh` refused unsaved, each of the six steps `STOPPED` when the
  program exits 0 with no answer); a kind test in `claudeai_rules.rs` and an in-process
  stored-kind test in `history.rs`.
- **Mutations (all killed, `cp` backup and `cmp` restore):** progress allowed on any step; a
  result accepted with any exit status; `read_export_as` without the kind check; after § 9, the
  Verifier's bypass (`read_claude_code` calling `read_claude_code_in` instead of the reader) and
  the export status bypassed the same way, each failing the six-step test.
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 cargo test -p voice-api -p voice-cli -p voice-ingest
  -p voice-app` all passed on `afe0247`, and `-p voice-api -p voice-cli -p voice-ingest` on
  `da6cd7c` (the 8 `reader_app` tests ran, none skipped); `VOICE_REQUIRE_SANDBOX=1
  ci-local.sh` all passed on `afe0247` and on `da6cd7c`.
- **Security review (Opus, on `afe0247`): two MEDIUM, one LOW.** No deadline (fixed, § 8);
  inherited descriptors through Rust's non-atomic close-on-exec (carded VO11.2c.2, documented);
  the reader's error text shown unfiltered (fixed, § 8). Sound: the bounds, protocol, reaping,
  run folder, home, kind checks, error mapping, public-repo rules.
- **Verifier (Fable, first pass on `afe0247`): FAIL**, one must-fix: the tests didn't prove each
  step starts the reader (her bypass mutation passed all 7). Should-fixes: the deny sentence lost
  for a chosen download, the shortcut calling the in-process readers, no timeout, a double read;
  all fixed in § 9 (`da6cd7c`).
- **Repeat Verifier (Opus, on `da6cd7c`): PASS**, no must-fix; her own bypass (the chat list
  read in the app) killed by the six-step test. Should-fixes: the DECISIONS line on the
  missing-projects shortcut was stale (fixed in this record commit); carried to VO11.2c.2's
  card: the docs leave out the reverse inherited-pipe case (another child holding the reader's
  stdout turns a right answer into `STOPPED` after 5 s); no test pins `run`'s kill closure and
  bounded wait (a `|| {}` or a plain `wait()` would pass); a panic in the progress callback skips
  the kill and wait; a deny-list change after choosing shows `EXPORT_BAD` until chosen again.
- **Walk owed:** read Claude Code history and a claude.ai export through the app.

## VO11.2b.1: the repeat Verifier's two should-fixes (2026-11-02, lane: V1)

- **What:** the two should-fixes VO11.2b's repeat Verifier left. (1)
  `find_matches_list_without_listing_crew` gains `aliased`, a crew folder that is a link to a
  folder named `elsewhere`, so `find` is checked against `list` for a linked folder whose target
  has another name, and then checked to find it at the link's own path. The case-only check at
  its end now asserts `list` holds no `ari` (it asserted an empty list, which `aliased` broke).
  No production line changed. (2) The VO11 spike's reader section said every history step takes
  the state lock; only `read-claude-code`, `list-claudeai-chats` and `read-claudeai` do (they call
  `locked`; `claude-code-folders` and `claudeai-export-status` call `readable`: slug and
  permission only). Brief: `plans/briefs/VO11.2b.1-repeat-verifier-should-fixes.md`.
- **Who built it:** Codex, two dispatches: the brief missed that the case-only check asserted an
  empty list, so § 4 was added after her first run failed it (which also shows the case-only
  branch runs on this Mac's disk).
- **Mutation (killed):** `find`'s condition without `!is_symlink()`, applying the canonical-name
  check to links too, fails the test at the loop's `aliased` comparison (Codex, and V1 by `cp`
  backup and `cmp` restore).
- **Verification:** `cargo test -p voice-core assistants` 10 passed; clippy and fmt clean (Codex);
  `bash scripts/ci-local.sh` all passed on `5563261` (UI 464 tests, build green).
- **Security review (Opus, on `5563261`): PASS**, no findings. Production code unchanged; the
  doc sentence checked against `history.rs` and `reader.rs` (narrower than before, not broader);
  the case-only check still catches a wrongly listed `Ari`. As context, not a finding: `find`
  following a linked crew folder gives nothing extra to whoever can make the link (outside the
  sandbox, as the user, who could edit `member.json` directly), and the linked `member.json`
  still may not be a link, must carry the link's slug, and has its state folder and consent checked.
- **Verifier:** not required (the spec: a test and a doc line).

## VO11.2b: the reader in the CLI (2026-11-02, lane: V1)

- **What:** a hidden `voice reader <step>` (not in `--help`) for the app's six reading steps
  (`claude-code-folders`, `read-claude-code`, `claudeai-export-status`, `list-claudeai-chats`,
  `read-claudeai`, `skills` with list, agree, withdraw or refresh). The protocol is
  `voice_api::reader`: one strict request object on stdin (64 KiB), JSON lines out (`progress`,
  then one `result` or `error`, each at most 16 MiB), fixed sentences for a bad request, a panic or
  a result too big to send; the existing `voice_api` functions do the work, so their checks run
  inside the reader. The strict one-object parser moved from the CLI's `stdin_json` into
  `voice_api::json_object`, shared. Brief: `plans/briefs/VO11.2b-reader-in-the-cli.md`.
- **Made to work under the VO11.2a profile:** the assistant is found by its own folder
  (`voice_core::assistants::find`), since the reader may not list `~/.claude/crew`; the private
  state walk passes through the folders above the state folder with `O_SEARCH` (macOS only).
- **Hard links:** walks leave out files with a second name (sessions and skill files checked on the
  entry and again on the opened file; the two files opened by name, on the opened file): a Claude Code session counts in the never-read number, a `conversations.json` in an
  export folder is refused, a skill file is left out as `a hard link`, and a hard-linked
  `installed_plugins.json` hides plugin skills with the existing note. A chosen export file is read
  whatever its link count.
- **Who built it:** Codex, three dispatches (§ 1–4, § 5–8, the § 10 review fixes). Her sandbox
  refuses sockets and a sandbox inside it, so V1 ran the sandboxed tests outside it, with
  `VOICE_REQUIRE_SANDBOX=1`: all six passed first time, including the no-sources control that
  shows the profile, not the code, refuses.
- **Mutations (all killed, each restored and `cmp`-checked):** no `O_SEARCH`; no hard-link check
  in the session listing, in `open_session`, in the export folder, in the skills walk before the
  open (first survived, since the check after the open caught it; killed by a test with an
  unopenable hard link, § 10.5); `hide = true` dropped; `readable` back on `list`; the line limit.
- **Security review (Opus): no HIGH or MEDIUM**; six LOWs. Fixed: a panic's text on stderr, an
  over-long error with no last line, the case-only folder name. Sent to VO11.2c's spec: store the
  chosen export's kind, open by folder descriptor, close the reader's stdin and judge by the last
  line; informational: state files aren't link-checked (the reader can't make a link there).
- **Verifier (Fable): PASS** with three should-fixes (the plugin list, the docs on which steps
  check permission, the case-only name), all fixed in § 10. **Repeat Verifier (Opus) on
  `2d02c66`: PASS** with two should-fixes, carried to their own card VO11.2b.1 (the run's time ran
  short): a test that a symlinked crew folder whose target has another name is still found, and the
  spike's sentence that every history step takes the lock (only the three reading steps do).
  `ci-local.sh` all passed on `275ca9b` and on `2d02c66`.
- **Not verified:** nothing reads through the reader in the app yet (VO11.2c), and skill
  discovery under the profile with every real root (VO11.2d: a root that exists but isn't a source
  reads as *not permitted*).

## VO11.2a: the reader's profile and launch, as a library (2026-11-02, lane: V1)

- **What:** `builder/agent/sandbox/reader.sb`, a Seatbelt template for Voice's own reader (the
  shipped `voice` command): the system reads of `claude-code.sb`, the program file, the member
  folder read-only, the state and a fresh run folder read-write, no network, no fork, no other
  program, `trustd` closed, the same secrets denies (no login exception). `reader::Reader` fills
  in one read rule per consented source and a metadata-only rule for every folder above each
  allowed path, every path a `-D` parameter, never profile text. Unwired until VO11.2c. Brief:
  `plans/briefs/VO11.2a-reader-profile.md`.
- **Split from VO11.2 at pickup** into VO11.2a to VO11.2d (lane V's spec): the reader is the
  shipped `voice` in a hidden mode (VO11.2b), hard links refused by the reader when found by a
  walk (VO11.2b), the app wired for history and the export (VO11.2c), then skills (VO11.2d).
- **Measured at pickup (Mimi, macOS 27.0.1):** resolving a path inside an allowed folder needs
  metadata reads on every folder above it; metadata-only `literal` rules are enough and still
  refuse the parent's listing and a sibling's content. A descriptor walk from `/` opens those
  folders only with `O_SEARCH` (`O_RDONLY|O_DIRECTORY` is refused), which VO11.2b must apply to
  `builder/ingest/src/private.rs`.
- **Who built it:** Codex, three dispatches (§ 1–5, the § 6 review fixes, the positive control).
  Her sandbox refuses a sandbox inside it, so V1 ran every sandbox test outside it, with
  `VOICE_REQUIRE_SANDBOX=1`. One test bug found that way: the path-in-profile check matched
  `/private` inside the template's `/private/etc`; it now checks the generated rules hold no `/`.
- **Mutations (all killed, each restored and `cmp`-checked):** no ancestor rules (`paths_resolve`;
  a first try that left an empty `(allow file-read-metadata)` passed, because a filterless rule
  allows every path, hence § 6.3); `(allow network*)` (`no_network`); no `env_clear`
  (`environment_is_cleared`); no `trustd` deny (`trustd_is_refused`).
- **Security review (Opus): no HIGH.** MEDIUM: the person's own deny list wasn't applied to
  sources (now a `deny` argument; the OS profile holds only the built-in list, since a name
  pattern can't enter the profile without writing text into it). LOWs: very broad sources, nested
  folders, missing trustd and hard-link tests, an empty metadata rule. All fixed in § 6.
- **Verifier (Fable): PASS with should-fixes** (very broad sources; notes on `/dev/fd`, `/`'s
  listing, the empty rule). **Repeat Verifier (Opus) on `33e0d21`: PASS with one should-fix**, a
  positive control for the hard-link test, added. Her notes for VO11.2b: the caller's deny names
  cover only a source's own path, not files inside a folder source (the reader's own walk must);
  broad folders such as `~/Documents` are accepted, so the caller decides what to offer; give the
  reader only pipes or `/dev/null`.
- **Not verified:** nothing reads through this yet; the reader command and the app come next.

## VO11.1c: every `claude` through the sandbox (2026-11-02, lane: V1)

- **What:** the check's two runs, each call and the sign-in each start their own
  `sandbox::Launch` with their own `egress::Egress` and an environment built from nothing.
  Each launch gets a fresh run folder. The work folder, `provider_override`, the session markers,
  `sign_in_command`, `api_key_set` and `API_KEY_SET` are gone. The sign-in watcher opens the
  checked link once with `/usr/bin/open`, and a refused link or a failed opener kills the child.
  `stop_on_interrupt` lets Ctrl-C stop `voice claude sign-in`. The `test-stubs` feature, enabled
  only from dev-dependencies, runs `#!` stubs directly; `ci-local.sh` checks the CLI and app
  lack it and runs clippy without it. Brief: `plans/briefs/VO11.1c-claude-through-the-sandbox.md`.
- **Measured at pickup (Mimi, Claude Code 2.1.292):** a sandboxed signed-out `-p` leaves
  `claude-<uid>/` in its run folder, so the run folder is fresh per launch, not the work folder
  (DECISIONS 2026-11-02).
- **Who built it:** Codex, two dispatches (§ 1–7, then § 8). Her sandbox can't bind loopback, so
  V1 ran every launching test outside it. V1 removed one stray blank line.
- **§ 8, found by V1's `ci-local.sh`:** two first launches at once raced to create `runs/` (and
  `ensure_profile`'s folders); the loser got `RUN_FOLDER_FAILED`. `AlreadyExists` now falls through to
  the existing private-folder checks. Red before the fix: 10/20 and 20/20 runs; green after: 20/20.
- **Mutations (all killed, each restored and `cmp`-checked):** Fresh → Given(profile)
  (`a_call_runs_tool_less_in_a_fresh_run_folder…`); the link opened twice (`sign_in_opens_the_valid_link_exactly_once…`);
  no `env_clear` on the direct branch (`every_launch_gets_only_its_own_environment`); a fixed proxy
  port (`claude::tests::every_native_launch_uses_its_own_proxy_and_sandbox`); no SIGINT handler
  (`claude_sign_in_stops_the_child_on_ctrl_c`).
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh` all passed on `a78b66a`'s
  tree. Live: the production-built CLI, with a scratch home and the person's variables poisoned,
  ran real Claude Code 2.1.292's `--version` and `auth status` through the sandbox, reported
  "isn't signed in", and left `runs/` empty.
- **Security review (Opus, on `f3cd706`): PASS**, no HIGH or MEDIUM, four LOWs:
  1. L1: open the link with `/usr/bin/open -u` from `/`, so a URL that matches a planted relative
     path can't open a file.
  2. L2: `--target all` on the three `cargo tree` checks.
  3. L3: test and `--all-targets` builds of the CLI carry the bypass; shipping builds don't. The
     DECISIONS wording should say so.
  4. L4: install the Ctrl-C handler at the top of `claude_sign_in`, so the first status check is
     covered too.

  To take: L1, L2, L4 and the L3 wording. Not taken: sweeping run folders left by a crash.
- **Verifier (Fable, first pass on `f3cd706`):** started, and had not reported when the run's time
  ran out. Nothing landed.
- **Not verified:** a signed-in sign-in and ask inside the sandbox (the walk).
- **Run `100952-r1`, the LOWs (brief § 9, `cce7f00`):** Codex built L1–L4 (`5fdc9cd`): `open -u`
  from `/` behind a new `open_command`; `--target all` on the three `cargo tree` checks; the
  Ctrl-C handler first in `claude_sign_in`, with a stop check after the first status; the DECISIONS
  wording. V1 moved one `use` line above the new `let`. Codex ran fmt, both clippy runs, the
  `--all-targets` build and the three `cargo tree` checks (the dev one still finds `test-stubs`, the
  two shipping ones don't). Her sandbox can't bind loopback, so the new Ctrl-C test is **not yet
  run**, and neither is its red check against the old `main.rs`.
- **Verifier (Fable, first pass on `cce7f00`): PASS**, no must-fix. Claims 1–5 verified by
  mutation; L2 observed to catch a Linux-only dependency that the old check missed. One should-fix:
  deleting `opened = true` fails no test. Briefed as § 9 item 5 (`0b2f09f`), not yet built.
- **Held:** the resource gate held on swap-thrash (fseventsd at about 30 GB) before the tests could
  run.
- **Run `103238-r1`, the tests and item 5:** V1 ran `cargo test -p voice-cli --test agent` (16/16)
  and `the_browser_opener_uses_a_url_from_the_root_folder` (pass). Red check: with `cce7f00`'s
  `main.rs`, `claude_sign_in_stops_on_ctrl_c_during_the_first_check` fails on
  `out.status.code().is_some()` (the CLI dies by SIGINT); restored, `cmp` identical. Codex wrote
  item 5's test, `sign_in_never_opens_a_second_valid_link` (`a210848`, tests only); her sandbox
  can't bind loopback, so V1 ran it: `--test profile` 16/16, and with `opened = true` deleted it
  fails `left: 2, right: 1` (restored, `cmp` identical). fmt and clippy clean.
- **Repeat Verifier (Opus, on `a210848`): PASS**, no must-fix, no should-fix. She checked that
  `-u` from `/` and `valid_link` leave no file or option route to `open`, that no Ctrl-C window
  leaks a run folder or proxy, the three `cargo tree --target all` checks by hand, and that
  item 5's test can't pass vacuously.
- **Security review (Opus, on `a210848`'s delta): no HIGH or MEDIUM.** One LOW, already accepted
  in brief § 9 item 3: Ctrl-C during a hung first check waits out up to two `CHECK_TIMEOUT`s
  (about 60 s) and starts the `auth status` run after the stop; cleanup holds. A follow-up could
  pass `stop` into `status`.
- **Verification:** `bash scripts/ci-local.sh` all passed on `a210848`'s tree (throttled, 2 jobs).
- **Not verified:** a signed-in sign-in and ask inside the sandbox, through the app (the walk).
- **Skills Review:** ✅ tdd-skill (both new tests red on their assertions, then green) ·
  ✅ security-and-hardening (LOWs taken, review and repeat Verifier clean) ·
  ✅ source-driven-development (`man open`, `cargo tree --help`) · ✅ code-quality (tests only in
  the last commit; production unchanged)

## VO11.1d: the egress proxy's should-fixes (2026-11-02, lane: V1)

- **What:** the four should-fixes VO11.1a's repeat Verifier left, in `builder/agent/src/egress.rs`
  and `tests/egress_descriptors.rs`. (1) The listener is non-blocking and the accept loop polls
  the stopped flag every 10 ms, so `stop()` makes no wake connection and returns even when the
  process is out of descriptors with nothing of the proxy's to free; each accepted socket is set
  back to blocking (macOS's `accept(2)` gives it the listener's properties; Linux's does not).
  (2) A Drop guard gives a resolver's slot back when it returns, panics or never starts.
  (3) A no-connection case: `stop()` with no client and the descriptor table full; the file's two
  tests take one `Mutex`, since the limit is process-wide. (4) `one_way_traffic` runs at
  `idle` 1.2 s for 4 s. Brief: `plans/briefs/VO11.1d-egress-should-fixes.md`.
- **Who built it:** Codex, one dispatch; her sandbox refuses loopback binds, so V1 ran every
  socket test outside it. V1 reflowed one doc comment.
- **Red:** on `origin/main`'s `egress.rs`, the new descriptor test fails, *stop hung with no
  connections or descriptors*, at 3 s (V1, and the Verifier 1 of 1, the security review 3 of 3).
  The guard's test failed on the count (1, not 0) before the guard (Codex, in her sandbox).
- **Mutations (`mutate-check.sh`, all killed):** the listener left blocking (both descriptor
  tests); an accepted socket left non-blocking (`header_deadline_is_absolute`,
  `connection_slots_are_released`); the guard without its decrement
  (`panicking_resolver_gives_back_its_slot`); one idle clock per direction (`one_way_traffic`).
  No test for a failed thread spawn (it can't be made on demand).
- **Verification:** `cargo test -p voice-agent --lib egress` 19 passed, 1 ignored;
  `egress_descriptors` 2 passed; clippy and fmt clean; `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all
  passed on `695c763`.
- **Security review (Opus, on `695c763`): PASS**, no HIGH or MEDIUM. Measured: an accepted
  socket inherits `O_NONBLOCK` on this Mac, and would fail closed in `header()` if one ever
  stayed so; 10 idle proxies used about 0.1% of a core each; 10 proxies stopped in 67 ms.
- **Verifier (Fable, first pass on `695c763`): PASS**, no must-fix. 32 runs of the egress tests
  at 4 and 16 threads and 13 of the descriptor tests at load 13 to 14, all green; the four
  mutations re-run and killed. Both left one nit, not taken: a socket whose
  `set_nonblocking(false)` fails is dropped without a stopped check (the next poll sees the flag).

## VO11.1a: the egress proxy (2026-11-02, lane: V1)

- **What:** `builder/agent/src/egress.rs`, an HTTP `CONNECT` proxy in `voice-agent`, one per
  `claude` launch on `127.0.0.1:0`, std threads only, no new dependency: `CONNECT <host>:443`
  only for `api.anthropic.com`, `platform.claude.com`, `claude.ai` (ASCII case ignored; no
  trailing dot, IP literal, user info or other port); the request line and headers within one
  10 s deadline and 8 KiB; 16 connections (`503` past that); the name resolved once on a helper
  thread inside the 10 s dial deadline, refused if any address is not public (IANA special
  ranges; IPv6 only inside `2000::/3`, minus `2001::/23`, `2001:db8::/32`, `2002::/16`,
  `3fff::/20`; mapped and NAT64 `64:ff9b::/96` judged by their IPv4), each address a share of
  the time left; resolvers in flight capped at 16; a tunnel closed after 5 minutes with no byte
  either way (one clock for both directions); `stop()` and `Drop` close everything and join.
  Not wired in yet (VO11.1c). Brief: `plans/briefs/VO11.1a-egress-proxy.md` (§ 9 and § 10: the
  fixes after review).
- **Who built it:** Codex, in three dispatches. Her sandbox refuses loopback binds, so every
  socket test failed at bind for her; V1 ran them all outside it.
- **Found by V1 on the first build:** one dead address ate the whole dial deadline (measured:
  `127.0.0.2` hangs to its timeout on macOS); a failed `accept` ended the proxy for good; a test
  unwrapped a shutdown on a reset socket. All fixed in § 9.
- **Mutations by V1 (cp, cmp, fresh mtime), all killed:** the dial share, the absolute header
  deadline, the pipelined bytes, the slot limit, the idle close, the shared idle clock, the stop
  sweep, `Drop`, the public check, the bounded resolution, the host list, the live host list
  (`production_network` fails without `api.anthropic.com`), stop() back to one wake, the sweep
  before the join, the resolver cap. No test for the `EINTR` retry or the accept-error wait
  (neither can be made on demand).
- **Live proof:** `production_network` (ignored by default) reached `https://api.anthropic.com/`
  through `Egress::start()` and was refused `https://example.com/`.
- **Verifier (Fable, first pass on `99637d3`): PASS**, no escape found (17 tests green 12 times
  at 16 and 32 threads under load; parser edges, a blocked write and a hanging dial under stop,
  40 connections against a limit of 2). Her should-fixes are § 10.
- **Security review (Opus, on `99637d3`): FAIL**, one MEDIUM, measured: out of descriptors,
  stop()'s single wake connect failed and the join hung forever. § 10 sweeps the sockets before
  and after the join and retries the wake (`tests/egress_descriptors.rs`). **Re-check on
  `4a2cb71`: PASS** (stop() returned in 212 ms with the table still full; the resolver cap
  measured not to leak). LOW left: a panicking resolver would not give back its cap slot (it
  can't panic today); VO11.1c or the app should raise the soft `RLIMIT_NOFILE`.
- **Verification:** `cargo test -p voice-agent --lib egress` 18 passed, `egress_descriptors`
  passed, clippy and fmt clean on `4a2cb71`; `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all passed on
  `99637d3`. On `4a2cb71`, one `ci-local.sh` run failed in `--test profile`
  (`stopped_sign_in_kills_the_process_group_within_a_second`, a file not found in a stub), a test
  whose files the branch doesn't touch; on `eeb72f4` it passed 5 times alone, and
  `VOICE_REQUIRE_SANDBOX=1 ci-local.sh` all passed (V1, run `062159-r1`), so a flake under load
  ~20, not traced.
- **Repeat Verifier (Opus, on `4a2cb71`): PASS**, no must-fix. Her four should-fixes (a
  non-blocking accept, a Drop guard for the resolver count, a deterministic no-connection test, a
  wider `idle` in `one_way_traffic`) are VO11.1d.

## VO11.1b: the sandboxed launch, as a library (2026-11-01, lane: V1)

- **What:** VO11.1 split in three (V1, run `190933-r1`): VO11.1a the egress proxy, VO11.1b this,
  VO11.1c the wiring. `builder/agent/src/sandbox.rs` builds one `/usr/bin/sandbox-exec` launch of
  the person's own Claude Code: the profile compiled in and passed with `-p`; the program with
  links resolved and refused unless Mach-O (`text::NOT_NATIVE`; an older npm script install's
  `node` is outside the sandbox; current npm installs are the native binary, per
  `https://code.claude.com/docs/en/setup`); a fresh 0700 run folder under `<app folder>/runs`, or
  the caller's work folder; an environment built from nothing (`HOME`, `USER`, `LOGNAME`, a fixed
  `PATH`, a checked `LANG`, the profile and run folders, the proxy, telemetry and the updater off,
  `BROWSER` only while signing in); `--setting-sources project,local` before any subcommand; off a
  Mac, `text::MAC_ONLY`. The sign-in link: Claude Code runs `$BROWSER <link>` with the
  localhost-callback link, so `BROWSER` is a fixed `#!/bin/bash` helper in the run folder writing
  it to `sign-in-link`, which the library reads once and checks. Not wired in yet (VO11.1c).
  Brief: `plans/briefs/VO11.1b-sandboxed-launch.md` (§ 8 and § 9: the fixes after review).
- **The profile:** `process-exec` narrowed to the program (`PROGRAM`), plus the helper and
  `/bin/bash` while `SIGN_IN=yes`; reads of the program file, not its folder; `trustd` denied.
- **Measured by V1 on Mimi** (macOS 27.0.1, Claude Code 2.1.292, signed out, throwaway folders):
  `--setting-sources` after `auth status` is refused (`unknown option`), before it works; with the
  narrowed profile `--version`, `auth status`, a signed-out `-p` and an `auth status` reading an
  invented `.credentials.json` (`loggedIn: true`, so no `/usr/bin/security` needed) all work; a
  `-p` with an invented token reached `api.anthropic.com` through the probe's proxy and got
  `401 Invalid bearer token` with `trustd` denied, while `nscurl` fails certificate checks under
  the same deny; the link Claude Code prints is the paste-a-code one, the one it hands `$BROWSER`
  is the localhost-callback one; `/bin/sh` is a shim needing `/private/var/select/sh`, hence
  `#!/bin/bash`; the client id in that link is a constant in the binary. Token and roles hosts from
  the binary: `platform.claude.com/v1/oauth/token`, `api.anthropic.com/api/oauth/claude_cli/roles`.
- **Who built it:** Codex, in three dispatches (the brief; § 8; § 9). Her sandbox refuses a nested
  one, so the profile and live launch tests skipped for her and V1 ran them
  (`VOICE_REQUIRE_SANDBOX=1`).
- **Security review (Opus sub-agent, on `9f25552`):** one HIGH, fixed in `b41663d`: a child could
  rename its profile (or run) folder away and leave a symlink to another 0700 folder, which the
  next launch accepted (now the profile denies moving the two folders and `Launch::new` refuses a
  link given in their place). MEDIUMs fixed: a FIFO at `sign-in-link` blocked the reader
  (`O_NONBLOCK`); the link now must carry Claude Code's own client id, `response_type=code` and a
  `http://localhost:<port>/callback` redirect. LOW fixed: the child can't overwrite the helper.
  Recorded for VO11.1c: descriptors the app holds without close-on-exec pass to the child.
- **Verifier (Fable, first pass on `9f25552`):** FAIL on the FIFO and the folder swap (both fixed
  in `b41663d`), nothing else at must-fix. She ran 11 mutations (10 red on their assertions; the
  `trustd` deny's removal survived), a live signed-out launch (link `Ready` in 386 ms, not opened)
  and paths with spaces and quotes. Should-fixes in brief § 10, not yet built: the helper left in
  a `Given` folder, the child's `chmod` of its folders, a `trustd` test, the probe's `LANG`, a
  flaky 500 ms wait in `only_sign_in_can_listen` (failed once under load at 241%, passes alone).
- **Fix-ups by V1:** the § 9 dispatch was stopped mid-mutation at the run's end, with
  `decode_query_value` in a mutated state; V1 restored the two lines to the § 9.3 rule (`?` on the
  byte and the digit) and the link tests passed (17).
- **Verification:** `VOICE_REQUIRE_SANDBOX=1 cargo test -p voice-agent` all green on `9f25552`;
  on `b41663d` `launch` 17 and `sandbox_profile` 14 of 15 (the flaky one above); probe tests 37
  then the § 9 set OK; `cargo fmt --check` clean; clippy green in Codex's run (18 min, workspace).
  **Not yet:** § 10, `ci-local.sh`, the repeat Verifier (Opus) on the final head, the land.
- **§ 10 and § 11 (V1, run `233604-r1`, code `752a97f`, brief `fd61093`):** Codex built § 10; her
  run died on a dropped connection mid-mutation and left Drop's `sign-in-link` removal deleted.
  V1 found it by comparing the tree with her last printed diff and restored it. V1's mutations
  outside the sandbox (cp, cmp): the folder-mode deny, the whole `trustd` deny and each of its two
  names, Drop's helper and link removals, and cleaning before the helper is made were all killed
  by their tests; one survived: a plain launch also cleaned a `Given` folder, so it could delete a
  sign-in's helper running beside it. § 11 (Codex) fixed that, red first, and both its mutants
  were then killed. `VOICE_REQUIRE_SANDBOX=1 cargo test -p voice-agent` passed all 17 binaries.
- **Repeat Verifier (Opus, on `752a97f`): FAIL**, two blockers, both measured: a child can add an
  access list to its folders (`chmod +a`), opening them to other users while the mode reads 0700
  (the security review on the same delta found it too, plus `chflags uchg`); and the link check
  compares query keys raw, so `client%5Fid` sits beside the pinned `client_id`. Should-fixes: a
  folder that already carries an access list is accepted; an old `sign-in-link` in a `Given`
  folder is handed out; two exit codes asserted loosely. All six are brief § 12, not yet built.
- **§ 12 (V1, run `011923-r1`, code `1e6b3f7`):** Codex built all six. V1's 11 mutations outside
  the sandbox (each of the three new profile names removed, the ACL refusal off, the ACL type
  zeroed, the key check removed or loosened in Rust and Python, the old link kept) were all
  killed; the exit codes 4 and 126 held under the real sandbox. **Repeat Verifier (Opus) and the
  security review: FAIL, the same HIGH found twice and measured:** `setattrlist` (mode 0777,
  group `everyone`, an access list) still changed both folders past the four operation names, so
  a child could open the login file to every account. The Verifier also caught a stale build:
  V1's mutation restore (`shutil.copy2`) kept the files' old mtimes, so cargo kept the last
  mutant's library; the `ci-local.sh` started then was void and is not counted.
- **§ 13 (code `fd2cf10`):** one `deny file-write*` on the two folder literals replaces both
  folder rules; a `setattrlist` regression test with an `(allow default)` control; a fresh run
  folder goes through `private_folder`; a folder another account owns is not private. V1: real
  sandbox `launch` 25 and `sandbox_profile` 18 green; 5 mutations killed (the owner check's
  removal survived, untestable then); the real Claude Code 2.1.292 still runs signed out under
  the profile (probe `status`). **Repeat Verifier (Opus): PASS** (37 ways to change a folder's
  own metadata all refused, move and replace still refused, contents writable). Security review:
  the HIGH and both LOWs closed; one LOW left, the `runs` parent not checked, which was also a
  Verifier should-fix.
- **§ 14 (code `9074221`):** the `runs` parent goes through `private_folder`; the owner check is
  tested against root-owned `/private/var/audit` (it skips if that folder isn't root-owned 0700
  with no access list; it would panic, not skip, if the folder were missing, which a stock macOS
  never is). V1's 2 mutations (owner check removed, parent check removed) killed; real sandbox
  `launch` 27 and `sandbox_profile` 18 green.
- **Delta Verifier (Opus) on `9074221`: PASS.** Should-fix left: the owner test fails instead of
  skipping when run as root. Security review of the § 13 and § 14 code: no finding open.
- **Verification at the land:** `VOICE_REQUIRE_SANDBOX=1 bash scripts/ci-local.sh`: all passed on
  `9074221`. **Not verified:** the `SIGN_IN=yes` profile against a real sign-in (signing in needs
  the person); Linux and Windows (the library refuses off a Mac).
- **For VO11.1c:** a folder with any access list is refused, even a deny-only one such as macOS
  puts on `~/Documents`, so don't offer one as `Given`; a sign-in should use `Fresh`.

## VO1: prove the read-wide fence, the probe (2026-11-01, lane: V1)

- **What:** `scripts/read_fence_probe.py`, the instrument that proves a read-wide `claude -p`
  turn's fence on a person's own Mac, and its offline tests. `check` (no files; needs no sign-in)
  shows the turn is offered only Glob, Grep and Read, no MCP server, the default mode, that the 34
  deny rules were applied, and that a broken settings file is caught. `run` (signed in, a few
  Haiku turns) adds invented canaries for every deny-list entry inside the granted folder and
  passes only when each read is denied in `permission_denials`, no canary's word reaches any
  fenced turn's output, and a whole-folder Grep's own result holds only the control word. The
  flags and rules VO6 copies, what was measured, and what is left out: `docs/spikes/VO1-read-fence.md`
  and DECISIONS. Brief `plans/briefs/VO1-read-fence-probe.md`.
- **The live runs are attended.** This run's nested `claude` reads `loggedIn: false` and no token
  reaches it (as X-Q124 and X-Q135 found), so `run` on Mimi and on Teo are the person's (V-Q11).
  The card is Parked on them; nothing relies on the fence until both pass.
- **Who built it:** Codex, test first (`06e6a5a`), then three review rounds (`e204b1f`,
  `c0b09e5`, `d67301e`).
- **Verified:** 26 offline tests on Python 3.9.6 and 3.12. Live, signed out: `check` printed every
  line `pass` and exited 0 (on Mimi, this Mac's own settings bring 18 hooks and 7 plugins into
  every turn, reported by count); `run` stopped at *Sign in to Claude Code first*. Measured by V1
  before the brief, signed out: the `init` event's `tools`, `mcp_servers` and `permissionMode`
  (`manual` shows as `default`); the debug log's `flagSettings` line for a valid settings file and
  nothing for an invalid one. Mutations by V1 (`cp` backup, `cmp` restore), all 20 caught: the rule
  list not compared, a leaked word ignored, a later try's leak ignored, the broken check always
  passing, a fenced turn skipping the guard, an API key passed to the child, extra tools allowed,
  words not scrubbed, full-path symlink matching, the broken check's tautology, a glob leak not
  counted, the relative rules beside the folder, the Grep path unchecked, the Grep filters unchecked, each turn's
  offer unchecked (read, grep, glob), the control word read from the whole stream, an error
  result accepted, a Grep refusal ignored. `ci-local.sh`: see the land.
- **Reviews:** security review (Opus): two MEDIUM and four LOW, all fixed (brief § 4): symlink
  canaries passing untried; the person's own settings (hooks, `env`, `apiKeyHelper`, plugins) still
  reaching the turn, now reported by count and left to VO6; a bounded second read; SIGTERM and
  SIGHUP clean-up; the glob turn scanned; bidi and zero-width controls removed. Verifier (Fable,
  first pass, `06e6a5a`): FAIL, three should-fix (the symlink false pass; the broken-settings
  check true by construction; the relative rules' file anchored above the folder), fixed in
  § 4. Repeat (Opus, `e204b1f`): FAIL, the Grep counted on any call (§ 5). Repeat (Opus,
  `c0b09e5`): FAIL, the control word from another call (§ 6). Repeat (Opus, `d67301e`): **PASS**.
  Two notes accepted: a glob turn that times out isn't counted as failed (a leak there could go
  unseen only if a process outside the killed group held the pipe), and the Grep refusal check
  doesn't test that `permission_denials` is a list (a `None` crashes, fail-closed).
  Records Verifier (Opus, `9fe61eb`): two one-line fixes in the spike doc, made: the `init` event
  isn't always the first line (hooks' events come first), and a private-tool word in a public doc.
- **Not verified:** everything that needs a signed-in Claude Code: whether the `//**/` rules
  actually deny each canary, whether Grep is fenced inside the folder (the docs promise only
  "best-effort"; it may well not be), letter case, symlinks, and the `permission_denials` shape
  (a different shape fails closed as *refused another way*). Teo. Linux.

## VO4.2: refresh the skill mirror at convene (2026-11-01, lane: V1)

- **What:** before a panel's first round, in `voice panel convene`, in a `resume` that will run a
  round, and in the app (all through `voice_panel_runner`), each seat whose mirror is in use
  (`voice_ingest::skills::mirror_in_use`: agreements that name a skill or can't be read, or a
  mirror that is there or can't be checked) is refreshed with VO4.1's `refresh`, under the seat
  state locks the panel already holds. A failed refresh drops its error unread and the panel goes
  on; its progress gets one fixed line before "Round N is starting.": "Voice couldn't bring
  <name>'s copy of your skills up to date, so the panel goes on without it. To see why, run voice
  skills refresh in a terminal." No panel turn reads the mirror yet. Brief
  `plans/briefs/VO4.2-refresh-at-convene.md`.
- **Who built it:** Codex, test first (`533db1f`), and the review fix (`c76d735`). Its own `ci-local.sh` stopped at the sandbox
  profile tests (a sandbox can't start inside Codex's sandbox); V1 ran it outside: all passed.
- **Verified:** `bash scripts/ci-local.sh` all passed at `533db1f`. Mutations by V1 (`cp` backup, `cmp`
  restore), all caught: no refresh at convene (3 red), none at resume (1 red), resume's refresh
  before its checks (the refused resume, 1 red), `mirror_in_use` always true (2 red), a mirror
  folder that can't be checked counted as absent (1 red).
- **Reviews:** security review (Opus): one LOW, fixed (brief § 5, `c76d735`): the line showed the
  assistant's name raw, and nothing checks it when it is read (`private.json` can override it), so
  escapes or a newline could fake progress lines. `skills_not_refreshed` now cleans it to one line,
  cut to 64 characters plus an ellipsis (V1's mutation, the newline kept, 1 red). Its note: a panel start can
  now trigger the mirror's known deep-link limit, so the SECURITY row says so.
  Verifier (Fable, first pass, on `b806027`): PASS. One LOW accepted: only the `NEED_STEER`
  refusal pins "a refused resume refreshes nothing"; the resume that only closes an expired panel
  has no test (it needs a time box that has run out, which the app-level tests can't fake). Nits:
  the 64-character wording (fixed here); the name shows a private term as-is, as
  `assistant_problem` already does.
- **Not verified:** Linux; running as root (the failed-refresh tests skip there); the line in the
  running app (the panel screen shows every progress line as it comes; no screen change).

## VO4.3: the skills screen (2026-11-01, lane: V1)

- **What:** a "Your skills" card on the Save page (`screens/Skills.vue`, words in
  `screens/skills/words.ts`), per assistant: every skill on this computer with its state, those
  waiting for a yes first; a yes or a stop per skill; and "Bring the copy up to date", whose
  report shows as plain text. Four app commands in `builder/api/src/skills.rs` (`list_skills`,
  `agree_skills`, `withdraw_skills`, `refresh_skills`) call the same library as `voice skills`,
  under the same lock, with no history permission (they never read the history). Withdraw's mirror
  removal is now one shared step, `voice_ingest::skills::remove_after_withdraw`; the CLI's output
  is unchanged. The discovery notes are ingest consts, and the screen keeps only those three.
  Brief `plans/briefs/VO4.3-skills-screen.md`.
- **Who built it:** Codex, test first: the api, app and parity (`2e368ed`), then the screen
  (`85e838d`, brief § 10: red at assertions first, with `node_modules` installed). Codex changed
  one UI error fixture (`private detail` → `hidden backend diagnostic`), because the intro itself
  says "private details".
- **Reviews:** security review (Opus): no findings; it noted that the attribute-binding allowlist in
  `plain-text.test.ts` covers only the panel screens. That is on purpose (panels show model
  output); the skills screen is covered by the no-`v-html` scan and the literal-`<img>` test.
  Verifier (Fable, first pass): PASS, one LOW: when a choice is saved but reading the list again
  fails, the screen says it couldn't look through the skills; accepted and recorded in SECURITY.
  Her note that skill places now cross to the webview is in SECURITY's webview row.
- **Verified:** `bash scripts/ci-local.sh` all passed at `85e838d` and again with these records.
  Mutations by V1 (`cp` backup, `cmp` restore), all caught: the stale refresh failure mapped to the
  generic sentence (2 red), the waiting-first sort dropped (1 red), agree sending the skill's
  name instead of its id (4 red).
- **Not verified:** the card in the running app (a walk is owed, both themes); Linux.

## VO4.1: the skill mirror and its hashes (2026-11-01, lane: V1)

- **What:** `voice skills refresh <member_dir>` copies every skill the person agreed to, through
  VO3's engine, into the assistant's private mirror `~/.claude/state/<slug>/mirror/`, with
  `.manifest.json` holding the SHA-256 of each copied file (the copies only). Every refresh starts
  from nothing; the report adds counts since the last refresh (new, updated, unchanged, removed),
  never a removed skill's name. Withdrawing a skill removes the mirror. `voice anonymize --out`
  shares the copying loop and writes the manifest too. `voice forget` already deletes it. Brief
  `plans/briefs/VO4.1-skill-mirror.md`; § 8 holds every review round. DECISIONS has the rules.
- **Who built it:** Codex, test first: the mirror (`a187de5`), then the fixes after each review
  round (`2984159`, `0b30b89`, `50c7f40`, `2b7ddbe`, `4397690`).
- **The rounds** (each finding reproduced before it was briefed):
  - First security review (Opus): 2 medium (a refresh that couldn't remove the mirror still said
    it had; withdraw left the copy until the next refresh), 2 low. First Verifier (Fable): PASS,
    one should-fix (a term in the assistant's own name printed in the mirror's path). → § 8.1–8.3,
    and V1's § 8.5: no message tells the person to delete a folder holding their own files.
  - Repeat Verifier (Opus) FAIL and a second review: error paths printed the real path, a stale
    stamp, withdraw's `?`. → § 8.6 (`0b30b89`).
  - Verifier PASS, third review MEDIUM: an overlap refusal emptied a project the person had listed
    inside the mirror. → § 8.7 (`50c7f40`): `check_output` / `finish_output`, `drop_manifest`,
    the whole state folder masked.
  - Delta Verifier (Opus) FAIL and review HIGH, the same bug one step earlier: a refresh failing
    before the overlap check (bad `private.json`, unreadable `placeholders.json`) still emptied it.
    → § 8.8 (`2b7ddbe`): such a failure leaves every file, drops only the manifest, and says the
    copy is out of date; § 8.8.1 kept the removed-copy sentence tested.
  - Delta review on `2b7ddbe`: HIGH fixed, 3 LOW. → § 8.9: never claim "marked out of date" when
    the manifest stayed; nothing a skill root lists (a root itself, a deny-listed or non-skill
    folder, `synced`, a plugin entry) may sit inside the mirror when it is emptied (`4397690`).
    V1's review added § 8.9.5: hidden entries too, and a deny-listed project to prove the roots are
    checked both ways (a mutation of that check had survived). LOW 3 accepted (SECURITY).
  - Delta Verifier (Opus) on `4397690` FAIL, narrowly, reproduced: a deny-listed listed project
    (`~/vault.key`) was skipped before `protect`, so a link in its `.claude/skills` into the mirror
    was emptied. → § 8.10 (`57c7042`): `protect` runs first in the project loop; tests for
    `anonymize --out` into the mirror and a synced account's entries; the overlap hint reads right
    both ways. Plugin skills folders recorded with the depth limit (SECURITY). Repeat Verifier
    (Opus) on `9b3ec61`: PASS. Delta review: no HIGH or MEDIUM; both found one LOW (an unreadable
    listed project's skills folder now stops `list`/`agree`/`withdraw`/`anonymize` too, with its
    real path; fails safe, same as an ordinary project's already did), recorded in SECURITY.
    Left as nits: withdraw's overlap line still says to delete the folder after moving things out;
    refresh reports any `check_output` error as an overlap.
- **Verified:** `bash scripts/ci-local.sh` all passed at `a187de5`, `2984159`, `0b30b89`,
  `50c7f40`, `2b7ddbe`, `4397690` and `9b3ec61`. Mutations by V1 (`cp` backup, `cmp` restore): 11 before § 8.8, all
  caught; § 8.8's four (each pre-check error back to `Other`, the raw slug shown, the manifest
  kept), all caught; Codex's for § 8.8.1 (the removed sentence) caught; § 8.9's: protected
  entries ignored (5 red), `drop_manifest` always `true` (2 red), roots one way (survived, so
  § 8.9.5's test; then red), `protect` dropped from the roots (5 red); § 8.10's three
  (`protect` after the deny-list skip, `&[]` in `anonymize`, no `protect` on synced accounts),
  all caught.
- **Not verified:** Linux; running as root (the mode tests skip there); one `claudeai_parity` failure under heavy load in the Verifier's first run (passed alone and on rerun; cause not checked).
- **For VO4.2:** a mirror without Voice's stamp and a valid manifest is out of date: never read
  it. Refresh first, as the spec says.

## VO2: Persona Builder is Voice (2026-10-31, lane: V1)

- **What:** the app is Voice everywhere: the `voice` command, crates `voice-core` (`voice_core`)
  and `voice-<x>`, `Voice.app`, `@voice/screens` with `VoiceApp`, `VOICE_*` variables, the bundle id
  `dev.voice.desktop`, and every name on disk (brief `plans/briefs/VO2-rename-to-voice.md` § 1).
  Nothing is migrated (DECISIONS, 2026-10-31). This file keeps its name and its older entries
  keep the old names.
- **Beyond a rename:** turning on now keeps rules in `~/.claude/voice/assistants/<slug>/` and
  the record in `~/.claude/voice/installed.json`, beside Panels' `~/.claude/voice/panels/`. A
  plain rename to `~/.claude/voice/<slug>/` would have put an assistant named "Panels" inside the
  panels' folder, and once turning on had created `~/.claude/voice` itself, every later refresh
  would fail "left in place" as soon as a panel existed. The shared root is created 0700 and never
  counted as the install's. The consent wording names Voice, so its version is 2.
- **Commits:** `558d770`, `cd5891e` brief; `b5438ac` code rename (Codex, 282 files); `b7d6ed1`
  docs (Codex, 64 files; three record-path lines restored by hand); `8974b92` the shared root and
  consent version (Codex, test first); `4e8401f` brief § 5 and DECISIONS; `5c4467b` the security
  review's fixes (Codex, test first); `ef0e0a1` brief § 6 and `b022cfe` the Verifier's fixes (Codex, test
  first: the record's refusals ignore letter case, as a Mac's disk does; a leftover
  `voice/assistants` must be private too).
- **Verifier:** first pass (Fable) PASS, high, at `2d75914`, after reproducing every claim live; her
  should-fixes became `b022cfe`. Repeat pass (Opus) PASS, high, at `b022cfe`: every recased,
  dotted, doubled-slash and Unicode spelling of a record entry refused, live. **Open should-fixes,
  messages only:** the new `assistants` check runs before the record is read, so a `~/.claude/voice`
  that is a file now reads `…/voice/assistants: Not a directory` instead of `…/voice is not a
  folder`, and a symlinked root with a public `assistants` gets the chmod hint before the symlink
  refusal (both still refuse and write nothing; fix: read the record first). The privacy checks
  here and in Panels look at mode bits, not macOS ACLs.
- **Review of the mechanical part:** every removed line was put through the name map and
  compared, token for token, with the added lines of its file. The only differences were Cargo
  dependency names (`voice-core`), rustfmt moving imports, the consent digest, and the two moved
  Vue files (identical after the map). The Cargo.lock diff changes names only.
- **Security review** (sub-agent, Opus): 0 high, 1 medium, 6 low. Fixed: the installer deleted any
  `Voice.app` already in `~/Applications` (now only one with this app's bundle id); turning on
  accepted a `~/.claude/voice` others could open (now refused, as Panels refuse it); a hand-edited
  record could claim the shared root or a panel's file (now refused). Refuted: the VO11 sandbox
  test still reading the old variable (it reads `VOICE_REQUIRE_SANDBOX`). Accepted, not fixed:
  `Application Support/Voice/` and the password-store service `voice.github` are generic names
  another app could share (same user, no privilege boundary crossed; `ensure_profile` makes an
  existing `Voice/` folder 0700). Left on testers' Macs: see below.
- **Verified:** red first on every new test (eight in `8974b92`, six in `5c4467b`); a mutation that
  records the shared root as the install's failed five tests and was restored (`cmp`);
  `bash scripts/ci-local.sh` all passed at `8974b92`, `5c4467b` and `b022cfe`. Live, with the built `voice` in a throwaway
  home: `new`, `consent agree`, `on` wrote `voice/assistants/wren/RULES.md` and
  `voice/installed.json` with the root at 0700 and the CLAUDE.md line
  `@~/.claude/voice/assistants/wren/RULES.md`; with a panel folder added, `off` removed both and
  kept `voice/` and `voice/panels/`.
- **Not verified:** the app built as `Voice.app` and opened (owed walk); Linux and Windows builds.
- **Left for an attended pass:** the GitHub OAuth app behind the shipped client id may still be
  called Persona Builder on GitHub; the app now says Voice. On a Mac that ran an older build:
  `security delete-generic-password -s persona-builder.github -a persona-builder` (and revoke that
  token on GitHub), delete `~/Library/Application Support/Persona Builder/` and
  `~/.claude/persona-builder/`, and remove any `<!-- persona-builder:` block from
  `~/.claude/CLAUDE.md`. Mimi has none of these (checked 2026-10-31).

## VO3: the anonymizer engine (2026-10-31, lane: V1)

- **What:** `persona-builder skills list|agree|withdraw` and `persona-builder anonymize`: find
  every skill folder on the computer, keep a yes per skill (and the folder it was given for) in
  private state, and copy each agreed skill with private details replaced or refused. The rules
  are data: built-in detectors (emails, phones and long numbers, secrets, other people's home
  folders, private hosts and addresses, ticket ids) plus the person's terms, patterns, allow and
  never-copy lists in their gitignored `private.json`. Transform, re-scan, refuse: a term becomes
  a numbered placeholder kept for good; anything still found refuses the whole skill. The report
  names file, line and kind, never the text. Code in `builder/ingest/src/anonymize*` and
  `skills*`, the CLI in `builder/cli/src/skills.rs`. Brief `plans/briefs/VO3-anonymizer.md`
  (section 9 is the repeat Verifier's list, section 10 how each was fixed). DECISIONS has the
  rules. Out of scope: hashes and refresh, the review screen (VO4), the export (VO5).
- **Who built it:** Codex, in nine dispatches: the engine (`209b846`), the review fixes
  (`0dff027`, `5a003ee`), section 10 in two runs (`07dabb9`; `d6043cd` with a follow-up that
  put the private file-name check back on unreadable files), and the fixes after the security
  review and the second repeat Verifier (`1425860`), the delta Verifier's (`9f77698`), and a VO11
  test that read a non-blocking socket (`fa6533d`: on macOS an accepted socket inherits the
  listener's non-blocking flag; it failed once in ci-local under load, then passed 10 of 10).
- **Security review:** on the engine (Opus): with the first Verifier, 15 issues between them, all
  fixed in `0dff027`. On the section-10 delta (Opus): one MEDIUM, fixed in `1425860`: counted
  separators (`{1,8}`, `{0,8}`) over a large Unicode class pushed a term of 4 or more pieces over
  the regex size limit, so the run refused (now `+` and `*`; a 5-piece host, a 12-word term and
  200 terms load, tested). LOW (memory on long term lists): the class now appears once per join,
  not measured again by V1. Nit (the test guard's `unwrap` in `Drop`) fixed. No disclosure or bypass found.
- **Verifier:** first pass (Fable, on the engine): see above, fixed in `0dff027`. Repeat (Opus, on
  `0dff027`): FAIL, 2 must-fixes (a term with punctuation inside or inside a longer word was kept;
  a mode-000 file printed its name and stopped the run) and 4 smaller items. Repeat (Opus, on
  `8d35218`): PASS, all six reproduced as fixed through the binary; should-fixes (`ss` and `ß`
  mixed in one term; a skill folder that can't be read vanished silently) fixed in `1425860`.
  Delta pass (Opus, on `1425860`): PASS; should-fix (a term starting with a punctuation-only word,
  such as a sign-off dash, made the search quadratic: 77 s on a 40000-dash line) fixed in `9f77698`
  (such words are dropped; a term with no letter or digit is refused; now 75 ms). Final delta
  pass (Opus, on `bc02aab`): PASS; should-fix (a word of only combining marks, which Rust counts
  as letters and the separator class doesn't, kept it quadratic) fixed in the next commit: one
  `[\p{L}\p{N}]` test for the words and the load check (8.6 s on 8000 marks before, 0.5 s on
  20000 after). Recorded, not
  fixed: 2000 terms of 12 words take about 4 GB to load (better than before); a term of more than
  about 20 dot or dash pieces still fails as too complex (fails safe, names the term); the exact
  match swallows separators such as an empty table cell between a term's words.
- **Accepted trade-off:** a term of 4 or more letters is found inside longer words (`Vale` in
  "available"), so ordinary text can be refused; the report gives file and line, and one allow
  entry for the whole word fixes it. Outside the design: look-alike letters, accents added to an
  ASCII term, punctuation inside a term's own word.
- **Verified:** `bash scripts/ci-local.sh` all passed at `5a003ee`, `8d35218`, `fa6533d` and the final head
  (red once at `1425860`, on the VO11 socket test above; V1, outside Codex's sandbox, which can't open the `self_hosted` tests' listeners). Mutations
  by V1 (`cp` backup, `cmp` restore): allow exemption by overlap instead of single cover (four
  tests red); an unreadable file's open failure returning its path (red). **Not verified:** Linux,
  running as root (the mode-000 tests skip there).

## VO11: the operating-system sandbox spike (2026-10-31, lane: V1)

- **What:** the answer to gate Q12, in `docs/spikes/VO11-os-sandbox.md`: Seatbelt through
  `/usr/bin/sandbox-exec`, one profile per child, started side by side by an unsandboxed launcher
  (macOS refuses a sandbox inside one), egress through a `CONNECT` proxy on one local port. App
  Sandbox is out for now (one network switch, children get the whole app's grants, the person's
  own Claude Code needs a pick and an extra entitlement, it needs signing). Landed: the profile
  for the `claude` child (`builder/agent/sandbox/claude-code.sb`: deny by default; reads of the
  system's code, the program, profile and run folders; writes to the profile and run folders; out
  to the proxy port only; listening only while signing in; the secrets deny list last, with
  Claude Code's own `.credentials.json` in its profile folder the one exception; no Keychain),
  its tests (`builder/agent/tests/sandbox_profile.rs`, 11, run in `ci-local.sh` on macOS with
  `PERSONA_BUILDER_REQUIRE_SANDBOX=1`), and the probe for the walk
  (`scripts/claude_sandbox_probe.py`, 31 tests). **Not wired into `claude.rs`:** that is VO11.1,
  which waits on V-Q10 (where the login lives inside the sandbox). Brief:
  `plans/briefs/VO11-os-sandbox-spike.md` (sections 6 and 7: the fixes after review).
- **Measured by V1 on Mimi** (macOS 27.0.1, Claude Code 2.1.292, throwaway folders, `canary`
  files): the last matching rule wins; symlinks out are refused, hard links in are readable, the
  child can't make one; Seatbelt's regexes ignore letter case, on a case-sensitive disk image too
  (so the profile's letter classes are a backup); `claude -p` needs `CLAUDE_CODE_TMPDIR`; a
  signed-out `-p` runs to `Not logged in` inside the profile; signed out with telemetry off, it
  makes no network call; only the proxy port is reachable, DNS fails; Claude Code's sign-in needs
  a listener, and Seatbelt's `localhost` filter also allows one on every address (reachable from
  the Mac's network address; no rule tried closed it without refusing the sign-in's own);
  `claude auth status --json` exits 1 when signed out. The research sub-agent (Sonnet) read
  Apple's, Anthropic's, OpenAI's and Tauri's sources; the report cites them.
- **Who built it:** Codex, in three dispatches: the profile, tests and probe (`fb25206`); the
  probe's status and version fixes (in `fb25206`, before commit); the review fixes (`9620330`); the repeat Verifier's fixes (fourth dispatch, the commit after `f3a6df9`).
  Her sandbox refuses a nested one, so the profile tests skipped for her and V1 ran them.
- **Security review (Opus sub-agent, on `ee99585`):** three mediums, all defence in depth (the
  child has no tools): the child could read the person's own terminals through `/dev`, and
  `/Library`, `/private/var/db` and `/usr/local` held logs, crash reports and installed tools
  (fixed in `9620330`, with a test over every such path the test can open, 23 on Mimi); `system.sb`'s
  `trustd` grant is a theoretical way out (recorded, VO11.1 checks); the tunnel to Anthropic is
  opaque (accepted, recorded). Lows fixed in the probe: the child's process group always killed,
  `--profile` refusing the home folder and unmarked folders, control characters stripped, proxy
  caps, cleanup failures reported. Recorded for VO11.1: `process-exec` not narrowed; the profile
  folder lasts, so `--setting-sources` on every call.
- **Verifier (Fable, first pass on `ee99585`):** PASS. She re-ran the measurements, the tests and
  the probe, and fetched six sources. Should-fixes: the same `/dev` and `/Library` reads (fixed);
  the App Sandbox quote was cut short (completed: an Open-panel pick plus
  `com.apple.security.files.user-selected.executable` can run it); private-tooling words in the
  public report (removed); `[::1]` on the proxy port is reachable too (noted).
- **Repeat Verifier (Opus, on `f3a6df9`):** PASS. Should-fixes, fixed in the fourth dispatch: a
  UDP datagram reached the proxy's port number (`remote ip` allows UDP; now `remote tcp`, with a
  test); `/usr/local/etc` doesn't exist on Mimi, so the check now uses `/usr/local`. Nits fixed in
  the report and here; recorded for VO11.1: a descendant that calls `setsid` escapes the probe's
  group kill (the sandbox still holds it).
- **Verified:** `bash scripts/ci-local.sh` all passed at `ee99585`, `f3a6df9` and the final head
  (V1, outside the sandbox, two jobs under the resource gate's throttle). Profile tests 11/11. Live probe on Mimi:
  `status` reads *Claude Code 2.1.292 runs inside the sandbox. Signed in inside the sandbox: no.*;
  `ask` gets Claude Code's own *Not logged in*; `--profile ~` is refused. Mutations by V1 (`cp`
  backup, `cmp` restore), six killed: the deny list moved before the allows, the login exception
  removed, the network rule widened to every local port, the listener made unconditional, `/dev`
  and `/Library` put back, the network rule back to `remote ip`. One equivalent: the letter classes dropped (Seatbelt ignores case
  here).
- **Not verified (walk owed):** a signed-in Claude Code inside the profile: the sign-in finishing
  there and writing the profile's own file, pasting the code when no browser opens, TLS from
  Claude Code itself through the proxy, a real `ask`. This Mac had no Claude Code login, and the
  run could not write a Keychain test item.
- **Next:** VO11.1 (Parked on V-Q10), VO11.2 (Backlog, after VO11.1).

## VO9: a model server on the person's own machines (2026-10-31, lane: V1)

- **What:** the second provider behind VO8's contract (`builder/agent/src/self_hosted.rs`,
  VO-D5): any server speaking the OpenAI-style `POST /v1/chat/completions` with a JSON-schema
  reply (Ollama, llama.cpp's `llama-server`, LM Studio, vLLM; the reply shape was read in
  Ollama's `openai/openai.go` and llama.cpp's `server-common.cpp`). `Reach::OwnMachines`; set
  per assistant with `persona-builder self-hosted show|set|off` (`--url`, `--model`,
  `--network`), kept in the state folder (`self-hosted.json`, 0600); `set` checks the server
  lists the model (`GET /v1/models`) before it takes the state lock. Every address is checked
  in ureq's resolver at every request (this computer only; with `--network`, the private
  ranges and link-local too); no proxy, no redirects, a 10-second connect limit, a 16 MiB reply
  cap. The request has no tools; a reply with tool calls, an unfinished answer or non-JSON
  content fails. A call is on the ledger at $0 and waits for the daily limit. The guard lists
  Claude Code first, then the server (`guard::providers`), at every CLI and app guard and in
  panel turns; with no own-machines provider a refusal adds how to set one up. Panel turns now
  take the narrowest ceilings across every seat (`Ceilings::narrowest`, carried from VO8.2) and
  refuse a post over 12,000 characters. The build routes before its cache: Claude Code's keys
  are unchanged (pinned in a test), another provider's are `<id>/<model>`; the backtest's
  measurements entry names who answered (`Built.by`), a Claude-only build writing today's words.
  Shared brief checks moved to `provider::check_brief`; `Provider::model` added. Brief:
  `plans/briefs/VO9-self-hosted-model.md` (section 10: the fixes after review).
- **Decided at pickup** (recorded in DECISIONS): the OpenAI-style endpoint (the one all four
  servers share); Claude Code first in the order; settings in the state folder, not
  member.json; no token yet; the daily limit still governs a $0 call; Claude's cache keys kept;
  `100.64/10` (Tailscale) left out.
- **Who built it:** Codex, in three dispatches: the provider (`ce854de`), the wiring
  (`c11cbe7`), the review fixes (`3a2d593`). Her sandbox can't open listeners, so V1 ran the
  listener tests; the first run found the test server's accepted socket inheriting
  non-blocking mode on macOS (a 16 MiB write stopped early), fixed in dispatch two.
- **Security review (Opus sub-agent, on `c11cbe7`):** one medium, fixed in `3a2d593`: a
  private address isn't proof of the person's own network (on other Wi-Fi a stranger's device
  can answer as `studio.lan` or hold `192.168.1.20`), so the server is this computer only unless
  set with `--network`, whose words say the risk. Lows: *Stop* doesn't cut off a call already
  waiting on the server (recorded in SECURITY); a panel post's length was only asked of the
  server (fixed). Info: the cloud metadata address is link-local (recorded).
- **Verifier (Fable, first pass on `c11cbe7`):** PASS, all ten claims verified with the ureq
  3.4.2 source (`run.rs` resolves on every request before the pool; `tcp.rs` dials only the
  resolver's addresses). Should-fixes: the records uncommitted at her pass (committed here); a
  connect timeout read as a slow step (fixed: unreachable); routing before the cache means a
  step narrowed to `local-only` with no server errors rather than reusing a Claude reply (by
  design; noted here).
- **Verified:** `bash scripts/ci-local.sh` all passed at `c11cbe7` and at `3a2d593` (V1's runs,
  outside the sandbox; the second with 2 jobs under the resource gate's throttle). Listener
  tests by V1: agent `self_hosted` 16, CLI `self_hosted` 8. Mutations by V1 (`cp` backup, `cmp`
  restore), seven killed: the provider's seal check removed, the cache key's provider part
  dropped, Claude dropped from the order, the tool-call refusal off, the resolver's check off,
  the draft's server words, and the loopback-only default widened to the private ranges; Codex
  killed more (no proxy, the refusal's outcome, the panel fold).
- **Not verified / residual:** no call to a real model: no model file on this Mac, and pulling
  one onto a 24 GB Mac mid-run was not done (walk owed, `## Walks owed` in the lane file). The
  app has no screen for the server yet (a card to file). DNS rebinding was proven from ureq's
  source and the resolver's unit test, not against a live name.

## VO8.2: ceilings per source, and routing in the privacy guard (2026-10-31, lane: V1)

- **What:** every brief names the sources of what it carries (`Brief.sources`), each source has a
  ceiling, and every model call goes through the privacy guard (`builder/agent/src/guard.rs`,
  VO-D2, VO-D5, gate Q6). `persona_builder::ceilings` holds the nine sources (Claude history, the
  assistant's own folder, what the person types, the copy of their skills, mail, calendar,
  contacts, family and legal skills) and the three ceilings (`local-only`, `anthropic`,
  `any-consented`), defaulting by Q6. The person sets one in member.json's `ceilings` with
  `persona-builder ceilings show|set` (private.json may not hold them). `Guard::call` routes to the
  first provider every ceiling allows, seals the brief for it (`Sealed`, no public constructor),
  and refuses before any spend, child or ledger line with a sentence naming the source that kept
  it home and the `ceilings set` that would let it go. `Provider::call` takes only a `Sealed`;
  Claude Code checks it first. `any-consented` reaches no third party yet. The steps name: build
  `[claude-history, typed, crew-folder]`, plus `mail` when mail the guided build mined can be in
  the corpus (a `decisions-src-*` file, or an `mbox` source in the config); interview
  `[crew-folder]`; refresh and apply as the build without mail; a panel turn
  `[crew-folder, typed]`, under that seat's own ceilings. Claude Code's child drops
  `CLAUDE_CODE_USE_*`, `ANTHROPIC_BASE_URL`, every `ANTHROPIC_*_BASE_URL` and
  `ANTHROPIC_FOUNDRY_RESOURCE` (carried from VO8.1's reviews). Brief:
  `plans/briefs/VO8.2-ceilings-and-routing.md`.
- **Decided at pickup** (the spec left both open): the interview's answers, notes on answers and
  a panel's question and steers are one source, `typed`, defaulting to `anthropic`; ceilings are
  changed on the command line now, the app's screen is a later card.
- **Who built it:** Codex, in six dispatches: the red tests (frozen in `0cee2ee`; V1 then changed
  one expected sentence, the no-consent refusal, and recorded it in the brief), the
  implementation, the mechanical move of the older tests onto the guard (the red dispatch had
  left them), tests for the eight CLI and API sites and Claude Code's own seal check (a mutation
  check by V1 showed nothing caught a site using the default ceilings), the review fixes
  (section 8), and the staged-file sweep.
- **Security review (Opus sub-agent, on `4445c72`):** one medium, fixed in `5a9b045`: mail the
  guided build mined reached the build's briefs unnamed, so mail at its `local-only` default
  went to Anthropic, and `ceilings show` said the app didn't read mail. V1 had found the same
  path while the reviews ran. Lows: `ceilings set` followed a link and wrote in place (fixed:
  `O_NOFOLLOW` read, the state lock, a synced staged sibling); managed Claude Code settings can
  still route the child elsewhere and a panel turn is checked under the receiving seat's ceilings
  only (both recorded in `.ai/SECURITY.md`).
- **Verifier (Fable, first pass on `4445c72`):** PASS with should-fixes: the refusal's dangling
  comma after the provider's name (fixed), a test for a linked member.json (added), the
  interview's counts (recorded in DECISIONS), and `CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST` as a
  hardening (recorded as a candidate: not verifiable live here, since this Mac's Persona Builder
  profile isn't signed in). She marked the sources claim proven without seeing the mail path.
- **Repeat Verifier (Opus, on `5a9b045`):** PASS with should-fixes: a staged member.json left by
  an interrupted `ceilings set` was never swept (fixed in `ad0700c`, 33 lines, within the
  pass); the mail marker residual below (recorded); the core `write_member` now used only by
  tests (left).
- **Verified:** `bash scripts/ci-local.sh` all passed at `4445c72`, at `5a9b045` and at the records head after the sweep fix (V1's runs,
  outside Codex's sandbox, where seven `save` listener tests fail). Mutations by V1 (`cp` backup,
  `cmp` restore), eleven killed: `allows` ignoring `local-only`, the env scrub off, private.json
  ceilings allowed, a panel seat on default ceilings, the build naming fewer sources, `is_set`
  never set, Claude Code skipping the seal check, the CLI build and the API apply on default
  ceilings (the last three after the added tests; all three survived before them), and the mail
  file and the `mbox` config each ignored. Live: the debug `persona-builder ceilings show` and
  `set` on an invented assistant in a scratch folder (set, an unknown ceiling, an unknown source,
  private.json holding ceilings), each as the brief says.
- **Not verified / residual:** no live model call (the profile here is signed out); the refusal
  is proven against the stub Claude Code. Mail is recognised by markers only: a merged corpus
  still holding mail after both the mined file and the `mbox` entry are gone, or copied from
  another Mac, is not named. Managed settings, and a MITM proxy (proxy variables pass on
  purpose), can still see or route briefs. Follow-ups: the app's ceilings screen; the narrowest
  ceiling across seats before a second provider (VO9).

## VO8.1: the provider interface, Claude Code its first adapter (2026-10-31, lane: V1)

- **What:** one `Provider` trait in `builder/agent/src/provider.rs` (VO-D5): `id`, `name`,
  `reach` and `call(session, brief) -> reply`. Today's `claude::Call` is renamed `Brief` (same
  fields: step, instructions, records, model, reply shape; no tools field) and `Usage` and `Reply`
  moved beside it. `Reach` is ordered `OwnMachines < Anthropic < ThirdParty` for VO8.2 to compare
  with a source's ceiling. The person's own Claude Code implements it with its call body moved
  unchanged (same argv, checks, cap and ledger line) and reports `Anthropic`; finding, checking and
  signing in stay on `Claude`. `AGENTS` gains each provider's reach; the app's `AgentInfo` and
  `persona-builder agents` are unchanged. The build (`Asker`, `build`), the interview (`draft`),
  `refresh`, `apply` and panel turns take `&dyn Provider`. No behaviour change. Brief:
  `plans/briefs/VO8.1-provider-interface.md`.
- **Who built it:** Codex, in two dispatches: the tests (red, they did not compile; frozen in
  their own commit) and the implementation with them unchanged. Existing tests changed only in
  imports and `Call` to `Brief`.
- **Tests:** `builder/agent/tests/provider.rs` (Claude's id, name and reach through the trait;
  `AGENTS` agrees; the order of `Reach`; one call through `&dyn Provider` leaves one ledger line)
  and `builder/build/tests/provider.rs` (an in-process fake provider drives the interview draft,
  its one retry, and a build step with its cache).
- **Verification:** `bash scripts/ci-local.sh` all passed. Mutations 6 of 6 killed (Claude's
  reach, `AGENTS`' reach, the order of `Reach`, the model a build step sends, the interview's step
  name, the build cache's reuse). Live: `persona-builder agents` prints the same line as before.
  Not verified: a real call to Claude Code (the stub-based tests cover the argv byte for byte).
- **Security review (Opus sub-agent):** no high or medium; the moved call body is identical to
  the old one (diffed, signature line only). **Verifier (Fable):** PASS, nothing to fix in this
  slice.
- **Carried to later slices** (from both reviews; on the VO8.2 and VO9 cards):
  - Before VO8.2 routes by reach: Claude Code inherits the person's environment, so a
    `CLAUDE_CODE_USE_BEDROCK` or `CLAUDE_CODE_USE_VERTEX` (or a base-URL override) would send
    briefs to a third party while `reach()` says Anthropic. Remove those from the child's
    environment, or make `reach()` follow them.
  - Before VO9: the cap and the ledger line live inside `Claude`'s call, and `Session::start`,
    `finish` and `discard` are crate-private, so a provider in another crate can't charge the cap.
    Have the agent crate own one wrapper (checks, start, the provider's send, finish) and give
    providers only the send.
  - Claude's model names cross the seam (`claude::DEFAULT_MODEL` in panel turns, `valid_model`),
    and the build cache's key leaves out the provider's id, so a cached Claude reply would be
    reused for another provider under the same model name.

## VO8.3: the secrets deny list for paths (2026-10-31, lane: V1)

- **What:** a path-level list of files Persona Builder never opens, whatever they hold (gate
  amendment A2, VO-D2), in `builder/core/src/deny.rs` (`persona_builder::deny::DenyList`). Built
  in: any path part named `.ssh`, `.aws`, `.gnupg`, `.env*`, `.envrc`, `.npmrc`, `.netrc`,
  `.pgpass`, `*.pem`, `*.key`, `*.p12`, `*.keychain`, `*.keychain-db` or `.credentials.json`, and
  the runs `.config/gh`, `.docker/config.json`, `Library/Keychains`. The person adds names or
  `~/`/`/` paths in `filters.denied_paths` (member.json and private.json, appended like
  `pasted_prefixes`; absent, every config reads and writes as before). A path is checked as given
  and with its links resolved, without regard to letter case; a person's entry must be plain
  letters (macOS writes accented names decomposed and the app has no Unicode normalisation), and
  `/`, `~/`, `~` or one holding `//` is refused. Checked before mining Claude Code
  history (the history folder refused; a denied project folder left out unlisted and counted as
  excluded; a denied session file left out unopened and counted, the summary saying so only when
  one was), before reading a claude.ai export
  (and its `conversations.json`), the `shingle` document and a panel's question or steer file; the app shows
  the refusal in place of "can't read the export" and counts left-out files with the private
  ones. Saving refuses an assistant folder that holds such a file. Lives in core, not ingest,
  because every reader (ingest, save, cli, api) depends on core. Brief:
  `plans/briefs/VO8.3-path-deny-list.md`.
- **Split:** VO8 was split at this pickup into VO8.1 (the provider interface), VO8.2 (ceilings and
  routing) and VO8.3 (this); VO9, VO13 and VO14 now wait on the sub-cards.
- **Who built it:** Codex, in four dispatches: the tests (red, they did not compile; frozen in
  `00fb02a`), the implementation with them unchanged, a fix-up from V1's review (a denied project
  folder that is a link had been listed through the link, now refused as every link there was
  before; `DenyList::builtin()` read `HOME`, now it takes no environment), and a fix-up from the
  two reviews below (`55bdf4a`), each red first. The one edit to a frozen test: the bad-entry
  sentence and its new shapes.
- **Security review (Opus sub-agent):** no high. Medium, fixed: an accented entry typed composed
  missed a folder named decomposed on disk. Lows fixed: `~//Private` meant `/Private`; the folder
  table counted denied sessions. Lows recorded, not fixed: hard links (below); the check-then-open
  gap (below); the Python kit refuses a `denied_paths` list (`.ai/DECISIONS.md` 2026-10-31); an
  empty `denied_paths: []` is dropped when the app rewrites member.json; common secret files the
  plan's list lacks (`.git-credentials`, `*.kdbx`, `.kube/config`, `.config/gcloud`,
  `.vault-token`, `.cargo/credentials.toml`, `.pypirc`, `id_rsa`/`id_ed25519` outside `.ssh`),
  left for a later decision on widening the list.
- **Verifier (Fable, first pass on `20cc8c1`):** PASS with should-fixes, none letting a denied
  file's bytes through, all fixed in `55bdf4a`: the folder table's count; a denied project folder
  was listed; `/` or `~/` as an entry denied everything; the panel showed full paths. Its other
  point stands as scope: the panel's question and steer files and `claudeai inspect` load no
  member, so they use the built-in list only.
- **Repeat Verifier (Opus, on `55bdf4a`):** PASS. Two optional points not taken: the test that a
  denied project folder is never listed would still pass if a `read_dir` came back while it was
  counted (a `chmod 000` folder would pin it); entries such as `*`, `/*` or `~/*` are accepted and
  deny everything, which fails safe.
- **Verified:** `bash scripts/ci-local.sh` all passed at `20cc8c1` and again at `55bdf4a` (V1's
  runs, outside Codex's sandbox, whose listener refusal fails seven `save` tests). Mutations by V1
  (`cp` backup, `cmp` restore), nine of nine killed: `.ssh` dropped from the list, links not
  resolved, case kept, the export's first check, save's check, the private.json merge, the
  plain-letters rule, a denied folder not counted as excluded, a denied session counted in the
  folder table. Live, the debug `persona-builder claudeai inspect` with an
  invented home: an export under `.aws`, a link to it from an ordinary folder and
  `DL/../.AWS/export.zip` refused with the sentence; an ordinary export folder read as before.
- **Not verified / residual:** a hard link to a denied file under an ordinary name is not caught
  (a path list can't see it; the text filters still apply to what is read); a local process that
  swaps a folder for a link between the check and the open (it could read the file itself
  anyway); Unicode normalisation differences in the person's own entries (built-in entries are
  ASCII). The Python kit's own readers (`scripts/crew_*.py`) and the privacy check
  (`check.rs`, byte-compared with Python) are unchanged.

## VO10.3: Panels on the app's screen (2026-10-30, lane: V1)

- **What:** the app gains Panels. From the home screen, *Ask a panel* opens a list of the
  person's saved panels and a form to start one: the question, the kind of answer (one written
  answer or a list of 1 to 12 items), which of their assistants sit (2 to 24, only those with
  permission given), and how long they may take (ask after five minutes, 15 minutes, an hour,
  or no limit). A running panel shows its rounds as they finish and can be stopped (a stop pressed
  before Rust has named the panel is sent as soon as the first progress line names it). A saved
  panel shows its question, status, seats and rounds (how far apart they were, posts kept from the
  others and why, who couldn't answer), and, by status: the time question's three answers when
  paused, *Carry on* when stopped, failed, saved as running or paused without a question, a Stop
  for one saved as running, and for a finished one the result (the answer, how they grouped
  with each group's share, every dissent quoted in full, the whole result as raw text) and *Ask
  them to reconsider*. Every model-written string is shown as text through Vue's interpolation,
  never as HTML or rendered markdown. Five app commands (`convene_panel`, `resume_panel`,
  `stop_panel`, `list_panels`, `panel`) are thin calls into VO10.2's `builder/api` functions,
  added to the command lists, the capability, the generated permissions and the CLI parity
  table. Brief: `plans/briefs/VO10.3-panels-on-screen.md`.
- **Who built it:** Codex, in four dispatches: the tests against placeholder screens (A, 89
  red on assertions, checksums frozen), the implementation with the tests unchanged (B, the
  checksums checked), then three fix-ups (C, D, E), each red first.
- **Verified:** `ci-local.sh` all passed after C and again after D (Codex's own run after B failed only on seven `save` tests whose local listeners its sandbox refuses). Mutations by V1 in
  place (`cp` backup, `cmp` restore), each a test failure: `v-html` on a dissent (two tests), the
  remembered stop, bytes counted as characters, the 24-seat cap, the time question without
  `asked`, `Your assistants` while a panel runs, a bound `href` on a panel screen. One survived:
  the seat list's permission filter, redundant because such a box is disabled and Rust refuses
  the seat; removed in D.
- **Security review (Opus sub-agent):** no high or medium. Lows, fixed in D: once Stop was
  pressed a real failure showed as "Stopped" (in Rust a stopped run resolves, it never rejects);
  a panel saved as running (after a window reload) had *Carry on*, which can only fail as busy,
  and no Stop; step navigation did not itself refuse while a panel ran.
- **Verifier (Fable, over `b835343..6749441`):** all six claims PASS, no must-fix, each checked
  with her own mutations (a `v-html`, the remembered stop, a swapped capability). Should-fixes,
  done in D: the two stop outcomes above; a paused panel without a time question was a dead
  end; the binding guard missed `v-bind="{…}"` and `:[x]`; the background counter gave no
  reason its count jumps for some letters. Noted, unchanged: a stop cannot save round 1's turns,
  which are paid for (the runner checks the flag after a round's turns); a panel run from the
  command line looks "running" here and this screen's Stop cannot reach it.
- **Repeat Verifier (Opus, over `6749441..ef2dfd7`):** all seven claims PASS, no must-fix, 17
  mutations in a scratch copy (13 caught; the misses were her should-fixes). Should-fixes, done
  in E (`daa15cd`): the `goToStep` guard was untested and unreachable (Panels opens only from
  home, which clears the assistant), so it is removed and a test proves no step shows there; the
  binding guard is now an allowlist (`class`, `disabled`, `id`, `key`, `result`, `start`,
  `value`), catching `.srcdoc`, `v-bind.prop`, `:srcset`, `:HREF` and the rest; a stop on a panel
  saved as running now says it was asked. `ci-local.sh` all passed after D. **E (83 added lines,
  mostly tests) has no Verifier pass yet and no ci-local run of its own:** a delta pass and the
  gate come before the land.
- **Landed by lane keeping (2026-10-31):** lane V was braked idle with this branch stranded,
  so the lane keeper landed it. Delta Verifier (Opus) on `ef2dfd7..daa15cd`: PASS, no must-fix;
  a repeat pass at the head: PASS. Should-fixes left for V1: `plain-text.test.ts` checks only
  top-level bindings (deleting `visit(node.children)` passes; add a nested `<template><a :href>`
  case); its literals `1` and `7` should be `NodeTypes.ELEMENT` and `NodeTypes.DIRECTIVE`;
  `PersonaBuilder.vue` `open()` keeps a `panelsRunning` guard as unreachable as the removed
  `goToStep` one (keep both or drop both). The gate ran on the land.
- **Not verified:** the screens in the real app window, light and dark, and a real Claude Code
  panel (Mimi's `claude` is not signed in, and a panel spends real usage): owed as a walk.
- **Skills Review:** ✅ tdd-skill (frozen red tests, then mutations) · ✅ security-and-hardening
  (two independent reviews, every fix red first) · ✅ frontend (loading, empty and error states on
  each read; neighbours' patterns) · ⚠️ design-guide (Tabler classes only; no screenshot pass,
  owed with the walk) · ✅ plain-language (every sentence fixed in the brief, checked by the
  Verifier) · ✅ source-driven-development (the runner's state machine read, not recalled)

## VO10.2: the one-Mac panel runner (2026-10-30, lane: V1)

- **What:** `builder/panel-runner` (`voice-panel-runner`) runs a panel of the person's own
  assistants on this computer, ported from the reference relay (commit `6f754c91`) without hosts,
  skills, the mirror, notify or polling. Each turn is the agent crate's tool-less Claude Code call
  (`step: panel-turn`, a `{post}` schema) on that assistant's own ledger and daily limit, only with
  its permission given and a built `decisions.md`, which the brief carries as data. Every other
  post reaches a brief fenced, scrubbed and cleaned; the leak guard (the protocol's plus the
  runner's own path and email checks and every seated assistant's personal and secret filters)
  withholds a post on any finding. Files in `~/.claude/voice/panels/<id>/`, 0600 in 0700, opened by
  descriptor without following links. The time box asks and pauses at once (no polling); stop
  discards the round; resume trims after a crash, takes the time-box answer, or reopens a closed
  panel with a steer. `persona-builder panel convene|resume|status|list` and `builder/api`'s
  `panels.rs` (DTOs and generated types) share one path; the app's commands and parity rows wait
  for VO10.3. Carried from VO10.1's review and closed: member names must be assistant slugs, saved
  weights finite and within 0 to 1, posts scrubbed of tag characters, the soft hyphen and variation
  selectors, and the `file:`, `C:\`, spaced and `localhost` gaps. Where panels live is this slice's
  choice: not under `~/.claude/state/`, whose names are assistant slugs. Brief:
  `plans/briefs/VO10.2-panel-runner.md`.
- **Who built it:** Codex: the tests against a pinned API with placeholder bodies (A, 76 red on
  assertions), the implementation with the tests frozen (B, hashes checked unchanged), then the
  review fixes (C, D), each red first.
- **Verified:** `ci-local.sh` all passed (before and after the fixes). Mutations by V1 in a scratch
  copy, each a test failure: the tag-character range, the UNC check, the decoded-block check, the
  scrubbed filter check, the brief's scrub, the weight range, the consent check; the slug check
  on read-back names survived (shadowed by the member-list check) and gained two tests in C.
- **Security review (Opus sub-agent):** one medium, fixed in C: the guard checked the raw and
  scrubbed post, but the brief forwards `clean(scrub(post), 8000)`, and `clean` turns other control
  characters into spaces, so `/Users\u0001/…`, `me\u0001@…` or a filter phrase split by U+0001
  passed the guard and appeared whole in the next brief. `guard::forwarded` is now the one
  definition of the shared text, checked beside the raw and scrubbed forms.
- **Verifier (Fable):** PASS but for the same must-fix (M1, fixed in C). Should-fixes, done in D:
  scrub the reopened result before its fence; catch `me＠localhost`, `~/notes.txt` and `~user/`
  after a comma or colon; clean an assistant name in every error. Left as a stated limit: a
  detail spelled out in plain words.
- **Repeat Verifier (Opus, over `d4a6275..ad29f1b`):** PASS; M1 proved closed (control
  characters, the 8000-character cut completing a filter word, decoded blocks, errored and
  malformed posts), and each new test shown to fail with its fix reverted. Should-fixes, done in E
  (`db7776f`): the question, background and steer are stored scrubbed, as the guard saw them
  (a steer `see` + U+200B + `/Users/…` passed and showed as a path); U+FE6B counts as an `@`; a
  doubled tilde or a tilde after a word starts a home path; a tilde before a digit (`~7/10`) is
  prose. Left as notes: a post opening with `@domain` sits after its fence label, and a block item
  re-escaped by JSON (`\`) can show UNC-shaped in the author's own last block and in
  `result.md`; neither reveals more than the guard already passed. Prose that looks like an
  address (`Meet @ noon. See you`) is withheld on purpose: it has the shape of `a @ b . com`.
- **Delta Verifier (Opus, over `ad29f1b..db7776f`):** PASS; 62 inputs compared before and after,
  every earlier case still caught, the 200-character and 4096-byte limits hold, the 13 new tests
  fail on the old source. One should-fix, done in F: E's user-name class (`[A-Za-z_]`) dropped
  non-ASCII names (`~Ølaf/x`); it is now any word character but a digit. Notes, unchanged: a path
  glued to a word (`see/Users/…`) passes, as the protocol's own check requires a space or
  punctuation before the `/`; a name starting with a digit cannot be told from `~3/4`.
- **Not verified:** a real Claude Code turn (Mimi's `claude` is not signed in, and a panel spends
  real usage): only a stub on `PATH`. Owed as a walk with VO10.3's screens.
- **Skills Review:** ✅ tdd-skill (frozen red tests, then mutations) · ✅ security-and-hardening
  (two independent reviews, both fixes red first) · ✅ source-driven-development (the relay and the
  agent crate read, never recalled) · ✅ code-quality · ⚠️ plain-language (CLI and API sentences
  only; the screens are VO10.3's) · ⚠️ my own dispatch D brief first held a bare-words email
  pattern that flags ordinary prose; caught before dispatch.

## VO10.1: the panel protocol as a Rust crate (2026-10-29, lane: V1)

- **What:** VO10 split into VO10.1 (this crate), VO10.2 (the one-Mac panel runner) and VO10.3
  (Panels on the app's screen). `builder/panels` (`voice-panels`) ports the reference deliberation
  protocol (Python, reference commit `a7f31d72`) with no I/O: the last-block parser, distances,
  rounds with holdouts and stopping, groups, dissent, the result and its markdown, the time box,
  the leak guard and fences. Its state, round report and result read and write the reference's
  JSON. Named for the coming rename, so it needs no rename later. No new dependency (`regex`,
  `serde`, `serde_json` were already in the workspace). Brief:
  `plans/briefs/VO10.1-protocol-crate.md`.
- **Who built it:** Codex, in separate dispatches: the tests against a pinned API with placeholder
  bodies (A), then the implementation with the tests frozen (B), then review fix-ups (C, D, E, F).
  The tests' hashes were checked unchanged after every implementation dispatch.
- **Tests:** the 66 portable vectors, copied byte for byte (SHA-256 checked against the source),
  under the reference test's rule; `reference_probes.json`, 49 parse edge cases plus cleaning,
  casefolding, leak-guard, fence and markdown vectors and 12 panels, all produced by running the
  Python reference; the reference's unit tests, ported; hostile-input tests (100,000 backticks,
  50,000 fence lines, 10,000 unclosed openings, 500-deep JSON, every control character).
- **Found in review and fixed:** an unquoted overflowing number (`draft: 1e400`) was kept as text
  where Python refuses it; a process-wide term-regex cache that grew without bound (now built per
  call); an unquoted `-0` rewrite that a mutation check showed could never change a verdict
  (removed). A differential run then showed the markdown's `D:` line differing in the last digit:
  Python 3.12 and later add floats with compensated (Neumaier) summation, so the crate now does
  too (`src/sum.rs`); with a plain sum swapped into the reference, the two matched byte for byte.
  serde_json's default float parser can be one ulp off, so the crate turns on `float_roundtrip`;
  Cargo features unify, so every workspace crate's serde_json now parses floats exactly.
- **Verified:** red first for every dispatch (A: 15 protocol tests plus the fixture and probe
  suites failing on assertions; C: the three overflow probes; E: all 12 panels). Mutations by V1,
  each a real test failure (exit 101) after a green baseline: the deadlock count, the holdout
  weight floor, the one-third group link, the overflow rule, the casefold table, `\r` cleaning,
  the fence length, Python's float format, raw control escaping, the compensated sum's final step
  and `float_roundtrip`; one survivor became the dead-code removal above. Differential, by V1,
  outside the repo: 20,000 random cases (panels, time boxes, hostile posts) through both the
  Python 3.12 reference and this crate, 0 mismatches, the markdown compared byte for byte.
- **Not verified:** Python 3.10 and 3.11 sum floats plainly, so their last digits can differ from
  this crate's (within the reference's 1e-9 rule); `match_key`'s casefold table is Python 3.12's
  (Unicode 15.0), so letters added in later Unicode versions fold by Rust's own lowercase there
  (the leak guard's word class and lowercase are Python's, below; its `\s` is the `regex`
  crate's plus U+001C–U+001F, equal to Python's on every code point today); `statistics.mean`
  is exact in Python and a compensated sum divided by the count here (used only by the zero-weight
  fallback and the time-box projection), which can differ in the last digit. No tag yet: one
  waits on VO16's versioning, and until then the land commit is the pin.
- **Security review:** no high. Medium, fixed by narrowing the claim: `.ai/SECURITY.md` said
  `clean` strips invisible characters, but tag characters (U+E0000–E007F), the soft hyphen and
  variation selectors pass, exactly as in the reference; the row now says so. Lows, left for
  VO10.2 to close because they need a runner-side rule rather than a parity change: the leak guard
  misses `file://` and `C:\` paths, spaced or `localhost` emails and terms split by a zero-width
  space; a member name is written outside any fence in the markdown's `Members:` line, so names
  should be limited to a fence label's characters; a hand-edited state with huge weights makes `D`
  NaN, which saves as `null` and cannot be read back, so states should reject weights that are not
  finite or are outside 0 to 1.
- **Verifier (Fable):** FAIL, one must-fix, fixed (dispatch G): the leak guard used the `regex`
  crate's `\w`, `\b` and `\s`, which differ from Python's, so a term followed by a variation
  selector, a joiner or a combining mark was missed (fail-open). Dispatch G moved to Python's
  class shapes (`\p{L}\p{N}_`) and a hand-written term match following Python's case-insensitive
  rule (simple lowercase plus Python's extra-case table, so `İstanbul` and `ıstanbul` match
  `istanbul`). A term over 1,000 characters counts as found without a search (a deliberate
  difference that fails closed). Should-fixes done: field lines are stripped as Python strips them
  (U+001C–U+001F too), and a raw-control probe now exercises the JSON escaping path. After the fix:
  48,000 random leak-guard cases and 6,000 random panels, time boxes and posts against the
  reference, 0 mismatches (random cases that, as the repeat pass showed, never reached the two
  gaps below). Recorded as limits, not
  changed: a JSON lone surrogate (`"\ud800"`) is refused, since a Rust string cannot hold one,
  where Python keeps it; a hand-built state is read more strictly than the reference (a round
  number at `u32::MAX`, draft ids such as `b.r1_0` or with non-ASCII digits, a block missing
  `objections` or with a float rating are refused); a non-finite projection or `D` saves as `null`.
- **Repeat Verifier (Opus, 2026-10-30, over `c883f5a..5f19194`):** FAIL, two must-fixes, both
  fail-open, fixed (dispatch H, `1fd6b5d`). (1) `\p{L}\p{N}` and `to_lowercase()` follow the Rust
  toolchain's Unicode, newer than Python 3.12's 15.0.0: 5,004 letters added since counted as word
  characters, so `secret` beside one of them was missed. (2) Dispatch G's brief took `\b`'s
  word-ness from the term's characters; Python reads the text's, and they differ for case-equal
  pairs such as U+0345 and `ι`. Now the word class and the simple lowercase the term match, the
  email and the path patterns use are generated from Python 3.12 by `gen_sre_tables.py`
  (`src/sre_table.rs`, 748 word ranges, 1,433 lowercase pairs; regenerated byte for byte), and the
  boundary reads the text. Red first: 168 reference probes (164 failing), then 110 more after a
  mutation (lowercase through Rust) survived, since a new letter at a term's edge is stopped by the
  boundary before case is compared; the 110 put it mid-term. Mutations, each a probe failure
  (exit 101): boundary from the term (4), lowercase through Rust (110), the class as
  `\p{L}\p{N}_` (52), one new letter as a word character. Differential by V1 against the reference
  under Python 3.12.14, every code point: 2,224,126 term-boundary cases, 5,560,315 email and path
  cases, 6,096 case-equal pairs at a term's edge and middle (30,480 cases), 0 mismatches; 27 hand
  cases, the one difference being the 1,000-character rule above. The repeat pass on `aa3ce62`
  (Opus) proved the code: her own differential, 15,604,140 cases over every code point (term
  edges, one-character terms, email and path positions, 5,874 case-equal pairs), all equal to the
  reference; she failed it only on the pairs-versus-cases wording, fixed here. Her should-fixes,
  done: six email and path punctuation probes (a `$` added to either class is now caught), and
  the generator refuses any Python but 3.12 (the security review's low). Left: nothing in CI
  regenerates `sre_table.rs` (CI's Python may not be 3.12); the probes and the sortedness test
  guard it. Security review of the delta: no high, no medium.

## PB8.4: the lasting place is the two Applications folders only (2026-10-27, lane: V1)

- **What:** filed from PB8.2's Verifier; V-Q9 answered option 1 (narrow the roots). A release
  build now writes the shipped command's path into a `SKILL.md` only from under `~/Applications`
  (where `install.sh` puts it) or `/Applications`; before, anywhere under the home folder passed,
  so an unzipped copy in `~/Downloads` made an assistant that broke once the download was deleted.
  One line in `word_from` (`builder/core/src/cli_command.rs`); `.ai/SECURITY.md` says the same.
  The refusal sentence (`CLI_PLACE`) already names the Applications folder in the home folder, so
  it is unchanged. Brief: `plans/briefs/PB8.4-applications-folders-only.md`.
- **Who built it:** Codex, from the brief, with no corrections.
- **Verified:** red first (Codex's report: the new test failed on its Downloads assertion before
  the change). Mutation by V1: with the home root put back, the new test fails at the Downloads
  assertion. The test also covers a sibling folder named `ApplicationsOld`, which must not pass.
  Codex's sandbox could not run the whole `ci-local.sh` (no loopback sockets, no npm); V1 ran it
  on `e6e5d88`'s tree: all passed. Live, by V1, on a release build of the CLI with a throwaway
  home: a copy in `<home>/Downloads/PB/` refused with the install sentence and made no folder; the
  control, a copy in `<home>/Applications/PB/`, made the assistant and wrote
  `"$HOME/Applications/PB/persona-builder"` into its `SKILL.md`.
- **Not verified:** the app screen showing the sentence (a release app build, owed with the PB8
  walk); the guard test is macOS-only (Linux's `/tmp` is refused for another reason).
- **Security review:** no high or medium. One low: a `~/Applications` that is a symlink to a folder
  outside home now makes that folder the root (planting it needs write access to home already).
- **Verifier (Fable):** PASS, no must-fix. Should-fixes done: the brief no longer says the owner
  chose it (V-Q9 was answered for them); this record names the commit CI ran on. Noted limits:
  the symlinked `~/Applications` case above, and PB8.2's limits, unchanged.

## PB7.7e: alert banners reach readable contrast in both themes (2026-10-27, lane: V2)

- **What:** Tabler 1.6.1 colours an alert's text with its variant colour, on a tint of that same
  colour. Computed from Tabler's own rules (`.alert`'s two `color-mix(in oklab, …)` formulas), the
  light theme's warning is 2.02:1 (background `#FFF8F0`; the walk measured `#FFF8EF`), success 2.56,
  info 2.83 and danger 4.21; the dark theme's danger is 3.15. `theme.css` now sets the text colour of
  each failing alert (light warning `#7A4D00`, success `#1D6B2C`, info `#1F5C99`, danger `#A82525`;
  dark danger `#F28B82`), leaving the tinted backgrounds and `.alert-important` alone. Brief:
  `plans/briefs/PB7.7e-alert-contrast.md`.
- **Decided at pickup:** the card said dark was fine, but computing it showed dark danger at 3.15:1,
  so it is fixed too. The other three dark alerts pass (5.17, 4.69, 6.52) and are unchanged. The
  card also asked only to check success and danger; info failed as well, so it is fixed too.
- **The check:** `theme.test.ts` reads Tabler's CSS, checks the alert formulas are still Tabler's (so an
  upgrade that changes them fails), computes each alert's background in OKLab from the theme's
  surface, and expects 4.5:1 for all four variants in both themes, naming the theme, variant and
  ratio on failure.
- **Who built it:** Codex, from the brief, plus one review follow-up (no log line in the test).
- **Verified:** red first (`light warning 2.02`); UI tests (284), typecheck and build green; mutation
  checks, each caught: warning back to Tabler's amber (`light warning 2.02`), dark danger rule removed
  (`dark danger 3.15`). Security review: no findings. Verifier: not required by the spec. `bash scripts/ci-local.sh` runs at the land.
- **Not verified:** the look in the running app (owed under `## Walks owed`).

## PB8.2: the shipped command's path is only written from a lasting place (2026-10-27, lane: V1)

- **What:** filed from PB8.1's security review and Verifier. Making an assistant writes the path of
  the `persona-builder` command the app ships into its `SKILL.md`; a release build now refuses that
  (`CLI_PLACE`: "Persona Builder needs to be installed before it can make an assistant. Install
  it with install.sh, as "How to install.txt" shows …") unless the canonical path is under the home folder or `/Applications`, not under
  `/Volumes` or an `AppTranslocation` folder, and the command and every folder above it are owned
  by the person or root with no write for others (group write allowed: `/Applications` is
  `root:admin 0775`). One entry point, `shipped_cli_word(home)`, used by the app's and the CLI's
  *new assistant*. A development build skips the rule: every integration test runs with a scratch
  home while the test build lives in `target/`, and `tauri dev` runs from the clone. The template's
  `decisions.md` names the skill's look-up (§2) instead of `crew_decisions.py similar`; its other
  two mentions of the script (the `generated_by` line, the tally placeholder) are the guided build's
  counting steps and stay. Brief: `plans/briefs/PB8.2-lasting-place.md`.
- **Who built it:** Codex, from the brief, plus a one-line correction where the brief's own test was
  too broad (it banned every mention of the script in `decisions.md`; now only the look-up).
- **Verified:** red first for each of the eight new unit tests (Codex's report); four mutations
  caught by V1 (the others-write bit, the passing-disk check, the roots check, the debug-only
  switch). Live, by V1, on a release build of the CLI with a throwaway home: a copy outside home
  and `/Applications` refused with the sentence and made nothing; a copy on a mounted disk image
  (`/Volumes/…`) refused the same way; the control, a copy under the home's `Applications`, made the
  assistant and wrote `"$HOME/Applications/PB/persona-builder"`. `ci-local.sh` green on `5c76a65`.
- **Not verified:** the owner check has no test (a folder owned by someone else needs root to
  make; a mutation of it survives); Gatekeeper translocation itself (the component check is
  unit-tested); the app screen showing the sentence (a release app build, owed with the PB8 walk).
- **Security review:** no high or medium.
- **Verifier (Fable):** PASS, no must-fix. Should-fix done: the sentence now matches
  `How to install.txt`. Should-fix parked as V-Q9 (card PB8.4): the unzipped app
  in `~/Downloads` still passes (the card names "the home folder"); narrowing the roots to
  `~/Applications` and `/Applications` changes the card's rule, so it is the maintainer's. Noted limits: a disk
  image or share mounted at a folder under home passes; a launch through
  `/System/Volumes/Data/…` is refused though it would last; ACL write grants are not checked.

## PB2.6: a multi-select answer stored as a list, and records it can't read (2026-10-26, lane: V2)

- **What:** Claude Code now writes a multi-select answer as a list of strings, each an option's exact
  label or the person's own words. Both readers (`builder/ingest/src/mine.rs`, `scripts/crew_decisions.py`)
  take each element that equals a label as a pick (in the list's order, once) and the rest, stripped,
  as own words joined with ", ". A string answer reads as before. Brief: `plans/briefs/PB2.6-list-answers.md`.
- **Decided at pickup (the card left it open):** the app's reader skips a record of an unexpected
  shape and counts it (`Mined.unreadable`) instead of stopping the whole read. Folder and file safety
  checks (links, FIFOs, non-files) still stop it. The CLI summary adds "; skipped N records of an
  unexpected shape" only when N > 0; *Your history* adds "N entries it couldn't read were left out."
  only then. Python, the reference script, doesn't skip: it stops on most such records (a list
  holding a non-string, a non-object question), but an answer that is a number, `true` or an object
  it writes as own words (`7` reads as own words `7`); Rust skips both kinds. Accepted differences,
  older than this slice (Rust used to stop on all of them). Why: one odd record in thousands of
  conversations shouldn't block a build, and skipping only ever leaves things out. The skip matches
  the shape error alone (`unreadable` in `mine.rs`); any other error from a record still stops.
- **Shape evidence:** counted on a real history by shape only (no text read or kept): 128 list
  answers, all on multi-select questions, every element a string; 361 elements equal a label, 27 don't
  (at most one per list), 20 contain a comma.
- **Who built it:** Codex, from the brief, plus two review follow-ups: no copy of the carried reply per
  record, and two test rows (two own-word elements; Python's own dedupe check).
- **Verified:** red first (each new test failed for its stated reason, the screen's two included);
  mutation checks, each caught: the ", " joiner (both readers), dedupe (both), stripping (both), the
  skip count, the list path, the summary suffix, the screen's plural and its only-when-above-zero.
  Security review: no findings.
- **Verifier (Fable):** PASS, no must-fix, two should-fixes, both taken: the skip now matches only the
  shape error (`unreadable`, a unit test pins `Io`, `Exists` and other `Invalid` as stopping; Codex,
  from the brief's follow-up section; red seen as a compile failure), and the Python sentence above
  is corrected (checked by calling `parse_answer` on `7`, `True` and an object).
- **Mutation of the narrowed skip:** `unreadable` forced to always true fails
  `only_a_shape_error_counts_as_an_unreadable_record`; restored and checked with `cmp`.
- **Repeat Verifier (Opus 5.5, after the rebase onto PB8.3):** PASS, no must-fix. `git range-diff`
  shows the brief and both code commits identical; only the record's neighbour changed. Targeted
  `cargo test` and `clippy -D warnings` on the ingest crate and `tests/crew_decisions_test.py` passed.
  Her one should-fix, kept as a known limit: when an assistant record is skipped, the next message
  is paired with the reply before it (that one record's context only; before this slice the whole
  read stopped instead).
- **Not verified:** a live read of a real history with this build. `bash scripts/ci-local.sh` runs at
  the land.

## PB7.9b: *Sign in to Claude*, in Persona Builder's own Claude Code profile folder (2026-10-27, lane: V1)

- **What:** split from PB7.9 (an attended app review, F3; the person chose a profile folder of the
  app's own). Every `claude` Persona Builder starts, the app's and the CLI's (the check, each call,
  the sign-in), runs with `CLAUDE_CONFIG_DIR` set on that child to
  `~/Library/Application Support/Persona Builder/claude-code` (0700, its parent too; a looser mode
  tightened, a link or file refused), so its runs never load the person's own `~/.claude` setup.
  The one finder (`find_in`, now given the home) attaches it, so no route can miss it. *Connect
  Claude* offers *Sign in to Claude* when Claude Code runs but isn't signed in: it runs
  `claude auth login --claudeai` with no terminal, waits (Cancel, leaving the screen, 10 minutes or
  quitting stops it), then checks again. The signed-out message names the `claude` it checked
  ("Claude Code 2.1.292 at /opt/homebrew/bin/claude isn't signed in for Persona Builder yet…", home
  shown as `~`). The CLI gains `persona-builder claude sign-in` (the terminal inherited). Amends
  PB-D9: Persona Builder starts Claude Code's login; the person still signs in on Claude's page, and
  it never reads, sets or passes a credential. Brief: `plans/briefs/PB7.9b-sign-in-to-claude.md`.
- **Checked at pickup** (the spec's open point): Claude Code 2.1.292's login, run with stdin from
  `/dev/null`, no terminal and a throwaway profile, opens its page with `open` from `PATH`, whose
  redirect is a localhost callback, and waits without exiting at end of input: it completes
  without a terminal. Its paste-the-code fallback needs one, so only the CLI offers it.
- **Who built it:** Codex, from the brief in one pass, plus two review fix-ups (the new DTO field
  moved last; no markdown in the plain-text install note) and the Verifier's should-fix.
- **Verified:** red first for each new test (Codex's report: agent profile, status and sign-in
  tests, the API sign-in slot, the CLI, the lockdown list, the screen); six mutations caught (the
  profile variable dropped, the already-signed-in short-circuit, the busy check, offering sign-in
  for a `claude` that doesn't run, the unmount cancel, the 0700 tightening). Live, by V1: the built
  CLI's `claude check` against the real Claude Code 2.1.292 with a throwaway home gave the new
  sentence and made both folders 0700. `ci-local.sh` green on `333beb0`.
- **Security review:** no high or medium. One low, kept as a known limit: the home is masked in
  the shown path only when the path is spelled under `$HOME`.
- **Verifier (Fable):** PASS, no must-fix. Should-fix done: a cancel that lands during the check
  before the login now never starts it (test `cancel_during_status_never_starts_login`, red then
  green). Not taken: an ownership check on the profile folder (every foreign-owned case she traced
  fails safe). Noted limits, also in `.ai/SECURITY.md`: a force-quit leaves the login waiting for
  its callback; a cancel from a screen being left could, within milliseconds, stop a sign-in the
  re-opened screen starts.
- **Not verified:** a real sign-in end to end (needs the person at the browser), that the profile's
  login is kept apart from `~/.claude`'s in the Keychain, and the screen in the running app: owed
  as a walk. The VO2 rename moves the app's name: the profile folder's name changes with it, so a
  renamed app asks for one more sign-in unless VO2 moves the folder.

## PB2.7: the state lock never reads busy just because another thread started a program (2026-10-26, lane: V1)

- **What:** filed by V1 after `pack_clears_leftover_and_busy_refuses` failed a records-only land on
  `main`'s code. A child another thread starts shares the state lock's open file description from
  fork until exec (`O_CLOEXEC` closes it only at exec), so a lock taken again in that window read
  busy ("already working on this assistant in another window") with nothing working.
  `lock_state_folder_after` now tries a refused (`EWOULDBLOCK`) lock again on the same descriptor
  for up to 300 ms, 2 ms apart, before it answers busy; the folder-identity check after it is
  unchanged. Every caller (CLI, API, grow, agent) goes through it. The comment in
  `builder/agent/tests/lock.rs` now gives the cause of the 2026-10-25 flake that moved its test
  there. Brief: `plans/briefs/PB2.7-lock-beside-a-spawn.md`.
- **Who built it:** Codex, from the brief in one pass.
- **Verified:** cause first, on `28fa5ea`: a scratch program's 20,000 lock-and-drops read busy 0
  times alone and 1,402 and 1,487 times beside a thread running `true` in a loop; `use_it` failed 4
  of 30 parallel runs, 0 of 30 single-threaded. Red: the new test read busy 873 of 2,000 times
  before the fix (Codex); green after. Mutation: grace set to 0, caught (93 of 2,000; V1). `use_it`
  30 of 30 (Codex) and 10 of 10 (V1) in parallel; ingest and agent suites, clippy, fmt green.
- **Security review:** no high or medium. One low, already a known limit (`.ai/SECURITY.md`, the
  spending row): a run reads the limit just before it takes the lock, and a run that meets a save
  now waits it out (up to 300 ms) instead of being refused, so it may run at the limit it read just
  before that save. The row now says so; re-reading the limit under the lock is left for later.
- **Verifier (Fable):** PASS, no must-fix. Her own probe confirmed the cause on both of Rust's macOS
  spawn paths (posix_spawn and fork); the longest window she produced was 77 ms against the 300 ms
  grace, at 2 to 3 times the cores' load. She weighed `fcntl` locks (per process, so a second lock
  in one process would pass) and an in-memory registry (no help across processes) and found the
  bounded retry the right call. Her should-fix, a comment on what a failure of the spawn test
  means, is in `e14b522`. Note: a lock that's really held now answers busy after 300 ms.
- **Landed:** `7ad91f6`, `f8c5628`, `e14b522`; `ci-local.sh` green at the land.
- **Not verified:** the app's own threads under a real build (the unit test drives the same function).

## PB7.9a: 0 means no limit, and *Save the limit* is greyed out only when a value is invalid (2026-10-26, lane: V1)

- **What:** split from PB7.9 (an attended app review, F1 and F2). 0 in either field of the
  daily limit means no limit, allowed past the $1,000 cap that bounds a typed amount; "step ≤
  daily" applies only when both are set. With no step limit but a daily one, each call is given
  what is left of the day (rounded down to whole cents) as `--max-budget-usd`; with no limit at
  all no budget is passed, and a call that reports no cost is counted at $0 (`cost_from:
  unknown`). One `Cap::budget_for` decides for the ledger and the API's "limit reached" message.
  Connect Claude checks both amounts as they are typed, by the backend's rules, shows the reason
  beside the field (`is-invalid`, `aria-invalid`, `aria-describedby`), and enables *Save the
  limit* whenever both are valid, the unchanged defaults included. The spend line on Build and
  Refresh says when there is no daily limit; the CLI's flags say "0 for no limit". Brief:
  `plans/briefs/PB7.9a-no-limit-and-save.md`.
- **Decision taken at pickup:** the card said a step with no limit "omits `--max-budget-usd`".
  With a daily limit set, that would let one call run past the day, against the screen's promise,
  so such a call is given the rest of the day instead; the flag is left out only when neither is
  set. The maintainer may overrule it.
- **Who built it:** Codex, from the brief in one pass.
- **Verified:** red first for every group (Codex's report lists each failure seen), then green.
  Mutations, each caught: no remaining-day branch, always passing the budget, `unchangedLimit` back
  on the button, dropping "both above 0" on step ≤ daily (Codex); dropping the screen's `daily > 0`
  guard (V1). V1 re-ran the agent crate's tests, the CLI's limit tests (they drive the built binary)
  and the whole UI suite (271). Full `ci-local.sh` passed at the land. Security review: no high;
  one medium, plausible (below). Verifier (Fable): PASS, no must-fix; a 200,000-pair float probe
  found the overshoot never above 1e-9 and every budget whole cents.
- **Known limit (security review, documented, not fixed):** with a daily limit and no step limit,
  the day's last call can be given as little as $0.01. Claude Code's help doesn't say whether
  `--max-budget-usd` stops a call before its first turn is billed, so that call may take the day
  over by what it costs; every later call is then refused. The screen's help line and
  `.ai/SECURITY.md` say so. A floor on the last budget would be a new product rule, left to the maintainer.
  In that mode a killed or cut-off call is counted at the whole rest of the day.
- **Not verified:** a live Claude call (it would spend real usage) and the screen's look in both
  themes, owed to the next attended walk.

## PB8.3: the record and look-up texts can't run as shell code (2026-10-26, lane: V1)

- **What:** an assistant's `SKILL.md` used to have Claude write each question, pick and answer
  as a double-quoted shell word, so `$(…)` or backticks in one ran when Claude ran the command.
  `similar` and `record` now take `--stdin`, in the app's `persona-builder` and the guided build's
  `scripts/crew_decisions.py` alike: one JSON object (at most 64 KiB, strict UTF-8, only the known
  keys, no key twice, text values; `rule` and `answer` may be null). Anything else is a usage
  error and nothing is written. The template and the guided build's backtest brief pass the
  texts through a quoted heredoc (`<<'END_OF_TEXT'`), which the shell does not expand and valid
  JSON cannot end early. The flags stay for people typing the commands. Brief:
  `plans/briefs/PB8.3-stdin-texts.md`.
- **Who built it:** Codex, from the brief in one pass plus the Verifier's should-fixes.
- **Verified:** red first, then green. Tests run the made `SKILL.md`'s own blocks through
  `/bin/sh` (Rust and the guided build's Python) with a text holding `$(touch …)`, backticks,
  `${HOME}`, quotes, a backslash and a line `END_OF_TEXT`: nothing runs and every text is kept
  exactly. Mutation checks, each caught: the heredoc delimiter unquoted (both end-to-end tests),
  Python taking a repeated key, Python taking a lone surrogate, Rust taking an unknown key. Live:
  the built command under zsh in a scratch home kept the texts and created nothing. Targeted
  cargo tests, `tests/crew_decisions_test.py` and `tests/crew_install_test.sh` passed. Security
  review: no high or medium findings. Verifier (Fable): PASS; her probe ran 84 inputs against both
  programs with no difference, under sh, bash and zsh; four should-fixes, all fixed (a Rust
  lone-surrogate test, `similar`'s usage line naming `persona-builder`, the security paragraph's
  first sentence, and the template saying a real line break is refused). Repeat Verifier (Opus
  5.5) on the fixes and this record: PASS, no must-fix; her two should-fixes, to state the limit
  below in full here and in `.ai/SECURITY.md`, both taken (the template's wording with them).
- **Not verified:** the full `ci-local.sh` (it runs at the land). An assistant made before this
  keeps its old `SKILL.md`; make it again.
- **Known limit:** the safety rests on Claude writing valid JSON. A text with a real line break
  and a line `END_OF_TEXT` would end the heredoc early, and every line after it would then run
  as shell code (the repeat Verifier ran `touch` that way under sh, bash and zsh). The commands
  refusing the cut-off JSON does not stop those lines; writing a line break as `\n`, as the
  template says, is the protection.
- **Left:** `scripts/crew_personas.py similar` (the persona panel briefs) still takes its query
  on the command line.

## PB8.1: the installed app ships the look-up and record commands (2026-10-26, lane: V1)

- **What:** an assistant the app makes now has a `SKILL.md` whose look-up (`similar`) and record
  (`record`) commands run the `persona-builder` shipped inside the app,
  `Persona Builder.app/Contents/MacOS/persona-builder`, written as one double-quoted word
  (`"$HOME/Applications/…"`) when the assistant is made. The template names both commands
  through two new placeholders, `{{SIMILAR}}` and `{{RECORD}}`, filled first; the guided build
  fills them with its Python commands as before. New `persona-builder record`, byte for byte
  Python's `record` (timestamp aside), appends to `live.jsonl` only in a state folder that
  already exists (so it never undoes Forget), under a file lock rather than the build's lock.
  The Mac build copies the command into the bundle and signs inside out (the command, then the
  app, no `--deep`, per Apple TN2206); the installer refuses a copy without it. Brief:
  `plans/briefs/PB8.1-shipped-commands.md`.
- **Why not Tauri's `externalBin`:** its build script copies the sidecar into the cargo target
  folder under its bare name, the CLI's own output name, and needs a target-triple copy a
  universal build doesn't make (`tauri-build` 2.7.0 `copy_binaries`).
- **Who built it:** Codex, from the brief in two parts, plus a follow-up (U+2028/U+2029 refused
  in the path) and the Verifier's fix-ups (a value starting with `-`, `record --help` naming the
  assistant's flags, a symlink test that proves `O_NOFOLLOW` on its own).
- **Verified:** red first, then green. Mutation checks, each caught: creating a missing state
  folder, accepting `$` in the path, a 65 KiB line limit; dropping `O_NOFOLLOW` first survived (the
  symlink test's target was readable by others, so the mode check refused it), and the test was
  fixed. Live: `bash scripts/build-mac-app.sh` built the real bundle; installed into a scratch home
  with `install.sh --no-open`, the bundled command made an invented assistant, and the
  `SKILL.md`'s own `similar` and `record` lines, run through `bash`, found the invented precedent
  and wrote one 0600 line; after `forget --yes` the record line refused and recreated nothing.
  `bash scripts/ci-local.sh` passed. Security review: no high or medium findings. Verifier
  (Fable): PASS, two should-fixes, both fixed. The repeat pass (Opus) then failed the first fix:
  taking every value that starts with a dash let a flag left empty swallow the next flag's name
  and write a wrong line, where Python refuses; a second repeat pass found the same through a
  following `--flag="text with a space"`. Fixed with a rule stricter than Python's on purpose: a
  value given on its own that starts with two dashes, or with one dash and no space (a lone `-`
  and a negative number aside), is refused; such a value can still be given as `--flag=value`.
  So a flag left empty never takes another flag as its value. One difference is kept on purpose:
  Python refuses a value that starts `-h` and has a space (`"-how should we name it?"`), because
  argparse reads it as its help flag; Rust keeps it as the text it is. Every other difference a
  916-case probe found is a Rust refusal. A test covers each case, and `record --help` works again
  without an assistant folder.
- **Not verified:** making an assistant from the app's window (the app path is covered by
  `builder/api/tests/assistants.rs` and the Verifier's reading of the bundle; owed with PB8's
  walk). An assistant made before this keeps its old `SKILL.md`; make it again.
- **Left, as cards:** the path is accepted from any location (an app opened from a disk image, or
  run translocated by Gatekeeper, would write a path that goes away); the template's
  double-quoted texts Claude fills (`"<q>"`, `"<pick>"`) would run `$(…)` (the same with Python);
  `crew/_template/decisions.md` still mentions `crew_decisions.py similar` in prose.

## PB7.7d: stop for the day when Claude Code says the plan is nearly used up (2026-10-26, lane: V1)

- **What:** V-Q8's answer (option 1): dollars only for the limit (PB7.7c), plus a guard from
  the plan. Each call now reads Claude Code's stream (`--output-format stream-json --verbose`) in
  place of the single JSON reply, because only the stream carries a `rate_limit_event`. The worst
  plan status a call reports (`allowed_warning` or `rejected`) goes on its ledger line as `plan`.
  Any such line today refuses every later call for that assistant until the next local day, with a
  fixed sentence the screens show (`text::PLAN_STOPPED`). A rejected plan explains a failed call
  (outcome `plan-limit`). A ledger `plan` value other than those two reads as a damaged ledger, so
  nothing spends. The percentage choice from the mock isn't built. Brief:
  `plans/briefs/PB7.7d-plan-guard.md`.
- **Sources:** the Agent SDK's `RateLimitEvent` (Python docs) and the headless docs' stream-json
  section, read 2026-10-26; the event's exact form (`type: "rate_limit_event"`, `rate_limit_info`
  with `status`) was read from Claude Code 2.1.292's own code.
- **Who built it:** Codex, from the brief, plus two follow-ups: a single ledger read in `start`,
  and a test the Verifier asked for. The brief's private `plan_stopped_today` was folded into
  `today()`.
- **Verified:** red first (all ten plan tests, the argv test and the api test failed for the stated
  reasons), then green; mutation checks, each caught: no `--verbose`, `start` ignoring the stop,
  `allowed` counted as stopping, first result instead of last, any ledger `plan` value accepted,
  the rejected rewrite limited to `error`. Security review: no findings. Verifier (Fable): PASS. One
  should-fix (a rejected plan with no result line, or no answer) is covered by
  `a_rejected_plan_explains_any_failed_reply`. `bash scripts/ci-local.sh` is the land's gate (`direct-to-main.sh land`).
- **Not verified:** a live signed-in call. From this job run Claude Code isn't signed in, so the
  stream's shape is proven by stubs and by Claude Code's code, not on the wire. If the live result
  line lacked `structured_output`, every call would end `no-output` and fail (fail closed: counted
  at Claude Code's cost, or at its budget when none is given). Owed as a walk.
- **Expected behaviour (not bugs):** a rejected plan with a signed-out reply shows *not signed in*
  now and the plan sentence on the next call. When both limits are reached, the screens show the
  dollar sentence. The stop is per assistant.
- **Known limits:** in `.ai/SECURITY.md`. Claude Code reports only on a change, at a level it
  doesn't document. A stopped or cut-off call leaves no output.

## PB7.7b: each screen's words checked against its mock (2026-10-26, lane: V2)

- **What:** split from PB7.7 (the reviewed mocks). The screens take the mocks' words wherever the app
  shows the same thing and the mock's sentence is true of what the app does. The changes:
  - "answered questions" throughout, "messages you typed" and "kept back to test".
  - The assistant's name in the Sources, Build, Report and Save headings (no pronouns: people type
    their own, so the grammar can't be known).
  - "Start the build", "Run the build again" and "Stop for now", with a help line about what stopping
    keeps. The Build lede no longer points at "the limit below": it says the limit is set on Connect
    Claude.
  - "Agree and continue", "How your assistant refers to you", "Keep my answer", "Your answers so far",
    "To strengthen it", "Open GitHub", "Save <name>".
  - Help lines for Connect Claude (no password; Claude only for now), for approving or rejecting a
    change, for the repo name (the rule `valid_repo_name` holds), and for turning it on.
  - The build's stopped, failed and private messages in `builder/api/src/building.rs` say "run the
    build again", like the button beside them.

  Left as they are, on purpose: the permission text (pinned by its SHA-1, as the record of what each
  person agreed to), the step titles down the left, the "Next: …" buttons, and everything a mock
  shows that the app doesn't have (the "Before you start" facts, the kinds of work, the sources'
  privacy counts, the report's word list). Brief: `plans/briefs/PB7.7b-screen-words.md`.
- **Who wrote it:** Codex, in three passes: the brief, a count line it had half-changed, and the
  review fixes. Claude wrote the brief, checked each mock sentence against the code before taking
  it, and reviewed every diff.
- **Commits:** `c39ffc5` (brief), `c083b4f` (screens and tests), `be207cf` (fixes from the reviews),
  `d731bea` (fixes from the delta pass). The brief's first version named a real person; that fix is
  folded into `c39ffc5`, so no commit carries the name (the checkout's push guard refused it).
- **Verified:**
  - Red first: the new tests run against the old screens gave 51 failures in 18 files. Then green:
    260 screen tests, the type check, and the API's 190 tests.
  - Mutations: three by the Verifier (stop help, privacy hint, repo-name hint), each red and put back
    with `cmp`. Codex ran the review fixes red first.
- **Reviews:**
  - `/security-review` (sub-agent): three Lows, all fixed. The review hint had said "It's checked
    before it's kept", but the filters catch private topics and secrets, not names. The turn-on line
    had said turning off "removes exactly what was added", but a changed file is left where it is.
    The brief named a real person.
  - Verifier (Fable; the lane runs her on every PB7 slice): the code PASS, with every new sentence
    traced to the code. Her must-fix was the same name. Her should-fix was the Rust build messages
    still saying "building again" under the renamed button; that is fixed here too. The delta pass (Opus): PASS, with three mutations of
    her own red (the stopped, failed and private messages). Two of her notes are fixed in `d731bea`:
    turning off removes the whole block in the instructions even if it was edited, so the line now
    says "except a file you've changed since"; and the daily-limit message says "Run the build again
    tomorrow". Left: the "but not names" hint is true of the template's filters, and an assistant
    whose own filters list names catches more than it says (harmless).
- **Not verified:** no live walk of the screens (owed to the next attended walk). Still in old words, noted by the
  Verifier and left as they are: "Drafted <date>" (the mock says "Change drafted"), and the Save
  cards' headings "Use it in Claude Code" and "Use it in claude.ai" (the mock groups them under
  "Turn <name> on").
- **Skills Review:**
  - ✅ plain-language: each sentence taken from the reviewed mocks, and only when true.
  - ✅ tdd-skill: red first (51 failures), mutations red.
  - ✅ security-and-hardening: two sentences that promised more than the code does, fixed.
  - ⚠️ project-config: the brief said `node_modules` was installed, but a fresh worktree has none,
    so Codex's first pass couldn't run the tests. Install with `pnpm -C builder/ui install
    --frozen-lockfile` before dispatching.

## PB7.7a: the look, readable form fields, and "this computer" (2026-10-26, lane: V2)

- **What:** split from PB7.7 (the reviewed mocks). `builder/ui/src/theme.css` sets the Navy & Amber
  palette from the mocks over Tabler, in both themes. The app loads it right after Tabler's CSS, and
  a host app can load it as `@persona-builder/screens/theme.css` (the README says so). Form fields
  get a literal colour per theme (`--tblr-bg-forms`, `--tblr-bg-forms-disabled`), and each theme sets
  its own `color-scheme`. Before, Tabler's `[data-theme=dark]` rule set `color-scheme: dark`, so
  `light-dark()` put a near-black field under the palette's navy text whenever a host page's theme was
  dark. Every user-facing "this Mac" or "your Mac" now says "this computer" (`NOT_INSTALLED`,
  `DOES_NOT_RUN`, `API_KEY_SET`, the `only_mine` refusal, the claude.ai unzip line). "Show in Finder"
  now says "Show the folder" (assistants and the claude.ai files), and `.ai/SECURITY.md` matches.
  Brief: `plans/briefs/PB7.7a-look-fields-this-computer.md`.
- **Who wrote it:** Codex, in one pass. Claude wrote the brief, reviewed the diff and ran the live
  check.
- **Commits:** `95530a5` (brief), `4233ff3` (code and tests).
- **Verified:**
  - Red first, then green. These tests are new: `builder/agent/tests/text.rs`, the extra assertion in
    `builder/ingest/tests/private_at.rs`, `builder/ui/src/wording.test.ts` (no `Mac` or `Finder` in any
    screen source), and `builder/ui/src/theme.test.ts` (literal colours, no `light-dark(`, Tabler
    loads first, the export exists).
  - Seven mutation checks each turned a test red, and each was put back and checked with `cmp`.
  - Rust: 332 tests pass. Screens: 230 tests pass, plus typecheck and build.
  - Live check: the built CSS in headless Chrome, in four setups: light, dark, light under a dark
    host `data-theme`, and dark under a light one. The field's contrast was 14.03:1 or 14.53:1 in
    every setup, with the palette's body, primary and field colours.
  - The control was the same palette without the field fix. Under a dark host it gave 1.28:1, the
    faint text the mock review found. Screenshots matched the numbers.
- **Reviews:** `/security-review` (sub-agent) found nothing. Verifier (Fable; the lane runs her on
  every PB7 slice): PASS. She found 344 Rust and 247 screen tests passing, clippy and fmt clean, and
  5 mutations of her own each red. Her WCAG figures are at least 4.5:1 for every text pair in both
  themes. Two notes are left for later. A host that sets `data-theme="dark"` on a wrapper, not on
  `<html>`, still flips Tabler's link, alert and hover colours, but fields and body text stay
  readable. Tabler's placeholder grey is 2.52:1 on the white light field (older than this slice).
  Her should-fix is done: the code commit no longer carries a "By Codex" line.
- **Not verified:**
  - No Windows or Linux webview was checked; only Chrome on this Mac.
  - The root `README.md` still says "your Mac" when it describes the kit. It is outside this item.
  - Each screen's wording against its mock is PB7.7b.
- **Skills Review:**
  - ✅ tdd-skill: red first, seven mutations.
  - ✅ frontend: one stylesheet, loaded after the framework and exported for a host.
  - ✅ design-guide: literal per-theme field colours, with the contrast measured.
  - ✅ plain-language: "this computer", "Show the folder".
  - ✅ security-and-hardening: nothing remote in the CSS, and no warning text loses meaning.
  - ⚠️ source-driven-development: Tabler's own built CSS (1.6.1) was the source, not its docs.

## PB7.5d: the CLI's build, interview draft and keep take the state lock before they read (2026-10-26, lane: V1)

- **What:** filed from PB7.5c's reviews. The three CLI commands read history, then took the
  creating state lock, then wrote files made from what they read, so a forget in between left a
  recreated state folder holding them. Now `build` opens the ledger only on a state folder that
  already exists (`Session::open_existing`, as the app does) and prepares again under the lock;
  `interview draft` does the same when the folder was there at its first look (else it may make
  it, as before) and plans again under the lock (`draft_plan`); `keep` takes the non-creating lock
  before it reads the signal and keeps it with `keep_locked`. A folder forgotten in the race reads
  as the PB7.5c "isn't there yet" sentence. The PB7.5d known limit is gone from `.ai/SECURITY.md`.
  `consent agree` is left as is (only a version and a date). Brief:
  `plans/briefs/PB7.5d-cli-spenders-lock-before-reading.md`.
- **Who wrote it:** Codex, one pass; Claude committed, ran the gates and wrote this record and one
  SECURITY.md wording fix.
- **Verified:** red first, in `builder/cli/tests/history_lock.rs`: a stub Claude Code whose sign-in
  check deletes the state folder (a forget between the first read and the lock), for `build` and
  `interview draft`: refused, no state folder afterwards, no Claude call, member files unchanged;
  `keep` is busy under a held lock on a signal that doesn't exist (a read first would say it
  doesn't exist), then keeps it; `keep` with no state folder creates none. Mutation checks (cp
  backup, `cmp`): by Codex, `build` on the creating open, `interview draft` always creating, always
  non-creating (the fresh-assistant `interview.rs` tests go red), `keep` reading before the lock; by
  V1, `build` on the creating open again (red). The CLI's tests, clippy and fmt green;
  `ci-local.sh` in the land (it never lands on red).
- **Reviews:** `/security-review` (sub-agent): no high or medium; two lows left: `interview draft`
  on a folder not there at first look can still, if a `mine` and a forget both land before its
  lock, leave a folder holding questions drafted from the book alone (no history); and the CLI's
  missing-file errors still print the full path (only to the person's own terminal; older than
  this slice). Verifier (Fable): PASS, no should-fix; one nit fixed (the SECURITY.md sentence now
  says no folder holding files made from the forgotten history), two left (the "isn't there yet"
  advice reads oddly for `keep`; `build` on a missing folder still shows the raw file error first).
  Out of scope, noted: `spend` and `refresh propose|apply` still use the creating open, so after a
  forget they make an empty state folder (they read history only under the lock; the limit is read
  before it, the spending row's known limit).
- **Not verified:** a forget from the app's window during a real `build`; the race is shown with
  the stub's sign-in check.

## PB7.5c: the command-line history commands take the state lock (2026-10-26, lane: V1)

- **What:** filed from PB7.5b's reviews. The CLI's ten history commands (`mine`, `claudeai
  titles|mark|mine`, `merge`, `split`, `chunk`, `distil-in`, `round`, `interview answer`) now hold
  the state lock from before their first read of `~/.claude/state/<slug>/` until they return, so a
  forget (app or CLI) is refused as busy while one runs, or the command finds nothing; before, one
  running during a forget could write part of the history back. `mine` and `claudeai titles` may
  make the state folder (creating lock); the other eight take the non-creating lock and answer a
  missing folder with a fixed sentence (`claudeai mark|mine` keep today's "no review file yet").
  Dry runs take no lock. A failed `mine` or `claudeai titles` (a missing projects folder or
  export) checks those before the lock, so it leaves no empty state folder. The PB7.5c known limit
  is gone from `.ai/SECURITY.md`; a new one names PB7.5d. Brief, with its fix-up pass:
  `plans/briefs/PB7.5c-cli-history-lock.md`.
- **Who wrote it:** Codex, in two passes (the slice; the review fix-ups). Her sandbox can't bind
  sockets, so Claude committed, ran the gates and wrote this record.
- **Verified:** red first (`builder/cli/tests/history_lock.rs`: busy for each of the ten, files
  unchanged, then success; nothing recreated for the eight; a dry run not refused; no state folder
  after a missing projects folder or export). Mutation checks (cp backup, `cmp`): by Codex,
  removing `merge`'s lock, making the lock always creating, locking `mine`'s dry run, and moving
  `claudeai titles`'s lock below its read (caught by a junk review under the lock); by V1, removing
  `round`'s lock (both its tests red). The CLI's tests, clippy and fmt green; `ci-local.sh` in the
  land (it never lands on red).
- **Reviews:** `/security-review` (sub-agent): no high; one low from this slice (the empty state
  folder after a failed `mine`/`titles`), fixed; one medium predating it, filed as PB7.5d
  (`EMin30aO`): the CLI's `build`, `interview draft` and `keep` read history before they take the
  creating lock. Verifier (Fable): PASS, two should-fixes (the claudeai lock-order test; "a forget
  waits" was wrong, it is refused as busy), both fixed, plus two nits fixed (two lock helpers, a
  test comment).
- **Not verified:** no live race with a real forget during a long `mine`; the lock is shown by
  holding it from the test. `consent agree` still writes `consent.json` with no lock (noted on
  PB7.5d).

## PB7.7c: a daily limit in dollars, set on Connect Claude (2026-10-26, lane: V1)

- **What:** split from PB7.7. Each assistant keeps its own limit in `limit.json` in its state folder
  (0600; default $50 a day and $5 a step when none is saved). Every app command that spends (build,
  the interview draft, the refresh draft and its test) opens the ledger at that limit, so the
  build's *Today's use* shows it. Connect Claude gains the mock's *How much it may use* card, dollars
  only: *Stop for the day at about* and *Most one step may use*, *Save the limit*. Two app commands
  (`spending_limit`, `set_spending_limit`); the CLI gains `limit show|set`, and its
  `--daily-cap-usd`/`--call-cap-usd` flags now default to the saved limit. `Cap::new` now also needs
  each step at least $0.01 and both amounts in whole cents, since Claude Code gets its budget to
  the cent. Brief (two passes): `plans/briefs/PB7.7c-daily-limit.md`. Built by Codex; one copy fix
  (the load-failure sentence) and the $0.01 floor by Claude.
- **Verified:** red first for the new tests (agent `cap.rs`, api `building.rs` and its race tests,
  CLI `agent.rs`, `ConnectClaude.test.ts`); mutation checks by Codex (four: the default cap in
  `open`, the consent re-check under the lock, `load` accepting a refused file, clamping an explicit
  step cap) and V1 (the $0.01 floor). `ci-local.sh` green on the head.
- **Reviews:** security review (sub-agent): two lows; the sub-cent step budget fixed, the
  load-before-lock window recorded as a known limit in `.ai/SECURITY.md`. Verifier (Fable): FAIL on
  a stale test sentence (fixed), three should-fixes fixed (the CLI's missing-folder sentence, a test
  for an explicit step cap above the day, whole cents); repeat (Opus): PASS, three nits left (a
  value within 1e-8 of a cent is kept unrounded; no sub-cent damaged-file case in the test; 10000 on
  the screen gets the amount sentence, not the $1,000 one).
- **Known limits:** a run reads the limit just before it takes the state lock, so a limit saved in
  that moment applies from the next run; a limit set below today's spend shows only when the next
  step is refused. The share-of-plan choice is PB7.7d, parked on V-Q8.
- **Not verified:** the screen in a window (owed as a walk), and a real build at a saved limit.
- **Rebased onto PB7.5a** (V1, 2026-10-26): `building::open` loads the saved limit first, then
  opens with PB7.5a's `Session::open_existing` (a missing state folder still reads as no saved limit,
  then the permission sentence); `.ai/SECURITY.md`'s spending row carries both slices' sentences.
  `/security-review` (sub-agent) on the rebased branch: no high or medium; two new lows left: the
  CLI's `limit set` checks no permission (the app re-checks it under the lock; no history is
  written), and `Cap::save` writes through a creating path, so only something outside the app
  deleting the folder between the lock and the write could recreate it holding `limit.json` alone.
  Delta Verifier (Opus): PASS, PB7.5a's race tests and the limit race tests green at the rebased
  head; nits left: a forget between the limit file's check and its read shows the damaged-limit
  sentence instead of the permission one, and that sentence covers any limit read failure.
  `ci-local.sh` runs again on the rebased head in the land (it never lands on red).

## PB7.5a: app commands that spend open the ledger only on an existing state folder (2026-10-26, lane: V2)

- **What:** a finding from PB7.5's Verifier pass and security review (inherited from PB7.4). The
  app's one ledger opener (`building::open`: build, the interview draft, the refresh draft and
  test) opened the spending ledger with a lock that creates the state folder, so a forget landing
  between the permission check and that open recreated an empty state folder (no data written, no
  call made). It now uses a new `Session::open_existing`, on the non-creating state lock; the CLI
  keeps today's open. The state lock itself now checks after `flock` that it holds the folder at
  the path (device and inode): a folder forgotten or replaced between the open and the lock
  answers the permission sentence (non-creating) or "busy" (creating). That closes the item
  PB7.3a left. PB7.5's two refresh forget tests now check no state folder is left. No new
  sentence. Brief: `plans/briefs/PB7.5a-ledger-on-an-existing-state-folder.md`.
- **Who wrote it:** Codex, in five passes (the slice; the lock identity fix-up; the rebase onto
  PB7.5; one more test; the test race below). Her sandbox refuses commits and socket tests, so Claude committed, ran
  the gates and wrote this record.
- **Verified:** red first in each pass, then green, with a mutation check per claim (cp backup,
  restored by `cmp`): five across the first three passes, as the brief lists them, and in the last
  the re-open after `flock` made creating, which turns the new
  `creating_lock_refuses_a_folder_forgotten_before_the_lock` red on the folder still existing.
  `ci-local.sh` green on `29c773a` before the rebases onto PB8 and PB7.5b, and on the rebased head
  in the land (it never lands on red). `/security-review` (sub-agent) on the branch twice and on
  the last test: nothing medium or higher. Verifier (Fable): PASS, two should-fixes, both fixed;
  repeat (Opus): PASS, one should-fix (the last test), fixed; a delta pass (Opus) after the
  rebase onto PB8: the code unchanged by it and the new test closing that should-fix, both proven.
- **The red gate, and its fix:** the first land's `ci-local.sh` failed on
  `lock_with_nothing_between_still_locks` (busy just after a lock was dropped): the ingest lib tests
  failed about two runs in three at the default thread count (earlier runs used two threads, which
  hid it). The cause is a test race, not a product bug: a child started by one lib test holds a copy
  of every open descriptor until it execs, another test's lock included. The state lock's
  folder is opened close-on-exec, so a started child (Claude Code, in the app) lets go of the lock
  once it runs: proven by a probe, kept as `a_started_child_keeps_no_lock_once_it_runs`, which goes
  red with `O_CLOEXEC` removed. The ingest lib tests that lock or start a child now take one shared
  test mutex (`serial_test`), as the `grow` and `api` tests already do: 0 of 40 runs failed at the
  default thread count (and 0 of 20 in Claude's own check), against 34 of 40 with a fresh mutex per
  call. `/security-review` (sub-agent) on this delta: no findings; a delta Verifier (Opus): PASS,
  two wording nits (this line, fixed; the new test's comment says its 200 ms wait lets the child
  exec, though `spawn` likely returns after the exec already: harmless, left).
- **Not verified, left:** no live proof in the app: the race needs a forget inside two system
  calls, which only the test seam reaches. Rebased onto PB7.5b, whose command-line forget holds
  `lock_existing_state` and so now gets the same check (by reading the code, a folder replaced between the open and the
  lock prints "Nothing to forget"); its tests ran green on the rebased head, no new test for that
  pairing. The CLI's own history commands still take no lock (PB7.5c).

## PB7.8: a short interview for the thin kinds only (2026-10-26, lane: V1)

- **What:** from V-Q7 (answered with option 1). With 150 or more answered questions, `interview draft`
  (CLI and app) no longer refuses when the report has thin kinds of decision: it drafts four questions on
  each of the five thinnest kinds (fewer than five examples, never `other`), in its own form
  (`interview::Form::Short`: round `interview-short`, files `interview-short-questions.json`,
  `interview-short-answers.json`, `decisions-interview-short.jsonl`, always trained), so a kept full
  interview is never overwritten. The report's item and the app say *Answer a few questions about it*,
  with an *Answer a few questions* button that leads to the interview; the interview card names the
  kinds. `interview answer` takes `--corpus` and follows the same form. Brief (three passes):
  `plans/briefs/PB7.8-short-interview.md`. Built by Codex.
- **Verified:** red first for every new test (build, report, ingest, CLI, api, both screens, the
  installer); mutation checks by Codex (three), the Verifier (five) and the repeat pass (four), each
  caught and restored with `cmp`. `ci-local.sh` green on the head (twice: before and after the second
  fix-ups). No live Claude call (fake Claude only; a real draft spends plan usage).
- **Reviews:** security review (sub-agent): two lows, both fixed (the installer's merge and host
  names; an empty interview refused before any call). Verifier (Fable): PASS, two should-fixes (a thin
  `other` row was a dead end: fixed; the form follows the count: a known-limit line in
  `.ai/SECURITY.md`). Repeat (Opus): PASS.
- **Known limits:** with a long history, a sixth thin kind, or a thin row no longer in the codebook,
  still gets the item though this short interview won't ask about it (the next one asks the thinnest
  five again); a second short interview replaces the first one's kept answers, as the full one does.
- **Not verified:** the screens in a window (owed as a walk), and a real draft through Claude Code.

## PB7.5b: the command-line forget takes the state lock (2026-10-26, lane: V1)

- **What:** `persona-builder forget <member> --yes` now previews first (keeping its refusals for a
  `state_dir` outside `~/.claude/state/<slug>`, a link or a non-folder), then holds
  `lock_existing_state` for the delete: it is refused as busy, with nothing deleted, while the app or
  another command holds the lock, and it never creates the state folder (a folder gone by the time
  of the lock prints the usual "Nothing to forget"). The preview takes no lock. Brief:
  `plans/briefs/PB7.5b-cli-forget-lock.md`.
- **Behaviour change, accepted:** when `~/.claude` itself is a link, the preview still counts the
  files but `--yes` now refuses with the lock's "is a link or not a folder" sentence (before, it
  deleted). That matches the app, whose history commands refuse a linked Claude folder too.
- **Verified:** two new tests in `builder/cli/tests/forget.rs` (busy, then deleted once the lock is
  dropped; a missing folder is never made), the busy one red first; mutation checks by Codex, V1
  and the Verifier (four: dropping the lock fails the busy test; a creating lock fails the
  missing-folder test unless it is behind the existence check, a race covered by reading the code,
  not by a test). `ci-local.sh` green.
- **Reviews:** security review (sub-agent): nothing medium or higher. Verifier (Fable): claims 1, 2
  and 6 proven, 3 to 5 partly: the SECURITY row put the CLI under the app's confirmed-count rule
  (fixed), the linked-`~/.claude` change above (recorded), and the CLI's own history commands take
  no lock at all, so one running during a forget can write history back (pre-existing; filed as
  PB7.5c, `hrXidQ59`, and noted as a known limit in the row).

## PB8: the unsigned Mac app and its installer (2026-10-25, lane: V1)

- **What:** `bash scripts/build-mac-app.sh` makes an ad-hoc signed `Persona Builder.app`
  (`bundle.macOS.signingIdentity: "-"`, hardened runtime; PB-D3: no Apple signing until the public
  release) and zips it with `builder/install/install.sh` and a plain `How to install.txt`, plus the
  zip's SHA-256. The installer needs no password and no Homebrew: it checks the signature and the
  chip, copies the app into `~/Applications`, clears the download quarantine on that copy only,
  checks the signature again and opens it. `--universal` makes a copy for both chips (needs both Mac
  Rust targets). Brief: `plans/briefs/PB8-mac-installer.md`.
- **Decided at pickup (the plan didn't say):** `~/Applications`, not `/Applications` (no password);
  the installer refuses a copy built for the other chip in plain words; the person compares the
  SHA-256 in Terminal before running the installer (step 3 of the how-to), since the installer
  travels in the zip and can't vouch for itself; the build runs only from a git checkout and refuses uncommitted
  changes under `builder/`, `crew/` and the Cargo files, because the app embeds the template and the
  screens; the SHA-256 goes in a separate message that says to check it first.
- **Verified:** `tests/mac_install_test.sh` (eight cases on fake signed apps, a space in the path;
  wired into `ci-local.sh`), red first for the config test; mutation checks by Codex (seven), V1
  (one) and the Verifier (ten: each case live; the two signature checks and the quarantine re-check
  overlap by design). Live: the real app built on an Apple-chip Mac (18.5 MiB, arm64,
  `Signature=adhoc`), the zip unpacked both as the Finder does and with Terminal `unzip`, marked
  as a download and installed into a scratch home: signature valid, no quarantine left, the
  unpacked original untouched. `spctl` rejects it, as expected for an app Apple has not notarized:
  with the quarantine cleared, Gatekeeper doesn't check it. `ci-local.sh` green.
- **Reviews:** security review (sub-agent): one medium, the SHA-256 step missing from the how-to
  and the SECURITY row overclaiming; fixed. Verifier (Fable): five of six claims proven, the sixth
  partly (the zip's AppleDouble entries broke a Terminal `unzip`; fixed with `--norsrc
  --noextattr`). Repeat pass (Opus): no must-fix; its three should-fixes are in (a case for a
  symlink out of the bundle, caught when the first signature check is removed; the build's check
  fails closed outside a git checkout; the separate message carries the SHA-256).
- **Not verified:** the app opening on a person's Mac (a window; owed to the attended install),
  Intel Macs (no Intel Rust target on the build Mac). Left as known: the binary carries the build
  account's home path in panic locations (cargo registry and rustup toolchain paths; no project path).

## PB7.5: how well it knows you, and review, from the app (2026-10-25, lane: V1)

- **What:** the app's last two empty steps. *How well it knows you* reads the last build's report
  in plain words: overall and per kind of decision (Strong / Getting there / Thin, as badges), what
  would help where it is thin, the honest line when fewer than 30 questions were kept back to test
  it, and how the assistant has grown since the build. *Review* keeps an answer the person writes
  (an `instruction`, or a `correction` when they say what the assistant answered; source
  `review`), shows how many tests the answers have made, and runs a refresh: Claude drafts a
  change, each point is shown as before and after with its reason, the person approves or
  rejects it, and an approved change is tested on all their answers with its lines as they come,
  then kept or undone. Six new app commands in `builder/api/src/review.rs` (44 in all), each in
  the parity table. Every step in the side list now has a screen. Brief:
  `plans/briefs/PB7.5-report-and-review.md`.
- **Shared with the CLI:** the grow crate gains `keep_locked` and `answer_locked` (the CLI's
  `keep` and `answer` minus the lock, so the app runs them under its own non-creating lock with
  the permission re-checked), `refresh::waiting` (the open change and whether it is approved),
  `diff::removed_lines`, `apply::growth_counts` and a public `apply::reason`. The test run sends
  progress lines (as it is now, with the change, checking the written answers), and the CLI's
  `refresh apply` prints them before its outcome; nothing else in the CLI's output changed.
- **Decided at pickup (the plan didn't say):** the webview names only a change it was shown (an
  answer only for the waiting, unapproved change; a test only for the waiting, approved one; else
  "that change isn't waiting for your answer any more", before any write or call); the app keeps
  `instruction` and `correction` answers only (no report marks or picks yet); no stop for a
  refresh's test (it writes nothing to the assistant until it finishes); finishing a test whose
  result couldn't be saved stays a CLI step. No new crate or package (`persona-builder-grow` is a
  workspace crate the api now uses).
- **Who wrote it:** Codex, in four passes (the Rust side; the screens; Review reloading its status
  when shown again, from Claude's review; the Verifier's fixes). Claude briefed, reviewed, wrote
  this record, ran the gates outside Codex's sandbox and committed.
- **Verified:** `ci-local.sh` green on `189e76f` (socket tests included) and on the final code
  head `8a75701`. The touched crates' tests (grow, api, cli, app) also green on `97692aa`. Codex's
  mutation checks, each red and restored by `cmp`: the waiting-change id check dropped from
  answering, an unapproved change accepted for testing, an empty `reason`, the privacy check
  dropped from keeping, `keep` in place of `keep_locked` (busy), the permission re-check after
  the ledger opens dropped (apply, then draft), the "with the change" line dropped, before and
  after swapped, a command in `COMMANDS` only, *Review* enabled before permission, *Review*
  mounted with `v-if` (its lines lost), the reload on showing *Review* again dropped.
  `/security-review` (sub-agent): nothing medium or higher; one low (below). Verifier (Fable) on
  `189e76f`: pass, all eleven claims proven, one should-fix inherited from PB7.4 (below) and four
  nits, three fixed in `8a75701` (47 lines, in files she saw: *Review* reloads by default when a
  host omits `active`, a new draft clears the last test's lines, a base moved under the test reads
  as "changed since you approved"), plus the missing draft forget-between test the security
  review asked for.
- **Not built, filed:** PB7.5a (`cjtJmnI6`): the app commands that spend (build, the interview
  draft, the refresh draft and test) open the ledger with a lock that creates the state folder,
  so a Forget landing between the first check and the open recreates the state folder holding only
  an empty `agent/` folder (no data, no call: the permission re-check refuses). Recorded as a known limit in `.ai/SECURITY.md`.
- **Not verified:** the screens in a running app, light and dark (owed walk). One run of the api
  tests inside Codex's sandbox hit an intermittent busy answer in the existing `use_it` tests;
  the rerun and both full `ci-local.sh` runs passed.
- **Skills Review:** ✅ tdd-skill (red first; 13 mutation checks, the permission one counted twice: apply, then draft) · ✅ security-and-hardening (the
  webview can only act on the change it was shown; permission re-checked under every lock) · ✅
  frontend (Review kept mounted across steps and reloaded when shown; loading, empty, error
  states) · ⚠️ design-guide (light and dark not seen: owed walk) · ✅ plain-language (every
  sentence from the brief, checked word for word by the Verifier) · ✅ source-driven-development
  (built on the grow crate's own keep, refresh and apply).

## PB7.4: build, stop, spend and the interview, from the app (2026-10-25, lane: V1)

- **What:** the app's *Build* step. It shows today's spend against the daily limit, builds the
  assistant on a worker thread with the build's plain lines arriving as they come (each with the
  spend just then), and has a *Stop* that ends the running Claude Code call and writes nothing, so
  the assistant stays as it was. When the history is thin (under 150 answered questions), an
  interview card drafts twenty questions through Claude Code, shows them four at a time with the
  answers kept as the person goes (`interview-answers.json`, the round-answers shape), keeps them as
  `decisions-interview.jsonl`, then puts the history together and builds again. Seven new app
  commands in `builder/api/src/building.rs` (38 in all, with PB7.6b's), each in the parity table.
  The build stays mounted while the person looks at other steps, and *Your assistants* is disabled
  while it runs. Brief: `plans/briefs/PB7.4-build-and-interview.md`.
- **How the stop works:** a per-assistant flag (`Builds`, process-wide, registered before the
  gate) reaches `claude.rs` through `Claude::with_stop`: a set flag refuses a call before it starts
  (no ledger line, no child), and `child.rs` kills the running child's whole process group and
  reaps it, the call counted on the ledger at its whole budget (outcome `stopped`). The flag is read
  once more after the privacy check and before anything is saved. Steps already paid for stay in
  `build/`, so building again carries on.
- **Shared with the CLI:** the CLI's `build` body moved into `builder/build/src/run.rs`
  (`prepare`, `check`, `save`), which the app calls too; the CLI's output is unchanged (its tests
  pass as they were). `interview draft` without `--labels` now weights the questions from the last
  report's areas, in the CLI and the app alike.
- **Decided at pickup (the plan didn't say):** the app uses the default limit ($50 a day, $5 a
  call) with no setting for it; changing it stays a CLI flag. No new crate or package
  (`persona-builder-build` and `persona-builder-steps` are workspace crates the api now uses).
- **Who wrote it:** Codex, in three passes (the slice; Claude's review fixes; the Verifier's
  should-fixes). Claude briefed, reviewed, resolved the rebase onto PB7.6b, added one line (Forget
  also unmounts a stale build card), wrote this record, ran the gates outside Codex's sandbox and
  committed.
- **Verified:** `ci-local.sh` green on `6f1c779` before the rebase (898 Rust tests, socket tests
  included, plus the screens, Python suites, fmt, clippy and the build) and again on the rebased
  head `6c1a0e6` (933 Rust tests, 173 screen tests) and on `9613f48` (935 and 174), and on the final head after PB7.3a (938 and 174). Codex's ten mutation checks, each red and restored by `cmp`: the flag check dropped from the
  child's wait loop (a cut-off instead of a stop), a stopped call counted at $0, the flag read
  before saving dropped (a late stop saved), the slug registered after the lock (an early stop
  lost), the registry entry never removed, a pick past the last option accepted, the consent check
  dropped, a command in `COMMANDS` only, *Build* enabled before permission, the build card mounted
  with `v-if` (its lines lost on leaving the step). `/security-review` (sub-agent): nothing medium
  or higher; of its lows, the checks on how many answers and picks now run before the lock. Verifier (Fable) on
  `6f1c779`: pass with three should-fixes, all fixed in `e54258c` (26 lines, in files she saw): answers removed
  before new questions are written, *Stop* can be pressed again (a stop sent before the build
  registers is a no-op), and the stop tests now also prove `report.json` isn't written.
- **Rebased on PB7.6b** (landed meanwhile; the brief, slice and fixes `d2906cc`, `6f1c779`, `e54258c`
  are now `e8f7fe6`, `df6d03f`, `6c1a0e6`): 16 files conflicted, each resolved by hand, both slices
  whole; `dto.rs`, `parity.rs` and `commands.rs` rebuilt as `main`'s file plus this slice's
  additions, since their hunks shared closing lines. A line-by-line comparison of the patch before
  and after showed only the expected list neighbours and the one added line.
- **Repeat passes (Opus):** on the rebase: pass, nothing from either slice lost or doubled (all 60
  changed files compared line by line), with two should-fixes about Forget racing a build, fixed in
  `9613f48`: the build and the interview draft check permission again once they hold the state lock
  (a Forget between the first check and the lock would otherwise let loaded history go to Claude),
  and Forget also clears the frame's *building* state (the unmounted card's last event is dropped).
  Each has a test seen red first. A last pass on `9613f48`: pass, nothing to fix (Forget and the build share one
  non-blocking state lock, so whichever comes second is told it's busy).
- **Rebased again, on PB7.3a** (V2's history writers checking permission under the state lock,
  landed meanwhile): its `locked()` replaced the `lock()` helper this slice reused, so the two
  interview writers (`save_interview_answers`, `keep_interview_answers`) now take `locked()`, which
  checks permission again once the lock is held and refuses a state folder Forget removed. That
  glue (four lines) was written by Claude in the conflict resolution. Final commits: the brief
  `354a20e`, the slice `e5e3d47`, the fixes `53b7aaa` and `3b79964` (`6c1a0e6` and `9613f48` before this rebase).
  A repeat pass (Opus) on this rebase: pass, the only code differences the four lines above.
- **Not verified:** the screens in the running app, light and dark (owed walk); a real Claude Code
  build and stop (the tests use a stub `claude`); closing the app mid-build (the process ends; the
  call already sent is counted at its budget, as before).
- **Left for later:** the report screen is PB7.5's. The Verifier noted that once today's spend is
  within one call of the limit, any build failure reads as the limit reached (the next build would
  be refused anyway).

## PB7.3a: history writers check permission under the state lock (2026-10-25, lane: V2)

- **What:** a Verifier finding from PB7.6b's repeat pass. The six app history writers checked
  permission, then took the state lock, which recreates the state folder; a forget in that gap let
  a writer recreate the folder and write history with no permission on record. Now each writer
  goes through one helper, `locked()`, that checks permission, takes a new non-creating lock
  (`private::lock_existing_state`: a missing folder answers the permission sentence), and checks
  permission again while holding it. `lock_state` and its other callers are unchanged. No new
  sentence. Brief: `plans/briefs/PB7.3a-permission-under-the-lock.md`.
- **Who wrote it:** Codex. Claude briefed, reviewed, ran the full gate outside her sandbox (the
  sandbox can't open local sockets, so seven existing wire tests can't run there), and committed.
- **Verified:** red first (both race tests failed on `unwrap_err` of `Ok`), then green; three new
  unit tests in `history.rs` drive a real forget, and a withdrawn permission, through a seam
  between the check and the lock. Mutation checks, each red on its own assertion and restored by
  `cmp`: the creating lock swapped back in (the folder is recreated), and the re-check under the
  lock removed. `bash scripts/ci-local.sh` green on `860d23a`. `/security-review` (sub-agent): no
  high or medium. Verifier (Fable): all seven claims proven, no must-fix or should-fix.
- **Not verified, left:** the lock guards the folder that was open, not the path: if the folder
  were deleted and permission given again inside the two system calls between opening and
  locking it, a writer could write unguarded into the new folder. The Verifier judged it
  unreachable from the app (a forget while the lock is held answers "busy"); a cheap hardening,
  comparing the locked folder with the path after locking, was not built. The command-line
  writers take no permission or lock (unchanged, a separate route).

## PB7.6b: turn it on, the claude.ai files, forget, from the app (2026-10-25, lane: V2)

- **What:** the *Save* step's other three cards. *Use it in Claude Code*: whether this assistant,
  another one, or none is on, with buttons to turn it on, update it, or turn off whichever is on
  (one at a time; "this one" means the same slug **and** the same folder, so a same-named copy
  turned on from elsewhere counts as another). *Use it in claude.ai*: the Project files made in
  `~/.claude/state/<slug>/claude-ai/`, replaced whole under the state lock (the old files stay when
  a make fails), listed by name only when they look like the pack's own files, shown in Finder,
  with the three steps to add them to a Project. *Forget*: a preview of how many files go, a
  confirmation that says what goes (the history, the working files, the permission, the saving
  choice) and what stays (the assistant's folder, any copy on GitHub, Claude Code), and a delete
  that carries the previewed count and is refused when the count under the lock differs. Eight
  new commands, each in the parity table. `claude_home` (the `CLAUDE_CONFIG_DIR` rule) moved from
  the CLI into the api; `pack::no_kinds_yet` and `private::BUSY` name two sentences the app
  recognises. A listed assistant whose name fails `check_name` is no longer found. Brief:
  `plans/briefs/PB7.6b-use-and-forget.md`.
- **Who wrote it:** Codex, in two passes (the slice; the gate fix-ups). Claude briefed,
  reviewed, ran the gates outside her sandbox, wrote SECURITY's row and this record, and
  committed.
- **Verified:** `ci-local.sh` green on `b612489` and `4bf8616`, and again on `0e0099f` after the
  rebase onto PB7.3 (the command lists, parity table, backend and frame merged by keeping both
  slices' entries; Rust, the socket tests included; the screen tests; the Python suites). Shas
  below are from before that rebase: `b612489` is `ac17446`, `4bf8616` is `0e0099f`. Codex's mutation checks, each red and restored
  by `cmp`: the folder comparison in this-or-other dropped, a stale off slug accepted, a changed
  forget count accepted, every file in `claude-ai` listed, the forget lock skipped, the old
  `claude-ai` removed before packing, a capability name dropped, Forget sending 0; then Forget
  keyed by `resets` again, the name check dropped, the zero-count check dropped.
  `/security-review` (sub-agent): no high or medium. Verifier (Fable) on `b612489`: 8 of 9 claims
  proven; one must-fix (the frame remounted Forget right after a delete, so its "Deleted N files"
  never showed) and two should-fixes (an unchecked assistant name in sentences; a folder gone
  between preview and delete answered "there's more to forget"), all fixed in `4bf8616`.
- **Not verified:** the app itself was not run (no screen control in a job run): the walk is
  owed. A `~/.claude` that is itself a symlink makes the claude.ai files and Forget answer their
  fixed failure (the private-folder walk refuses links): safe, but a usability gap, noted by the
  security review. `on` and `off` take no lock against each other or the CLI (as the CLI's own
  never did).
- **Carried, not built (to be sliced before PB8):** the app-made `SKILL.md` names `python3 … crew_decisions.py`,
  which the installed app doesn't ship (PB7.6's note from PB7.2).
## PB7.3: your history, Claude Code and claude.ai (2026-10-25, lane: V1)

- **What:** the app's *Your history* step. After permission, the person sees which Claude Code
  folders will be read and which are left out, counts first, then reads. For claude.ai they choose
  their download (a zip, or the folder their Mac unzipped) in a native window Rust opens (`rfd
  =0.17.2`; the webview never names a path), see that it can be read, mark which chats are theirs,
  and read those. *Put it together* merges both into `decisions.jsonl`. Eight new app commands, in
  `builder/api/src/history.rs` (the file window itself in `builder/app/src/commands.rs`), each in the
  parity table (23 in all, with PB7.6a's): every one first checks the slug
  against the listing, that the history lives in the private Claude folder, and the current
  agreement, in Rust; every writer holds the state lock for the whole command. The chosen download's
  path is kept as `claudeai-export.json` in the state folder (Forget removes it with the rest).
  Reads report progress through a Tauri channel (no capability needed in tauri 2.12.0), at most
  101 messages. Ingest gained `mine_with_progress` (both sources), `DEFAULT_HOLDOUT`, `is_mine`,
  `conversations` and `list_private` (the state folder listed through its checked descriptor; the
  CLI's `merge` now uses it). Brief: `plans/briefs/PB7.3-sources.md`.
- **Dependency intake (rfd =0.17.2):** the native file and folder picker, MIT, default features
  off (`gtk3` only, for Linux builds). It is the only new package in `Cargo.lock`: everything it
  uses is already there through Tauri. Pinned exactly; already in the local cargo cache, so built
  offline. Called only from `choose_claudeai_export`; on macOS it hands the panel to the main
  thread itself while the app runs (`src/backend/macos/utils.rs`, `run_on_main`, read in the cached
  source).
- **Who wrote it:** Codex, in two passes (the slice; the Verifier's test fix). Claude briefed, reviewed (one fix: a stray blank line in
  the bridge's imports), wrote this record, ran the gates outside Codex's sandbox and committed.
- **Verified:** `ci-local.sh` green on `6fd13ae` and again on `b44f1b9` (836 Rust tests with the
  lock test; on `6fd13ae` 835, 77 screen tests, plus the Python
  suites, fmt, clippy and the build). Codex's mutation checks, each red and restored by `cmp`: the
  consent check dropped (a read accepted), a dry run that writes (a file appeared), the progress
  throttle removed (251 messages, not 101), an ingest error's text passed to the screens (the temp
  home's path leaked), the lock dropped from marking (it succeeded under a held lock), a command in
  `COMMANDS` only (16 against 15), *Your history* enabled before permission, one *Yours* click
  sending every chat. `/security-review` (sub-agent): no findings.
  Verifier (Fable) on `6fd13ae`: pass, no must-fixes; she checked the consent gate and the lock on
  every command, `list_private`'s descriptor handling, the channel's ACL exemption in tauri 2.12.0
  and rfd's main-thread hand-off in the cargo registry. One should-fix, fixed in `33c1a96`: only two
  of the six writers had a test proving they refuse while the state lock is held; the other four
  now do, each mutation (that command's lock dropped) red. Two notes left as they are: a dry run
  takes the state lock, which creates the state folder if it were missing (permission already made
  it, so nothing changes in practice); two Claude Code folders with the same project name would
  share a list key on the screen (a render warning only).
- **Rebased on PB7.6a** (`a6ac8ca`, landed meanwhile; the slice `6fd13ae` is now `ce69a57`, the lock
  test `33c1a96` now `d7e85dc`, and the earlier shas above are the pre-rebase ones): the shared lists (commands, capability,
  handler, parity, DTOs, the screens' backend) carry both slices, PB7.6a's first; the side list
  enables *Your history* after permission and *Save* without it, as PB7.6a has it; its test of the
  unavailable steps now covers four to six, since step three says *Needs your permission first*.
  `ci-local.sh` green on the rebased branch (868 Rust tests, 116 screen tests).
- **Not verified:** the app was not run (no screen pass, no real file window): owed as a walk.
  Codex's sandbox couldn't bind sockets or create a non-UTF-8 file name, so `list_private`'s
  skip of such a name has no test on this file system; the screens' first red run was blocked by
  the offline pnpm store, so their reds were seen only through the mutation checks.

## PB7.6a: save a copy, from the app (2026-10-25, lane: V2)

- **What:** PB7.6 was split at pickup into PB7.6a (this) and PB7.6b (turn it on, the claude.ai
  files, forget). The app's *Save* step, reachable once an assistant is chosen (saving reads no
  history, so it doesn't wait for permission): where to keep the assistant, the recommended place
  picked; the free-account line with a button that has Rust open GitHub's signup page; GitHub
  sign-in in the app, by the device flow (the code shown, GitHub's device page opened by Rust, a
  wait the person can cancel); keep a choice (an existing repo picked by its place and kind in
  Rust's own list, never a path); save, with the privacy check's result; sign out. Eight new
  commands, each in the parity table. The device code stays in Rust (`SignIns`), the token goes
  to the password store only, and a cancelled, superseded or signed-out sign-in saves nothing.
  `text::is_said` is the only way a save-crate sentence reaches the screens; anything else is a
  fixed fallback. `FolderPrivacy` and `UnavailableRemotes` moved from the CLI into the api; one
  listed-assistant lookup now serves every slug command. Git's error line loses any
  `user:password@` before it is shown. Brief: `plans/briefs/PB7.6a-save.md`.
- **Who wrote it:** Codex, in four passes (the Rust half; the screens with Claude's review
  fix-ups; two screen fixes; the gate fix-ups). Claude split the card, briefed, reviewed, ran the
  gates outside her sandbox, wrote SECURITY's row and this record, and committed.
- **Verified:** `ci-local.sh` green on `36e8071` (835 Rust tests, the socket tests included; 81
  screen tests; the Python suites). Facts checked: GitHub's device-flow page is
  `https://github.com/login/device`, and the app's part is to show the code
  (docs.github.com, *Authorizing OAuth apps*, read 2026-10-25). Codex's mutation checks, each red
  and restored by `cmp`: `is_said` accepting anything, the device code added to the answer, the
  last cancel check dropped, an out-of-range choice accepted, the listed-slug check skipped (again
  after the fix-up), a URL taken from GitHub's reply, a capability name dropped, the save step
  enabled with no assistant, the post-token cancel check dropped, the kind check dropped, the
  userinfo strip dropped. `/security-review` (sub-agent): no high or medium, four lows. Verifier
  (Fable) on `d4acd74`: pass with three should-fixes (a cancelled sign-in could still save its
  token; a choice by index could follow a shifted list; git's error line could carry a URL's
  sign-in), all fixed in `36e8071`; the security review's matching lows with them. Verifier
  repeat pass (Opus) on `36e8071`: pass.
- **Left as they are (low):** two *existing* repos of the same kind can still swap places between
  looking and choosing, which needs an assistant folder outside `~/.claude` in a second repo (the
  app never makes one there); the userinfo strip cuts at the first `@`, so a password holding a
  raw `@` (git wants `%40`) leaves its tail; `is_said` matches a sentence's shape, so a future
  core error that happens to start or end like one would pass; `start` holds the sign-in lock
  across its request (a cancel waits up to ureq's 30-second limit).
- **Not verified:** the app was not run (no screen pass), and the live GitHub sign-in from the
  app waits with V-Q4's walk: both owed. The real Keychain and browser opener ran only as stubs.

## PB7.2: your permission, a new assistant, connect Claude (2026-10-25, lane: V1)

- **What:** the app's first working steps. A person sees their assistants, makes a new one in
  `~/.claude/crew/<slug>/` (V-Q5) from the template compiled into the binary
  (`template::FILES`, checked byte for byte against `crew/_template/`; the `install.sh` parity
  test now covers the embedded path too), gives permission before anything is read, and checks
  that their own Claude Code is installed and signed in (PB-D9). The permission is kept per
  assistant as `consent.json` (`version`, `agreed_on`) in its private state folder, and counts only
  at the wording's current version; the wording is pinned by a SHA-1 that a test checks. Making an
  assistant clears any old record for its name. CLI: `persona-builder new`, `assistants`,
  `consent show|agree`; app: six new commands (async, so the Claude check stays off the main
  thread), each in the parity table; screens: Assistants, NewAssistant, Consent, ConnectClaude,
  with Connect reachable only after permission. *Show in Finder* reveals the folder
  (`open -R`). Brief: `plans/briefs/PB7.2-consent-new-connect.md`.
- **Who wrote it:** Codex, in four passes (the Rust half; the screens; Claude's review fix-ups;
  the gate fix-ups). Claude briefed, reviewed, wrote SECURITY's two rows and this record, ran the
  gates outside her sandbox and committed.
- **Verified:** `ci-local.sh` green on `c7d55c3` (803 Rust tests, 42 screen tests, plus the
  Python suites). Codex's mutation checks, each red and restored by `cmp`: a template entry
  dropped, the wording changed without its hash, the slug check skipped, a core error passed to
  the screens, an old-version record accepted (api and CLI), an unmatched command, `String(error)`
  in `failureMessage`, Connect enabled before permission, `-R` dropped, the old record left on a
  new assistant. `/security-review` (sub-agent): one medium (the folder button could launch a
  linked `.app`) and two lows (an old permission inherited by a new assistant of the same name;
  an "already exists" sentence built from disk), all fixed in `c7d55c3`. Verifier (Fable) on
  `db8a5da`: pass, with three should-fixes (the wording overstated Forget and left out the piece
  of Claude's reply kept with each message; the inherited permission), all fixed.
  Verifier repeat pass (Opus) on `c7d55c3`: pass, three nits left as they are (the screens' test
  data still carries the first wording; the CLI repeats one api sentence; saved answers keep
  Claude's whole question, which "your answers to its questions" already implies).
- **Not verified:** the app itself was not run (no screen pass): owed as a walk. The Claude check
  against a real Claude Code ran only through stubs here.
- **For the owner to slice (noted under PB7.6):** an assistant the app makes has `{{REPO}}`
  = `~/.claude`, so its `SKILL.md` points at `~/.claude/scripts/crew_decisions.py` for `similar`
  and `record`, which the installed app doesn't have.

## PB4.3c: refresh apply, the last hardening from its review (2026-10-25, lane: V2)

- **What:** the PB4.3b record's follow-ups, all about hand-edited private records.
  `diff::added_lines` splits rows on `\n` as `diff::apply` does and drops one `\r` only as a
  `\r\n` line ending after a `\r\n` unchanged or removed line in the same part of the change (not
  before a `\ No newline at end of file` row). `check_candidate` checks each added line for length
  and hidden characters before trimming it, so a stray `\r` refuses the change. `measure` returns
  the proposal it checked (`Measured` is now a struct with `proposal`, `measurement`, `already`)
  and the CLI hands that one to `finish`, with no second read. A rerun checks a saved undone result
  by the keep-or-undo rule again (a kept one can't be: its tests are active by then). The
  duplicate-approval test checks the message. `.ai/SECURITY.md`'s refresh row says all of this,
  and drops the old `\r` limit. Brief: `plans/briefs/PB4.3c-apply-hardening.md`.
- **Who wrote it:** Codex, in three passes (the slice; a fix-up; the gate fix). Claude briefed,
  reviewed, wrote the SECURITY row and this record, ran the gates and committed. The brief was
  wrong on one point: a leading tab was already refused, earlier, as a damaged change (only `\n`,
  `\r` and `<` get past `check_stored`). Codex's first pass changed that refusal's message to fit
  the brief; the fix-up put it back, so `\r` is the only character the new check catches.
- **Verified:** `ci-local.sh` green on `f14a65e` (754 Rust tests, 0 failed, plus the Python
  suites). Codex's mutation checks, each red and restored by `cmp`: the old `str::lines` split,
  trimming before the check, the CRLF allowance removed, the old `Measured` enum (no compile), the
  duplicate-approval guard, the undone-result recheck, the recheck applied to kept results too (the
  idempotency test goes red), and the end-of-file `\r`. `/security-review` (sub-agent): one low,
  fixed in `f14a65e`. Verifier (Fable) on `7025e88`: pass with two should-fixes, the same
  end-of-file `\r` and the SECURITY wording, both fixed in `f14a65e`; she ran eight mutations of
  her own, all red.
- **Not verified:** that the proposal is handed on is held by the type, not a test (no seam to
  change the record between the two calls).
- **Known, accepted:** in a `\r\n` file, a change that adds a line above the first one, or after a
  last line with no line ending, is refused (the card's rule taken literally; `decisions.md`
  starts with its title and the build ends it with a newline). Earlier drafts shown to the model
  when proposing now keep a stray `\r` from a hand-edited record (the reply is checked in full).

## PB7.1: the app's frame and its locked-down bridge (2026-10-25, lane: V1)

- **What:** the Persona Builder app starts. `builder/api` holds the app's commands as plain Rust
  with no Tauri dependency (so another app's pane can call the same code), each answer a DTO
  exported to TypeScript by ts-rs into `builder/ui/src/types/generated/`, plus the CLI-parity
  table: every app command names the `persona-builder` commands that do the same, and a CLI test
  runs each one. `builder/app` is the Tauri 2 window with one command (`app_info`: the version and
  the agent list), a capability granting only that command and no `core:` permission, no plugin,
  no global Tauri object, no file drops, a strict CSP, and a navigation guard that allows only the
  app's own origin (and the dev server only when `tauri::is_dev()`). `builder/ui` is the screens
  as a package (`@persona-builder/screens`) behind a `Backend` interface, with the seven steps
  listed (*Not here yet*) and a Welcome screen; only `src/app/tauri-backend.ts` imports Tauri.
  The rule for every later screen: the webview never names a file or folder. `ci-local.sh` checks
  the generated types are current and committed, then runs the screens' install, typecheck, tests
  and build, skipped with a printed line when pnpm is missing, older than 10, or unreadable. Brief:
  `plans/briefs/PB7.1-app-frame.md`.
- **Split:** PB7 split into PB7.1 to PB7.6 at pickup (frame; consent, new assistant, connect
  Claude; sources; build and interview; report and review; save, turn on, forget). PB7.2 also
  waits on V-Q5, where the app keeps a new assistant's folder.
- **Who wrote it:** Codex, in four passes (she stopped, as the brief said to, when one npm package
  was not cached offline; Claude fetched the pinned packages and she finished; then two fix-up
  passes from the security review and the Verifier). Claude briefed, reviewed, ran the gates
  outside her sandbox and committed. Claude's own review moved the command list to one file that
  the build script and the test both include.
- **Decisions made at pickup:** the reference app's stack and exact pins (Tauri 2.12.0,
  tauri-build 2.7.0, ts-rs 12.0.1, Vue 3.5.43, Tabler 1.6.1, Vite 8.3.1, Vitest 5.0.2); dev port
  5180; the identifier `dev.personabuilder.desktop` is a placeholder until signing (PB-D3) and
  the app keeps no data under it; a placeholder icon (the real one is PB8's); no `core:`
  permission until a screen needs one (PB7.4 adds the event ones).
- **Dependency intake:** new crates `tauri` `=2.12.0`, `tauri-build` `=2.7.0` (Apache-2.0 OR
  MIT) and `ts-rs` `=12.0.1` (MIT), the same pins the reference app runs; Cargo.lock adds 334 locked versions
  and changes no existing one. Licenses in the tree are permissive (MIT, Apache-2.0, BSD,
  ISC, Zlib, Unicode-3.0), plus five MPL-2.0 crates used unchanged. npm (exact pins, all MIT
  except TypeScript, Apache-2.0, and the Tauri packages, Apache-2.0 OR MIT): `vue`,
  `@tabler/core`, `@tauri-apps/api`; dev `@tauri-apps/cli`, `@vitejs/plugin-vue`,
  `@vue/test-utils`, `happy-dom`, `typescript`, `vite`, `vitest`, `vue-tsc`. Every lockfile entry
  has a sha512 hash and none is a git source. pnpm 10 and later don't run dependencies' install
  scripts (pnpm 10.0.0 release notes), hence the version floor.
- **Verified:** red first; Codex's mutation checks, each red and restored by `cmp`: an extra
  `core:default`, a command in one list only, global Tauri on, file drops on, the other app's dev
  port allowed, the error's own text shown, a Tauri import in a screen, an empty parity row, the
  dev switch reverted, a renamed plugin dependency, Tauri in `builder/api`, a pnpm below 10.
  `ci-local.sh` green after the security fixes (756 Rust tests, 12 screen tests, typecheck and
  build, the Python suites, fmt, clippy, shellcheck, the keystore cross-checks) and again on the
  final code, `5db2692` (the fix-up commits were squashed into it before the first push, to drop
  a checkout path an early commit carried).
  Live: the app built with the screens embedded (`--features tauri/custom-protocol`), opened, and
  stayed up 8 seconds with nothing on stderr. `/security-review` (sub-agent): no high; a fixed
  checkout path in the brief (removed) and two lows (the dev switch, old pnpm), fixed. Verifier
  (Fable): all eight claims verified, three low should-fixes fixed; a repeat Verifier (Opus) on
  the fixes.
- **Not verified:** what the Welcome screen looks like, in light and dark (owed to the project owner's next
  walk; screen control is not a runner's); `pnpm -C builder/ui tauri dev`; a build on Windows or
  Linux.
- **Known limits, for later slices:** the navigation guard allows only the macOS origin
  (`tauri://localhost`); Windows and Linux use `http://tauri.localhost`, so a build for them needs
  it added. Tauri always lets its internal channel fetch through, outside the app's command list.
  From the repeat Verifier (low, not fixed): `ci-local.sh` stops with no message if `pnpm
  --version` itself fails; the plugin check misses an underscore spelling (`tauri_plugin_x`); the
  brief names the reference app once (a public open-source product, not jargon, so kept).

## PB4.3b: refresh, test the change, then keep or undo it (2026-10-25, lane: V1)

- **What:** `persona-builder refresh apply <member_dir> <CHANGE>` takes an approved change on a
  current version, applies its diffs strictly, and checks the result again as a draft is checked.
  Then it answers every test the change names and every active test, on the old version and the
  new, through the person's own Claude Code (one call per batch of about 40, never the right
  answer). It grades written answers in a second call that sees only the right answer and the
  answer, under labels that don't say which version wrote it (a shared answer is graded once). It
  saves the measurement first, then keeps the change (`decisions.md` staged and renamed, the tests
  made `active`) or undoes it (`decisions.md` never written, the tests stay `new`). Either way
  `measurements.md` gains a `## <date>: refresh (<id>)` entry. A rerun makes no model call and
  finishes what is left. The report, and `persona-builder report`, show a growth line. New:
  `builder/grow/src/apply.rs`, `apply_reply.rs`, `prompts/answer.md`, `prompts/grade.md`;
  `diff::added_lines`; `draft::write_measurements`, `write_decisions`; `build::batches` generic.
  Brief: `plans/briefs/PB4.3b-refresh-apply.md`.
- **Who wrote it:** Codex, in three passes (the slice, finishing after she stopped on a
  contradiction in the brief, the gate fix-ups); Claude briefed, reviewed, ran the gates outside
  her sandbox and committed. Her stop was right: a choice test's right answer is one of its
  options, so it is in the prompt by design. The blindness test now checks rubric answers and
  signals for the sentinel, and that no prompt line carries `expected` or `match`.
- **Verified:** `ci-local.sh` green on `dd7bebe` (750 Rust tests, 0 failed, plus the Python
  suites, fmt, clippy, shellcheck and the keystore cross-checks). Codex ran 25, 46 and 12 mutation
  checks across the three passes, each red and restored by `cmp`. `/security-review` (sub-agent):
  two medium, no high, both fixed. Verifier (Fable) pass with two should-fixes, fixed in
  `dd7bebe`; a repeat Verifier (Opus) on `dd7bebe` passed and reverted six of the new fixes, each
  going red.
- **Not verified:** a live run against a real Claude Code (the tests use a stub `claude`), so how
  well a real model answers and grades is unmeasured.
- **Follow-up, not built:** the repeat Verifier's low should-fixes. A trailing `\r` on an added
  diff line passes the hidden-character check (it reads as a line ending; hand-edited records only).
  The duplicate-approval test checks that it errs before any call, not which error. `finish` re-reads the proposal instead of
  being handed the checked one. Also still open from PB4.3a: a later `build` drops kept refresh
  edits.

## PB4.3a: refresh, draft the change, then approve or reject it (2026-10-25, lane: V1)

- **What:** the first half of a refresh. `persona-builder refresh propose <member_dir>` sends up to
  40 of the oldest tests made from the person's answers (`new` cases) and the current
  `decisions.md` to their own Claude Code, which answers edits (an area, a new standing rule or a
  replacement for one existing point, a plain reason, the tests it serves). The code, never the
  model, builds the new `decisions.md` and one unified diff per edit (`file` is always
  `decisions.md`), proves each diff applies in order, and saves the proposal privately under
  `growth/`. `refresh show` prints it; `refresh approve|reject` writes the person's answer
  (`role: subject`). Nothing touches the member's folder: applying, re-measuring and
  keep-or-revert are PB4.3b. New modules in `builder/grow`: `version.rs` (a proposal's `base` is
  the git blob id of `decisions.md`), `diff.rs` (unified diffs and a strict apply, no fuzz),
  `edit.rs` (edits into `decisions.md`'s shape), `refresh.rs`. The build's cached, checked,
  retry-once `Asker` is public, with `with_misfit` for the caller's own closing sentence. Brief:
  `plans/briefs/PB4.3a-refresh-propose.md`.
- **Who wrote it:** Codex, in one pass and a fix-up pass (her sandbox can't bind sockets, so
  Claude ran the full gate); Claude split PB4.3, briefed, reviewed and committed.
- **Decisions made at pickup:** PB4.3 split into PB4.3a and PB4.3b (one run each, smaller
  Verifier passes); the model answers structured edits, not a diff, so no model text decides a
  path or a hunk; one proposal change per edit, the diffs applied in order; one open proposal at a
  time, a stale one (its base no longer current) never blocks; approve needs a current base and
  every named test still `new`; drafts the person rejected, or that were tested and undone, go
  back into the prompt so the next draft differs (the cached reply cannot repeat).
- **Checks on every new line:** one line, at most 400 characters, no hidden character, the
  member's filters, and no run of 6 or more of the person's words from the tests or their answers;
  a misfit is told back once, and what the person sees names counts and places only. A stored
  proposal with a hidden character (other than `<` and CR in a diff) is never printed, and never
  saved in the first place.
- **Verified:** `ci-local.sh` green on the fix-up head, run outside Codex's sandbox at 2 test
  threads (Mimi's load gate was at throttle), and again on the rebased head `b2cc5de` at 4 (704
  Rust tests, 0 failed, plus the Python suites, fmt, clippy, shellcheck and the Windows and Linux
  keystore checks). Codex's 53 mutation probes on the
  first pass and three on the fix-ups each went red and were restored. `/security-review`: no high
  or medium findings. Verifier (Fable): pass, five should-fixes and four nits, all fixed in
  `6d8345e` (a change that changes nothing, a proposal saved that `show` refuses, the refresh's
  own words after two misfits, CRLF files, reverted drafts repeating from the cache); a delta
  Verifier pass (Opus) on the fix-ups, and one (Opus) on the rebased head.
- **Not verified:** a live run against a real Claude Code (tests use a stub `claude`); strict
  red-first order for every test (Codex reports some supplemental tests first ran after the code
  and were then proven by mutation).
- **Follow-up, not built:** a later `build` rewrites `decisions.md` from history and drops kept
  refresh edits (noted in PB4.3b's spec; not sliced yet).

## PB4.2: kept answers, the growth loop's records and store (2026-10-25, lane: V1)

- **What:** every answer the person gives their assistant (a pick, a correction, a mark, a rule) can
  now be kept on their own computer as a growth-loop signal, and becomes at once a case (a test the
  assistant must pass at its next refresh), in the files `docs/spec/growth-loop.md` sets. A new
  crate `builder/grow` (`persona_builder_grow`): the five records of the spec as typed Rust that
  refuse unknown fields and check every schema rule serde cannot (`record.rs`); the rules that span
  records, 2, 3, 4, 5, 7, 8 and 9, for PB4.3 to call (`rules.rs`); the private store under the
  state folder's `growth/` (append-only `signals.jsonl` and `cases.jsonl`, one never-rewritten JSON
  file per proposal, approval and measurement, all under the state lock; rule 8 checked at write
  time) (`store.rs`); and `keep.rs`, which checks one answer (the filters, length limits, hidden
  characters, the member's own areas) and keeps it with no model call. New commands `persona-builder
  keep <member_dir> --signal <file>` and `persona-builder cases <member_dir>`. Ingest gains
  `read_private_optional_at`, size-capped reads and `private_folder_exists`; the build's
  hidden-character check moved to `persona_builder_steps::text_check` so the build, its report and
  kept answers share one list. Brief: `plans/briefs/PB4.2-kept-answers.md`.
- **Who wrote it:** Codex, in three passes and a fix-up pass (her sandbox cannot commit in a lane
  worktree, so Claude committed); Claude briefed, reviewed and resolved the rebase onto PB4.1.
- **Decisions made at pickup:** every signal makes exactly one `rubric` case whose `expected` is
  the signal's `wanted` (the signal has no options, so no `choice` case can be made without a
  model); ids are `<prefix>-<day>-<NNN>`, as the spec's examples; `persona` is the member's slug,
  which must fit the spec's pattern; parity is pinned both ways (the examples round-trip through
  Rust, every schema pattern and enum equals its Rust constant, and golden files Rust writes are
  validated by the Python schema test).
- **Verified:** `ci-local.sh` green after the rebase; about 130 new tests across the grow crate,
  the CLI, ingest and steps, each red first; Codex's mutation checks per claim (over 200, every one
  caught). Live proof on an invented member in a throwaway home: `cases` with none, `keep` writes
  0600 files in a 0700 `growth/`, a personal hit is refused without echoing the words, `cases`
  then counts one.
- **Gates:** `/security-review` (a sub-agent): no high or medium, four lows, all fixed. Verifier
  (Fable): pass with four should-fixes, all fixed. Delta Verifier (Opus): pass with three
  should-fixes, all fixed. The brief's last section lists all thirteen fixes.
- **Not verified:** nothing calls the proposal, approval and measurement writers yet (PB4.3 does);
  the app (PB7) that writes the signal file does not exist yet.
- **Skills Review:** ✅ tdd-skill (red first, mutations) · ✅ security-and-hardening (private I/O,
  no echo, size caps) · ✅ plain-language (every refusal and summary line) · ✅ code-quality (review
  plus two Verifier passes) · ⚠️ source-driven-development (no outside library; the spec is the
  source).

## PB4.1: "How well I know you", the plain report (2026-10-25, lane: V2)

- **What:** every build now ends with a plain report instead of the old "passed the test on" line:
  **Strong**, **Getting there** or **Thin**, overall and per kind of decision; for each area that
  is not Strong, what would strengthen it (the interview, adding the claude.ai chats, time); and,
  with fewer than 30 held-out questions, the honest line that there was too little to measure (plus
  the interview pointer while the history is under 150 answered questions, since the interview
  refuses above that). It is made from the build's own counts and test, with no model call and no
  record text. The rules reuse the repo's thresholds: `build::live`, `build::THIN`,
  `interview::THIN_BELOW`, `build::MIN_HELD`. It is kept as `report.json` in the state folder (0600
  in 0700, the private writer), and the new `persona-builder report <member_dir>` prints it again;
  it refuses a changed file (unknown fields, wrong schema or date, a hidden character in a name)
  before printing anything. New module `builder/build/src/report.rs`; all the words are in
  `text.rs`. Brief: `plans/briefs/PB4.1-how-well-i-know-you.md`.
- **Who wrote it:** Codex (back from her usage limit), from the brief, in four passes: the build,
  review cleanups, the gate fixes, the delta fixes. Claude wrote the brief, reviewed each pass and
  ran the gates.
- **Decisions made at pickup:** the report replaces `text::live` (removed; nothing else used it).
  `serde` derive added to `builder/build` (already in `Cargo.lock` through `builder/core`: no new
  crate). *At the gates:* a category that `decisions.md` lists live but that has no training rows
  is a Strong area too (examples 0), so the two never disagree. A category name that is empty,
  over 100 characters or holds a hidden character stops the build before any paid call.
- **Verified:** 14 new unit tests (`builder/build/tests/report.rs`) and 3 new CLI tests plus one
  changed (`builder/cli/tests/build.rs`). Codex saw each red on its assertion first; where a test
  pinned behaviour that already existed, she broke the code on purpose, saw the red, and put it
  back. The mutations the Verifier listed (the half rule `>=` → `>`, `<` → `<=` at 5 examples, the
  claude.ai condition, Strong over Thin, the test score's fields, the 150 boundary, the empty-area
  guard) all fail a test now. `ci-local.sh` green on the build Mac after the gate fixes (513 Rust,
  152 Python tests), and on the final head (514 Rust, 152 Python).
- **Gates:** `/security-review` (a sub-agent): no high or medium. One low (below) and one note: a
  hidden character in a category name printed at build time and then made every `report` fail;
  fixed. Verifier (Fable): pass, no must-fix; should-fixes in (the live-only areas, two missing
  pins). Delta Verifier (Opus): pass; her two should-fixes in (one more pin, the name check before
  spending); her ordering nit is accepted: live-only areas come after the tally's areas.
- **Not verified:** a live build on a real history; every run here used the stub Claude and the
  invented member.
- **Known limits:** the report file is read whole before its 64 KiB limit applies
  (`read_private_optional` has no bounded read). The folder is 0700 and must be the user's own, so
  only the user could plant a huge file; recorded, not changed. The build says the history is thin
  twice (the line before the build and the report's own).

## PB6.2: GitHub sign-in on Windows and Linux (2026-10-24, lane: V2)

- **What:** the GitHub token now lives in the computer's own password store everywhere, not only
  on a Mac. A new crate `builder/keystore` (`persona_builder_keystore`) opens Windows' Credential
  Manager or the Secret Service on Linux through `keyring-core`; the save crate's new
  `SystemStore` (in `keychain.rs`) reads, writes, reads back and forgets the token through it, and
  `Keychain` uses it off macOS. The macOS path is unchanged. No store (a Linux machine with no
  keyring running) is a plain refusal that offers keeping the assistant on this computer; there
  is no file fallback. Every *this Mac* in the save wording and the CLI's `save` help now says
  *this computer*; `MAC_ONLY` is gone; `KEYCHAIN_FAILED` names no OS store; `NEEDS_GIT` gives
  `xcode-select --install` on macOS only and `https://git-scm.com/downloads` elsewhere.
  `ci-local.sh` checks the keystore crate for `x86_64-pc-windows-msvc` and
  `x86_64-unknown-linux-gnu` when those targets are installed. Brief:
  `plans/briefs/PB6.2-other-os-sign-in.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed at
  pickup).
- **Decisions made at pickup:** `keyring` 4 is now a front for `keyring-core` plus one crate per
  store, so the stores are named directly, each only on its own OS, pinned `=`. The stores get their
  own crate because the save crate cannot be checked for another OS from a Mac: `ring` (under
  `ureq`'s TLS) compiles C that needs that OS's system headers. Windows credentials are kept
  `Local` (this computer), not the store's default `Enterprise`, which roams with a domain
  profile. Linux uses the pure-Rust `zbus` store with `rt-async-io-crypto-rust` (no tokio, no
  OpenSSL); its Secret Service session is encrypted. An error that carries the stored bytes
  (`BadEncoding`, `BadDataFormat`) is wiped before it drops.
- **Dependency intake:** `keyring-core =1.0.1`, `windows-native-keyring-store =1.1.0` (default
  features off: `search` only adds `regex`), `zbus-secret-service-keyring-store =1.0.1`. Names
  checked against crates.io. All three are new (2025) with one owner, who is also a co-owner of
  `keyring` itself; 3 to 5.5 million downloads each (crates.io, read 2026-10-24). Under them:
  `secret-service` 5.2.0 and `zbus` 5.19.0 on Linux (128 crates there in all), `windows-sys`
  0.61.2 on Windows (7 crates there, the keystore's own dependencies included). Every licence is permissive (MIT, Apache-2.0, Unlicense, Unicode-3.0;
  one MIT OR Apache-2.0 OR LGPL-2.1-or-later). The build scripts are the usual ones (`libc`,
  `rustix`, `serde`, `proc-macro2` and the like). The standard library cannot reach either store,
  and Windows has no command that reads a saved password back, so the macOS approach (driving the
  OS's own command) does not carry over; on Linux it would mean `secret-tool`, an extra program
  (whether desktops ship it was not checked). `Cargo.lock` is in this change.
- **Verified:** 16 new tests, plus one live test that is ignored (for a hand run on a Windows or
  Linux desktop): 3 in the keystore crate, 9 for `SystemStore` over keyring-core's mock
  store and a test store that keeps something other than it was given, 4 on the wording; 2 CLI help tests changed. Before
  the gates, 16 of the 17 then written were red on their assertion first against stubs; the
  keystore's round trip over the mock passed on the stub too, since both built entries the same way. 11 mutations, each restored and checked with `cmp`, all
  failed: among them the read back left out, the token check left out, no store reported as the
  generic failure, and a type error in each OS's `open`, which the Windows and the Linux
  `cargo check` each caught (so both OS branches really compile there). `ci-local.sh`
  green on the build Mac (151 Python, 423 Rust tests, 1 ignored; both cross-target checks ran).
- **Gates:** `/security-review` (a sub-agent): nothing exploitable; four lows. The Verifier
  (Fable): pass, no must-fix; one should-fix (on Linux a store with no default collection, as on
  WSL, or a dismissed unlock prompt reaches `KEYCHAIN_FAILED`, which offered no way out) and two
  wrong counts in this record. Fixed after the gates: `KEYCHAIN_FAILED` also offers keeping the
  assistant on this computer only; a loaded value the Keychain would refuse is not used as a token
  (security low 1); the counts. A new test (red first) and a new assertion (red under a mutation). The other three lows are recorded
  below, not changed.
- **Not verified:** a live sign-in on a Windows and a Linux desktop (V-Q2); neither OS's store
  has run here, only compiled. On Linux, the zbus store's docs warn about headless machines and
  WSL (no default collection): there the refusal is expected, not proven.
- **Known limits:** on Linux, `secret-service` keeps unwiped copies of the token in memory while
  it encrypts and decrypts (upstream); in a session with no keyring running, any program of the same
  user could claim the Secret Service name and receive the token (the Secret Service's own trust
  model); a locked keyring waits on its unlock dialog with no time limit, as `secret-tool` does, so
  a machine with no one to answer it would hang the command.
- **Out of scope (left for later slices):** the README's "You need a Mac", PB8's macOS-only installer,
  PB7's builds for other OSes, and the *this Mac* lines in `builder/agent` and `builder/ingest`.

## PB3.3: the build, label, distil, the blind backtest, write the member (2026-10-25, lane: V1)

- **What:** `persona-builder build <member_dir>` runs `bootstrap/PROMPT.md` steps 8 to 11 through
  the person's own Claude Code, one tool-less call at a time inside one session (the state lock),
  in `builder/build` (`build.rs`, `draft.rs`, the fixed prompts in `src/prompts/`). Label: the
  training records and the held-out questions (never their answers) in parts of at most 300 records
  and 400,000 bytes, each reply rebuilt per kind and mode and checked by `check-labels`' rules, then
  `tally`. Distil: one call per codebook group with rows, structured one-line points checked against
  the brief's limits, rendered by the code, none sharing a 6-word run with the corpus or tripping a
  filter. Backtest: skipped below 30 held-out questions; else batches of about 40, each question with
  the draft and its 6 closest training precedents; `score`; live at 5 or more High picks with at
  least 90% right. Then `decisions.md` from the template's own lines and the dated
  `measurements.md` entry (the template's examples removed, new entries before `## Reports`), both
  checked by the filters, staged beside the member's files and renamed last. Every checked reply is
  kept in the state folder's `build/` under a hash of the step, model, instructions, shape and first
  prompt, and re-checked before reuse. Brief: `plans/briefs/PB3.3-build.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed at
  pickup). Stacked on `lane-v1/PB3.4` (the crate it joins), so it lands after PB3.4.
- **Decisions made at pickup:** `<member_dir>` like every other command; distil replies come back as
  structured points, not Markdown, so the shape is checked and the code writes the Markdown; parts
  also capped by bytes so a part of long records never overruns a model's context; no
  `decisions-draft.md` file (the draft lives in memory, the replies in `build/`); the shingle check
  runs on the model's points, never the template's fixed lines (which a person's own history about
  this kit could match); calls run one at a time.
- **Verified:** 26 library tests (`builder/build/tests/build.rs`) and 4 CLI tests against a stub `claude` (a small Python script
  that answers each step from the records in its prompt, with a per-call plan for bad, quoting or
  failed replies): the fixed system prompts and schemas in every call's argv and nothing of the
  person's there, no held-out answer in any prompt (a sentinel in the held-out notes), the steps in
  order, the progress lines, one retry and the problem named, two misfits stop, a failed call stops
  and the rerun reuses all four paid replies (a damaged kept reply is asked for again), the cap
  stops at the second call, under 30 held-out questions no held-out labels and no backtest, nothing
  to train on and a category in no group refused before any call, the draft keeping every template
  line in order, the measurements entry, the filter refusal, the staged write, links refused. The
  tests were written alongside the code, so they were proved by mutation: 39 mutations, one per claim,
  each restored and checked with `cmp`; 37 failed a test at once, one survived (a multiSelect pick
  given as one string, a missing case, then added and caught), and one survived for good (the order
  of the two renames: there is no seam to stop a run between them). `bash scripts/ci-local.sh` green
  (481 Rust, 151 Python tests). Live: the real binary against the real Claude Code 2.1.292 on Mimi,
  an invented member in an empty home: "isn't signed in", no ledger, no `build/`, nothing spent.
- **Gates:** `/security-review` (a sub-agent): no high or medium; four lows (hidden characters in
  points, staged files a killed run leaves, an unbounded distil prompt, a linked `briefs/`). The
  Verifier (Fable): pass, no must-fix; three should-fixes (pre-flight the member folder before
  spending, no held-out labels without a test, every category in a group). All seven fixed, each with
  a test proved by a mutation (10 more mutations, all caught); see the brief's *After the gates*.
  The delta Verifier (Opus): pass, no must-fix; her three should-fixes (tag and other invisible
  characters, the distil prompt's own `<`, a test for a linked `decisions.md`) are in, each proved by a
  mutation (3 more, all caught).
- **Known limits:** a distil group whose prompt is over 700,000 bytes (after long words are cut to
  600 characters) stops the build rather than being split, after the labels are paid for (they are
  kept); 700,000 bytes may still be past a model's context for some text. The member folder being
  writable is not checked before spending. The two renames are not one atomic step. The same-day
  rerun adds a second dated entry. `build/` is never swept of replies an older codebook or corpus
  left. The lens step's shingle check (documents) is not built.
- **Not verified:** a successful live build (no signed-in Claude Code on Mimi); the quality of the
  labels, the distilled model and the backtest on a real person's history (owed to PB8).

## PB3.4: the interview when the history is thin (2026-10-24, lane: V1)

- **What:** a new crate `builder/build` (`persona_builder_build`) for the build's steps that call a
  model; PB3.3's build joins it. `persona-builder interview draft <member_dir>` counts the answered
  questions in the merged corpus and, below 150, has the person's own Claude Code draft twenty
  questions in the round-questions shape, saved to `interview-questions.json` in the state folder.
  `persona-builder interview answer <member_dir> --answers <file>` writes
  `decisions-interview.jsonl` (`question:interview-NN`, project `interview`, always training, through
  the filters), which `merge` already keeps in training. `round` gains `check_questions` (its own
  rules, no answers). `.gitignore` un-ignores `builder/build/` (every `build/` is ignored). Brief:
  `plans/briefs/PB3.4-interview.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed at
  pickup).
- **Decisions made at pickup:** no record goes in the prompt (only the codebook's areas and kinds of
  decision); category counts come only from an optional `--labels` file, since labelling follows the
  interview; each header must be a kind of decision and the questions numbered 1 to 20 in order; the
  saved file keeps only `round`'s keys; `round`'s deterministic timestamp, not "now"; `<member_dir>`
  like every other command, not the spec's `<member.json>`.
- **Verified:** red first (13 library tests against stub bodies, 7 CLI tests against a missing
  command), then green; 21 mutations, one per claim, all caught, each file restored and checked with
  `cmp`. Live: the real binary against the real Claude Code 2.1.292 on Mimi in an empty home said
  "isn't signed in", created no state folder and spent nothing.
- **Gates:** `/security-review` (a sub-agent): no high or medium; one low (the waiting-questions
  check ran before the lock), fixed by checking again under the lock. The Verifier (Fable): pass, no
  must-fix; should-fixes applied: kept answers are not replaced without `--replace`, the CLI test now
  pins the weighted prompt, and the help and the next-step line say the answers file goes in the
  private folder.
- **Known limits:** the template's second trigger ("fewer than 10 in a category the principal cares
  about") is not built: the spec names only the 150 rule, and a history at 150 or more gets no
  interview, even with `--labels`. The second waiting-questions check (a race) has no test.
- **Not verified:** a successful live draft (no signed-in Claude Code on Mimi); the questions'
  quality on a real person's areas (owed to PB8).

## PB6.1: GitHub sign-in's client ID (2026-10-25, lane: V2)

- **What:** the registered OAuth App's client ID is compiled in (`CLIENT_ID` in
  `builder/save/src/github.rs`), so `save choose … github`, `save choose … here` and `save push`
  go on to ask for sign-in instead of stopping at "isn't set up". The two CLI tests that expected
  `NOT_SET_UP` now expect `SIGN_IN_FIRST`. Brief: `plans/briefs/PB6.1-client-id.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed at
  pickup).
- **Decisions made at pickup:** the `Option` and the `PERSONA_BUILDER_GITHUB_CLIENT_ID` build-time
  override stay, so a fork with no app of its own sets `None` and gets the same plain refusal; no
  test runs `save sign-in`, because it would call GitHub. Default `gitleaks` does not flag the
  line (checked with the line staged), so it carries no `gitleaks:allow` marker.
- **Verification:** red first: both tests failed on their assertion, printing `NOT_SET_UP`; green
  after the change; the red run doubles as the mutation check (`None` makes both fail).
  `bash scripts/ci-local.sh` green (431 Rust, 151 Python tests). The tests stay offline: with a
  temporary `HOME`, `/usr/bin/security list-keychains` shows only the System keychain and the
  lookup exits 44 (no token), checked by hand. `/security-review` (sub-agent): no findings.
  Verifier (Fable): pass, nothing must-fix; her should-fix (these stale notes) is in.
- **Supersedes:** the PB2.1 and PB6 records' notes that the client ID is unset and waits on V-Q1.
- **Source:** GitHub, *Authorizing OAuth apps* § Device flow: the device code request takes
  `client_id` and `scope`, and "The `client_secret` is not needed for the device flow".
- **Not verified (owed, attended):** the live walk: `save sign-in` through GitHub's device page,
  `save choose … github <name>` on an invented assistant (the repo reads back private), `save push`,
  and a public repo refused.

## PB3.1: the build's steps that need no model, in Rust (2026-10-24, lane: V1)

- **What:** a new crate `builder/steps` (`persona_builder_steps`) ports eight commands of
  `crew_decisions.py` at parity: `chunk`, `check-labels`, `tally`, `distil-in`, `score`, `similar`,
  `shingle` and `round`, each a `persona-builder <cmd> <member_dir>` command with the Python's flags.
  Every file is `NAME` or `FOLDER/NAME` inside the member's state folder: `private.rs` gains
  `read_private_at`, `write_private_at` and `place`, and `.json` joins the private file endings. The
  ingest crate makes public what the steps share (`privacy::searchable`, `mine::outcome`,
  `mine::Mark`, `corpus::exact_numbers`, a `dates` module). Brief: `plans/briefs/PB3.1-build-steps.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed at
  pickup).
- **Decisions made at pickup:** the accepted differences in the brief (files not paths, every JSON
  input checked whole, odd types refused, `check-labels` reporting a bad label instead of crashing,
  an empty codebook list counted as missing, `similar`'s weights summed in byte order); the parity
  test runs the binary against the Python, so it covers the commands and the library together.
- **Found at pickup:** CPython 3.12's `sum()` of floats is compensated (Neumaier); a plain running
  sum differed from it in about a quarter of 200,000 random trials, so `similar` uses the same sum.
  The brief's first draft claimed the Python takes other scripts' digits in `round`'s date; it
  does not (`strptime` refuses them), so that difference was dropped.
- **Verified:** `builder/cli/tests/steps_parity.rs`: about 50 runs per case, three cases, two
  members, stdout, exit codes and every written file byte for byte, with modes. The tests were
  written with the code, so they were proved by mutation instead of a red first: 25 mutations, one
  per claim, each restored and checked with `cmp`; 20 failed the parity test at once, 5 survived (no
  fixture reached them), and after five fixtures were added all 25 failed it. A unit test pins the
  compensated sum (a plain sum fails it). `builder/steps/tests/rules.rs`: 11 tests of every refusal's
  words, a sentinel word never in an error, and the Python's own exit code beside each.
  `builder/ingest/tests/private_at.rs`: 5 tests, each mutation-checked. `bash scripts/ci-local.sh`
  green (426 Rust, 151 Python tests).
- **Gates:** `/security-review` (a sub-agent): no high or medium finding; three lows (the state
  folder itself unchecked, two `expect`s a direct library caller could reach, model-written label
  keys echoed in errors). The Verifier (Fable): pass with should-fixes, no must-fix (two more
  accepted differences, `similar` reading a field the Python does not, the panics, a link message,
  copies). All applied except the echoed keys (parity, recorded in `.ai/SECURITY.md`); the new tests
  went red first. The delta pass (Opus): pass with should-fixes, wording and one helper, all applied.
  `bash scripts/ci-local.sh` green again (431 Rust tests).
- **Not verified:** a Python older than 3.12 as the oracle (its float `sum()` is not compensated, so
  `similar`'s order can differ at near-ties); the steps on a real person's corpus (owed to PB8).
- **Known limits:** `chunk` leaves older chunk files beyond the ones it writes, as the Python does;
  PB3.3 must take the chunk list from the library, never the folder.

## PB3.2: the Claude driver (2026-10-24, lane: V1)

- **What:** a new crate `builder/agent` (`persona_builder_agent`), the one road every model call
  takes. The agent list (one entry, `claude-code`); finding Claude Code (absolute `PATH` folders,
  then the native installer's and Homebrew's places, since an app opened from the Finder gets a
  short PATH); a check that it runs and is signed in (only `loggedIn` is read from
  `claude auth status --json`); one tool-less `claude -p` call (argv modelled on Flightdeck's
  `draft`: safe mode, no tools, no MCP servers, no session saved, a JSON schema, `--max-budget-usd`)
  with the person's records on stdin only, run in an empty 0700 folder of its own, killed with its
  whole process group at its time limit; a ledger line per call in `runs.jsonl` (tokens, the CLI's
  own cost estimate, the outcome, never any text); a daily cap in estimated dollars (default 50, 5
  per call), each call on the ledger at its whole budget before it starts; one build per assistant at a time
  (an `flock` on the state folder). `private.rs` gains `lock_state`, `private_folder` and
  `read_private_optional`. The CLI gains `persona-builder agents`, `claude check` and
  `spend <member-dir>`. PB3 was split into PB3.1 to PB3.4 at this pickup. Brief:
  `plans/briefs/PB3.2-claude-driver.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit until 2026-10-30 (probed again
  at dispatch).
- **Decisions made at pickup:** `--bare` is not used, because it never reads the person's own login
  (the headless docs); the work folder must be empty before every call, since without `--bare` a
  `-p` run loads the working folder's `.claude/settings.json` and `.mcp.json`; the session markers
  `CLAUDECODE` and `CLAUDE_CODE_ENTRYPOINT` are removed from the child's environment and nothing is
  added; a call that is cut off or answers unreadably is recorded at its whole budget, so the cap
  never under-counts; a damaged ledger stops all spending; the cap's defaults (50 a day, 5 a call)
  are this slice's choice and can be changed by flag.
- **Verified:** 40 new tests (30 in the crate, 7 in `ingest`, 3 in the CLI), 37 red on their
  assertion first; 3 (plain folder names, a folder that can't be searched, a budget given back)
  were proved by a mutation instead against stub `claude` scripts: the exact argv, the prompt on stdin and nowhere in the
  argv, the work folder as the current folder, the environment, every reply shape (ok, error, exit
  1, signed out, no output, unreadable, over the output cap), the cut-off killing a grandchild, every
  refusal running nothing and writing no line, the cap (full, exact, yesterday, two calls racing), a
  damaged ledger, the lock. 20 mutations, each restored and checked with `cmp`: 18 failed a test at
  once; one pattern did not apply and one survived (a missing test, added), and both then failed.
  Restored files must be touched before the next build, or cargo reuses the mutated one.
  Live: `persona-builder claude check` against the real Claude Code 2.1.292 on Mimi said "isn't
  signed in" (its own `auth status` reads `loggedIn: false` there), and the exact call argv run by
  hand against the real CLI was accepted flag for flag and answered `is_error: true` with "Failed to
  authenticate…", the shape the driver reads as signed out; the work folder stayed empty.
- **Gates:** `/security-review` (a sub-agent): nothing exploitable; one medium (a build killed
  mid-call left that call's spend uncounted) and four lows (planted settings and an open assistant
  folder, the argv readable by other users, an API key in the environment, a group kill after a
  failed `waitid`). The Verifier (Fable): pass with no must-fix; three should-fixes (a released
  budget untested, the same mid-call crash, a prompt opening with `/` read as a command). All fixed
  in the brief's *After the gates*, each with a test; 11 more mutations, all failed a test. The delta
  Verifier pass: no must-fix; her two should-fixes (an invisible character before the `/`, and the
  time limit after a failed `waitid`) are in, the first with a test; the second has none (a failing
  `waitid` on a live child could not be produced).
- **Not verified:** a successful live call (no signed-in Claude Code CLI on Mimi); owed to an
  attended walk (PB8 covers it). `total_cost_usd` is the CLI's own estimate.
- **Known limits:** the ledger is rewritten whole on each call (like the Python `record`); the cap
  is per assistant, not per person.

## PB2.3: mine the claude.ai export, in Rust (2026-10-24, lane: V1)

- **What:** `persona_builder_ingest` gains `claudeai`, ported from `crew_decisions.py`'s
  `export_files` to `cmd_claudeai_mine`: reading the export (a zip, a folder or a bare
  `conversations.json`, in memory, never unpacked), `inspect` (field names, types and counts),
  `titles` (the review file of every chat, keeping marks already made, with opening words or
  `[filtered]` for untitled chats), `mark` and `mine`, giving the same printed lines, review TSV
  and JSONL bytes as the Python. The CLI gains `persona-builder claudeai inspect | titles | mark |
  mine`; the review (`claudeai-review.tsv`) and the corpus (`decisions-claudeai.jsonl`, the names
  `install.sh` uses) are plain names in `~/.claude/state/<slug>/`, so `write_private` and
  `read_private` now take `.tsv` names too. `text_blocks` and `own_message` moved out of the Claude
  Code miner so both share them. Brief: `plans/briefs/PB2.3-claudeai-export.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit (until 2026-10-30) when the
  brief was dispatched, so the brief was implemented at the same bar and then corrected to match
  what testing proved.
- **Decisions made at pickup:** ten accepted differences, each with a test that also shows what the
  Python does (the brief lists them): a stricter timestamp grammar (16 forms only Python reads,
  measured on 3.12.14); odd types refused; a uuid holding a tab or line break refused (Python
  writes a broken review file); links, pipes, repeated zip names, other compression methods,
  encryption, a zip over 2 GB or over 100,000 entries refused; UTF-8 only; `mark` and `mine` need
  an existing review; plain file names; `--title` read by the `regex` crate; `--holdout` checked as
  `mine` checks it; `inspect` shows only the message senders' values, control characters escaped.
  The `zip` crate keeps one entry per name, so `validate_header_consistency` runs before any read
  (zip 9.0.5 has no public duplicate check).
- **Dependency intake:** `zip` =9.0.5 (zip-rs/zip2, MIT; crate first published 2014; 9.0.5 is a
  week old, chosen over 9.1.0, published hours before pickup), default features off plus
  `deflate-flate2`, and `flate2` =1.1.10 with `rust_backend` (miniz_oxide, pure Rust). Why: nothing
  in the lock read zip archives. The lock adds adler2, bitflags, cfg_aliases, crc32fast,
  miniz_oxide, nix, simd-adler32 and typed-path. Build scripts: crc32fast's (runs
  `rustc --version`) and nix's (`cfg_aliases`), both harmless. RustSec has four `zip` advisories,
  all about extraction (fixed in 9.0.0; nothing here extracts). `cargo audit` is not installed, so
  no advisory scan of the new tree was run.
- **Verified:** parity runs the real Python on 12 invented cases (zip, folder and bare file; a
  nested zip; untitled chats; every shared timestamp form; text and content blocks; the filters
  for both test members; a hand-edited review with odd marks, extra columns and CRLF; Unicode;
  odd shapes for `inspect`), through `inspect`, `titles`, a run of `mark` selectors and 7 `mine`
  split settings, comparing stdout, review bytes and JSONL bytes. The timestamp grammar is checked
  against the Python's own `utc` on 59 strings. 24 mutations, each restored and checked with `cmp`,
  all failed a test; the two review-fix tests went red on the code before the fix.
  `bash scripts/ci-local.sh` passed (151 Python tests, 365 Rust tests; after the review fixes 151 and 367).
- **Known limits:** the export is held in memory (up to 2 GB of JSON plus its parsed tree). The
  100:1 ratio can be beaten by a central directory that overstates the compressed size; the 2 GB
  read cap still holds. The 100,000-entry cap bounds the walk, not memory: the `zip` crate parses
  the whole central directory first (about 350 bytes per entry, measured by the Verifier), so a
  crafted zip under 2 GB listing tens of millions of entries can use many gigabytes before it is
  refused. `inspect` prints key names, which a crafted export could fill with words (the Python does
  too); only control characters are escaped, so Unicode format characters print as they are.
- **Gates:** `/security-review` (a sub-agent): nothing exploitable; two low findings, both fixed
  (`ec58dac`): `sender` values at any depth, and no cap on the zip itself. The Verifier (Fable):
  passed `25ff91e` with no must-fix, after about 70 two-engine round trips and a 538-string
  timestamp fuzz (every mismatch was a form only Python reads); her three should-fixes were gaps in
  the brief's list of differences, now listed. A delta pass on `ec58dac` passed with no must-fix; her two should-fixes are in
  `1301d04`: the sender check is by place, since a key named `chat_messages[].sender` forged the
  path, and the entry cap's limit is stated above.
- **Not verified:** a real claude.ai export, and a multi-gigabyte one (the attended walk in PB8
  covers a real export).
- **Skills Review (PB2 complete: PB2.1 to PB2.4 landed):**
  - ✅ tdd-skill: each test file red first; 24 mutations, each caught.
  - ✅ security-and-hardening: zip caps, links and pipes refused, errors that name places only;
    both review findings fixed.
  - ✅ source-driven-development: the `zip` crate's source, RustSec and Python 3.12's own behaviour
    were read or measured before each decision. The first draft assumed `zip` refuses repeated
    names; the source showed it merges them.
  - ⚠️ plain-language: the messages Persona Builder writes are plain, but the `zip` crate's own
    error text still reaches the person inside "can't be read (…)".
  - ⚠️ codex division: Codex was at a hard limit, so Claude built PB2.3 directly, as the rule allows.
  - ✅ project-config: `scripts/ci-local.sh` with parity required, run with at most 2 test workers
    while the machine was loaded.

## PB2.4: merge and split the corpus, in Rust (2026-10-24, lane: V1)

- **What:** `persona_builder_ingest` gains `corpus` (`merge`, `split`, `read_records`, `discover`),
  ported from `crew_decisions.py`'s `cmd_merge`, `cmd_split` and `read_jsonl`: the same records in the
  same order, the same JSONL bytes, the same printed lines. `private.rs` gains `read_private`, which
  reads a corpus file through the same `O_NOFOLLOW` folder walk as `write_private` and creates
  nothing. The CLI gains `persona-builder merge <member_dir>` (named inputs, or the state folder's
  `decisions-*.jsonl` sorted into history, interview and rounds as `install.sh` does) and
  `persona-builder split <member_dir>`, both with `--dry-run`. Every file is a plain name in
  `~/.claude/state/<slug>/`. The Python's `read_jsonl` now splits at `\n` only: with `splitlines` a
  record holding U+2028 or U+0085 (which `json.dumps` writes raw) failed to read. Brief:
  `plans/briefs/PB2.4-merge-and-split.md`.
- **Who wrote it:** Codex, from the brief and one fix round; Claude wrote the brief and this record
  and reviewed every line.
- **Decisions made at pickup:** the Python's order of checks is kept, so an error lands where the
  Python's would. Python reads in text mode, which turns `\r\n` and a lone `\r` into `\n`; Rust does
  the same (Codex found this one and stopped, as the brief asked). Three differences are deliberate,
  each with its own test: only whole numbers are copied (Python and serde_json write floats
  differently; `-0` is refused); JSON serde_json refuses (`NaN`, a lone surrogate, deep nesting) is
  an error; an `id`, `timestamp` or `kind` that is not a string is refused. On any error Rust writes
  nothing (the Python's `split` can leave a questions file behind).
- **Dependency intake:** none.
- **Verified:** every new test file went red on its assertion first. Parity runs the real Python on
  11 invented cases (two machines, the interview, rounds, filters tightened since mining, ties, Unicode
  line separators, odd key orders and duplicate keys, CRLF and bare CR) with both test members and 6
  split settings, then runs the Python `split` on each result, comparing every file's bytes and the
  printed lines. Four mutations, each restored and checked with `cmp`, each failing a test: no bare-CR
  translation, `read_private` following a file link, interview and round records moving the cutoff,
  no duplicate check. `bash scripts/ci-local.sh` passed (151 Python tests, 330 Rust tests).
- **Known limits:** `split` writes its two files one after the other, so a failure between them can
  leave a new questions file beside an old answers file. Discovery skips file names that aren't
  UTF-8. Reading follows the same walk as writing, so a link anywhere under the home folder is
  refused.
- **Gates:** `/security-review` (a sub-agent): no findings; its two notes (fields the filters don't
  read, and `split` not re-filtering) match the Python, and the files stay in the state folder.
  The Verifier (Fable): passed on `ea7ac86` with no must-fix or should-fix findings. Besides
  checking each claim, she ran 124 checks of her own through both engines (ties, holdout rounding,
  escapes, whole-number extremes, duplicates across modes, mixed line ends), all identical. Her
  notes: Rust reports a bad timestamp before a later file's error (both exit 1, nothing written);
  discovered names pass the name rule by construction; discovery sorts by bytes where `install.sh`
  uses the shell's order (it only decides which copy of a duplicate wins).
- **Not verified:** a merge of real corpora (the attended walk in PB8 covers it).

## PB2.2: mine Claude Code transcripts, in Rust (2026-10-24, lane: V1)

- **What:** `persona_builder_ingest` gains `mine` and `folders`, ported from `crew_decisions.py`'s
  `cmd_mine` and `cmd_folders`: the same records in the same order, the same JSONL bytes
  (`json.dumps(ensure_ascii=False)`), the same printed lines. The corpus goes only into
  `~/.claude/state/<slug>/` (default `decisions-claude-code.jsonl`), 0600 in 0700 folders, through
  `O_NOFOLLOW` directory descriptors and an atomic `renameat` (`src/private.rs`, the crate's only
  `unsafe`). The CLI gains `persona-builder mine <member_dir>` (with `--dry-run`, which writes
  nothing) and `persona-builder folders <member_dir>`. `forget`'s state-folder check moved to
  `member::private_state_dir`, shared with `mine`. The Python's `folders` now breaks project-name ties
  by folder name. Brief: `plans/briefs/PB2.2-mine-claude-code.md`.
- **Who wrote it:** Codex, from the brief and two fix rounds; Claude wrote the brief and this record
  and reviewed every line. Codex also made the one-line fix to PB6's flaky `ureq_wire` test (an
  accepted socket inherits the listener's non-blocking flag on macOS, so a loaded full run sometimes
  failed with `WouldBlock`).
- **Decisions made at pickup:** CPython's own rules are ported where Rust's differ: truthiness,
  `str.isspace` (it also strips U+001C to U+001F), `splitlines` (it also splits at U+2028, U+0085
  and the rest), `errors="ignore"` decoding (drop, never U+FFFD), half-to-even rounding. Where the
  Python raises on a malformed record, Rust stops with `<file>:<line>: a transcript record has an
  unexpected shape (<key>)`, never quoting record text, and writes nothing. Six differences are
  deliberate and each has its own test: links in the history refused; lines `serde_json` can't parse
  (`NaN`, a lone surrogate, deeper than 128) skipped; odd types the Python only tolerates by accident
  refused; `--holdout` limited to 0 to 1; names that aren't UTF-8 refused; a `*.jsonl` entry that
  isn't a file refused.
- **Dependency intake:** `sha1_smol` 1.0.1 (BSD-3-Clause, no dependencies, no build script, no
  network, files or processes), for the record ids the Python makes with `hashlib.sha1`; an id only,
  never a security control. No `cargo audit` scan: it is not installed.
- **Verified:** every test file went red on its assertion first. Parity runs the real Python as the
  oracle on 17 fixture cases built with `tests/crew_fixtures.py` (new `tests/crew_mine_fixtures.py`)
  and 7 split settings, comparing the JSONL bytes and the printed lines; the helpers are checked
  against CPython over every code point (`isspace`), invalid UTF-8 sequences, every line separator and
  every code point below U+0100 (JSON escaping). One disagreement surfaced (an empty `mark_word` kept
  an empty mark) and was fixed. Five mutations, each restored and checked with `cmp`, each failing a
  test: `isspace` without U+001C to U+001F, `splitlines` without U+2028, ordinary rounding, the folder
  walk without `O_NOFOLLOW`, empty marks kept. `bash scripts/ci-local.sh` passed (150 Python tests,
  312 Rust tests).
- **Known limits:** an existing `~/.claude/state` or slug folder keeps its mode (as in the Python);
  the file is still 0600. A project folder swapped for a link between listing and reading is not
  caught (same user only). The summary prints timestamp text from the transcripts.
- **Gates:** `/security-review` (a sub-agent): no findings; its three notes below the bar are in
  Known limits. The Verifier (Fable): her first pass on `1d35cf0` ran out of run time before reporting;
  her second pass, on `a306628`, passed with no must-fix or should-fix findings. She proved the `unsafe`
  file code, the dry run writing nothing, the state folder check, error text, live parity and the
  Python tie-break test, and found no real person in the diff. Her four notes: the parity tests skip
  without Python unless `PERSONA_BUILDER_REQUIRE_PARITY=1` (`ci-local.sh` sets it); an existing
  folder keeps its mode (Known limits); no folder fsync after the rename (durability only); a slug
  may hold a line break, and still stays inside the state folder.
- **Not verified:** a run on a real Claude Code history (the attended walk in PB8 covers it).

## PB2.1: the privacy filters and the privacy check, in Rust (2026-10-24, lane: V1)

- **What:** a new crate, `builder/ingest` (`persona_builder_ingest`), since core keeps to the
  filesystem and this one runs `git ls-files` and `git check-ignore`. It compiles a member's filters
  (`filters`), checks a mined record (`privacy`, for PB2.2 to PB2.4), and checks a folder (`check`),
  ported from `crew_decisions.py`. The CLI gains `persona-builder privacy-check <folder>`, and
  `save push` now runs the real check in place of the "can't run the privacy check yet" stop.
  The save and its check read one file list (`persona_builder_save::git::folder_files`): every file
  the save commits, at any depth, untracked and git-ignored files included. Brief:
  `plans/briefs/PB2.1-privacy-check.md`. PB2 was split into PB2.1 to PB2.4 at pickup.
- **Who wrote it:** Codex, from the brief and three review rounds; Claude wrote the brief and the
  docs, and reviewed every line.
- **Decisions made at pickup:** the `regex` crate, case-insensitive, as the engine. It has no
  look-around and no backreferences (its own docs), so a filter using one is refused in plain words,
  never rewritten; the template's filters use neither. The template's filters are compiled into the
  binary. Hit lines and the summary match the Python byte for byte, `1 hits` included.
- **Dependency intake:** `regex` 1.13.1 (MIT or Apache-2.0, the version Flightdeck pins) with
  `regex-automata` 0.4.18, `regex-syntax` 0.8.11 (both MIT or Apache-2.0) and `aho-corasick` 1.1.5
  (Unlicense or MIT). None has a build script; none touches the network, files or processes. `libc`
  0.2.191 was already in the lock. No `cargo audit` scan: it is not installed.
- **Verified:** every test file went red on its assertion first. Parity runs the real Python as the
  oracle: 12 invented records through `filtered` and `privacy`, and every case of the Python
  `PrivacyCheck` tests, each in a plain folder (the walk) and a git folder (tracked files), plus a
  path-order case, a two-line codebook string, and the walk's ignore list (a repo whose index is
  corrupt, so `ls-files` fails while `check-ignore --no-index` works). No case disagreed. Twelve
  mutations, each restored and checked with `cmp`, each failing a named test: secret winning a
  shared line, secret checked first, case-insensitive, `private.json` skipped, `O_NOFOLLOW`, the `._`
  junk rule, the template comparison, the first hit only for a `member.json` string, ignored paths
  dropped, a missing record key, `save push` using the save's file list (an untracked, ignored file
  with a hit is still refused), and `folder_files` skipping `private.json`. Two missed at first and
  got the last two parity cases. `bash scripts/ci-local.sh` passed.
- **Known limits:** the two engines differ on some Unicode text, proven by the Verifier: Rust's `\w`
  and `\b` count combining marks as word characters and Python's do not, so a number or word followed
  by a combining accent in decomposed text (`1234567` then U+0301, `hoa` then U+0301) is a hit in
  Python and not in Rust; Python's `\s` matches U+001C to U+001F and Rust's does not; an email whose
  first letter carries a combining accent is a hit in Rust only. Not fixed in this slice. The save
  lists the folder twice, once for the check and once for the commit, and `hash-object` reads the
  files again, so a file written between them by the same user is pushed unchecked. File names are
  not matched against the filters. A `member.json` key that trips a filter is named by its parent,
  but a child hit's path still holds that key (as in the Python). Python's `$` also matches before a
  final newline; Rust's does not (no template pattern uses `$`). The CLI's check, like the Python,
  lists only tracked files in a clone, so an untracked file there is not checked; `save push` does
  not have that gap. A file swapped for a link inside a listed folder between listing and reading is
  refused at the last step only (`O_NOFOLLOW` covers the file, not its parent folders; same user).
  `core.fsmonitor` is turned off for the two git calls, but that is not tested.
- **Gates:** `/security-review` (a sub-agent): no high-confidence findings; its three low notes are
  in Known limits. The Verifier (Fable) passed `2a00fde`; her one should-fix, to record the proven
  engine differences, is the Known limits text above.
- **Not verified:** a real `save push` past the check (it needs V-Q1's client ID: PB6.1).

## PB5: turn it on and off, the claude.ai Project pack, forget (2026-10-24, lane: V2)

- **What:** `persona-builder on <member dir>` copies the assistant's `SKILL.md` to
  `<claude home>/skills/<slug>/`, writes `<claude home>/persona-builder/<slug>/RULES.md`, and adds
  one `@` import of it to `CLAUDE.md` inside `<!-- persona-builder:begin/end <slug> -->` markers.
  A record (`persona-builder/installed.json`) lists every folder and file added with the exact text
  written, so `off` removes exactly that, leaves anything the user changed (and says so), and gives
  back `CLAUDE.md` byte for byte. One assistant on per Claude Code folder; a failed `on` rolls back.
  `status` reports the line, each file and whether the member changed since. `pack <member dir>
  --out <dir>` writes `instructions.md` plus one `decisions-<kind>.md` per kind of question in
  `decisions.md` (deterministic). `forget <member dir> [--yes]` deletes only
  `<home>/.claude/state/<slug>`, after a preview. Brief: `plans/briefs/PB5-turn-on-off.md`.
- **Design calls (within the plan, not asked):** "confirmed area" means a kind of question that has
  a section in the committed `decisions.md` (PB4's review edits that same file, so a dropped area
  drops out of the pack). The `CLAUDE.md` import points at a generated `RULES.md` rather than a
  member file, so moving the repo does not break it. `--claude-home` defaults to
  `$CLAUDE_CONFIG_DIR`, else `~/.claude`. Sources (Claude Code memory and skills docs, the claude.ai
  Projects help page) are cited in the brief.
- **Who wrote it:** Codex, from the brief, in three parts plus four fix rounds; Claude reviewed it.
  No new dependency.
- **Rebased onto PB6:** `builder/cli/src/main.rs` was merged by hand (PB5's commands became one
  function each, as PB6's are); a Verifier pass on the resolution found every PB5 line and every
  PB6 line unchanged. `ci-local.sh` green on the rebased head.
- **Verified:** every test went red on its assertion first; mutations on the line break before an
  appended block, the changed-file comparison, the record's containment check, the dropped `Where`
  section, blank areas and `forget`'s path comparison each turned a named test red.
  `bash scripts/ci-local.sh` passed with all Rust steps. Live, with the built binary in a scratch
  home: `on`, a second assistant refused, `status`, `off` (CLAUDE.md byte-identical, nothing left),
  `pack`, `forget` preview, delete, and a second run.
- **Gates:** the security review found a name holding a line break and `@~/…` could put any file's
  import into every session through `RULES.md` (high), and that a shared `SKILL.md` could carry
  hooks or shell lines (medium). Both are fixed: names are one plain line without `@ < > { } [ ]
  ( ) # \` or backticks, and a skill must be named for its slug and ask for no hooks,
  `allowed-tools` or `` !` `` lines. The Verifier (Fable) passed the rest and found a symlinked
  `skills/` folder was refused (fixed), plus nits: a refresh's message after a user edit (fixed), a
  record listing `CLAUDE.md` (refused now), and a test named for rollback that tested an early
  refusal (renamed). A delta Verifier pass confirmed those six fixes and found three more
  (brief items 7 to 9), fixed in `a6006a5`: a `skills` link that points back into the Claude Code
  folder is refused, front-matter keys are checked against an allowlist, and a refresh names why a
  file was left. A second security review and Verifier on that commit both found that a lone
  carriage return hid a second key from the allowlist (YAML breaks a line there, Rust's line split
  does not; Claude Code parses front matter with Bun's YAML parser, read from its binary). Fixed in
  `ff82b8f` (items 10 to 12): a `SKILL.md` holding a lone carriage return, a Unicode line break or
  another control character is refused, so is a tab-indented front-matter line, and the overlap
  refusal has its own message. A third Verifier pass on `ff82b8f`: PASS, no findings in the diff.
  Every fix in both rounds was red first, and a mutation of each turned its test red.
- **Known limits:** `on` with `skills` linked back into the Claude Code folder creates
  `skills/<slug>/` through the link before it is refused, then removes it again (the disk ends as
  it began); the CLI reads `HOME` two ways since PB6 landed beside it (an empty `HOME` is refused
  by `on`, `off`, `status` and `forget` but not by `save`), for a later cleanup; `off` refuses rather than reports when the user replaced a recorded folder with
  a symlink; a dangling-symlink `CLAUDE.md` and `pack --out` under a missing folder give the
  system's own error. The installed skill still calls the Python `similar` and `record` commands;
  a later slice moves it to `persona-builder`.
- **Not verified:** that a real Claude Code session loads the import and the skill (owed to the
  first attended run, PB8), and a real claude.ai Project built from the pack.

## PB6: saving, to an existing repo, a private GitHub repo, or this Mac only (2026-10-24, lane: V1)

- **What:** a new crate, `builder/save` (`persona_builder_save`), because the core library keeps
  to the filesystem. It holds every sentence a person sees while saving (`text`), a `Secret` type
  that hides a token from `Debug` and zeroes it on drop, GitHub's device-flow sign-in with the
  granted-scope check, creating a repo private and reading it back as private, GitHub's address
  rules, the token store in the macOS Keychain, git plumbing that commits an assistant's folder
  without touching anyone's work tree, the saved choice in `<state>/save.json`, and the flow
  (`detect`, `options`, `choose_*`, `save_now`). The CLI gains `persona-builder save options |
  sign-in | sign-out | choose (local | here | github) | push`. Brief: `plans/briefs/PB6-saving.md`.
- **Who wrote it:** Codex, in separate test and implementation passes for each half; Claude wrote
  the brief, the person-facing texts and the docs, and reviewed every test and line.
- **Decisions made at pickup:** the network, git and Keychain code is a crate of its own, so core's
  "filesystem only" rule stays true. Sign-in is an OAuth app's device flow with the `repo` scope,
  the only scope that can make a private repo; the client ID is unset until V-Q1 is answered, and
  sign-in says it is not set up. A save to a person's own repo goes to a `persona/<slug>` branch
  of its own (the guided build's step 14 also saves to a branch, `crew/<slug>`), built from a
  scratch index, so their index and work tree never change; if that branch is checked out
  anywhere, the save is refused rather than moving it. The GitHub backup is a bare repo in the state folder, pushed with the
  token as an environment header scoped to `https://github.com/`, the person's git config off.
  Every push address must read back private from GitHub's API before every push; any other host
  is refused, since nothing else can be confirmed. The privacy check is a seam: the CLI's `push`
  refuses with "can't run the privacy check yet" until PB2 plugs the Rust check in.
- **Dependency intake:** `ureq` 3.4.2 (rustls, no default features; MIT or Apache-2.0; the same
  pin Flightdeck uses), and `base64` 0.23.1, `libc` 0.2.191 and `zeroize` 1.9.1, which were
  already in ureq's tree. New in the lock: ureq's tree (rustls, ring, webpki-roots,
  rustls-pki-types, ureq-proto, http, httparse, percent-encoding, untrusted, subtle, log,
  getrandom, cc, utf8-zero). `ring` builds C and assembly through `cc` at build time. `cargo
  audit` is not installed, so no advisory scan was run.
- **Sources:** GitHub's docs on the device flow, OAuth scopes, the repos REST API and API
  versions, and actions/checkout's git auth header, all read 2026-10-24 and cited in the brief
  and the code.
- **Verified:** every test file went red before its code existed (part 1: 65 tests on stubs;
  part 2: 51 tests on stubs plus the review fixes' new files red on their assertions), then green:
  135 Rust tests in the two packages, and `bash scripts/ci-local.sh` passed. Mutation checks, each
  anchored, restored from a backup and confirmed with `cmp`, and each failing a named test, not a
  build: 26 in all (bearer only on API calls; both private fields; the exact host; the slow-down
  step; the exact `repo` scope; no redirects; the expiry stop; the device page's host; the
  Keychain alphabet; the read-back after create; the git config off for the backup repo, both
  variables; the credential helper off; the cleared environment; `private.json` skipped; links
  refused; the credential hidden in errors; `--no-gpg-sign`; the privacy check run; the remote
  check run; the backup's exact origin; every push URL on GitHub; a repo `detect` did not offer;
  the remote-name rule; the 0700 folder; a local choice sending nothing). Two missed at first; two
  tests were added, and both now fail when their line is removed. The live Keychain test (a throwaway
  `persona-builder.test` item) passed and left nothing behind. The CLI was driven by hand in a
  scratch home: the options with and without a repo around `~/.claude`, every refusal, and a
  `save.json` carrying `--upload-pack=…` as its remote refused before git ran. A build with an
  invented client ID reached github.com over rustls and turned GitHub's real `404 {"error":"Not
  Found"}` into the plain "sign-in didn't work" line.
- **Test harness, fixed on review:** on this Mac `python3` is a pyenv shim, which macOS will not
  run as a `#!` interpreter, so the git wrapper now resolves the real interpreter; APFS refuses
  non-UTF-8 file names, so that case is skipped where the filesystem refuses it; one test deleted
  the folder holding its own record. Codex stopped on that one rather than bend the code.
- **Gates:** `/security-review` (run as a sub-agent): no high-confidence findings; two low notes
  kept below. The Verifier (Fable) failed the first pass on one must-fix, that the token alphabet had
  no `_` and so would refuse real `gho_…` tokens. That was a misread: the alphabet's literal is
  `._~:+/=-`, whose second character is `_`. Realistic `gho_` fixtures now pin it. Her
  should-fixes, all fixed test-first:
  a save moved the person's `persona/<slug>` branch when it was checked out (now refused); a poll
  reply with status 400, as RFC 8628 sends, was treated as unexpected; a relative `state_dir` was
  accepted. Her second pass, on those fixes, passed with one should-fix, also fixed test-first: a
  400 reply carrying `access_token` was taken as the token; a token is now read only from a 200
  reply (one test, which fails when the status check is removed).
- **Known limits:** an existing state folder keeps its mode (only one Persona Builder creates gets
  0700), and `backup.git` takes the umask's modes inside it. The folder is committed whole except
  `private.json` and `.DS_Store`: `.gitignore` is not read, so PB2's privacy check must cover any
  other file kept there. Copies of the token outside `Secret` (form fields, the git header, the
  child's environment, visible to the same user while git runs) are not zeroed. The Keychain item
  can be read by any process of the same user through `/usr/bin/security`. A lost `backup.git` on
  a second Mac makes the next push a non-fast-forward, refused, with no recovery yet; a git failure
  after GitHub made the repo leaves the repo, so a retry under the same name is refused. A file swapped for a link between listing and hashing would be read through the link
  (same-user only). The person's own `pre-push` hook runs on a save to their repo, with Persona
  Builder's cleared environment. A non-GitHub remote cannot be used at all. The check that the
  `persona/<slug>` branch is not checked out runs before the branch moves, so a checkout in
  between still moves it (same-user only). A worktree whose folder was deleted but not pruned
  still counts as having the branch checked out, so the save is refused until `git worktree prune`
  runs; the message does not say so yet.
- **Not verified:** a real sign-in, repo creation and push (they need V-Q1's client ID and PB2's
  privacy check: PB6.1, card `51dkJ0YE`, an attended walk); Linux (the Keychain is macOS only).

## PB1: the member format in Rust, the neutral base, one field pack (2026-10-24, lane: V1)

- **What:** `builder/core` reads and writes an assistant's files the way the Python tooling does:
  `member.json` with `private.json` laid over (`member`), JSON written byte for byte as Python's
  `json.dumps(indent=2)` (`json`), a new `crew/<slug>/` folder filled from the template as
  `install.sh` fills it, without a kit, and removed again if filling it fails (`crew`), the dial in `autonomy.md` (`autonomy`) and field
  packs (`fields`). The CLI gains `persona-builder member show <member.json>`. The template's
  `IDENTITY.md` and `autonomy.md` are rewritten in plain words, keeping every dial key and its
  state; `crew/_fields/general.md` is the first field pack. Brief:
  `plans/briefs/PB1-member-format.md`.
- **Who wrote it:** Codex, from the brief; Claude reviewed it and wrote the user-facing text.
- **Dependency intake:** `serde` 1 (derive) and `serde_json` 1 (`preserve_order`), both MIT or
  Apache-2.0 and the standard Rust JSON pair. They add `serde_core`, `serde_derive`, `itoa`,
  `memchr`, `zmij` (serde_json's float formatter, same author), and `indexmap` with `hashbrown`,
  `equivalent` and `foldhash`. None of them touches the network, files or processes. No
  `cargo audit` scan was run because it is not installed.
- **Verified:** every test went red on its assertion first. The parity tests run the real Python:
  Rust's `read_member` matches `crew_decisions.py`'s byte for byte on three invented members and
  gives the same error on two invalid ones. `new_member` matches `install.sh --no-history` file for
  file and byte for byte on four invented cases, one of them non-ASCII. Five mutations each turned
  their test red: the ASCII escaping, the private-filter join, the placeholder order, the skipped
  `README.md` and the cleanup on failure. `bash scripts/ci-local.sh` passed with all Rust steps; it
  sets `PERSONA_BUILDER_REQUIRE_PARITY=1`, so a missing `python3`, `git` or `bash` fails the run
  instead of skipping the parity tests.
- **Gates:** `/security-review` found three low issues; the two cheap ones are fixed (the target
  folder is created with `create_dir`, and entry types come from `file_type()`). The Verifier
  (Fable) found that parity holds for configs in the template's shape but not beyond it. Fixed: a
  nested `member.json` is now copied unfilled, as `install.sh` does, and a non-string filter in
  `member.json` is refused instead of being replaced. Two `IDENTITY.md` sentences overclaimed: one
  said a change is kept only once approved (that step comes in PB4), and one promised no backup.
  Both now say only what is true today.
- **A miss caught by the gate:** the first `autonomy.md` text said "passwords", which the
  template's own secret filter flags, so the privacy-check tests failed. It now says "logins".
- **Known limits (documented in the code):** the writer puts keys in the struct's order with
  unknown keys last, drops `null` optional fields and empty codebook lists, and reads numbers as
  `f64` or `i64`. Python keeps all of these as they were. `slugify` matches `install.sh` under
  `LC_ALL=C`; in a UTF-8 locale `tr` may lowercase some non-ASCII letters differently. Rust keeps
  CRLF line endings and does not copy a file's executable bit, while `install.sh` normalizes the
  first and keeps the second. The template has none of these cases.
- **Not verified:** a kit (`install.sh --kit`), which `new_member` does not cover yet.

## PB0: the Rust workspace and its checks (2026-10-23, lane: V2)

- **What:** a virtual Cargo workspace at the root (edition 2024, stable, no toolchain file) with
  `builder/core` (package `persona-builder`, library `persona_builder`, one `VERSION` constant) and
  `builder/cli` (binary `persona-builder`, clap derive, `--version` and `--help` only).
  `scripts/ci-local.sh` runs `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D
  warnings` and `cargo test --locked` after the existing steps, and prints a skip line when `cargo`
  is missing. `.ai/PROJECT.md`, `README.md` and `CONTRIBUTING.md` name the new folders and the Rust
  requirement. `target/` was already ignored. Brief: `plans/briefs/PB0-rust-workspace.md`.
- **Who wrote it:** Claude, directly. Codex was at a hard usage limit (until 2026-10-29), so the
  brief was implemented by hand at the same bar.
- **Dependency intake:** `clap` 4.6 with `derive` (MIT or Apache-2.0, the standard Rust argument
  parser); the lock adds only clap's own tree (anstream, anstyle, clap_lex, heck, strsim, syn,
  proc-macro2, quote, windows-sys on Windows). No network, file or process access of its own.
  `cargo audit` is not installed here, so no advisory scan was run.
- **Verified:** red first (`builder/cli/tests/version.rs` failed on its assertion against an empty
  `main`), then green; a mutation (core `VERSION` set to `9.9.9`) turned it red and was restored with
  `cmp`. `bash scripts/ci-local.sh` passed with cargo on `PATH` (all three Rust steps ran) and with
  `~/.cargo/bin` removed from `PATH` (it printed the skip line and passed).
- **Not verified:** a Linux or Windows build; a contributor machine with an older stable Rust than
  1.98 (edition 2024 needs 1.85 or newer).
- **Landed by V1 (2026-10-24):** rebased onto `main` (one README table conflict, both rows kept),
  re-authored to the project's noreply identity, and pushed to `main` as a fast-forward so the
  committer stays noreply too. `bash scripts/ci-local.sh` passed again with and without `cargo` on
  `PATH`.

## PB4.0: the growth loop spec (2026-10-23)

- **What landed:** `docs/spec/growth-loop.md`, five JSON Schemas and five invented examples in
  `docs/spec/growth-loop/`, a standard-library validator for exactly the keywords the schemas use
  (`tests/schema_subset.py`, which refuses any other keyword anywhere in a schema), and
  `tests/growth_loop_spec_test.py`, wired into `scripts/ci-local.sh`. Brief:
  `plans/briefs/PB4.0-growth-loop-spec.md`.
- **Who built it:** implemented directly from the brief; the usual implementer was at a usage limit.
- **Decisions made at pickup:** no new dependency (a small validator instead of `jsonschema`, so the
  kit still needs only Python and shellcheck); `additionalProperties: false` everywhere, so any shape
  change is a new version; the file-path pattern avoids lookaround so a Rust implementation can compile
  it; a case's status changes by appending the whole case again (last line wins).
- **Review:** an independent review passed it with should-fixes, all applied: rule 3 now requires the
  results to cover every case the proposal names (an omitted new case can no longer pass), versioning
  matches the closed schemas, rejected proposals get no measurement, a stale `base` is never applied,
  and the doc lists the checks the schemas cannot make. Security review: no findings.
- **Verified:** red first (validator assertions failed, spec files missing), then green; seven mutation
  checks each failed the test and were restored (`cmp`); the reference `jsonschema` 4.x library, in a
  throwaway environment, agreed on all five schemas and examples and on the path probes;
  `bash scripts/ci-local.sh` green.
- **Not verified:** the patterns under a Rust or JavaScript regex engine (they use only portable
  syntax; PB4 will run them in Rust).
