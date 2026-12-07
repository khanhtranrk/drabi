# Managed Wine lifecycle

**Status:** Implemented and validated
**Tracking:** #16

## Intent

Keep a managed Wine session active until the Wine server for its selected
prefix has terminated, not merely until the top-level Wine launcher exits.
This keeps session and runner leases, prefix ownership, playtime, hooks, and
cleanup aligned with the actual Windows runtime.

## Current behavior and risks

- `launch::run_target` waits for the selected launcher with `Child::wait()`.
  Wine clients that outlive that launcher can continue using the prefix after
  Drabi records playtime, runs `post_exit`, and releases its runner lease.
- Calling `wineserver -w` before the Wine server exists is racy: it can return
  immediately, before the launcher has initialized the server.
- For a Wine runner supplied as an executable rather than a build root,
  helper lookup can fall back to `PATH`; that could select a `wineserver` from
  a different Wine installation.
- The compositor-scoped session lock and Wine runner lease cover the current
  managed call and hooks, but there is no shared per-prefix lock for managed
  sessions and prefix-mutating commands. The prefix-create lock is global and
  does not coordinate these operations.
- A detached `__wait-runner` supervisor owns the inherited session/runner lock
  descriptors. A signal sent directly to that supervisor currently terminates
  it without waiting for the managed child, releasing those locks early.
- Installer and uninstaller flows inspect or mutate prefix state outside their
  nested launch calls, so their full prefix operation must participate in the
  same ownership lease.

## Goals

- Resolve `wineserver` from the exact selected Wine runner.
- Prevent `-w` from racing server startup and wait for actual Wine server
  termination before completing a managed Wine lifecycle.
- Give a managed operation exclusive Drabi ownership of its normalized
  `WINEPREFIX` through process wait and post-exit cleanup.
- Coordinate launches and Drabi prefix-mutating operations with the same
  per-prefix lease.
- Preserve the launcher's exit status and handle signals without allowing an
  interrupted server watcher to release ownership early.
- Add isolated CLI tests for a launcher exiting before its Wine client, normal
  server termination, signals, and prefix ownership conflicts.
- Preserve current UMU/Proton launch and wait behavior.

## Non-goals

- Build a general-purpose process manager or infer Windows process ownership
  from Linux PPID.
- Use `wineserver -k` for normal cleanup.
- Coordinate arbitrary Wine programs started outside Drabi; Drabi's prefix
  lease only coordinates Drabi-managed operations.
- Change normal explicit detached-launch behavior or UMU/Proton lifecycle
  semantics. The lock-owning detached supervisor must still survive shutdown
  signals long enough to retain its locks until the child finishes.
- Prevent users from registering multiple games against the same prefix;
  serialize their managed sessions and prefix operations instead.

## Approaches

1. **Start the selected wineserver persistently, launch, restore zero
   persistence, then wait with `-w`.** The pre-start guarantees a server exists
   before the launcher can exit; persistence prevents the no-client startup
   window from closing it. After launcher exit, `-p0` lets Wine terminate the
   server when its last client exits, and `-w` observes that termination.
   This is the selected approach.
2. **Poll Wine's Unix socket or lock files, then call `-w`.** This avoids
   changing persistence but depends on Wine's internal socket layout and still
   has a race between observing the endpoint and calling `-w`.
3. **Track descendant processes or build a generic process supervisor.** This
   cannot establish Windows-client lifetime from Linux PPID and is outside the
   requested scope.

## Design

- Add an exact-runner `wineserver` helper resolution path. A managed Wine
  runner directory uses its own `bin/wineserver`; a standalone executable uses
  its canonical installation directory. Do not silently use `PATH` when the
  selected runner has no matching helper; report a clear error before launch.
- For a managed Wine invocation, run the selected helper with `-p` and the
  same `WINEPREFIX` and relevant launch environment before spawning the Wine
  launcher. After the launcher exits (or fails to spawn), set persistence to
  the Wine default with `-p0`, then wait with `-w`. Only a successful wait
  confirms the runtime ended. If resetting persistence or waiting fails,
  report the error and retry while retaining all leases; do not report
  completion or run cleanup while server state is unknown.
- Use the launcher's exit status as the game result. A shutdown signal received
  by Drabi must not terminate the `-w` monitor. Finish monitoring first; if the
  launcher was not itself terminated by a signal, return `128 + signal` for a
  recorded Drabi shutdown signal, then run configured cleanup. Capture
  shutdown signals in managed Wine foreground launches and in the detached
  lock-owning supervisor; do not forward a signal by killing wineserver.
