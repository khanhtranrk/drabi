# Wine Worker Handshake and Recovery Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bound managed Wine worker startup before readiness and provide actionable, rate-limited wineserver recovery guidance without releasing ownership before confirmed shutdown.

**Architecture:** Keep the existing Wine worker and pipe handshake. Poll worker readiness and exit status under a 30-second deadline; on timeout, terminate and reap the worker while the frontend still owns its leases. Keep wineserver retries indefinite, but rate-limit clear diagnostics that identify what failed and how to recover safely.

**Tech Stack:** Rust, libc pipe/poll/signal APIs, Cargo unit and CLI integration tests.

**Spec:** `docs/superpowers/specs/2026-12-07-wine-worker-handshake-and-recovery-design.md`

## Global Constraints

- The pre-ready timeout is 30 seconds; worker readiness occurs after signal-handler installation and before any Wine control or launcher starts.
- Keep prefix and runner leases until the worker has exited or successful identity-verified `wineserver -w` confirms runtime shutdown.
- Wineserver failures and timeouts retry indefinitely; no failure or timeout proves shutdown.
- Never invoke `wineserver -k` for normal cleanup.
- UMU/Proton launch and wait behavior remains unchanged.

## Review Focus

- Worker exits before sending readiness: parent returns a useful error and does not block waiting on a dead worker.
- Worker remains alive but never sends readiness: parent times out, terminates/reaps it, and holds leases until reaped.
- Shutdown signal arrives before readiness: frontend retains the request and forwards only after worker handlers are installed.
- Wineserver cleanup repeatedly fails: diagnostic is actionable and rate-limited, while the session and prefix lease remain active.
- Wineserver later recovers: only successful `-w` and identity verification finish the lifecycle and permit hooks/lease release.

---

### Task 1: Bound the Wine Worker Readiness Handshake

**Files:**
- Modify: `src/lifecycle.rs`
- Test: `src/lifecycle.rs` unit tests
- Test: `tests/cli.rs` existing managed signal lifecycle regression

**Interfaces:**
- Produces: `await_wine_worker_ready(child: &mut Child, reader: &mut File, timeout: Duration) -> Result<()>`; returns only after one readiness byte, reports early child exit, and on timeout kills and reaps the worker before returning an error.
- Consumes: `run_wine_managed()` existing child process, readiness reader, and transferred leases.

- [x] **Step 1: Add a failing worker-exit regression** that runs `run_wine_managed()` with the test executable as the worker and asserts the returned error reports the worker's pre-ready exit status.
- [x] **Step 2: Run the focused regression and verify failure.** Run `cargo test --locked --bin drabi await_wine_worker_ready`; expected: assertion fails because the existing handshake reports only a generic pipe-read error.
- [x] **Step 3: Add readiness helper tests** for early worker exit and a worker that remains alive without writing until the short test deadline; assert timeout kills and reaps it. The CLI signal regression exercises the ready path.
- [x] **Step 4: Run the new helper tests against the existing helper behavior and verify timeout failure.** Run `cargo test --locked --bin drabi await_wine_worker_ready`; expected: the timeout assertion fails because the helper has no deadline yet.
- [x] **Step 5: Implement readiness polling in `src/lifecycle.rs`.** Use a 30-second production deadline; retain the frontend's leases until timeout handling has killed and reaped the pre-ready worker. Preserve parent-captured signals and forward them only after readiness.
- [x] **Step 6: Run focused unit and signal tests.** Run `cargo test --locked --bin drabi await_wine_worker_ready` and `cargo test --locked --test cli managed_wine_signal_during_pre_launch_keeps_prefix_lease`; expected: all pass and signal exit still waits for wineserver shutdown.
- [x] **Step 7: Commit the handshake behavior and tests** as `fix: bound managed Wine worker readiness`.

### Task 2: Make Persistent Wineserver Failures Actionable

**Files:**
- Modify: `src/lifecycle.rs`
- Test: `tests/cli.rs` wineserver failure lifecycle tests

**Interfaces:**
- Produces: lifecycle-local retry diagnostics that print on the first failure and then no more often than every 30 seconds, including selected wineserver path, leased prefix, failed control, error, and safe recovery guidance.
- Consumes: existing `wait_wine_with_timeout()` retry loops and the identity-bound `PrefixIdentity`.

- [x] **Step 1: Extend the CLI failure test** to trigger at least three consecutive reset failures before recovery; capture stderr and assert one initial notice, safe recovery instructions, a conflicting prefix operation fails while the session is retained, and successful shutdown eventually releases the lease.
- [x] **Step 2: Run the focused test and verify failure.** Run `cargo test --locked --test cli wineserver_control_failure_does_not_complete_the_session`; expected: it fails because diagnostics are generic and repeated per attempt.
- [x] **Step 3: Implement retry diagnostics in `src/lifecycle.rs`.** Preserve indefinite retries and current shutdown criteria; replace per-attempt stderr spam with the documented immediate/periodic notice.
- [x] **Step 4: Run focused recovery tests.** Run `cargo test --locked --test cli wineserver_`; expected: all pass, including existing recovery and lease-retention cases.
- [x] **Step 5: Commit the retry diagnostics and tests** as `fix: explain Wine server recovery retries`.

### Task 3: Document and Verify the Lifecycle Guarantees

**Files:**
- Modify: `docs/user-guide.md`
- Modify: `docs/context.md`
- Modify: `docs/decisions/0003-wait-for-managed-wine-lifecycle.md`
- Add: `docs/superpowers/specs/2026-12-07-wine-worker-handshake-and-recovery-design.md`
- Add: `docs/superpowers/plans/2026-12-07-wine-worker-handshake-and-recovery.md`
- Modify: `graphify-out/` generated tracked outputs

- [x] **Step 1: Update lifecycle documentation** with the 30-second pre-ready timeout, signal ordering, retry notice behavior, and safe recovery instructions; state that runtime failures remain fail-closed and UMU/Proton is unchanged.
- [x] **Step 2: Run complete checks.** Run `cargo fmt --all -- --check`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `python3 tests/distribution.py`, and `graphify update .`; expected: all checks pass and graph reflects source changes.
- [x] **Step 3: Review and commit documentation plus generated graph outputs.** Confirm only the approved scope is changed, retain unrelated pre-existing untracked files, and use an English `docs:` message including the required co-author trailer.
