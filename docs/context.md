# drabi project context

## Goal

Provide a lightweight Linux launcher for Windows games and installers. Users can run through user-local UMU with Proton or launch directly through a selected Wine build, with an explicitly initialized prefix.

## MVP acceptance flow

1. Register or discover a Proton or Wine runner, or install a verified managed build.
2. Run `prefix create` with the selected runtime and runner.
3. Launch an installer whose path includes spaces with that runtime, runner and prefix.
4. Register the installed executable with the same prefix and launch it by ID.
5. Remove the registration and verify that the executable, prefix and runner remain on disk.

The CLI regression suite substitutes local UMU and Wine executables and uses temporary XDG directories. Tests cover runtime selection and legacy migration, argv boundaries, environment, child exit status, explicit prefix creation, installer/uninstaller runtime persistence, verified Wine release fixtures, safe removal and file preservation. A Linux smoke test used DW-Proton 11.0-17 and Steam Runtime 4 to create and inspect a temporary prefix, run a Windows command executable from a path containing spaces, and run it by registration ID. The ID launch returned the requested Windows exit code 37. Removing the registration preserved the prefix and executable. No representative commercial game has been validated with direct Wine; use the README flow to validate graphics and game-specific compatibility.

## Design details

- Runtime precedence is CLI → saved game → global default. Runner precedence is CLI → saved game when it belongs to that runtime → runtime-specific global default → discovered runner.
- UMU runner selectors resolve to absolute Proton directories. Wine selectors resolve to a validated Wine executable or build root.
- The prefix probe recognizes `drive_c` and `system.reg` at either the supplied path or its `pfx` child. This is a structural check. The selected Proton build determines compatibility with existing Wine data.
- UMU is the managed launcher for Proton and handles Steam Linux Runtime provisioning. Wine launches directly and initializes prefixes with `wineboot --init`. See the [UMU runtime decision](decisions/0001-delegate-runtime-to-umu.md) and [Wine runtime decision](decisions/0002-support-wine-runtime.md).
- Managed Wine launches resolve `wineserver` from the selected runner and set `WINESERVER` to that executable, overriding inherited and game-configured values. They start it with zero idle persistence before launching, then wait for server shutdown after launcher exit; Wine persistence is set at server startup, not by a later control invocation. The worker readiness handshake is limited to 30 seconds; frontend signals received before readiness are recorded and forwarded only after the worker has installed its handler. Failed cleanup calls retry indefinitely without releasing ownership and produce actionable, rate-limited recovery guidance. Wine launcher shutdown signals are forwarded, with a five-second escalation to SIGKILL before the server wait continues. Managed launches and prefix mutations use an exclusive prefix lease held through runtime shutdown, playtime, and post-exit hooks; detached Wine workers retain both prefix and runner leases. Prefix paths traversing dangling symlinks are rejected to keep lease identity stable. The lease coordinates Drabi operations using the same data directory, not external Wine processes. Zero persistence may affect external Wine clients sharing the prefix. UMU/Proton retains its existing launcher wait. See [the managed Wine lifecycle decision](decisions/0003-wait-for-managed-wine-lifecycle.md).
- Game IDs and UMU IDs are independent. The CLI uses the former to locate game TOML. UMU receives the latter through `GAMEID`.
- Commands report local errors with actionable paths. `doctor` is read-only. It reports configuration and structural checks.

## Feature follow-up

The GE-Proton, DW-Proton and UMU-Proton providers install verified releases into independent version directories. The Kron4ek provider does the same for supported Wine Vanilla, Staging and public Staging-TkG assets. It verifies upstream SHA-256 metadata or the checksum file and validates the archive before atomic publication. WineHQ installations remain external registrations. Drabi does not download authenticated Actions artifacts or build Wine from source. Managed Proton and Wine builds use separate roots and leases; unmarked discovered directories and external registrations are preserved. Valve Proton installation is delegated to Steam. Runner management does not change game files.

