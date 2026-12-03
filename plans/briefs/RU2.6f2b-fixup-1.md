# RU2.6f2b fix-up 1: open a practice round under the session's lock

Found by the runner, running `builder/api/tests/review.rs` (Codex's sandbox can't bind the sockets those tests need):
`practice_opens_questions_in_the_order_the_model_drafted` fails. `review::practice_draft_in` opens a `Session`,
which holds the assistant's state lock, and then calls `practice::open`, which takes `store.lock()` again and refuses
with "Voice is already working on this assistant in another window…" (mapped to `GROWTH_DAMAGED`). The change draft
avoids this the same way `practice::keep_answers_locked` does: a `_locked` variant for callers that hold the lock.

- In `builder/grow/src/practice.rs`, split `open` like `keep_answers` / `keep_answers_locked`: `pub fn open(..)` takes
  `store.lock()?` and calls a new `pub fn open_locked(store, drafted, kinds, now) -> Result<Round>`, documented
  `/// The caller holds the assistant's state lock.`, which holds today's body after the lock (the waiting check, the
  copy, every check, the write) unchanged. No check changes.
- In `builder/api/src/review.rs` `practice_draft_in`, call `practice::open_locked` instead of `practice::open`, with a
  one-line comment that the session holds the state lock.
- No test changes are needed: the failing review test is the red. Don't run the review suite (your sandbox can't);
  run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
  `cargo test --locked -p voice-grow --test practice -- --test-threads=2`. Don't commit.
