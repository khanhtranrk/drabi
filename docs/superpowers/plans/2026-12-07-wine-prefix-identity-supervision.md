# Wine Prefix Identity and Lifecycle Supervision Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep Wine operations bound to the leased prefix, make each wineserver control attempt bounded, and preserve ownership after the Drabi front end is killed.

**Architecture:** Extend `PrefixLease` to retain and validate its resolved identity. Route every managed Wine lifecycle wait through the existing Wine-specific `__wait-wine` worker, which owns cloned prefix/runner leases and survives front-end SIGKILL. Bound each wineserver command attempt, but retry fail-closed until `-w` succeeds for the same prefix identity.

**Tech Stack:** Rust, `std::process`, Unix `flock`, process groups/signals, Clap, isolated Cargo CLI tests.

**Spec:** `docs/superpowers/specs/2026-12-07-wine-prefix-identity-supervision-design.md`

## Global Constraints

- Every Wine command uses the selected runner's resolved `wineserver` and the lease-bound absolute `WINEPREFIX`.
- Every held prefix lease is verified against the prefix requested by its caller.
- A timeout only ends one control-command attempt; it never confirms Wine runtime shutdown.
- Keep prefix and runner leases until the bound prefix identity is valid and `wineserver -w` succeeds.
- Use a 30-second per-attempt limit for `-p`, `-p0`, and `-w`; keep the one-second delay after failed cleanup attempts.
- Do not use `wineserver -k` for normal cleanup.
- Keep hooks and playtime in the Drabi front end, after worker completion; after front-end SIGKILL those cannot run, but worker ownership persists.
- Do not change UMU/Proton launch, detached-wait, or prefix behavior.

## Review Focus

- A caller supplies the lease for prefix A while requesting prefix B: reject before invoking Wine or mutating either prefix (Task 1).
- A symlink alias is retargeted after lease acquisition: Wine and cleanup must continue using the bound path A, not the new target B (Task 2).
- The bound directory is replaced while a worker is active: detect device/inode drift and do not accept another prefix's `-w` result as shutdown (Task 2).
- The bound directory is replaced while startup `-p` is running: do not launch Wine or release worker ownership until the original identity is addressable again (Task 2; regression added during Task 5).
- A startup `-p` attempt times out: terminate only that command attempt and do not start Wine until a later `-p` succeeds (Task 4).
- A cleanup `-p0` or `-w` attempt times out: retain ownership and retry; only a successful `-w` for the bound prefix permits worker exit (Task 4).

---

### Task 1: Bind PrefixLease to a Resolved Identity

**Files:**
- Modify: `src/prefixes.rs`
- Test: unit tests in `src/prefixes.rs`

**Interfaces:**
- Add `PrefixIdentity` containing the normalized absolute path and optional `(device, inode)` for an existing directory.
- Extend `PrefixLease` to retain `PrefixIdentity` alongside the lock file.
- Add `PrefixLease::path(&self) -> &Path`.
- Add `PrefixLease::ensure_matches(&self, paths: &Paths, prefix: &Path) -> Result<()>`.
- Add `PrefixLease::verify(&self) -> Result<()>`.
- Add `PrefixLease::pin_created_identity(&mut self) -> Result<()>` for a prefix created while its lease is held.
- Keep `lease(paths, prefix) -> Result<PrefixLease>` and preserve stable lock naming for prefixes that do not yet exist.

- [ ] **Step 1: Write failing identity tests**

