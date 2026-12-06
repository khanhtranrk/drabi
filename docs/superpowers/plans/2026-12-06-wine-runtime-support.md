# Runtime-aware Wine Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a Wine runtime and Wine runner management while preserving UMU + Proton behavior and existing configurations.

**Architecture:** Add typed runtime selection, runtime-scoped defaults and external runners, a validated Wine runner resolver, and runtime-specific command/prefix execution. Keep Proton and Wine provider namespaces separate while sharing verified archive staging and lifecycle protections where the existing code supports it.

**Tech Stack:** Rust, clap, serde/TOML, existing `curl` + archive/checksum stack, Cargo CLI integration tests.

**Spec:** `docs/superpowers/specs/2026-12-06-wine-runtime-design.md`

## Global Constraints

- Keep one TOML file per game. Validate IDs before deriving paths.
- Keep `run --dry-run` read-only and offline.
- Check prefix initialization before launching an executable. Only explicit `prefix create` and `game install` request initialization.
- Preserve game, prefix and external runner files when removing registrations.
- Use direct process arguments and an absolute resolved Proton directory. Keep UMU Launcher user-local.
- Exercise CLI changes through the normal executable with temporary XDG directories.
- Do not install system Wine packages or compile Wine sources.
- Use external Wine-TkG registration unless a public, unauthenticated artifact with verifiable integrity is available.

## Review Focus

- Legacy flat global settings and old game files with a Proton runner must continue to select UMU — test config parsing and launch resolution.
- Explicit runtime/runner mismatch must fail before side effects — test `run`, prefix initialization, and game installation.
- Wine direct launch and prefix creation must not invoke UMU — test with distinct local Wine and UMU fixtures.
- Wine archive metadata, checksums, architecture, and archive layout are untrusted — test rejection before publication.
- Managed Wine removal must refuse active/default/game-referenced versions and preserve prefixes/external runner files — test removal through CLI.

---

### Task 1: Runtime-scoped configuration and legacy compatibility

**Files:**
- Modify: `src/config.rs`
- Modify: `src/launch.rs`
- Modify: `src/runner.rs`
- Modify: `src/releases.rs`
- Modify: `src/main.rs`
- Modify: `src/installation.rs`
- Modify: `tests/cli.rs`
- Modify: `examples/config.toml`

**Interfaces:**
- Add a serializable `Runtime` enum with `Umu` and `Wine` variants and stable TOML/CLI values `umu` and `wine`.
- Add global `DefaultSettings { runtime: Option<Runtime>, prefix: Option<PathBuf> }` and runtime-keyed settings containing `default_runner` and runtime-scoped external runners.
- Add optional runtime to `GameFile`; new game construction records the resolved runtime.
- Preserve loading of old `default_runner`, `default_prefix`, `[external_runners]`, and game files without a runtime; interpret the legacy runner as UMU.
- Update existing Proton, prefix, diagnostics, and removal call sites to read runtime-scoped settings without changing their UMU behavior.

- [x] **Step 1: Write failing CLI/config tests** for the canonical config example, runtime-scoped UMU external runner listing, legacy flat config, legacy game file with Proton runner, and missing-runtime fallback to UMU.
- [x] **Step 2: Run the focused tests** with `cargo test --locked --test cli <test-name>` and confirm failures are about unsupported config/runtime behavior.
- [x] **Step 3: Implement typed config models and compatibility parsing** in `src/config.rs`; update existing UMU settings consumers to use runtime-scoped accessors and serialize only the canonical format.
- [x] **Step 4: Run the focused tests** and confirm canonical and legacy cases pass.
- [ ] **Step 5: Commit** as `feat: add runtime-scoped configuration`.

### Task 2: Runtime-aware runner resolution and Wine external runners

**Files:**
- Modify: `src/runner.rs`
- Create: `src/wine_runner.rs`
- Modify: `src/main.rs`
- Modify: `tests/cli.rs`

**Interfaces:**
- Add `ResolvedRunner::{Proton(PathBuf), Wine(WineRunner)}`; `WineRunner` carries a validated Wine executable and resolves sibling helper binaries for managed archives or host PATH helpers for external system installs.
- Resolve a runner using `(paths, runtime, requested_name)`; retain Proton-specific release scan and lease behavior.
- Add `drabi wine scan`, `drabi wine register <name> <path>`, and `drabi wine unregister <name>`; registration accepts an executable or a Wine build root and stores an absolute validated path in the Wine runtime settings.

- [ ] **Step 1: Write failing integration tests** for scanning/registering WineHQ-like executable fixtures, resolving a managed-root fixture, and rejecting a Proton runner selected under Wine (and vice versa).
- [ ] **Step 2: Run those tests** and confirm the new commands and validation are absent.
- [ ] **Step 3: Implement Wine validation, resolution, scan, and registration**; keep Wine entries separate from legacy UMU external registrations.
- [ ] **Step 4: Run focused tests** and confirm mismatches fail before launch and registration round-trips through config.
- [ ] **Step 5: Commit** as `feat: resolve Wine runners by runtime`.

### Task 3: Wine command dispatch and prefix tools

