# VF75: the key-save test waits for its stub as long as the other sign-in tests

Lane V, test-only. One file: `builder/api/tests/claude_sign_in.rs`. Change nothing else.

## Why

`key_save_is_refused_while_signing_in` waits at most 3 seconds for its stub `claude` to touch
`status-started`, then asserts the file exists. On a heavily loaded Mac the stub's shell had not
started within 3 seconds, and the full gate went red at that assertion. VF16 already gave every other
wait on a stub start in this file the constant `STUB_START` (30 seconds, defined near the top of the
file). That constant is only a ceiling: the loop returns as soon as the file appears, so a passing
run is no slower.

## The change (exactly this)

1. In `key_save_is_refused_while_signing_in`, the polling loop reads
   `begun.elapsed() < Duration::from_secs(3)`. Replace `Duration::from_secs(3)` with `STUB_START`.
   Run `cargo fmt` on the crate if the line now fits differently.
2. Give the assertion right after that loop a message, as the other start waits in the file do:
   `assert!(stub.0.join("status-started").exists(), "status did not start");`
3. Change nothing else. In particular, do not touch:
   - the `Duration::from_secs(1)` checks that assert something returned at once (`begun.elapsed() <
     Duration::from_secs(1)`): they assert speed, they do not wait on a stub;
   - any `sleep` inside a stub's shell script;
   - `STUB_START`'s value.

## Check

From the worktree root:

```
cargo fmt --check
cargo test --locked -p voice-api --test claude_sign_in
```

Both must pass. Do not commit; the reviewer commits.