- Run wineserver control and wait commands in a separate process group so a
  signal to Drabi or its launcher cannot terminate the monitor.
- Add a prefix lease backed by an OS file lock under Drabi's data directory,
  keyed by a normalized/canonical prefix identity. Use fail-fast acquisition
  with an actionable “prefix in use” error. Hold it before `pre_launch` and
  until after playtime recording and `post_exit`.
- Apply the same lease to all managed launches and mutating prefix operations:
  `prefix create`, Wine configuration/registry/control tools, Winetricks,
  `game install`, and `game uninstall`. Hold it for the complete
  install/uninstall workflow, including registry snapshots and purge. Wait for
  the Wine server for Wine tools too. Read-only inspect/list and dry runs do
  not acquire a lease. Pass an already-held lease through nested calls to
  avoid self-deadlock.
- Keep the compositor session lock and managed Wine runner lease held through
  server shutdown and hooks. No normal cleanup path sends `wineserver -k`.
- Keep UMU/Proton's current launcher wait and runtime behavior. Prefix locking
  is coordination only; it does not add a Proton server-wait mechanism.

## Constraints and risks

- Wine documents `-p` without a timeout as persistent and `-p0` as zero-second
  persistence. Resetting to zero can affect an external Wine process sharing
  the prefix; Drabi can serialize only its own operations. The existing guide
  already warns users that other launchers may share prefixes.
- A `-w` failure does not prove that the server ended. The implementation must
  fail closed: report the failure and retry reset/wait while retaining prefix,
  runner, and session ownership. This may keep the managed Drabi process
  blocked if the selected Wine server cannot confirm termination.
- For an existing prefix, canonicalize the directory before deriving its lock
  key. Before creation, canonicalize the longest existing ancestor and append
  the normalized non-existent path components. This makes aliases through
  existing symlinked parents share a lock identity.
- Apply the effective launch environment to wineserver control/wait commands,
  including environment overrides and removals, so they address the same
  server instance as the Wine client.
- Preserve existing direct argv execution, selected runner leases, dry-run
  read-only behavior, and prefix initialization rules.

## Validation and documentation

- CLI fixtures verify that a launcher can exit before its Wine client, server
  shutdown ends the managed wait, control failures retry, signals do not end
  monitoring early, and prefix/runner ownership spans lifecycle cleanup.
- Additional CLI coverage verifies exact-runner helper selection, rejection of
  inherited and game-configured `WINESERVER` overrides, prefix path aliases
  and conflicts, spawn failure cleanup, and install/uninstall lease reuse.
- Updated the user guide, project context, and ADR 0003 to describe server
  waiting, Drabi-only prefix ownership, external-process limitations, and the
  unchanged UMU/Proton lifecycle.
- `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` passed (53 tests).
- `graphify update .` rebuilt the code graph (716 nodes, 1,873 edges, 39
  communities). Its update command does not semantically index Markdown.

## Implementation notes

- `WineRunner::wineserver` resolves the helper only within the selected Wine installation. `wait_wine` pins `WINESERVER` on the launch command to that path, overriding inherited or game-configured values. A missing helper is an error; Drabi does not fall back to another runner on `PATH`.
- Managed Wine waits use `-p` before launch, then `-p0` and `-w` after launcher exit. A failed reset or wait is reported and retried; the session does not claim the runtime ended while its state is unknown.
- Prefix leases are exclusive, fail-fast OS file locks keyed by normalized prefix identity. Managed launches and mutating prefix workflows share the lease, including install/uninstall and nested prefix creation.
- A managed Wine session keeps its prefix, runner, and applicable compositor-session ownership through confirmed server shutdown, playtime recording, and `post_exit`. A shutdown signal does not interrupt the wineserver monitor.
- The shutdown handler is installed before `pre_launch`, so a signal during the hook is recorded instead of terminating Drabi and releasing ownership early.
- Prefix leases coordinate Drabi only. External Wine applications sharing the prefix are not locked out, and resetting persistence may affect their server.
- UMU/Proton launch waiting remains based on the existing launcher process lifecycle; no Proton wineserver monitor was added.
- CLI coverage includes launcher/client lifetime separation, normal server exit, control/wait retries, spawn failure, shutdown signals, exact-runner helper selection, prefix path aliases/conflicts, retained runner leases, and install/uninstall lease reuse.