Add:
- `prefix_lease_rejects_mismatched_identity`: acquire A; assert matching A succeeds and B fails with a prefix-identity error.
- `prefix_lease_detects_replaced_directory`: acquire an existing directory; rename it and create another directory at the bound pathname; assert `verify()` fails.
- `prefix_lease_pins_canonical_path_after_alias_retarget`: acquire through a symlink to A; retarget the symlink to B; assert the lease path remains A and `ensure_matches(alias)` fails.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked prefix_lease_`

Expected: the new mismatched-identity and replacement tests fail before the identity is stored by `PrefixLease`.

- [ ] **Step 3: Store and validate prefix identity**

Implement `PrefixIdentity`, retain it in `PrefixLease`, return the bound absolute path from `path()`, and compare canonical path plus available device/inode in `ensure_matches()` and `verify()`. Record the created directory identity using `pin_created_identity()` without changing the lock identity chosen for an absent path.

- [ ] **Step 4: Verify lease identity tests**

Run: `cargo test --locked prefix_lease_`

Expected: all prefix lease unit tests pass, including the existing normalization, alias, and second-owner cases.

- [ ] **Step 5: Commit**

Commit as `fix: bind prefix leases to filesystem identity`.

### Task 2: Enforce the Lease at Every Wine Prefix Boundary

**Files:**
- Modify: `src/launch.rs`, `src/prefixes.rs`, `src/installation.rs`, `src/lifecycle.rs`
- Test: `tests/cli.rs`

**Interfaces:**
- `run_with_prefix_lease()` and `create_prefix_with_runtime_and_lease()` call `PrefixLease::ensure_matches()` before any prefix operation.
- Wine commands use `PrefixLease::path()` for `WINEPREFIX`.
- Wine launch, prefix tools, prefix creation, install, and uninstall verify identity before launch and before/after wineserver cleanup.
- `lifecycle::wait_wine_with_identity()` receives the acquired `PrefixIdentity`, validates it before and after each wineserver command, and retries without releasing ownership when identity has drifted.
- Prefix initialization calls `pin_created_identity()` after successful creation.

- [ ] **Step 1: Add failing lease-mismatch and drift tests**

Add `run_with_prefix_lease_rejects_a_different_prefix` to prove an installer/uninstaller cannot retain lease A while invoking Wine against B.

Add `managed_wine_cleanup_stays_on_leased_prefix_after_alias_retarget`: start Wine using an alias to prefix A, retarget the alias to B while the fake server is waiting, then assert cleanup keeps `WINEPREFIX` at A and the lease remains held until A's server marker is released.

Add `managed_wine_fails_closed_when_bound_prefix_is_replaced`: replace the bound directory while the worker is waiting, assert the worker does not accept cleanup against the replacement, restore the original directory, then allow confirmed shutdown.

Add `managed_wine_startup_prefix_drift_keeps_lease_until_identity_returns`: replace the bound directory while startup `-p` is blocked, assert the launcher does not start and a competing prefix operation is rejected, restore the original directory, then allow cleanup and verify the worker releases its lease only after `-w`.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked --bin drabi prefix_lease_ && cargo test --locked --test cli managed_wine_cleanup_stays_on_leased_prefix_after_alias_retarget && cargo test --locked --test cli managed_wine_fails_closed_when_bound_prefix_is_replaced`

Expected: mismatch is not rejected at the supplied-lease boundaries and Wine currently follows the mutable `WINEPREFIX` path.

- [ ] **Step 3: Validate and propagate the lease-bound path**

In `run_target()`, validate any supplied lease, acquire one when absent, and use the lease path for Wine environment and cleanup. In `prefixes::tool()`, use its acquired lease path and pass it to the Wine worker. In create/install/uninstall flows, validate the shared lease instead of ignoring it, use its bound path, and pin the created filesystem identity after initialization. Check identity before and after each Wineserver control result; a mismatch is an error that cannot be treated as shutdown.

- [ ] **Step 4: Verify prefix operation regressions**

Run: `cargo test --locked --bin drabi prefix_lease_ && cargo test --locked --test cli managed_wine_cleanup_stays_on_leased_prefix_after_alias_retarget && cargo test --locked --test cli managed_wine_fails_closed_when_bound_prefix_is_replaced && cargo test --locked --test cli wine_install_and_uninstall_reuse_the_prefix_lease`

Expected: all tests pass, and the mismatched lease fails before external commands or filesystem mutation.

- [ ] **Step 5: Commit**

Commit as `fix: keep Wine operations on the leased prefix`.

### Task 3: Make the Existing Wine Worker Own Managed Lifecycles

**Files:**
- Modify: `src/lifecycle.rs`, `src/main.rs`, `src/launch.rs`, `src/prefixes.rs`
- Test: `tests/cli.rs`

**Interfaces:**
- Add `lifecycle::run_wine_managed(command: &Command, wineserver: &Path, identity: PrefixIdentity, leases: Vec<File>, game_id: Option<&str>, interrupted: impl Fn() -> Option<i32>) -> Result<i32>`.
- Extend `wait_wine_detached(fds: &[i32], wineserver: &Path, identity: PrefixIdentity, argv: &[OsString], on_start: impl FnOnce()) -> Result<i32>` so detached Wine also validates the transferred identity.
- Extend hidden `__wait-wine` with an optional game ID; its worker calls `note_launch()` only after the Wine launcher starts.
- Transfer the `PrefixIdentity` path and optional device/inode token with the worker arguments; never reconstruct identity from `WINEPREFIX` after the lease is transferred.
- Keep `wait_wine()` as the worker-local lifecycle implementation.
- Managed parent and worker both retain lease descriptors until the worker confirms shutdown and the parent completes hooks/playtime.

- [ ] **Step 1: Add a SIGKILL ownership regression test**

Add `managed_wine_worker_holds_prefix_lease_after_frontend_sigkill`: start a managed Wine run, wait until the fake `wineserver -w` blocks, send SIGKILL only to the Drabi front-end PID, and verify a competing prefix operation is rejected while the server is active. Release the server marker and verify the prefix operation eventually succeeds.

