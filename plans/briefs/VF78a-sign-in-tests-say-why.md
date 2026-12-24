# VF78a: the sign-in tests say why they failed

Lane V, test-only. One file: `builder/api/tests/claude_sign_in.rs`. Change nothing else.

## Why

`already_signed_in_never_starts_login_and_releases_the_slot` failed once in a full gate at `assert!(answer.ready)`, which
prints no reason, though the status holds one. The cause turned out to be a child inheriting another run's pipe; VF78b
fixes that. This slice makes the next such failure say what Voice said.

## The change (exactly this)

1. Every `assert!` on a `ClaudeStatus`'s `ready`, `can_sign_in` or `can_sign_in_with_subscription`, true or negated, prints
   the whole status when it fails. The type derives `Debug`, so: `assert!(answer.ready, "{answer:?}");`.
2. Where the status is not bound to a name yet, as in `assert!(stub.sign_in(&state).ready);`, bind it first:
   `let answer = stub.sign_in(&state);`, then assert as above. Call it `status` where the test already has an `answer` still in
   use. The call must run exactly as often as before.
3. Leave alone: every `assert_eq!`; assertions on files, times and `runs()`; every stub; every wait. No helper, no macro, no
   retry, and no condition changes.

## Check

From the worktree root, both green:

```
cargo fmt --check
cargo test --locked -p voice-api --test claude_sign_in
cargo test --locked -p voice-api --test claude_sign_in --features claude-subscription
cargo clippy --locked -p voice-api --all-targets --features claude-subscription -- -D warnings
```

`rg -n 'assert!\(!?[^"]*\.(ready|can_sign_in|can_sign_in_with_subscription)\);' builder/api/tests/claude_sign_in.rs` prints
nothing.

Do not commit; the reviewer commits.
