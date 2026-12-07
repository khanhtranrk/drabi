# ADR 0003 · Wait for managed Wine runtime shutdown

## Status

Accepted.

## Context

A Wine launcher process can exit while Windows clients still run inside Wine. Waiting only for the launcher can therefore record playtime, run post-exit hooks, and release runner or prefix ownership while the runtime is still using the prefix. Waiting with `wineserver -w` alone is also racy if no server has started yet. Detached launches must preserve the same ownership boundary, and a shutdown signal must not leave an unresponsive launcher blocking shutdown forever.

Drabi needs to preserve prefix integrity across its managed launches and mutating prefix operations without inferring Windows process relationships from Linux process ancestry. Cleanup failures must not release ownership before server shutdown is confirmed. It must not change UMU/Proton's existing lifecycle.

## Decision

For managed Wine work, resolve `wineserver` from the selected Wine runner and set `WINESERVER` on the launch command to that exact executable, overriding inherited and game-configured values. Start it with zero idle persistence using `-p0` before launching Wine; after the launcher exits, wait for server shutdown with `-w`. Wine applies persistence when a server starts, so a later `-p0` invocation cannot reset the already-running server. Bound each control invocation to 30 seconds; on timeout, terminate and reap that control process group, treat the attempt as failed, and retry. A timeout is never shutdown confirmation. Only successful `-w` against an unchanged leased identity completes the session. Do not use `wineserver -k` for normal cleanup.

Bind each prefix lease to its resolved absolute path and filesystem device/inode when present. Validate caller-supplied leases against the requested prefix, and use the lease-bound path for Wine and wineserver operations. If identity changes, do not accept cleanup success; retain ownership until the path again resolves to the leased identity. The existing Wine-specific worker owns transferred leases for both foreground managed and detached Wine waits. The foreground parent waits for that worker, relays handled signals, and runs playtime and post-exit hooks only after normal worker completion. If the front end is killed, the worker continues to hold ownership and wait for server shutdown; hooks and playtime cannot run after the front end is gone. Forward shutdown signals to the Wine launcher process group and send `SIGKILL` to that group if it has not exited after five seconds; always continue the wineserver shutdown check before completing the session.

The foreground parent waits at most 30 seconds for the worker readiness handshake. The worker installs its shutdown handler before reporting readiness and starts no wineserver control or Wine launcher before that point. The parent records signals received during the handshake and forwards them only after readiness. If the worker exits before readiness, report its exit status; if it remains unready, terminate and reap it before releasing frontend-held leases.

If wineserver cleanup keeps failing, retry indefinitely and emit actionable recovery guidance immediately and then no more often than every 30 seconds while failures continue. Identify the selected wineserver, prefix, failed control, and error; tell users to restore the selected runner and its runtime dependencies and keep Drabi running. Warn against killing Drabi or removing/replacing the prefix. Failed commands and timeouts never confirm shutdown or release ownership.

Use an exclusive per-prefix Drabi lease for managed launches and prefix-mutating operations. Hold it through runtime shutdown and managed cleanup, and pass an existing lease through nested install/uninstall workflows. A conflicting Drabi operation fails rather than sharing the prefix concurrently. UMU/Proton continues to wait on its existing launcher process.

## Consequences

- Wine session completion, runner/session lease release, playtime recording, and post-exit hooks follow wineserver shutdown rather than launcher exit.
- Managed and detached Wine workers retain prefix ownership until wineserver shutdown; managed Wine also retains its selected runner lease. UMU/Proton detached waiting remains launcher-based.
- Shutdown signals reach the Wine launcher; an unresponsive launcher is force-stopped after five seconds, while wineserver confirmation still governs session completion.
- Drabi serializes its own operations on a prefix, including symlink aliases that resolve to the same prefix identity. A supplied lease for another prefix is rejected.
- A timed-out `-p`, `-p0`, or `-w` process is only a failed control attempt; cleanup retries retain ownership until successful `-w` on the bound identity.
- A stalled pre-ready worker is stopped and reaped after 30 seconds; startup signals remain recorded by the frontend until the worker is ready to handle them.
- Persistent cleanup failures keep the session active and leases held, while periodic recovery notices explain safe next steps without recommending forceful cleanup.
- Killing the foreground Drabi process does not release the worker's prefix or runner lease, but playtime and hooks cannot run after that process is gone.
- Prefix paths traversing dangling symlinks are rejected so a lease cannot change identity during prefix initialization.
- The lease does not coordinate applications started outside Drabi. Zero persistence may affect external Wine clients that share the prefix; users should close them or use separate prefixes.
- If Wine cannot confirm server shutdown, the managed command can remain blocked while it retains ownership. This is preferable to reporting a completed session while Wine may still be using the prefix.
- Repeated transient wineserver cleanup errors can recover; persistent failures remain fail-closed and keep ownership.
- UMU/Proton lifecycle behavior is unchanged.

## Alternatives considered

- Start the server with `-p` and call `-p0` after launcher exit. Rejected because persistence options apply to a newly started server; the second process cannot change the active server holding the prefix lock.
- Poll Wine sockets or lock files. Rejected because these are implementation details and still leave a race before the wait begins.
- Infer Windows-client lifetime from Linux descendants or build a general process manager. Rejected because Linux PPID does not establish Wine client lifetime and this is outside the feature scope.
- Use `wineserver -k` to clean up. Rejected because forcibly terminating the server is not a safe normal completion signal and may disrupt clients.

## References

- [Managed Wine lifecycle specification](../superpowers/specs/2026-12-07-wine-managed-lifecycle-design.md)
- [Wine runtime decision](0002-support-wine-runtime.md)
