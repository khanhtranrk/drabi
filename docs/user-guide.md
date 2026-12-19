# Using drabi

## Reuse an existing installation

Find the executable, prefix and runner in your existing launcher's settings. A Proton runner folder should contain an executable file named `proton`. Register the folder under a short name, then register the game with the same prefix and runner.

```sh
drabi proton register dw "$HOME/.local/share/Steam/compatibilitytools.d/DW-Proton Latest"
drabi prefix inspect "$HOME/.wine"
drabi game add --id my-game --name "My Game" \
  --exe "$HOME/Games/My Game/Game.exe" --prefix "$HOME/.wine" --runner dw
drabi run my-game --dry-run
```

You can pass the full runner path instead of registering an alias. drabi stores a game registration separately and uses the original game files. Two games can share a Wine prefix, as a launcher and a game often do. Proton and Wine can change files in a shared prefix, so keep track of which runtime and runner the other launcher uses.

Drabi installs UMU Launcher when a Proton game needs it and the active launcher is missing. To check for a newer UMU Launcher, run `drabi update`. UMU can still provision its own Steam Linux Runtime when needed. Direct Wine launches do not use UMU.

## Wine runners and prefixes

Select a runtime independently from its runner. `umu` uses Proton; `wine` invokes a Wine executable directly. The command-line `--runtime` takes precedence over a saved game's runtime, which takes precedence over `[default].runtime`. For old game files with a saved runner and no runtime, Drabi assumes UMU. A runner saved for a different runtime is not reused; the selected runtime's default is used unless `--runner` is supplied.

WineHQ packages are installed by the host, not by Drabi. Discover PATH executables and register a stable name when needed:

```sh
drabi wine scan
drabi wine register wine-staging /usr/bin/wine-staging
drabi prefix create "$HOME/Games/wine-prefix" --runtime wine --runner wine-staging
drabi run ./setup.exe --runtime wine --runner wine-staging \
  --prefix "$HOME/Games/wine-prefix"
```

`wine register` accepts either a Wine executable or a build root containing `bin/wine`; `wine unregister` removes only the config reference. Drabi never installs or updates privileged WineHQ system packages.

For managed builds, Drabi reads public Kron4ek GitHub release metadata and supports host-compatible Vanilla, Staging, and Staging-TkG `.tar.xz` builds when a SHA-256 digest or checksum file is available:

```sh
drabi wine list --available
drabi wine search staging-tkg
drabi wine install wine-<version>-staging-tkg-amd64
drabi wine update wine-<version>-staging-tkg-amd64
drabi wine list
drabi wine remove wine-<version>-staging-tkg-amd64
```

Use the exact build ID printed by `wine list --available`; `drabi wine install latest` selects the latest compatible Vanilla build. Installs verify the digest, archive layout, and executable `bin/wine` and `bin/wineboot` before publishing. Failed installs leave no published runner. Updates install alongside existing builds, so saved games stay pinned. Removal refuses active builds and versions selected by a runtime default, external registration, or saved game; it never deletes prefixes or external runner files. Drabi uses only public release downloads: it does not fetch authenticated Actions artifacts or build Wine from source. Wine archives are not self-contained; the host must provide Wine's shared-library dependencies.

If the public release catalog has no TkG archive with verifiable SHA-256 metadata, Wine search and available-list commands print a warning; TkG builds can still be registered as external runners.

Wine prefix creation uses the selected build's `wineboot --init`. Prefix tools and Winetricks use the same runtime and `WINEPREFIX`; pass `--runtime wine` and optionally `--runner` to override the global choice. The prefix must be initialized explicitly before a normal launch. Wine does not provide Proton's Steam Linux Runtime or Proton-specific game fixes.

For managed Wine work, drabi resolves `wineserver` from the selected runner and sets `WINESERVER` to that exact executable, overriding inherited or game-configured values. It starts Wine without a preceding wineserver control call, then uses `wineserver -w` after the launcher exits or fails to confirm that the server shut down. Each `-w` attempt is limited to 30 seconds; a timed-out or failed attempt is retried while Drabi retains the prefix and runner leases. Before the worker reports ready, Drabi allows up to 30 seconds for its startup handshake; if the worker exits early or remains unready, Drabi reports the failure and reaps it before returning.