Add a regression asserting ordinary managed signal handling still returns `128 + signal`, and hooks/playtime occur only after the worker finishes.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked managed_wine_worker_holds_prefix_lease_after_frontend_sigkill && cargo test --locked managed_wine_signal_ && cargo test --locked post_exit`

Expected: the SIGKILL case fails because the front end currently owns the only managed Wine prefix lease.

- [ ] **Step 3: Route managed Wine through `__wait-wine`**

Create a foreground worker invocation that transfers cloned prefix/runner lease descriptors, Wine argv/environment/current directory, wineserver path, and optional game ID. Have the parent wait for the worker and forward handled shutdown signals. Keep standard streams usable, playtime and hooks in the parent, and recent-launch recording in the worker's existing `on_start` point. Route all direct managed Wine `wait_wine()` call sites, including `run_target()`, Wine prefix tools, and `wineboot`, through this function. Do not change the UMU/Proton code path or detached return behavior.

- [ ] **Step 4: Verify managed and detached lifecycle behavior**

Run: `cargo test --locked managed_wine_worker_holds_prefix_lease_after_frontend_sigkill && cargo test --locked managed_wine_signal_ && cargo test --locked detached_wine && cargo test --locked session_supervisor`

Expected: all pass; managed worker retains the lease after front-end SIGKILL, while detached Wine, Proton, hooks, and signal behavior remain unchanged.

- [ ] **Step 5: Commit**

Commit as `fix: supervise managed Wine lifecycle independently`.

### Task 4: Bound Wineserver Control Attempts Without Weakening Fail-Closed Cleanup

**Files:**
- Modify: `src/lifecycle.rs`
- Test: unit tests in `src/lifecycle.rs`

**Interfaces:**
- Add a 30-second production control-attempt timeout and a private timeout-injection path for unit tests.
- Replace blocking `Command::status()` in `run_wineserver()` with isolated process-group spawn, `try_wait()` polling, timeout termination/reaping, and an explicit timeout error.
- Preserve `wait_wine()` signature; timeout is reported as a failed command attempt to its retry logic.

- [ ] **Step 1: Write failing timeout/retry tests**

Add:
- `wineserver_startup_timeout_retries_before_launch`: first `-p` runs beyond a short injected timeout, second returns successfully; assert Wine launcher starts only after successful `-p`.
- `wineserver_reset_timeout_retries_while_retaining_ownership`: first `-p0` times out; assert it is reaped, cleanup retries, and `-w` is not accepted before a successful reset.
- `wineserver_wait_timeout_retries_without_completing_session`: first `-w` times out while the fixture server remains active; assert the worker keeps ownership and only exits after a later successful `-w`.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked --bin drabi wineserver_`

Expected: the new tests fail because control commands currently use unbounded `status()`. Test fixtures must self-release after a short bounded interval so an unimplemented timeout cannot hang the test suite.

- [ ] **Step 3: Poll and bound each control command**

Run each `-p`, `-p0`, and `-w` in its own process group. On timeout, send SIGKILL only to the control invocation group, reap its direct child, and return a typed timeout error. Treat startup `-p` timeout as a retry and do not start Wine until `-p` succeeds. Treat `-p0`/`-w` timeout as cleanup failure, retain all worker leases, emit the existing warning, and retry after one second. A timeout never returns success.

- [ ] **Step 4: Verify timeout and recovery tests**

Run: `cargo test --locked --bin drabi wineserver_`

Expected: all control timeout, existing failure, and repeated-recovery tests pass. No timeout path releases a lease without successful `-w`.

- [ ] **Step 5: Commit**

Commit as `fix: retry timed out wineserver controls safely`.

### Task 5: Document, Verify, and Update PR #17

**Files:**
- Modify: `docs/user-guide.md`, `docs/context.md`, `docs/decisions/0003-wait-for-managed-wine-lifecycle.md`
- Regenerate: `graphify-out/` after source changes

**Interfaces:**
- Documentation matches the 30-second per-attempt limit, bound prefix identity, managed worker ownership, and fail-closed shutdown semantics.
- PR #17 remains open and unmerged.

- [ ] **Step 1: Update lifecycle documentation**

Document identity-bound leases and validation, foreground managed Wine worker ownership after front-end SIGKILL, bounded control attempts with retries, `-w` as the only shutdown confirmation, and the fact hooks/playtime cannot run after SIGKILL. State that UMU/Proton behavior and ordinary cleanup without `-k` are unchanged.

- [ ] **Step 2: Run required project verification**

Run:
- `cargo fmt --all -- --check`
- `cargo clippy --locked --all-targets -- -D warnings`
- `cargo test --locked`
- `python3 tests/distribution.py`
- `graphify update .`

Expected: all commands exit successfully; update the expected test count in the PR body.

- [ ] **Step 3: Review full branch diff**

Run `git diff --check`, review the branch diff against `master`, and scan staged names/content for secret-like additions. Remove only generated graph cache files not used by the project.

- [ ] **Step 4: Update PR #17 and push the existing branch**

Update the PR body in English with the identity, supervision, timeout, tests, and limitation summary. Push only `fix/16-wine-managed-lifecycle`; do not merge.

- [ ] **Step 5: Commit**

Commit as `docs: explain Wine identity and supervisor guarantees`.
