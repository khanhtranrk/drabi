# Wine Worker Handshake and Recovery Design

## Intent

Prevent a managed Wine frontend from waiting forever for a worker that is stuck
before its readiness handshake, and make persistent wineserver failures
actionable without weakening the fail-closed lifecycle.

## Approaches

- **Keep the blocking handshake:** worker errors close the pipe and are already
  observed, but a live worker stuck before readiness can block forever.
- **Bound pre-ready startup (selected):** wait up to 30 seconds for readiness,
  observe early worker exit, and on timeout kill and reap only the worker before
  returning an explicit error. The worker has not started wineserver or Wine
  before readiness, and the frontend retains its lease until the worker exits.
- **Bound all wineserver retries:** rejected because a retry limit would either
  release ownership without shutdown confirmation or require a broader
  background-supervisor architecture.

## Design

The managed frontend polls the readiness pipe and worker status under a
30-second deadline. Worker readiness remains after installing its shutdown
handler and before any Wine control or launcher starts. Signals received by
the frontend before readiness remain recorded and are forwarded only after the
worker is ready; this preserves the existing ownership handshake and avoids
delivering a signal before the worker can handle it. If the worker exits before
readiness, report its status. If it remains unready at the deadline, terminate
and reap it before releasing frontend-held leases and report the timeout.

Wineserver cleanup continues retrying indefinitely. Replace per-attempt warning
spam with an initial failure notice and periodic actionable guidance identifying
the selected wineserver, leased prefix, and failed control operation. Tell users
to restore the selected runner/runtime dependencies and keep Drabi running;
explicitly warn against killing Drabi or replacing/removing the prefix. Never
interpret a timeout or failed control command as shutdown, invoke `-k`, or
release a lease absent a successful identity-verified `-w`.

## Constraints and non-goals

- Keep the existing Wine worker and prefix/runner lease design.
- Do not change UMU/Proton launch or wait behavior.
- Do not add a generic process manager, force-stop Wine, or provide an unsafe
  manual cleanup command.
- Add regressions for a stalled pre-ready worker, early worker exit, a signal
  recorded before readiness and forwarded after readiness, and actionable
  repeated wineserver failure while ownership remains held.

## Verification

Run focused regressions, the complete `cargo test --locked` suite, formatting,
Clippy, distribution smoke tests, and `graphify update .`.