A timeout is not proof of shutdown: only a successful `-w` against the leased prefix identity completes the session. Failed wineserver cleanup continues retrying indefinitely. Drabi prints actionable recovery guidance on the first failure and periodically thereafter, including the selected wineserver and prefix. Restore the selected runner's wineserver executable and runtime dependencies, and keep Drabi running so it can retry. Do not kill Drabi or remove or replace the prefix while shutdown is unconfirmed; Drabi retains ownership until a successful identity-verified `-w`. It does not use `wineserver -k` for normal cleanup. An external Wine client sharing the prefix can keep its server active and prolong this wait; Drabi cannot coordinate that client. Playtime recording and `post_exit` run only after the server exits. UMU/Proton keeps its existing launcher wait; drabi does not add a Proton server monitor.

Managed launches and prefix-mutating drabi operations, including prefix tools, install and uninstall, take an exclusive lease bound to the resolved absolute prefix path and, when present, its filesystem device/inode. A caller cannot reuse a held lease for a different prefix. Wine launch and cleanup use the lease-bound path, not a mutable symlink alias. If the path is replaced while a session is active, shutdown is not confirmed and ownership stays held until the path again resolves to the leased identity. Prefix paths traversing dangling symlinks are rejected.

Foreground managed Wine runs use a separate Wine worker that owns transferred prefix and selected-runner leases until server shutdown. This worker continues monitoring if the Drabi front end is killed; in that case playtime and hooks cannot run because the front end is gone. Detached Wine workers use the same identity-bound lifecycle and retain both leases. Wine prefix tools also wait for their selected wineserver before releasing the lease. A conflicting Drabi operation fails with a prefix-in-use error. This coordinates Drabi operations that use the same data directory; it cannot lock out Wine applications started by other launchers or directly by the user. An external Wine client sharing the prefix can keep the server active until that client exits.

On SIGINT, SIGTERM, or SIGHUP, drabi records the request while the worker starts and forwards it only after the worker has installed its signal handler and reported ready. It then forwards the signal to the Wine launcher process group. If the launcher has not exited after five seconds, drabi force-stops that group, then still waits for wineserver shutdown before completing the session. A launcher signal does not end a managed session while Wine clients remain active.

Global defaults are runtime-scoped:

```toml
[default]
runtime = "wine"
prefix = "~/.wine"

[runtimes.umu]
default.runner = "dw"

[runtimes.wine]
default.runner = "wine-staging"
```

Older `default_runner`, `default_prefix`, `[external_runners]`, and game files without `runtime` remain readable; legacy runner registrations are interpreted as UMU. Drabi writes the canonical runtime-scoped format when the configuration changes.

## Pick and update Proton

```sh
drabi proton search --limit 5
drabi proton install latest
drabi proton list
drabi proton update GE-Proton
```

Use `drabi proton list --available` for installable versions grouped by source. Add `--source dw`, `--source umu`, `--source ge` or `--source valve` to show one family. The default limit is five versions per family. Install a listed version by its exact name, or install the newest stable release with `drabi proton install dw`, `drabi proton install umu` or `drabi proton install ge`.

GE-Proton, DW-Proton and UMU-Proton archives are verified and installed by drabi. Valve Proton and Proton Experimental are distributed by Steam. For example, `drabi proton install proton-experimental` opens an installation request in Steam. After confirming, run `drabi proton list` to see builds installed in the default Steam library and choose `--runner proton-experimental`. For a custom Steam library, use the Proton directory as the runner path or register it with `drabi proton register`. Steam handles updates and removal for its builds.

Search lists matching stable builds from the latest 100 upstream releases. Copy the version from search to install a particular build. Downloaded versions are kept in separate directories and existing game settings keep their version. After updating, use `drabi game edit <id>` to try the new version for one game. Use `drabi proton remove <version>` to remove an unused version after its games exit. drabi blocks removal during launch sessions and prefix commands it starts. Versions explicitly selected by a saved game, the global default or an external registration are protected from removal. `drabi proton unregister <name>` only removes an external reference.

Set defaults in `${XDG_CONFIG_HOME:-$HOME/.config}/drabi/config.toml`. See [the sample config](../examples/config.toml). Runtime and runner selection follow CLI → saved game → global default. Prefix selection follows CLI → saved game → global prefix; drabi uses `~/.wine` when no prefix is specified or configured.