**Files:**
- Modify: `src/launch.rs`
- Modify: `src/prefixes.rs`
- Modify: `src/main.rs`
- Modify: `tests/cli.rs`

**Interfaces:**
- Extend launch options with `runtime: Option<Runtime>` and derive runtime/runner using CLI → game → global precedence.
- Build UMU commands only for `ResolvedRunner::Proton`; build direct Wine commands only for `ResolvedRunner::Wine`.
- Add Wine prefix initialization with the selected runner's `wineboot --init`.
- Route `winecfg`, `regedit`, `control`, and Winetricks through the selected runtime and `WINEPREFIX`.

- [ ] **Step 1: Write failing fixture tests** asserting Wine dry-run argv, Wine launch exit status, Wine prefix creation via `wineboot --init`, and that neither operation invokes the UMU fixture.
- [ ] **Step 2: Run focused tests** and confirm they fail against current UMU-only launch.
- [ ] **Step 3: Implement runtime-specific command builders and prefix tool dispatch** while preserving UMU's current environment cleanup and Proton compatibility runtime handling.
- [ ] **Step 4: Run focused tests**; also assert `--runtime umu --runner <wine>` fails before any fixture executes.
- [ ] **Step 5: Commit** as `feat: launch and manage prefixes with Wine`.

### Task 4: Persist runtime across game operations

**Files:**
- Modify: `src/main.rs`
- Modify: `src/installation.rs`
- Modify: `src/game_session.rs` only if launch options do not already carry the saved `GameFile`
- Modify: `tests/cli.rs`

**Interfaces:**
- Add `--runtime` to `game add` and `game install`; save the resolved runtime and runner in the game's TOML.
- Registered launch, game session launch, install, and uninstall use the saved runtime and runner.
- An explicit `run --runtime` overrides the saved runtime; if the saved runner belongs to another runtime, use the selected runtime's default unless `--runner` is explicitly supplied.

- [ ] **Step 1: Write failing tests** for runtime persistence on `game add` and `game install`, saved-runtime uninstall, runtime override, and legacy-game UMU behavior.
- [ ] **Step 2: Run the focused tests** and confirm saved Wine games currently route through UMU.
- [ ] **Step 3: Implement runtime persistence and propagate the selection** through registration, installer/uninstaller, and game-session paths.
- [ ] **Step 4: Run the focused tests** and confirm launch/install/uninstall each use the expected runtime fixture.
- [ ] **Step 5: Commit** as `feat: persist game runtime selection`.

### Task 5: Managed Kron4ek Wine releases and safe removal

**Files:**
- Create: `src/wine_releases.rs`
- Modify: `src/main.rs`
- Modify: `src/runner.rs` or shared runner lease helper, keeping provider-specific behavior explicit
- Modify: `tests/cli.rs`

**Interfaces:**
- Add `drabi wine list [--available]`, `search`, `install`, `update`, and `remove`.
- Add a Kron4ek provider parser that selects Linux archives for the current architecture and supported build variants, verifies SHA-256 metadata or the provider's checksum file, validates the extracted `bin/wine` and prefix helpers, then atomically publishes under `data/runners/wine/<version>`.
- Add managed Wine leases and removal checks for runtime-scoped defaults, external registrations, saved games, and active launches.
- Do not fetch authenticated Actions artifacts or build Wine-TkG source; report managed TkG downloads unavailable when the public artifact contract is not met.

- [ ] **Step 1: Write failing provider fixture tests** for search/list, supported architecture selection, successful install, checksum mismatch, wrong archive layout, and guarded removal.
- [ ] **Step 2: Run the focused provider tests** and confirm provider commands are not implemented.
- [ ] **Step 3: Implement Kron4ek metadata/archive handling** using staged downloads, strict URL/architecture validation, digest verification, and atomic publication.
- [ ] **Step 4: Implement Wine leases and reference-aware removal** without deleting prefixes or external runner files.
- [ ] **Step 5: Run the provider tests**; verify failed installs leave no published runner and failed removals preserve data.
- [ ] **Step 6: Commit** as `feat: manage verified Kron4ek Wine builds`.

### Task 6: Doctor, documentation, and full verification

**Files:**
- Modify: `src/main.rs`
- Modify: `README.md`
- Modify: `docs/user-guide.md`
- Modify: `docs/context.md`
- Create: `docs/decisions/0002-support-wine-runtime.md`
- Modify: `examples/config.toml`
- Modify: `tests/cli.rs`

- [ ] **Step 1: Add failing help/completion/doctor tests** for the Wine namespace and runtime-specific health checks.
- [ ] **Step 2: Implement runtime-aware diagnostics** and add CLI descriptions/completions through clap.
- [ ] **Step 3: Document setup, precedence, WineHQ external registration, Kron4ek managed installs, TkG limitations, and prefix behavior; record the runtime decision.**
- [ ] **Step 4: Run focused CLI tests:** `cargo test --locked --test cli`.
- [ ] **Step 5: Run project checks:** `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`.
- [ ] **Step 6: Run `graphify update .` and inspect the tracked diff** to ensure only intended source/docs/graph changes are included.
- [ ] **Step 7: Commit** as `docs: document runtime-aware Wine support` (docs/tests may be split if the implementation diff warrants it).
