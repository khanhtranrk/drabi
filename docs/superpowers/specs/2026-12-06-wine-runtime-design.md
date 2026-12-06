# Runtime-aware Wine support

**Status:** Approved by the user for implementation
**Tracking:** #11

## Intent

Allow users to choose UMU + Proton or direct Wine when launching Windows programs, managing prefixes, and installing games. Keep existing UMU behavior intact while adding WineHQ system-package discovery, managed Kron4ek builds, and external registration for Wine-TkG builds.

## Goals

- Accept `--runtime umu|wine` and reject a runner that does not belong to the selected runtime.
- Add `drabi wine` discovery, registration, and managed runner commands alongside `drabi proton`.
- Select a per-runtime default runner and persist runtime selection for newly registered games.
- Route launch, prefix initialization/tools, game installation, and game uninstallation through the selected runtime.
- Keep managed runners isolated by runtime, verify managed archives before publishing, and protect active or referenced runners from removal.
- Read existing config and game TOML without requiring a manual migration.

## Non-goals

- Drabi will not install or update host WineHQ distribution packages.
- Drabi will not compile upstream Wine or Wine-TkG from source.
- Wine builds do not gain UMU's Steam Linux Runtime, Proton fixes, or Proton-only compatibility behavior.
- Existing Wine prefixes and game files are never removed as part of runner registration/removal.

## Approaches

1. **Duplicate the Proton manager for Wine.** Fast initial implementation, but duplicates security-sensitive download, staging, locking, and removal logic.
2. **Runtime-aware selection and launch with provider-specific managers over shared safe archive primitives.** Keeps public `proton` and `wine` command namespaces, preserves each provider's metadata/layout rules, and avoids a premature generic provider framework. **Recommended and approved by the user.**

## Interface and behavior

- `Runtime` has the values `umu` and `wine`. `--runner` selects a Proton build for UMU and a Wine build for Wine. A mismatch is an actionable error.
- Runtime precedence is CLI, saved game, global default, then UMU for legacy config. Runner precedence is CLI, saved game (when it belongs to the selected runtime), then that runtime's default.
- New game registrations save their selected runtime. A legacy saved runner with no runtime is interpreted as UMU. Legacy registrations with no saved runner use the configured global runtime.
- `run --dry-run` stays read-only and offline and displays the actual runtime command/environment without installing UMU, creating prefixes, or downloading runners.
- UMU continues to receive the absolute Proton directory and `WINEPREFIX`; Wine invokes its selected Wine executable directly. Explicit prefix creation uses UMU's current initialization flow or Wine's `wineboot --init`.
- Prefix tools and Winetricks must use the selected runner. Installer and uninstaller invocations use the runtime and runner saved for that game.
- Managed Proton and Wine builds have separate data roots and leases. Removal refuses active or referenced runners and never removes game/prefix data.

## Configuration

Canonical configuration:

```toml
[default]
runtime = "wine"
prefix = "~/.wine"

[runtimes.umu]
default.runner = "dw-11.0"

[runtimes.wine]
default.runner = "wine-staging"
```

Omit `prefix` to retain the `~/.wine` default. Missing new configuration fields mean UMU, preserving old installations. Legacy `default_runner`, `default_prefix`, and `[external_runners]` settings are read as UMU settings; writes use the canonical runtime-scoped form.

## Providers

- WineHQ packages installed by the host are discovered/registered as external runners; Drabi does not invoke `apt`, `dnf`, or other privileged package managers.
- Kron4ek release archives are the first managed Wine provider. Select architecture-specific assets, verify upstream SHA-256 metadata/checksum, validate archive layout and executable before atomically publishing.
- Wine-TkG is externally discoverable/registerable. Managed downloads are enabled only for public, unauthenticated artifacts with verifiable integrity metadata; Drabi does not use a user's GitHub credentials or build Wine from source.

## Constraints

- Preserve one TOML file per game and validate IDs before deriving paths.
- Keep all process invocations as direct arguments; never interpolate shell commands.
- Preserve `run --dry-run` read-only/offline behavior and explicit-only prefix initialization.
- Retain the existing Proton lease/removal protections and apply equivalent protection to managed Wine builds.
- Wine archives and third-party metadata are untrusted: validate source URLs, architecture, digest, extraction layout, executable and publication target.
- User-facing CLI changes must be covered by isolated CLI tests and documented in README, user guide, and project context.

## Open to implementation

- Exact WineHQ executable/binary discovery paths across supported distributions.
- The exact available-releases policy for TkG when no qualifying public artifact feed exists. In that case, retain external registration and report that managed installation is unavailable rather than guessing an artifact.
