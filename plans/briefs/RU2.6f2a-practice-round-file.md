# RU2.6f2a: a practice round lives in a private file, and the voice command line shows, answers and keeps it

V1 wrote this brief on 2026-12-03 from the card and plan RU's step RU2.6. It is decision-complete: build exactly
this, nothing more. No model call and no schedule here: RU2.6f2b makes the weekly tick draft rounds, and RU2.6f3 adds
the page. This slice gives them the file, the rules and the command.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`. Skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md` (every user-facing sentence),
`~/.codex/skills/security-and-hardening/SKILL.md`.

## Where things stand on `main` (read 2026-12-03, `origin/main` `2b78f1f1`)

- A practice round today is run by a member repo's own script, outside Voice. It picks up to five kinds of decision
  the assistant gets wrong most often from `decisions.md`, has Voice draft one practice question per kind
  (`voice interview draft --kind K … --per-kind 1 --replace`, which writes `interview-practice-questions.json` in the
  private folder through `voice_build::interview` with `Form::Practice`), asks the person, and keeps each answer as a
  test with `voice keep --signal <file>` holding `{"kind": "pick" | "instruction", "area": <kind>, "situation":
  <question>, "wanted": <answer>, "source": "practice-round"}`: a pick keeps the option's label, plus `": "` and its
  description when it has one; own words keep the words, cut to 2,000 characters. It records which questions were kept
  and which `keep` refused, so a re-run never keeps one twice.
- The script picks kinds from two tables in `decisions.md` (cells stripped of `*` and backticks):
  - `| Category | High | Medium | Low | Live |` (the backtest's calibration table, `voice_build::draft::calibration_rows`;
    a cell is `hits/n` or `—`; Live is `yes` or `no`). A **near miss** is a row whose High cell is `h/n` with
    `n >= 5` and `(h + 1) * 10 >= n * 9`, and which is not live.
  - `| Category | Questions | … | Own words | … |` (`voice_steps::labels::tally_markdown`). A row counts when Questions
    and Own words are whole numbers with Questions `>= 5` and Own words `>= 1`; it is ranked by Own words / Questions,
    highest first.
  - Result: near misses in table order, then the own-words rows by that share (ties keep table order), no repeats,
    never `other`, only names matching `^[a-z0-9]+(?:-[a-z0-9]+)*$`, at most five.
- RU2.6a's waiting change (`builder/grow/src/waiting.rs`) is the pattern to copy: a private file in the growth folder,
  read with `read_private_strict_at_max` (link, non-regular, mode, owner and size each refused with its own sentence),
  written with `write_private_at`, one answer, the answer taken back when what follows it fails, and `voice growth
  show|answer` in `builder/cli/src/growth.rs`. `keep::keep_locked` (`builder/grow/src/keep.rs`) keeps a signal while
  the caller holds the state lock; it makes no model call.

## Decisions (settled; don't revisit)

### 1. `builder/grow/src/practice.rs` (new, `pub mod practice` in `lib.rs`)

- `pub fn kinds(decisions: &str) -> Vec<String>`: the script's rule above, with one fix: a row is live when its Live
  cell is `yes` or `live` (case-insensitive). The script only knew `live`; Voice writes `yes`.
- The file is `practice-round.json` in the growth folder, at most 64 KiB, schema `voice.practice-round/v1`:

  ```rust
  #[serde(deny_unknown_fields)] pub struct Round {
      pub schema: String, pub round: String, pub member: String, pub drafted: String,
      pub questions: Vec<Question>,            // 1 to 5
      pub answer: Option<RoundAnswer>,
      pub kept: Vec<u8>, pub refused: Vec<u8>, // question numbers, each at most once across both
      pub closed: Option<String>,              // the UTC stamp it was kept at
  }
  #[serde(deny_unknown_fields)] pub struct Question { pub n: u8, pub kind: String, pub question: String, pub options: Vec<Choice> } // n = 1.., 2 to 4 options
  #[serde(deny_unknown_fields)] pub struct Choice { pub label: String, pub description: String }
  #[serde(deny_unknown_fields)] pub struct RoundAnswer { pub via: waiting::Via, pub at: String,
      pub picks: BTreeMap<u8, char>, pub words: BTreeMap<u8, String> }   // 'a'.. ; a number in both is refused
  ```
  The round id is `practice-<YYYY-MM-DD>` from `drafted`. `member` must equal the store's slug. Read it the way
  `waiting.rs` `read` does, with its own sentences in `voice_grow::text` (reuse the waiting sentences' wording style:
  say what is wrong and that Voice left the file as it is).
