# ADR 0003 · Wait for managed Wine runtime shutdown

## Status

Accepted.

## Context

A Wine launcher process can exit while Windows clients still run inside Wine. Waiting only for the launcher can therefore record playtime, run post-exit hooks, and release runner or prefix ownership while the runtime is still using the prefix. Waiting with `wineserver -w` alone is also racy if no server has started yet. Detached launches must preserve the same ownership boundary, and a shutdown signal must not leave an unresponsive launcher blocking shutdown forever.

Drabi needs to preserve prefix integrity across its managed launches and mutating prefix operations without inferring Windows process relationships from Linux process ancestry. Cleanup failures must not release ownership before server shutdown is confirmed. It must not change UMU/Proton's existing lifecycle.

## Decision

For managed Wine work, resolve `wineserver` from the selected Wine runner and set `WINESERVER` on the launch command to that exact executable, overriding inherited and game-configured values. Start it persistently with `-p` before launching Wine; after the launcher exits, reset persistence with `-p0` and wait for server shutdown with `-w`. If reset or wait cannot confirm shutdown, report the failure and retry while retaining ownership. Do not use `wineserver -k` for normal cleanup. Detached Wine supervisors retain both the prefix and runner leases through the same wineserver wait. Forward shutdown signals to the Wine launcher process group and send `SIGKILL` to that group if it has not exited after five seconds; always continue the wineserver shutdown check before completing the session. Reject dangling-symlink prefix paths so lease identity cannot drift during initialization.

Use an exclusive per-prefix Drabi lease for managed launches and prefix-mutating operations. Hold it through runtime shutdown and managed cleanup, and pass an existing lease through nested install/uninstall workflows. A conflicting Drabi operation fails rather than sharing the prefix concurrently. UMU/Proton continues to wait on its existing launcher process.

## Consequences

- Wine session completion, runner/session lease release, playtime recording, and post-exit hooks follow wineserver shutdown rather than launcher exit.
- Detached Wine sessions retain both runner and prefix ownership until wineserver shutdown; UMU/Proton detached waiting remains launcher-based.
- Shutdown signals reach the Wine launcher; an unresponsive launcher is force-stopped after five seconds, while wineserver confirmation still governs session completion.
- Drabi serializes its own operations on a prefix, including symlink aliases that resolve to the same prefix identity.
- Prefix paths traversing dangling symlinks are rejected so a lease cannot change identity during prefix initialization.
- The lease does not coordinate applications started outside Drabi. Restoring zero persistence may affect external Wine clients that share the prefix; users should close them or use separate prefixes.
- If Wine cannot confirm server shutdown, the managed command can remain blocked while it retains ownership. This is preferable to reporting a completed session while Wine may still be using the prefix.
- Repeated transient wineserver cleanup errors can recover; persistent failures remain fail-closed and keep ownership.
- UMU/Proton lifecycle behavior is unchanged.

## Alternatives considered

- Call `wineserver -w` without first starting a persistent server. Rejected because it can return before the Wine launcher has initialized its server.
- Poll Wine sockets or lock files. Rejected because these are implementation details and still leave a race before the wait begins.
- Infer Windows-client lifetime from Linux descendants or build a general process manager. Rejected because Linux PPID does not establish Wine client lifetime and this is outside the feature scope.
- Use `wineserver -k` to clean up. Rejected because forcibly terminating the server is not a safe normal completion signal and may disrupt clients.

## References

- [Managed Wine lifecycle specification](../superpowers/specs/2026-12-07-wine-managed-lifecycle-design.md)
- [Wine runtime decision](0002-support-wine-runtime.md)