Without a Proton runner selection, drabi picks the first available runner in this order:

1. Registered runners, sorted by alias.
2. Runners in the Drabi data directory, sorted by directory name.
3. Detected Valve tools in Steam catalog order.

Without a Wine runner selection, it tries registered, managed, then system Wine runners. Set `default.runner` in the relevant `[runtimes.*]` table or save a runner for a game to keep using the same build.

## Set up a new game

1. Select the runtime and create a prefix with `drabi prefix create "$HOME/Games/my-prefix" --runtime <umu-or-wine> --runner <name>`.
2. Start the installer with `drabi run ./setup.exe --runtime <umu-or-wine> --prefix "$HOME/Games/my-prefix" --runner <name>`.
3. Locate the final game executable and pass it to `drabi game add --exe`. Use `--runtime` and `--runner` to save the matching selection. You can run `drabi game add` from a terminal to enter the required fields interactively.
4. Run `drabi run <id> --dry-run` to check paths and arguments, then run `drabi run <id>` to start the game.

Use `drabi run <id> --dry-run --show-env` to view the assembled command as an argument list, the working directory and environment values set by drabi. The preview leaves the inherited shell environment undisclosed. Leave out `--show-env` when sharing a preview that could contain private environment values.

`drabi run` expects the selected prefix to be initialized. `prefix list` combines the default, paths used by saved games and prefixes previously created by drabi. Choose a runner that supports Winetricks before running a verb. A Winetricks verb can make lasting changes to the prefix.

These commands use your default prefix and runner when omitted. `inspect` only checks the prefix and needs no runner.

```sh
drabi prefix inspect
drabi prefix create
drabi prefix winecfg
drabi prefix regedit
drabi prefix control
drabi prefix winetricks list-installed
```

Run `prefix create` when the selected prefix is new. To use another prefix, pass its path after the subcommand. For Winetricks use `--prefix <path>`, for example `drabi prefix winetricks list-installed --prefix "$HOME/Games/my-prefix"`. A path with a slash or an existing directory followed by verbs is also accepted in the old positional syntax. Use `--runner <name-or-path>` to override the runner. drabi runs multiple Winetricks verbs separately, reports each failure and returns the first nonzero status.

For Steam-style compatdata with a real `pfx/` directory, pass the parent compatdata path. A normal prefix and its `pfx -> .` link are supported. If `pfx` points to another directory, drabi stops because the selected runtime could replace the link. Inspect the destination and select the intended prefix before retrying. If initialization fails and leaves files behind, inspect the partial directory or create a prefix at a new empty path.

## Install and uninstall a Windows game

```sh
drabi game install "$HOME/Downloads/Game Setup.exe"
drabi game install "$HOME/Downloads/Wine Game Setup.exe" --runtime wine --runner wine-staging
drabi game install "$HOME/Downloads/Other Setup.exe" --isolated-prefix
drabi game uninstall my-game
```

The installer uses the configured runtime, prefix and runner. Use `--runtime umu|wine`, `--prefix <path>` or `--runner <name-or-path>` to override them; the selected values are saved with the game and reused for launch and uninstall. drabi initializes a new prefix with the selected runtime when needed. It waits for the installer and compares Wine's uninstall registry, new or changed shortcuts, and executable metadata. A valid Desktop or Start Menu shortcut has priority. If discovery is inconclusive, drabi asks you to select or provide the executable in an interactive terminal. When the installer fails or registration is cancelled, its output remains in the prefix. Use `game add` if you already know the executable. An optional `--id` sets the registration ID in advance.

Uninstallation asks for confirmation and uses the registry entry with the saved runner and prefix. drabi removes the registration and shortcut after a successful exit and evidence that the application was removed. It accepts direct local Windows executable commands and registered MSI product GUIDs. Registry commands that need a command wrapper or resolve outside the prefix require manual uninstallation. `game remove` removes the registration and its managed artwork and recent entry, preserving the installed game.

Use `game uninstall <id> --purge` to delete the prefix of a game installed with `--isolated-prefix`. That includes saves inside that prefix. Close the game and any tools using the prefix first. drabi refuses purge if another saved game shares it, if it overlaps the default prefix, or if additional applications remain registered there. Install discovery scans the prefix's local C: drive. Shortcuts pointing to other drives or containing only shell identifiers may need manual selection.

