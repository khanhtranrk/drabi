# Wine Prefix Identity and Lifecycle Supervision

## Intent

Keep every Wine launch, wineserver control request, and prefix mutation bound to the exact prefix whose lease Drabi owns. Prevent an unresponsive wineserver command from trapping the Drabi front end in one uninterruptible wait, and retain the prefix and runner leases if the front-end process is killed while Wine may still be active.

The user selected reuse of the existing Wine-specific `__wait-wine` worker as the lifecycle owner for both managed and detached Wine runs. This remains a narrow Wine lifecycle mechanism; UMU/Proton behavior is unchanged.

## Audit Findings

- `PrefixLease` currently stores only a lock file. Its hash is computed from a resolved/normalized path, but the resolved identity is not retained on the lease.
- `run_with_prefix_lease()` skips acquiring a new lease when given one, without checking that the supplied lease corresponds to the requested prefix. `create_prefix_with_runtime_and_lease()` accepts a lease but does not use it.
- Wine commands use the original `WINEPREFIX` path. `wait_wine()` copies that environment into each wineserver invocation. A symlink retargeted after lease acquisition can therefore route the runtime or cleanup to another prefix/server.
- `run_wineserver()` blocks in `Command::status()`. Returned errors enter the fail-closed retry loop for `-p0` and `-w`, but a hung command never returns to that loop. Initial `-p` failure currently exits before launcher startup and without a shutdown-confirmation sequence.
- A foreground managed Wine run owns its lease in the Drabi process. SIGKILL closes that descriptor even if the Wine launcher or server remains active. Detached Wine already has an independent `__wait-wine` worker that owns transferred lease descriptors.
- Wine documents that a server is selected by the `WINEPREFIX` directory device/inode and that `-w` waits on the server lock. Wine's server startup path forks a daemon, calls `setsid()` in the daemon, and synchronizes startup with its parent. This permits isolating a timed-out wineserver command process group without treating its termination as server shutdown. See [wineserver(1)](https://raw.githubusercontent.com/wine-mirror/wine/master/server/wineserver.man.in) and [server/request.c](https://github.com/wine-mirror/wine/blob/master/server/request.c).

## Goals

- Bind each `PrefixLease` to a stable, absolute prefix identity; reject a caller-supplied lease for a different prefix.
- Use the lease-bound path for Wine launch, prefix initialization/tools, and every wineserver command. Detect identity changes before and after external operations; never accept `-w` as proof of shutdown if the bound identity changed.
- Make the Wine worker the sole runtime and lease owner for foreground managed and detached Wine sessions. The parent waits for it, relays handled shutdown signals, and retains existing hook/playtime behavior after confirmed runtime completion.
- Bound each wineserver control invocation. A command timeout is a failed attempt, never shutdown confirmation; retain ownership and retry until control succeeds and `-w` confirms server exit.
- Keep enough ownership in the worker to survive SIGKILL of the Drabi front end.
- Leave UMU/Proton lifecycle, detached behavior, hooks, and prefix leases unchanged except for rejecting a mismatched lease at shared API boundaries.

## Non-goals

- Do not add a generic process manager, infer Windows client lifetime from Linux PPID, or use `wineserver -k` for ordinary cleanup.
- Do not release a lease because a timeout elapsed, a launcher exited, or a control command was killed.
- Do not promise that hooks or playtime can run after SIGKILL of the front end; no process remains to execute them. The surviving Wine worker must retain ownership until it confirms server shutdown.
- Do not coordinate Wine applications launched outside Drabi.

## Approaches Considered

1. **Reuse the existing Wine worker for all Wine lifecycle waits — selected.** Pass it the identity-bound prefix and runner leases, the selected wineserver, and the launch argv/environment. The front end waits synchronously for managed runs and keeps its current detached return behavior. One worker owns startup, launcher supervision, cleanup retries, and transferred locks. This directly reuses the already-tested detached path and avoids competing cleanup owners.
2. **Add a separate guardian that takes over only after the parent dies.** This leaves the current foreground waiter intact but requires a handoff protocol and careful coordination with an in-flight `-p0`/`-w` child. A crash can otherwise cause two owners to issue cleanup concurrently. It is more complex than making the existing worker authoritative.
3. **Add only per-command timeouts in the current front end.** This makes individual waits bounded but cannot retain a `flock` after SIGKILL. It does not meet the ownership requirement.

## Selected Design

### Identity-bound prefix lease

Extend `PrefixLease` to retain the resolved absolute identity used to acquire its lock, along with filesystem identity information when the prefix already exists. For a not-yet-created prefix, retain its normalized path identity and record the created directory identity once initialization succeeds. Expose a narrow validation/path accessor rather than passing an unassociated `File`.

All APIs that accept a held lease must validate it against the requested prefix. In particular, validate the leases in `run_with_prefix_lease()` and `create_prefix_with_runtime_and_lease()`; remove the currently ignored lease parameter behavior. Use the lease-bound path for Wine's `WINEPREFIX`, including `wineboot`, prefix tools, game launch, and wineserver cleanup. Verify the bound identity before launch and before/after wineserver operations. If the path has drifted, do not launch against a new target or count cleanup as successful; retain the worker and lease until the original identity is safely addressable again.