- `pub fn open(store, drafted: &serde_json::Map<String, Value>, kinds: &[String], now: &str) -> Result<Round>`:
  takes the practice questions file's object (`{"questions": [{"n", "header", "question", "options": [{"label",
  "description"?}]}]}`, as `interview::check` returns it), requires one question per kind with `header` equal to that
  kind, question at most 400 characters, labels at most 100, descriptions at most 300, no control or format
  character, and writes the round under the state lock. Refuse (one plain sentence) while a round is not closed.
- `pub fn read(store) -> Result<Option<Round>>` and `pub fn waiting(store) -> Result<Option<Round>>` (not closed).
- `pub fn answer(store, round: &str, picks, words, via, now) -> Result<Round>`: under the state lock; refuses a
  missing, closed, other-round or already-answered file; every number must be a question of the round, every pick a
  letter within its options, every text trimmed, not empty, at most 2,000 characters, no control or format character
  except newline and tab; at least one answer. Writes the answer, then keeps (next point) in the same lock; if keeping
  fails with an error other than `keep` refusing one answer, write the file back as it was before the answer and
  return the error.
- `pub fn keep_answers_locked(store, member, filters, now) -> Result<Kept>` (and `keep_answers` taking the lock):
  for an answered, not-closed round, for each answered question not in `kept` or `refused`, build the signal above and
  call `keep::keep_locked`; `Ok` adds it to `kept`, `Err(Error::Invalid(_))` adds it to `refused`, any other error is
  returned. Write the file after each question, so a crash never keeps one twice. When every answered question is in
  one of the lists, set `closed` to `now`. `Kept { kept: usize, refused: usize, unanswered: usize }`.

### 2. The command line (`builder/cli/src/growth.rs`)

- `voice growth show <member_dir>` keeps its output and, when a round waits, prints after it: one heading line with the
  round's date, each question as `Q<n> <question> (<kind>)` and its options as `a) <label>: <description>` (no colon
  part when the description is empty), then the command to answer. Print file text through `text::waiting_shown`.
- New: `voice growth practice <MEMBER_DIR> <ROUND> --answers-file <FILE>`, the file read as `read_answer_note` reads
  a note (`NAME` or `FOLDER/NAME` in the private folder, at most 16 KiB, an object) holding
  `{"picks": {"1": "a"}, "words": {"2": "…"}}` (both optional, `deny_unknown_fields`). It answers with
  `Via::Command`, keeps, and prints one sentence: how many answers became tests, how many Voice refused, how many
  questions had no answer. Exit 1 on any refusal, with the sentence on stderr.

## Tests first (red, then green)

`builder/grow/tests/practice.rs`, invented assistant (reuse `tests/common` helpers the waiting tests use):
`kinds` on invented tables (near-miss edge `h/n` at the 90 % line, `n < 5`, live `yes` and `live`, own-words order and
ties, `other` and bad names dropped, cap of five, cells with `*` and backticks); `open` refuses a second open round, a
question set that doesn't match the kinds, over-long text and control characters; the strict read refuses a link,
mode 0640, another round id, an unknown field, over 64 KiB, each with the file unchanged; `answer` refuses a closed,
answered or other round, a letter beyond the options, a number not in the round, empty or over-long words, a number in
both maps; keeping keeps picks and words as the right signals (read the cases back), records `kept`, closes the round,
and a second `keep_answers` keeps nothing; a refused answer lands in `refused` and the rest are kept.
`builder/cli/tests/growth.rs`: `growth show` prints a waiting round; `growth practice` answers and keeps from a file,
refuses a link and a file outside the private folder. Run one mutation per rule and see a test fail.

## Never

- No model call, no network, no new dependency, no change to the waiting change, the weekly tick or the app (Tauri).
- No Flightdeck term, no real person, no fixed path.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow -p voice-cli -- --test-threads=2` green (some CLI tests bind sockets and may fail in
your sandbox: say which). Don't commit; the runner commits.