## Add a game to your application menu

Install the CLI into its final location, then run:

```sh
drabi game create-shortcut my-game --name "My Game" --icon "$HOME/Pictures/my-game.png"
```

drabi uses `--icon` first, then `[desktop].icon`, then the first embedded icon from the game's Windows executable. If extraction is unavailable, Drabi uses a cached SteamGridDB icon when present. Generated icons are saved as PNG under `${XDG_DATA_HOME:-$HOME/.local/share}/drabi/icons`. The menu uses its default icon when Drabi has no icon source.

Use `drabi game create-shortcut my-game --dry-run` to preview the icon source, output path and desktop entry without writing files.

The entry opens the saved game by ID and is stored in `${XDG_DATA_HOME:-$HOME/.local/share}/applications`. Run `game create-shortcut` again to refresh the entry, or `game remove-shortcut my-game` to delete it. Removing the game registration prints a reminder if its shortcut still exists. If the binary moves, regenerate the entry from the new location. Settings in `[desktop]` are used by future generations, for example:

```toml
[desktop]
name = "My Game"
icon = "~/Pictures/my-game.png"
```

## Read output from scripts

Lists display aligned tables by default. Use `--format json` when another program needs to read the result:

```sh
drabi game list --format json
drabi game show my-game --format json
drabi proton list --available --format json
drabi wine list --available --format json
drabi wine search staging-tkg --format json
drabi prefix inspect --format json
```

The option also works with `game playtime`, `proton list`, `proton scan`, `proton search`, `wine list`, `wine search` and `prefix list`. List commands return JSON arrays, including an empty array for no matches. Single-item commands return objects. Diagnostics go to standard error. Check the exit status before using output. A catalog request can return available sources with warnings if another source is unreachable. Plain `game show` still prints the TOML file.

## Tune one game

Try GameMode or Gamescope for a single run with the matching flag. Replace `my-game` with your saved game ID.

```sh
drabi run my-game --gamemode
drabi run my-game --gamescope
drabi run my-game --gamemode --gamescope --dry-run --show-env
```

In the preview, read `Command argv` from left to right. With both tools enabled, the command starts with `gamemoderun`, followed by `gamescope` and its options, then `umu-run` or the selected Wine executable and the game executable. GameMode appears as the `gamemoderun` wrapper in the command.

To save settings for this game, run `drabi game edit my-game` and add or update these tables.

```toml
[performance]
gamemode = true
mangohud = true

[gamescope]
enabled = true
fullscreen = true
width = 1920
height = 1080
render_width = 1280
render_height = 720
refresh_rate = 60
arguments = []
```

In this example, Gamescope presents a 1920 × 1080 output with a 1280 × 720 game resolution and a 60 Hz refresh rate. To use Gamescope with defaults, set only `enabled = true` under `[gamescope]`.

Use `--mangohud` to enable MangoHud for one run. Use the matching `--no-gamescope`, `--no-gamemode` or `--no-mangohud` flag to disable a saved setting for one run. GameMode needs `gamemoderun` on your PATH. MangoHud with Gamescope uses `mangoapp`.

If an enabled tool is missing, both a normal launch and a dry run stop before opening the game. For example, enabling GameMode without `gamemoderun` reports `gamemoderun is enabled but missing from PATH`. Run `drabi doctor` to check which tools are available.

Saved executable arguments go in `[game].arguments`. Use `--arg=-flag` for an argument starting with a dash. Put custom environment variables in `[environment]` or pass `--env KEY=VALUE` on the command line.

## Run lifecycle hooks, track playtime or detach

Edit a saved game with `drabi game edit <id>` and add any of the settings you need:

```toml
[lifecycle]
track_playtime = true
detached = false
pre_launch = ["/home/user/.local/bin/gaming-start", "--mode", "minimal"]
post_exit = ["/home/user/.local/bin/gaming-stop"]
```

Each hook is optional. Use an array with the executable followed by its arguments. Drabi executes it directly in the effective game working directory with the game environment, including `--env` overrides. Use an executable script for shell features such as pipelines or variable expansion. A dry run skips both hooks.