Application-menu entries launch saved game IDs through the absolute drabi binary path. Desktop entry quoting follows the freedesktop string and Exec escaping rules. Prefix tools reuse the selected runtime and runner. Gamescope, GameMode and MangoHud are optional host tools. Managed launches support opt-in playtime and argv-based lifecycle hooks. Runner and prefix leases remain held through the runtime wait and both hooks. For Wine, the runtime wait ends only after the selected wineserver exits; failed wineserver cleanup retries retain ownership, and an unresponsive launcher is escalated after five seconds. Detached Wine workers retain both leases through server shutdown. For UMU/Proton, the existing launcher wait is unchanged. Playtime excludes hook execution. A configured post-exit hook can clean up after a failed pre-launch hook or launcher startup, and after the runtime ends. Detached launches reject hooks and playtime unless overridden with `--managed`.

## Verification limits

CLI integration tests cover isolated UMU and Wine launches, Wine server shutdown after launcher exit, signal handling, front-end SIGKILL ownership, exact-runner helper resolution, conflicting prefix ownership, runtime-specific prefix tools, menu entry generation, verified Proton and Wine release installation/removal, and opt-in lifecycle settings. Unit tests cover Wine control-command timeouts and retry behavior. Prefix leases bind a resolved path and filesystem identity when available; mismatched leases are rejected, and symlink retargeting or directory replacement cannot count as confirmed shutdown. A 30-second control timeout terminates only one wineserver invocation and never releases the lease; only successful `-w` confirms completion. Prefix leases coordinate Drabi operations using the same data directory, not arbitrary external Wine processes. The Linux verification also downloaded and verified GE-Proton11-14, ran Winetricks through DW-Proton, and launched a generated desktop entry through GIO using a fixture executable. [Issue #6](https://github.com/khanhtranrk/drabi/issues/6) tracks real graphics and game-specific compatibility checks. EAC and BattlEye support is Proton-specific and relies on the official runtime and game developer support.


## Audit follow-up

Prefix validation follows the directory the selected runtime will use and rejects a `pfx` symlink that redirects to another directory. Prefix leases retain their canonical absolute path and filesystem device/inode when present, reject mismatched supplied leases, and reject dangling symlinks. Wine launches and control commands use that bound path and revalidate identity around shutdown checks. Managed runner removal takes an exclusive per-version lease. Launches and prefix tools hold a shared runner lease; Wine managed and detached sessions additionally hold an exclusive prefix lease until wineserver shutdown. Foreground managed Wine uses the existing Wine worker so ownership survives a SIGKILL of the front end. Wine installs and uninstalls also lease their selected managed build. This coordinates drabi processes using the same data directory.

Launches reuse the active UMU Launcher without an update check or install lock. When it is missing, Drabi bootstraps it under the install lock. Explicit updates use that lock and report failures. A verified replacement can recover an incomplete version directory. The original contents remain under `umu/recovery-*/incomplete`. Installed UMU versions continue to be retained.

## Game installer workflow

Game install snapshots the selected prefix's local C: drive and Wine uninstall hives around a managed invocation through the selected runtime. Discovery ranks new or changed executable candidates using Desktop and Start Menu links, uninstall entries and PE version resources. Game install and game add share TOML registration. Installation metadata records the matched registry key when available. Saved runtime, runner and prefix paths keep the installed game tied to its installation environment.

Game uninstall requires a successful Windows uninstaller and observable removal of the registry entry or executable. Prefix purge is limited to prefixes explicitly created with the isolated option. drabi checks their ownership marker, other game registrations and remaining registry entries. Users can manage portable apps inside a prefix outside of drabi's view.

## Frabi frontend integration

Frabi owns the UI, Applications tab, and hardware settings in its separate
project. Drabi exposes its game library and compositor-scoped managed sessions
through CLI commands. A detached worker holds an OS lock during game execution
and cleanup, allowing a frontend to close and reopen independently.
