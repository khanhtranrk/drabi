# ADR 0002 · Add a direct Wine runtime

## Status

Accepted.

## Context

Drabi originally launched Windows programs through UMU and Proton. Users also need to select Wine builds directly, including Wine installed by the host and managed public builds, while keeping existing game files, runner registrations, and configuration working.

## Decision

Represent runtime selection as `umu` or `wine`. UMU continues to launch Proton and retains UMU's existing prefix initialization and compatibility behavior. Wine launches its selected executable directly, initializes prefixes with `wineboot --init`, and routes Wine tools through the same runner and `WINEPREFIX`.

Store global runtime and prefix choices under `[default]`; store each runtime's default runner and external registrations under `[runtimes.umu]` or `[runtimes.wine]`. New game registrations save their runtime and runner. CLI selections override saved game selections, which override global defaults. Old flat runner settings and game files without a runtime remain readable; a legacy saved runner means UMU.

Treat WineHQ installations as external runners: Drabi discovers and registers them but never invokes a privileged package manager. Manage Kron4ek builds in a runtime-specific directory. Use only its public GitHub release API and public release downloads; select host-compatible Vanilla, Staging, and Staging-TkG `.tar.xz` assets, verify SHA-256 metadata or the release checksum file, validate the extracted Wine and prefix helpers, then publish atomically. Do not fetch authenticated Actions artifacts or build Wine from source. Wine-TkG is managed only when a public release artifact has verifiable integrity metadata; otherwise it remains externally registerable.

Use shared per-build leases while launches, prefix operations, installers, or uninstallers execute from a managed Wine build. Refuse removal when a lease is active or when the build is selected by a Wine runtime default, external registration, or saved game. Runner removal never deletes prefixes or external runner files.

## Consequences

- Users can choose `--runtime umu|wine` and the selected runtime determines the runner namespace and process invocation.
- Wine does not receive Proton/UMU behavior or the Steam Linux Runtime. Wine's host shared-library dependencies remain the user's responsibility.
- The default runtime can be changed without rewriting game files. Existing flat config is migrated on write.
- Managed builds are verified before publication and remain pinned by saved game selections; updates install a newer version alongside existing builds.

## Alternatives considered

- Keep all Windows execution behind UMU. This preserves current behavior but excludes direct Wine users.
- Duplicate Proton's release manager. This duplicates security-sensitive download and removal logic; instead, the Wine provider has its own metadata/layout rules and uses the same verification principles.
- Install WineHQ packages automatically. This requires distribution-specific privileged operations and is outside Drabi's user-local runner management.
- Download Wine-TkG Actions artifacts or compile sources. Actions downloads are authenticated, and building Wine is explicitly outside scope.

## References

- [Kron4ek Wine-Builds releases API](https://api.github.com/repos/Kron4ek/Wine-Builds/releases)
- [Kron4ek Wine-Builds README](https://github.com/Kron4ek/Wine-Builds)
- [UMU runtime decision](0001-delegate-runtime-to-umu.md)