Drabi prepares the runtime, runs `pre_launch`, waits for the game, saves playtime if enabled, and runs `post_exit`. For managed Wine launches, “waits for the game” includes waiting for the selected Wine server to exit, not just the launcher process. Playtime is off by default and excludes time spent in the hooks. View the total with `drabi game playtime <id>`.

If `pre_launch` fails, Drabi reports the failure and skips the game. Configure a `post_exit` script that can safely undo partially applied changes. Drabi calls it after a failed pre-launch hook, if the game launcher cannot start, and after the game exits successfully or unsuccessfully. `DRABI_EXIT_CODE` contains the game launcher's exit code, the failed pre-launch hook's exit code if the game was skipped, or `125` if Drabi could not start the hook or launcher. Signal exits use `128 + signal number`. A failed cleanup hook emits a warning and preserves the original result. Cleanup requires the Drabi process to remain running.

Use `drabi run <id> --detached` or save `detached = true` to start a separate session and print its log path. Hooks and playtime require a managed launch. Use `drabi run <id> --managed` to override a saved detached setting.

## Troubleshoot

| Symptom | What to check |
| --- | --- |
| Missing prefix | Confirm the path with `prefix inspect`. Create it explicitly if it is new. |
| Prefix is already in use | Wait for the other drabi launch or prefix operation to finish. Wine processes started outside drabi are not coordinated by its prefix lease. |
| Runner is missing or the wrong one was chosen | Try `proton list` or `wine scan`, then select the matching `--runtime` and pin a version with `--runner` or edit the game configuration. |
| First launch takes a while | UMU can need to download and unpack the Steam Linux Runtime. Run from a terminal to view progress. |
| Game works in another launcher | Compare the executable, prefix, runner version, working directory, environment and arguments with `run <id> --dry-run`. |
| Shortcut opens nothing | Try the same game ID in a terminal and consult `drabi doctor`. Regenerate the shortcut if drabi moved. |
| An optional tool is enabled but missing | Install it via your distribution or launch with the matching `--no-...` flag. |

For supported games using UMU/Proton, drabi passes through Proton's EAC and BattlEye runtime variables and discovers standard Steam installations of those runtimes when present. Set `PROTON_EAC_RUNTIME` or `PROTON_BATTLEYE_RUNTIME` in the game environment for a custom location. These Proton-specific integrations do not apply to direct Wine; compatibility depends on the game developer and selected runner.

## Frontend integration

Frabi is a separate graphical frontend for games managed by Drabi. It uses
the commands below and can be launched as Urabi's Station.

- `drabi game library` returns a JSON array of registered games with available
  artwork paths, installation metadata, recent history, and tracked playtime.
- `drabi game session start <id>` validates the registration and starts a
  managed game in the current compositor session. It holds a lock through the
  cleanup hook, bypasses the per-game Gamescope wrapper, and returns once the
  detached worker starts. The command prints the worker log path.
- `--on-exit <PROGRAM>` and repeatable `--on-exit-arg <ARG>` on
  `session start` run the given argv, without a shell, after the managed
  session finishes and its lock is released. Drabi starts it detached and does
  not wait for it. It is not stored in game configuration and does not run
  when the launch fails before the worker starts.
- `drabi game session status` returns `"idle"`, `{"game":"<id>"}`, or
  `"busy"` as JSON. Run it in the same compositor environment as the launch.

## Download SteamGridDB artwork

Set `STEAMGRIDDB_API_KEY` in your environment to enable discovery. Game
registration and installation save the registration before trying SteamGridDB.
A unique exact title match is selected automatically. In a terminal Drabi
offers a choice when the result is ambiguous. Without a key, Drabi reports
that discovery is unavailable and completes registration.

```sh
drabi game artwork my-game
drabi game artwork my-game --provider-id 17830
```

The first command refreshes the saved match or searches by title when there is
no saved match. Use `--provider-id` to select a different SteamGridDB title.
Drabi reuses unchanged downloads. Grid, Hero, Logo and Icon files and their
provider IDs are stored under `${XDG_DATA_HOME:-$HOME/.local/share}/drabi/artwork/<id>/`.
Removing the registration removes its managed artwork. Creating a shortcut
can reuse a cached icon without contacting SteamGridDB.
