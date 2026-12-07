# Graph Report - fix-16-wine-managed-lifecycle  (2026-12-07)

## Corpus Check
- 36 files · ~41,897 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 2, .toml 2)

## Summary
- 748 nodes · 1902 edges · 43 communities (41 shown, 2 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 59 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a2ffc7db`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- wine_releases.rs
- cli.rs
- drabi
- installation.rs
- config.rs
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
- runtime.rs
- main.rs
- ADR 0001 · Delegate Windows execution to UMU
- Working on drabi
- Format
- Contributing
- lifecycle.rs
- Review Focus
- Wine Lifecycle Hardening Design
- SessionAction

## God Nodes (most connected - your core abstractions)
1. `Paths` - 107 edges
2. `executable()` - 42 edges
3. `Runtime` - 27 edges
4. `run_target()` - 26 edges
5. `GameFile` - 24 edges
6. `Action` - 21 edges
7. `GameAction` - 20 edges
8. `atomic_write()` - 19 edges
9. `uninstall()` - 18 edges
10. `execute()` - 15 edges

## Surprising Connections (you probably didn't know these)
- `game_session_is_available_to_independent_launchers()` --calls--> `status()`  [INFERRED]
  tests/cli.rs → src/game_session.rs
- `publish_version()` --references--> `publish`  [INFERRED]
  src/runtime.rs → .github/workflows/release.yml
- `Action` --references--> `Options`  [INFERRED]
  src/main.rs → src/launch.rs
- `run_target()` --calls--> `validate_env()`  [INFERRED]
  src/launch.rs → src/config.rs
- `wine_command()` --references--> `WineRunner`  [INFERRED]
  src/launch.rs → src/wine_runner.rs

## Import Cycles
- 2-file cycle: `src/runner.rs -> src/wine_runner.rs -> src/runner.rs`

## Communities (43 total, 2 thin omitted)

### Community 0 - "wine_releases.rs"
Cohesion: 0.12
Nodes (32): Asset, asset_url(), available(), Build, Staging, StagingTkg, Vanilla, Candidate (+24 more)

### Community 1 - "cli.rs"
Cohesion: 0.12
Nodes (67): add_post_exit_hook(), artwork_is_fetched_after_registration_and_reused_offline(), blocks_removal_during_managed_and_detached_launches(), check_runner_release(), creates_updates_and_removes_desktop_entries(), detached_wine_holds_prefix_and_runner_leases_until_server_exit(), discovery_pe(), discovery_shortcut() (+59 more)

### Community 2 - "drabi"
Cohesion: 0.20
Nodes (10): Commands, Configuration and development, Contributing, Download a binary manually, drabi, Install on Linux, Installation and updates, Publish a release (+2 more)

### Community 3 - "installation.rs"
Cohesion: 0.10
Nodes (38): available_id(), auxiliary(), Candidate, candidates(), drive_root(), extension(), find_uninstall(), icon_exe() (+30 more)

### Community 4 - "config.rs"
Cohesion: 0.06
Nodes (40): atomic_write(), atomic_write_bytes(), DefaultSettings, Desktop, Game, GameFile, Installation, parse_game() (+32 more)

### Community 5 - "artwork.rs"
Cohesion: 0.14
Nodes (24): API, Asset, asset_path(), curl(), directory(), discover(), download_kind(), encode() (+16 more)

### Community 6 - "launch.rs"
Cohesion: 0.07
Nodes (56): handle_shutdown(), lease_path(), run_game(), Running, running(), Busy, Game, Idle (+48 more)

### Community 8 - "Using drabi"
Cohesion: 0.15
Nodes (13): Add a game to your application menu, Download SteamGridDB artwork, Frontend integration, Install and uninstall a Windows game, Pick and update Proton, Read output from scripts, Reuse an existing installation, Run lifecycle hooks, track playtime or detach (+5 more)

### Community 9 - "Managed Wine lifecycle"
Cohesion: 0.20
Nodes (10): Approaches, Constraints and risks, Current behavior and risks, Design, Goals, Implementation notes, Intent, Managed Wine lifecycle (+2 more)

### Community 10 - "Paths"
Cohesion: 0.12
Nodes (31): Paths, Asset, asset_url(), available(), family(), install(), install_release(), lease() (+23 more)

### Community 11 - "distribution.py"
Cohesion: 0.20
Nodes (4): confirm_purge(), executable(), run(), test_distribution()

### Community 12 - "Action"
Cohesion: 0.14
Nodes (13): Action, Completions, Doctor, Game, Prefix, Proton, Run, SessionRun (+5 more)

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

### Community 33 - "runtime.rs"
Cohesion: 0.08
Nodes (20): json(), list(), find_tool(), Gamescope, Performance, require(), wrappers(), executable() (+12 more)

### Community 34 - "main.rs"
Cohesion: 0.16
Nodes (10): forget_recent(), Cli, edit_game(), game_action(), game_ids(), GameRow, main(), path_has_executable() (+2 more)

### Community 35 - "ADR 0001 · Delegate Windows execution to UMU"
Cohesion: 0.33
Nodes (6): ADR 0001 · Delegate Windows execution to UMU, Alternatives considered, Context, Decision, References, Status

### Community 36 - "Working on drabi"
Cohesion: 0.40
Nodes (5): Code map, graphify, Invariants, Mandatory contribution workflow, Working on drabi

### Community 37 - "Format"
Cohesion: 0.40
Nodes (5): list_runners(), list_wine_runners(), Format, Json, Text

### Community 38 - "Contributing"
Cohesion: 0.50
Nodes (4): AI-assisted contributions, Contributing, Repository safety, Workflow

### Community 39 - "lifecycle.rs"
Cohesion: 0.07
Nodes (23): GameCard, library(), detach(), DetachedWaiter, Launcher, Wine, failed_wine_launcher_spawn_still_waits_for_server_shutdown(), last_played() (+15 more)

### Community 40 - "Review Focus"
Cohesion: 0.25
Nodes (7): Global Constraints, Review Focus, Task 1: Stabilize Prefix Lease Identity, Task 2: Keep Detached Wine Ownership Through Runtime Shutdown, Task 3: Forward Signals and Escalate an Unresponsive Wine Launcher, Task 4: Prove Wineserver Recovery and Update Lifecycle Documentation, Wine Lifecycle Hardening Implementation Plan

### Community 41 - "Wine Lifecycle Hardening Design"
Cohesion: 0.29
Nodes (6): Approaches, Constraints and validation, Findings, Goals and non-goals, Intent, Wine Lifecycle Hardening Design

### Community 42 - "SessionAction"
Cohesion: 0.67
Nodes (3): SessionAction, Start, Status

## Knowledge Gaps
- **66 isolated node(s):** `Idle`, `Busy`, `Launcher`, `Wine`, `Run` (+61 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 246 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Paths` connect `Paths` to `wine_releases.rs`, `runtime.rs`, `main.rs`, `installation.rs`, `config.rs`, `artwork.rs`, `launch.rs`, `lifecycle.rs`, `Format`?**
  _High betweenness centrality (0.148) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `run_target()` (e.g. with `validate_env()` and `PrefixLease`) actually correct?**
  _`run_target()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Idle`, `Busy`, `Launcher` to the rest of the system?**
  _66 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `wine_releases.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12307692307692308 - nodes in this community are weakly interconnected._
- **Why does `publish` connect `publish` to `runtime.rs`, `steps`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Should `cli.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.1210645894190198 - nodes in this community are weakly interconnected._
- **Why does `publish_version()` connect `runtime.rs` to `publish`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._