The lock file identity remains stable across initialization of a previously absent prefix. Canonical aliases to the same existing prefix continue to conflict. A path that resolves to a different target after lease acquisition must not silently retarget the running session.

### Wine worker ownership

Promote the existing hidden `__wait-wine` worker into the foreground managed Wine path as well as the detached path. The parent clones and transfers its prefix and selected-runner lease descriptors before starting the worker. The worker protects lease descriptors from inheritance by the Wine launcher, runs `wait_wine()`, and exits only after confirmed shutdown. The parent keeps its own lease descriptors while it waits and runs the existing playtime and post-exit sequence after a normal worker result.

For managed launches, the worker inherits standard input/output/error and the parent forwards handled shutdown signals to it. The worker continues to forward signals to the isolated Wine launcher and retains the existing five-second launcher escalation. The helper remains independent if the front end is killed by PID; it then continues lifecycle monitoring and owns the leases until server shutdown. If the front end is SIGKILLed, hooks/playtime cannot run, but the worker must not release ownership early.

Pass the existing `on_start`/recent-launch behavior into the worker so recent history is recorded only after the Wine launcher starts. Do not move playtime or hooks into the worker.

Route all direct managed Wine uses of `wait_wine()` through the same worker boundary, including `run_target()`, Wine prefix tools, and `wineboot` initialization under an existing prefix lease. Leave Proton/UMU invocations on their current path.

### Bounded wineserver control attempts

Run each `-p`, `-p0`, and `-w` control invocation in its own process group and poll it against a fixed 30-second per-attempt limit. On timeout, kill only that control invocation group, reap it, report a retry warning, and treat it as a failed command. Wine's daemon startup calls `setsid()`, so the control process group is not the Wine server's lifecycle group. Do not signal a Wine server with `-k`.

Retry a timed-out startup `-p` until a successful call establishes persistence before launching the Wine executable. For failed or timed-out `-p0`, continue the existing fail-closed cleanup retry loop. A timed-out `-w` may be restarted as another wait attempt, but only a successful `-w` is confirmation. Keep the one-second delay after failed cleanup attempts. Any identity mismatch also keeps the worker in a fail-closed state; it is not converted into success by a control-command timeout.

The timeout is an attempt bound, not a lifecycle deadline. If wineserver remains unresponsive or Wine clients remain active indefinitely, the worker and leases remain active indefinitely rather than falsely reporting completion.

## Behavior to Preserve

- On ordinary managed completion, Drabi records the same exit status, playtime boundary, and post-exit hook timing as before.
- A forwarded shutdown signal remains the reported managed exit code after the worker has confirmed wineserver shutdown.
- Detached Wine still returns after worker startup and writes to its existing log; detached Proton retains launcher waiting.
- Prefix create/install/uninstall continue to reuse their acquired prefix lease; mismatched lease use fails before any runtime or filesystem mutation.
- Wineserver cleanup still never uses `-k`.

## Regression Tests

- A held lease for prefix A is rejected when an API attempts to use prefix B; install/create/uninstall nested callers pass the matching lease.
- A Wine prefix alias is retargeted after lease acquisition. Wine and wineserver cleanup must remain bound to the acquired prefix, or fail closed without releasing ownership.
- Replace/rename the bound prefix directory while a worker is active. The worker must not accept another prefix's `-w` success as shutdown of the original identity.
- A managed Wine run starts the worker; kill only the Drabi front-end PID while the fake wineserver remains active. A conflicting prefix operation must remain blocked until the server marker is released.
- Fake `wineserver -p` and `-p0` commands hang longer than a short injected test timeout, then recover. Verify each control process is reaped, the launcher is not started before successful `-p`, and lease ownership persists until successful `-w`.
- A timed-out `-w` is retried and never treated as shutdown confirmation.
- Existing managed Wine signal, hook/playtime, detached Wine ownership, Proton detached lifecycle, and repeated wineserver recovery tests remain green.

## Implementation Calls

- Use an internal short timeout in tests; do not add a user-facing timeout option or general process-management abstraction.
- Keep the timeout as a fixed implementation constant unless compatibility testing shows a valid runner needs a different value.
- Do not redesign the Wine server protocol. Treat persistent timeout/error states as fail-closed and retain the worker's lease.
- Review the use of inherited terminal descriptors and signal forwarding for managed sessions; the worker must not break ordinary foreground Wine output or the existing signal exit-code contract.

## References

- `src/prefixes.rs`: prefix lease identity.
- `src/launch.rs`: managed Wine launches and prefix initialization.
- `src/prefixes.rs`: Wine prefix tools.
- `src/lifecycle.rs` and hidden `__wait-wine`: Wine worker and wineserver lifecycle.
- `tests/cli.rs`: isolated CLI regression fixtures.
