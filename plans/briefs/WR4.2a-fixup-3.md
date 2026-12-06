# WR4.2a fix-up 3: row actions wait for Refresh too

Applies on top of `lane-v1/WR4.2a` at `950f786a`; every rule in the earlier WR4.2a briefs still holds. From the repeat
Verifier on `950f786a` (PASS-WITH-SHOULD-FIX).

1. **While Refresh is reading, no row action starts (should-fix).** In `builder/ui/src/screens/Flights.vue`, pass
   `:busy="loading || activeRequests > 0"` to each `HeldRow`. Red test first in `Flights.test.ts`: hold the
   `flightsHeld` promise of a Refresh back (a `deferred`), then check that the row's *Open*, *Approve* and *Decline*
   buttons are disabled and that clicking *Decline* calls `flightsDecline` zero times; resolve it and the buttons are
   enabled again. Mutation: dropping `loading ||` turns it red (`cp` backup, `cmp` restore).
2. **A test that a failed Open stays in the row (Verifier note).** In `Flights.test.ts`, a failed `flightsHeldItem`
   shows its sentence inside `[data-held-row]` and not in a page-level `role="alert"` outside the row. No code change.

Verify: `pnpm -C builder/ui exec vitest run src/screens/Flights.test.ts src/VoiceApp.test.ts --maxWorkers=1` and
`pnpm -C builder/ui exec vue-tsc --noEmit`, if your sandbox allows them. One commit, message in a file,
`ui: WR4.2a fix-up 3, … (written by Codex; lane: V1)`, no AI trailers; if git writes are refused, leave it uncommitted.
