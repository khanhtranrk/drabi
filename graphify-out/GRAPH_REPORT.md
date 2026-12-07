# Graph Report - fix-16-wine-managed-lifecycle  (2026-12-07)

## Corpus Check
- 34 files · ~38,082 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 2, .toml 2)

## Summary
- 713 nodes · 1858 edges · 38 communities (35 shown, 3 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 59 edges (avg confidence: 0.75)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a0258881`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- wine_releases.rs
- cli.rs
- runtime.rs
- installation.rs
- main.rs
- artwork.rs
- launch.rs
- game_session.rs
- Using drabi
- Managed Wine lifecycle
- Source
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
- Format
- on
- SessionAction
- drabi
- doctor
- installation.rs
- prefixes.rs
- performance.rs
- Serialize

## God Nodes (most connected - your core abstractions)
1. `Paths` - 107 edges
2. `executable()` - 38 edges
3. `Runtime` - 27 edges
4. `execute()` - 27 edges
5. `run_target()` - 25 edges
6. `GameFile` - 24 edges
7. `game_action()` - 23 edges
8. `Action` - 20 edges
9. `GameAction` - 20 edges
10. `uninstall()` - 19 edges

## Surprising Connections (you probably didn't know these)
- `game_session_is_available_to_independent_launchers()` --calls--> `status()`  [INFERRED]
  tests/cli.rs → src/game_session.rs
- `publish_version()` --references--> `publish`  [INFERRED]
  src/runtime.rs → .github/workflows/release.yml
- `Action` --references--> `Options`  [INFERRED]
  src/main.rs → src/launch.rs
- `run_with_prefix_lease()` --references--> `PrefixLease`  [INFERRED]
  src/launch.rs → src/prefixes.rs
- `run_target()` --references--> `PrefixLease`  [INFERRED]
  src/launch.rs → src/prefixes.rs

## Import Cycles
- 2-file cycle: `src/runner.rs -> src/wine_runner.rs -> src/runner.rs`

## Communities (38 total, 3 thin omitted)

### Community 0 - "wine_releases.rs"
Cohesion: 0.12
Nodes (32): Asset, asset_url(), available(), Build, Staging, StagingTkg, Vanilla, Candidate (+24 more)

### Community 1 - "cli.rs"
Cohesion: 0.13
Nodes (60): add_post_exit_hook(), artwork_is_fetched_after_registration_and_reused_offline(), blocks_removal_during_managed_and_detached_launches(), check_runner_release(), creates_updates_and_removes_desktop_entries(), discovery_pe(), discovery_shortcut(), doctor_checks_the_selected_wine_runtime_without_requiring_umu() (+52 more)

### Community 2 - "runtime.rs"
Cohesion: 0.20
Nodes (8): Asset, curl(), DOWNLOADS, install_latest(), preserves_an_incomplete_version_when_publishing_a_repair(), publish_version(), Release, RELEASES

### Community 3 - "installation.rs"
Cohesion: 0.13
Nodes (26): auxiliary(), Candidate, candidates(), drive_root(), extension(), find_uninstall(), icon_exe(), is_exe() (+18 more)

### Community 4 - "main.rs"
Cohesion: 0.13
Nodes (11): Desktop, Game, GameFile, Installation, Prefix, Runner, Umu, GameRow (+3 more)

### Community 5 - "artwork.rs"
Cohesion: 0.06
Nodes (66): API, Asset, asset_path(), curl(), directory(), discover(), download_kind(), encode() (+58 more)

### Community 6 - "launch.rs"
Cohesion: 0.05
Nodes (48): DefaultSettings, Runtime, Umu, Wine, RuntimeDefaults, RuntimeSettings, Settings, validate_env() (+40 more)

### Community 8 - "Using drabi"
Cohesion: 0.06
Nodes (32): Code map, graphify, Invariants, Mandatory contribution workflow, Working on drabi, AI-assisted contributions, Contributing, Repository safety (+24 more)

### Community 9 - "Managed Wine lifecycle"
Cohesion: 0.06
Nodes (30): ADR 0001 · Delegate Windows execution to UMU, Alternatives considered, Context, Decision, References, Status, ADR 0002 · Add a direct Wine runtime, Alternatives considered (+22 more)

### Community 10 - "Source"
Cohesion: 0.14
Nodes (29): execute(), Asset, asset_url(), available(), family(), install(), install_release(), lease() (+21 more)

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

### Community 29 - "Format"
Cohesion: 0.67
Nodes (3): Format, Json, Text

### Community 30 - "on"
Cohesion: 0.67
Nodes (3): on, push, tags

### Community 31 - "SessionAction"
Cohesion: 0.67
Nodes (3): SessionAction, Start, Status

### Community 33 - "doctor"
Cohesion: 0.11
Nodes (25): doctor(), list_runners(), list_wine_runners(), path_has_executable(), find_tool(), is_managed(), steam_runner(), steam_runners() (+17 more)

### Community 34 - "installation.rs"
Cohesion: 0.28
Nodes (3): operation_lock(), OWNER, select()

### Community 35 - "prefixes.rs"
Cohesion: 0.25
Nodes (12): lease(), list(), paths(), prefix_identity(), prefix_lease_coalesces_canonical_aliases(), prefix_lease_normalizes_not_yet_created_paths(), prefix_lease_rejects_a_second_owner(), PrefixLease (+4 more)

### Community 36 - "performance.rs"
Cohesion: 0.31
Nodes (4): Gamescope, Performance, require(), wrappers()

## Knowledge Gaps
- **63 isolated node(s):** `Staging`, `StagingTkg`, `Vanilla`, `Dw`, `Ge` (+58 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 230 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Paths` connect `artwork.rs` to `wine_releases.rs`, `doctor`, `installation.rs`, `prefixes.rs`, `main.rs`, `runtime.rs`, `launch.rs`, `game_session.rs`, `Source`?**
  _High betweenness centrality (0.147) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `run_target()` (e.g. with `validate_env()` and `PrefixLease`) actually correct?**
  _`run_target()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Staging`, `StagingTkg`, `Vanilla` to the rest of the system?**
  _63 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `wine_releases.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12307692307692308 - nodes in this community are weakly interconnected._
- **Why does `publish` connect `publish` to `steps`, `runtime.rs`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Should `cli.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12910798122065728 - nodes in this community are weakly interconnected._
- **Why does `publish_version()` connect `runtime.rs` to `publish`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._