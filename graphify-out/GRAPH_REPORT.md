# Graph Report - fix-16-wine-managed-lifecycle  (2026-12-07)

## Corpus Check
- 38 files · ~48,363 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 2, .toml 2)

## Summary
- 811 nodes · 2047 edges · 49 communities (46 shown, 3 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 68 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a25fe144`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Paths
- cli.rs
- drabi
- installation.rs
- runtime.rs
- artwork.rs
- launch.rs
- Using drabi
- Managed Wine lifecycle
- Paths
- distribution.py
- Action
- GameAction
- publish
- Runtime-aware Wine support
- Review Focus
- drabi project context
- steps
- ProtonAction
- WineAction
- build
- PrefixAction
- with
- uninstall.sh
- validate-tag
- include
- env
- install.sh
- ADR 0002 · Add a direct Wine runtime
- on
- ADR 0003 · Wait for managed Wine runtime shutdown
- drabi
- Format
- prefixes.rs
- ADR 0001 · Delegate Windows execution to UMU
- Working on drabi
- config.rs
- Contributing
- lifecycle.rs
- Review Focus
- Wine Lifecycle Hardening Design
- Wine Prefix Identity and Lifecycle Supervision
- SessionAction
- Review Focus
- main.rs
- pathbuf
- desktop.rs
- Serialize

## God Nodes (most connected - your core abstractions)
1. `Paths` - 108 edges
2. `executable()` - 45 edges
3. `Runtime` - 27 edges
4. `run_target()` - 25 edges
5. `GameFile` - 24 edges
6. `Action` - 21 edges
7. `GameAction` - 20 edges
8. `atomic_write()` - 19 edges
9. `PrefixIdentity` - 18 edges
10. `lease()` - 17 edges

## Surprising Connections (you probably didn't know these)
- `game_session_is_available_to_independent_launchers()` --calls--> `status()`  [INFERRED]
  tests/cli.rs → src/game_session.rs
- `publish_version()` --references--> `publish`  [INFERRED]
  src/runtime.rs → .github/workflows/release.yml
- `DetachedWaiter` --references--> `PrefixIdentity`  [INFERRED]
  src/lifecycle.rs → src/prefixes.rs
- `configure_wine_worker()` --references--> `PrefixIdentity`  [INFERRED]
  src/lifecycle.rs → src/prefixes.rs
- `run_wine_managed()` --references--> `PrefixIdentity`  [INFERRED]
  src/lifecycle.rs → src/prefixes.rs

## Import Cycles
- 2-file cycle: `src/runner.rs -> src/wine_runner.rs -> src/runner.rs`

## Communities (49 total, 3 thin omitted)

### Community 0 - "Paths"
Cohesion: 0.13
Nodes (32): Asset, asset_url(), available(), Build, Staging, StagingTkg, Vanilla, Candidate (+24 more)

### Community 1 - "cli.rs"
Cohesion: 0.12
Nodes (71): add_post_exit_hook(), artwork_is_fetched_after_registration_and_reused_offline(), blocks_removal_during_managed_and_detached_launches(), check_runner_release(), creates_updates_and_removes_desktop_entries(), detached_wine_holds_prefix_and_runner_leases_until_server_exit(), discovery_pe(), discovery_shortcut() (+63 more)

### Community 2 - "drabi"
Cohesion: 0.20
Nodes (10): Commands, Configuration and development, Contributing, Download a binary manually, drabi, Install on Linux, Installation and updates, Publish a release (+2 more)

### Community 3 - "installation.rs"
Cohesion: 0.09
Nodes (38): available_id(), auxiliary(), Candidate, candidates(), drive_root(), extension(), find_uninstall(), icon_exe() (+30 more)

### Community 4 - "runtime.rs"
Cohesion: 0.18
Nodes (12): Asset, curl(), DOWNLOADS, ensure_installed(), entry(), install_latest(), install_or_update(), preserves_an_incomplete_version_when_publishing_a_repair() (+4 more)

### Community 5 - "artwork.rs"
Cohesion: 0.15
Nodes (23): API, Asset, asset_path(), curl(), discover(), download_kind(), encode(), fetch() (+15 more)

### Community 6 - "launch.rs"
Cohesion: 0.10
Nodes (36): DefaultSettings, Runtime, Umu, Wine, RuntimeDefaults, RuntimeSettings, Settings, validate_env() (+28 more)

### Community 8 - "Using drabi"
Cohesion: 0.15
Nodes (13): Add a game to your application menu, Download SteamGridDB artwork, Frontend integration, Install and uninstall a Windows game, Pick and update Proton, Read output from scripts, Reuse an existing installation, Run lifecycle hooks, track playtime or detach (+5 more)

### Community 9 - "Managed Wine lifecycle"
Cohesion: 0.20
Nodes (10): Approaches, Constraints and risks, Current behavior and risks, Design, Goals, Implementation notes, Intent, Managed Wine lifecycle (+2 more)

### Community 10 - "Paths"
Cohesion: 0.06
Nodes (61): directory(), atomic_write(), parse_game(), Paths, validate_id(), forget_recent(), note_launch(), playtime() (+53 more)

### Community 11 - "distribution.py"
Cohesion: 0.20
Nodes (4): confirm_purge(), executable(), run(), test_distribution()

### Community 12 - "Action"
Cohesion: 0.13
Nodes (14): Action, Completions, Doctor, Game, Prefix, Proton, Run, SessionRun (+6 more)

### Community 13 - "GameAction"
Cohesion: 0.14
Nodes (14): GameAction, Add, Artwork, CreateShortcut, Edit, Install, Library, List (+6 more)

### Community 14 - "publish"
Cohesion: 0.17
Nodes (12): concurrency, cancel-in-progress, group, jobs, publish, name, permissions, contents (+4 more)

### Community 15 - "Runtime-aware Wine support"
Cohesion: 0.18
Nodes (10): Approaches, Configuration, Constraints, Goals, Intent, Interface and behavior, Non-goals, Open to implementation (+2 more)

### Community 16 - "Review Focus"
Cohesion: 0.20
Nodes (9): Global Constraints, Review Focus, Runtime-aware Wine Support Implementation Plan, Task 1: Runtime-scoped configuration and legacy compatibility, Task 2: Runtime-aware runner resolution and Wine external runners, Task 3: Wine command dispatch and prefix tools, Task 4: Persist runtime across game operations, Task 5: Managed Kron4ek Wine releases and safe removal (+1 more)

### Community 17 - "drabi project context"
Cohesion: 0.22
Nodes (9): Audit follow-up, Design details, drabi project context, Feature follow-up, Frabi frontend integration, Game installer workflow, Goal, MVP acceptance flow (+1 more)

### Community 18 - "steps"
Cohesion: 0.36
Nodes (9): steps, steps, id, name, run, shell, uses, working-directory (+1 more)

### Community 19 - "ProtonAction"
Cohesion: 0.22
Nodes (9): ProtonAction, Install, List, Register, Remove, Scan, Search, Unregister (+1 more)

### Community 20 - "WineAction"
Cohesion: 0.22
Nodes (9): WineAction, Install, List, Register, Remove, Scan, Search, Unregister (+1 more)

### Community 21 - "build"
Cohesion: 0.25
Nodes (8): env, if, needs, runs-on, timeout-minutes, LZMA_API_STATIC, TARGET, build

### Community 22 - "PrefixAction"
Cohesion: 0.25
Nodes (8): PrefixAction, Control, Create, Inspect, List, Regedit, Winecfg, Winetricks

### Community 23 - "with"
Cohesion: 0.29
Nodes (7): with, if-no-files-found, merge-multiple, name, path, pattern, persist-credentials

### Community 24 - "uninstall.sh"
Cohesion: 0.62
Nodes (6): fail(), main(), purge_config(), purge_data(), remove_owned(), uninstall.sh script

### Community 25 - "validate-tag"
Cohesion: 0.33
Nodes (6): validate-tag, prerelease, valid, outputs, permissions, runs-on

### Community 26 - "include"
Cohesion: 0.40
Nodes (5): strategy, runner, target, include, matrix

### Community 27 - "env"
Cohesion: 0.50
Nodes (4): GH_TOKEN, PRERELEASE, TAG, env

### Community 28 - "install.sh"
Cohesion: 0.83
Nodes (3): fail(), main(), install.sh script

### Community 29 - "ADR 0002 · Add a direct Wine runtime"
Cohesion: 0.29
Nodes (7): ADR 0002 · Add a direct Wine runtime, Alternatives considered, Consequences, Context, Decision, References, Status

### Community 30 - "on"
Cohesion: 0.67
Nodes (3): on, push, tags

### Community 31 - "ADR 0003 · Wait for managed Wine runtime shutdown"
Cohesion: 0.29
Nodes (7): ADR 0003 · Wait for managed Wine runtime shutdown, Alternatives considered, Consequences, Context, Decision, References, Status

### Community 33 - "Format"
Cohesion: 0.33
Nodes (6): list_runners(), list_wine_runners(), Format, Json, Text, print_releases()

### Community 34 - "prefixes.rs"
Cohesion: 0.08
Nodes (32): GameCard, handle_shutdown(), lease_path(), library(), run_game(), Running, running(), Busy (+24 more)

### Community 35 - "ADR 0001 · Delegate Windows execution to UMU"
Cohesion: 0.33
Nodes (6): ADR 0001 · Delegate Windows execution to UMU, Alternatives considered, Context, Decision, References, Status

### Community 36 - "Working on drabi"
Cohesion: 0.40
Nodes (5): Code map, graphify, Invariants, Mandatory contribution workflow, Working on drabi

### Community 37 - "config.rs"
Cohesion: 0.30
Nodes (7): Desktop, Game, GameFile, Installation, Prefix, Runner, Umu

### Community 38 - "Contributing"
Cohesion: 0.50
Nodes (4): AI-assisted contributions, Contributing, Repository safety, Workflow

### Community 39 - "lifecycle.rs"
Cohesion: 0.07
Nodes (31): configure_wine_worker(), detach(), DetachedWaiter, Launcher, Wine, executable(), failed_wine_launcher_spawn_still_waits_for_server_shutdown(), install_shutdown_handler() (+23 more)

### Community 40 - "Review Focus"
Cohesion: 0.25
Nodes (7): Global Constraints, Review Focus, Task 1: Stabilize Prefix Lease Identity, Task 2: Keep Detached Wine Ownership Through Runtime Shutdown, Task 3: Forward Signals and Escalate an Unresponsive Wine Launcher, Task 4: Prove Wineserver Recovery and Update Lifecycle Documentation, Wine Lifecycle Hardening Implementation Plan

### Community 41 - "Wine Lifecycle Hardening Design"
Cohesion: 0.29
Nodes (6): Approaches, Constraints and validation, Findings, Goals and non-goals, Intent, Wine Lifecycle Hardening Design

### Community 42 - "Wine Prefix Identity and Lifecycle Supervision"
Cohesion: 0.13
Nodes (14): Approaches Considered, Audit Findings, Behavior to Preserve, Bounded wineserver control attempts, Goals, Identity-bound prefix lease, Implementation Calls, Intent (+6 more)

### Community 43 - "SessionAction"
Cohesion: 0.67
Nodes (3): SessionAction, Start, Status

### Community 44 - "Review Focus"
Cohesion: 0.22
Nodes (8): Global Constraints, Review Focus, Task 1: Bind PrefixLease to a Resolved Identity, Task 2: Enforce the Lease at Every Wine Prefix Boundary, Task 3: Make the Existing Wine Worker Own Managed Lifecycles, Task 4: Bound Wineserver Control Attempts Without Weakening Fail-Closed Cleanup, Task 5: Document, Verify, and Update PR #17, Wine Prefix Identity and Lifecycle Supervision Implementation Plan

### Community 45 - "main.rs"
Cohesion: 0.16
Nodes (4): GameRow, main(), path_has_executable(), RunnerRow

### Community 46 - "pathbuf"
Cohesion: 0.21
Nodes (5): find_tool(), Gamescope, Performance, require(), wrappers()

### Community 47 - "desktop.rs"
Cohesion: 0.33
Nodes (8): atomic_write_bytes(), create(), embedded_icon(), entry_path(), remove(), remove_if_present(), value(), write_icon_key()

## Knowledge Gaps
- **66 isolated node(s):** `Launcher`, `Wine`, `Staging`, `StagingTkg`, `Vanilla` (+61 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 273 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Paths` connect `Paths` to `Paths`, `Format`, `prefixes.rs`, `installation.rs`, `runtime.rs`, `config.rs`, `artwork.rs`, `launch.rs`, `lifecycle.rs`, `main.rs`, `desktop.rs`?**
  _High betweenness centrality (0.142) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `run_target()` (e.g. with `validate_env()` and `PrefixLease`) actually correct?**
  _`run_target()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Launcher`, `Wine`, `Staging` to the rest of the system?**
  _66 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Paths` be split into smaller, more focused modules?**
  _Cohesion score 0.1337126600284495 - nodes in this community are weakly interconnected._
- **Why does `publish` connect `publish` to `steps`, `runtime.rs`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._
- **Should `cli.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11813106082868058 - nodes in this community are weakly interconnected._
- **Why does `publish_version()` connect `runtime.rs` to `publish`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._