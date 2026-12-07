# Graph Report - fix-16-wine-managed-lifecycle  (2026-12-07)

## Corpus Check
- 34 files · ~38,239 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 2, .toml 2)

## Summary
- 716 nodes · 1873 edges · 39 communities (37 shown, 2 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 59 edges (avg confidence: 0.75)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `1fb7ba49`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Paths
- cli.rs
- drabi
- discovery.rs
- main.rs
- artwork.rs
- launch.rs
- Using drabi
- Managed Wine lifecycle
- releases.rs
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
- installation.rs
- ADR 0001 · Delegate Windows execution to UMU
- Working on drabi
- Format
- Contributing

## God Nodes (most connected - your core abstractions)
1. `Paths` - 107 edges
2. `executable()` - 39 edges
3. `Runtime` - 27 edges
4. `execute()` - 27 edges
5. `run_target()` - 25 edges
6. `GameFile` - 24 edges
7. `game_action()` - 23 edges
8. `Action` - 20 edges
9. `GameAction` - 20 edges
10. `atomic_write()` - 19 edges

## Surprising Connections (you probably didn't know these)
- `game_session_is_available_to_independent_launchers()` --calls--> `status()`  [INFERRED]
  tests/cli.rs → src/game_session.rs
- `publish_version()` --references--> `publish`  [INFERRED]
  src/runtime.rs → .github/workflows/release.yml
- `record()` --calls--> `atomic_write()`  [INFERRED]
  src/lifecycle.rs → src/config.rs
- `write_recent()` --calls--> `atomic_write()`  [INFERRED]
  src/lifecycle.rs → src/config.rs
- `Action` --references--> `Options`  [INFERRED]
  src/main.rs → src/launch.rs

## Import Cycles
- 2-file cycle: `src/runner.rs -> src/wine_runner.rs -> src/runner.rs`

## Communities (39 total, 2 thin omitted)

### Community 0 - "Paths"
Cohesion: 0.13
Nodes (35): Paths, execute(), winetricks(), Asset, asset_url(), available(), Build, Staging (+27 more)

### Community 1 - "cli.rs"
Cohesion: 0.12
Nodes (63): add_post_exit_hook(), artwork_is_fetched_after_registration_and_reused_offline(), blocks_removal_during_managed_and_detached_launches(), check_runner_release(), creates_updates_and_removes_desktop_entries(), discovery_pe(), discovery_shortcut(), doctor_checks_the_selected_wine_runtime_without_requiring_umu() (+55 more)

### Community 2 - "drabi"
Cohesion: 0.20
Nodes (10): Commands, Configuration and development, Contributing, Download a binary manually, drabi, Install on Linux, Installation and updates, Publish a release (+2 more)

### Community 3 - "discovery.rs"
Cohesion: 0.13
Nodes (26): auxiliary(), Candidate, candidates(), drive_root(), extension(), find_uninstall(), icon_exe(), is_exe() (+18 more)

### Community 4 - "main.rs"
Cohesion: 0.08
Nodes (20): DefaultSettings, Desktop, Game, GameFile, Installation, parse_game(), Prefix, Runner (+12 more)

### Community 5 - "artwork.rs"
Cohesion: 0.12
Nodes (30): API, Asset, asset_path(), curl(), directory(), discover(), download_kind(), encode() (+22 more)

### Community 6 - "launch.rs"
Cohesion: 0.07
Nodes (42): start_game(), add_compatibility_runtimes(), check_creatable_prefix(), check_prefix(), create_prefix_at(), create_prefix_with_runtime(), create_prefix_with_runtime_and_lease(), exit_code() (+34 more)

### Community 8 - "Using drabi"
Cohesion: 0.15
Nodes (13): Add a game to your application menu, Download SteamGridDB artwork, Frontend integration, Install and uninstall a Windows game, Pick and update Proton, Read output from scripts, Reuse an existing installation, Run lifecycle hooks, track playtime or detach (+5 more)

### Community 9 - "Managed Wine lifecycle"
Cohesion: 0.20
Nodes (10): Approaches, Constraints and risks, Current behavior and risks, Design, Goals, Implementation notes, Intent, Managed Wine lifecycle (+2 more)

### Community 10 - "releases.rs"
Cohesion: 0.10
Nodes (36): list_runners(), Asset, asset_url(), available(), family(), install(), install_release(), is_managed() (+28 more)

### Community 11 - "distribution.py"
Cohesion: 0.20
Nodes (4): confirm_purge(), executable(), run(), test_distribution()

### Community 12 - "Action"
Cohesion: 0.14
Nodes (13): Action, Completions, Doctor, Game, Prefix, Proton, Run, SessionRun (+5 more)

### Community 13 - "GameAction"
Cohesion: 0.12
Nodes (17): GameAction, Add, Artwork, CreateShortcut, Edit, Install, Library, List (+9 more)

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
Cohesion: 0.07
Nodes (30): doctor(), game_ids(), list_wine_runners(), path_has_executable(), find_tool(), Gamescope, Performance, require() (+22 more)

### Community 34 - "installation.rs"
Cohesion: 0.07
Nodes (45): atomic_write(), atomic_write_bytes(), validate_id(), create(), embedded_icon(), entry_path(), remove(), remove_if_present() (+37 more)

### Community 35 - "ADR 0001 · Delegate Windows execution to UMU"
Cohesion: 0.33
Nodes (6): ADR 0001 · Delegate Windows execution to UMU, Alternatives considered, Context, Decision, References, Status

### Community 36 - "Working on drabi"
Cohesion: 0.40
Nodes (5): Code map, graphify, Invariants, Mandatory contribution workflow, Working on drabi

### Community 37 - "Format"
Cohesion: 0.25
Nodes (6): Format, Json, Text, json(), list(), inspect()

### Community 38 - "Contributing"
Cohesion: 0.50
Nodes (4): AI-assisted contributions, Contributing, Repository safety, Workflow

## Knowledge Gaps
- **63 isolated node(s):** `Staging`, `StagingTkg`, `Vanilla`, `Dw`, `Ge` (+58 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 230 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Paths` connect `Paths` to `runtime.rs`, `installation.rs`, `main.rs`, `artwork.rs`, `launch.rs`, `Format`, `releases.rs`?**
  _High betweenness centrality (0.146) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `run_target()` (e.g. with `validate_env()` and `PrefixLease`) actually correct?**
  _`run_target()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Staging`, `StagingTkg`, `Vanilla` to the rest of the system?**
  _63 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Paths` be split into smaller, more focused modules?**
  _Cohesion score 0.12513842746400886 - nodes in this community are weakly interconnected._
- **Why does `publish` connect `publish` to `runtime.rs`, `steps`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Should `cli.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12432432432432433 - nodes in this community are weakly interconnected._
- **Why does `publish_version()` connect `runtime.rs` to `publish`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._