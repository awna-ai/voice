# VF62: an unattended monthly backtest makes a bounded number of model calls

Lane V, runner V1, 2026-12-06. Card `LvskMYsv`. Written by Claude for Codex.

## Why

Since RU2.6f1, Voice's weekly tick (`builder/api/src/weekly.rs` `decide`) runs the monthly backtest with
nobody watching, through `builder/api/src/review.rs` `backtest_refresh_in`, which calls
`voice_grow::backtest::backtest` (`builder/grow/src/backtest.rs`). The backtest answers every new test
since the last kept change (`since_kept`), in batches of about 40 (`voice_build::build::BATCH`), with one
answer call per batch, and then grades the rubric tests in batches of about 40 (`apply::grade_answers`).
When the person never keeps a change, the test list keeps growing, so the number of model calls has no
upper bound. With a subscription sign-in only the per-call cap applies (`builder/agent/src/ledger.rs`
`Cap::for_sign_in`), so nothing bounds the total.

## The decision (settled at pickup; do not reopen)

**Limit the unattended backtest to the newest tests.** Do not skip it. The weekly tick backtests on at
most the newest `UNATTENDED_MOST = 120` tests since the last kept change (three batches of 40: at most
three answer calls and at most three grading calls, plus the existing retry on a misfit reply). The
command line's `voice refresh backtest` stays exactly as it is: it still backtests every test since the
last kept change.

## What to change

1. `builder/grow/src/backtest.rs`
   - Add, next to `MOST_NAMED`:
     ```rust
     /// The most tests an unattended backtest (Voice's weekly tick) answers: the newest ones since the
     /// last kept change. Three batches of about 40, so at most three answer calls and three grading
     /// calls, however long the person goes without keeping a change.
     pub const UNATTENDED_MOST: usize = 3 * voice_build::build::BATCH;
     ```
     and a compile-time check that it is at least `MIN_HELD`
     (`const _: () = assert!(UNATTENDED_MOST >= MIN_HELD);`), so a capped run can never turn into
     `TooFew` because of the cap.
   - Add one parameter to `pub fn backtest(...)`: `newest: Option<usize>`, placed right after `now: &str`
     and before `progress`. `None` means every test since the last kept change (today's behaviour).
     `Some(n)` means only the newest `n` of them.
   - Apply it right after `let tests = since_kept(store)?;`: when `Some(n)` and `tests.len() > n`, keep
     the last `n` (the list is oldest first, so drain the front; the order stays oldest first). Everything
     after that line (the `TooFew` check, the area check, the longest-words check, the batches, the
     grading, the Calibration words with their first and last day, the named tests) works on the capped
     list, unchanged. Do not change `since_kept` itself.
   - No new user-facing sentence. The Calibration line already says how many tests and which days, which
     stays true for the capped list.
2. `builder/api/src/review.rs` `backtest_refresh_in`: pass `Some(backtest::UNATTENDED_MOST)`. It is only
   called by the weekly tick (`weekly.rs` `run_due`); say so in a one-line comment at the call.
3. `builder/cli/src/main.rs` (the `voice refresh backtest` call, near line 2420): pass `None`.
4. `builder/grow/tests/backtest.rs`: the existing `Setup::backtest` helper passes `None`. Add a
   `backtest_newest(&self, n: usize)` helper (or a parameter) for the new tests.

## Tests first (red, then green)

Write these before the code change, run them, and see them fail on their assertion (a compile error for
the missing parameter is not a red; add the parameter with `let _ = newest;` first if you need it to
compile, then see the assertion fail, then implement).

In `builder/grow/tests/backtest.rs`, with the existing `Setup` and its stub
(`tests/fixtures/backtest_stub.py`, which writes each call's prompt to `stub/stdin<n>`):

1. **The cap answers only the newest tests.** Keep 135 invented tests since the last kept change, spread
   over several days so the timestamps stay valid (`keep_tests` writes `T10:{i:02}:00Z`, so use at most 45
   per day: for example 45 on each of three days). Run the backtest with `Some(120)`.
   - The answer calls together name exactly the newest 120 test ids, and none of the oldest 15 (read the
     `stdin<n>` files whose prompt starts `Answer each test`, parse each JSON line with an `id`).
   - There are exactly 3 answer calls.
   - The drafted change's Calibration section counts 120 tests.
2. **No cap answers every test.** The same 135 tests with `None`: the answer calls name all 135 ids
   (4 answer calls).
3. **A list under the cap is unchanged.** 60 tests with `Some(120)`: all 60 are answered, exactly as with
   `None` (compare the drafted change's `changes` from both runs on two fresh `Setup`s).

Keep every existing test in `builder/grow/tests/backtest.rs`, `builder/api/tests/weekly.rs` and
`builder/cli/tests/refresh.rs` passing without loosening any assertion.

Do one mutation check yourself on the cap: change the drain to keep the *first* `n` instead of the last
`n` (back the file up with `cp`, restore with `cp`, compare with `cmp`; never `git checkout --`), and show
that test 1 goes red. Report it.

## Rules

- Invented data only. No real person's name, handle or words in any file (this repo is public: read
  `AGENTS.md`). No fixed paths.
- Match the surrounding style: doc comments in full sentences, no new dependencies, no `unwrap` in
  non-test code.
- Skills: read `~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/code-quality/SKILL.md` first.
- Run, and report the exact result lines of:
  - `cargo fmt --check`
  - `cargo test --locked -p voice-grow --test backtest`
  - `cargo test --locked -p voice-api --test weekly`
  - `cargo test --locked -p voice-cli --test refresh`
  - `cargo clippy --all-targets --locked -- -D warnings`

  Use `-j 2` on every cargo command (the machine is under load). If a package name differs, read it from
  the crate's `Cargo.toml`.
- Commit when green, with the message in a file (`git commit -F`), first line
  `grow: VF62, the weekly tick's backtest answers at most the newest 120 tests (written by Codex; lane: V1)`,
  and a short body saying why. Do not push.
