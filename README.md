# drabi

drabi is a Linux command-line launcher for Windows games and installers. Choose UMU with Proton or launch directly with Wine; drabi saves one TOML file per game and can add games to your application menu.

## Install on Linux

Release binaries support x86-64 and AArch64 (ARM64) on Linux with GNU libc 2.35 or newer. Ubuntu 22.04 and compatible newer distributions can use these binaries. The installer verifies the release as your user and installs the executable to `/usr/bin/drabi`, requesting `sudo` for that file operation. Configuration and game data remain in your user's XDG directories.

### Installation and updates

Install or update to the latest stable release with the same command:

```sh
curl -fsSL https://raw.githubusercontent.com/khanhtranrk/drabi/master/install.sh | sh
```

It verifies SHA-256 before atomically replacing the binary. Run the same installer again to update **Drabi itself**. The `drabi update` subcommand updates UMU Launcher. Run the script without `sudo`; it asks for privilege only when writing to `/usr/bin`.

### Uninstall

Remove the executable with:

```sh
curl -fsSL https://raw.githubusercontent.com/khanhtranrk/drabi/master/uninstall.sh | sh
```

The uninstaller requests `sudo` to remove `/usr/bin/drabi`. Run it as your user, without `sudo`, so `--purge` uses the correct user's configuration and data directories.

To remove Drabi's generated configuration and data as well, run the following and type `yes` at the terminal prompt:

```sh
curl -fsSL https://raw.githubusercontent.com/khanhtranrk/drabi/master/uninstall.sh | sh -s -- --purge
```

Close Drabi-managed games and tools before purging. Purge removes known Drabi-owned files under the XDG configuration and data directories. It preserves external runners and Wine prefixes. Purge skips symlinked data roots and leaves symlink targets outside the Drabi directories intact. Remove any application-menu shortcuts with `drabi game remove-shortcut <id>` before uninstalling if you want to remove those too.

### Download a binary manually

Open [GitHub Releases](https://github.com/khanhtranrk/drabi/releases) and download `SHA256SUMS` and the binary for your architecture to the same directory.

| Linux architecture | Release asset |
| --- | --- |
| x86-64 | `drabi-x86_64-unknown-linux-gnu` |
| AArch64 | `drabi-aarch64-unknown-linux-gnu` |

From the download directory, verify the binary before installation. This example uses x86-64.

```sh
asset=drabi-x86_64-unknown-linux-gnu
awk -v asset="$asset" '$2 == asset' SHA256SUMS | sha256sum --check &&
  sudo install -m 0755 "$asset" /usr/bin/drabi
```

## Quick start

With `drabi` installed and on your PATH, pick a runner and create a prefix. Proton downloads use curl. UMU needs a compatible Python installation and a host that can run the Steam Linux Runtime.

```sh
drabi proton search
drabi proton install latest
drabi proton list

drabi prefix create "$HOME/Games/demo-prefix"
drabi run "$HOME/Downloads/Game Setup.exe" --prefix "$HOME/Games/demo-prefix"

drabi game add --id demo --name "Demo Game" \
  --exe "$HOME/Games/demo-prefix/drive_c/Games/Demo/Game.exe" \
  --prefix "$HOME/Games/demo-prefix"

drabi run demo --dry-run
drabi run demo
drabi game create-shortcut demo
```

Use the actual location of the installer and the game executable. drabi selects the first available runner unless you select one for the launch or [set a default](examples/config.toml). If you already play the game through another launcher, follow [Reuse an existing installation](docs/user-guide.md#reuse-an-existing-installation).

Drabi installs UMU Launcher on first use and reuses the active copy on later launches. Run `drabi update` to check for and install a newer UMU Launcher. The first prefix creation or launch can take several minutes while UMU provisions the Steam Linux Runtime.

For direct Wine, install a public Kron4ek build or register Wine already installed by your distribution. The exact build name comes from `wine list --available`; choose `wine-staging` (or another system executable) after `wine scan`.

```sh
drabi wine scan
drabi wine list --available
WINE_BUILD='wine-<version>-amd64' # Replace <version> with an ID from the list.
drabi wine install "$WINE_BUILD"
drabi prefix create "$HOME/Games/wine-prefix" --runtime wine --runner "$WINE_BUILD"
drabi run "$HOME/Downloads/Game Setup.exe" --runtime wine \
  --runner "$WINE_BUILD" --prefix "$HOME/Games/wine-prefix"
```

Kron4ek builds include Vanilla, Staging, and Staging-TkG variants when the public release provides a verifiable archive. Wine is invoked directly and does not provision UMU or the Steam Linux Runtime. The system must provide Wine's runtime libraries; see the [user guide](docs/user-guide.md#wine-runners-and-prefixes).

## Commands

| Command | What it does |
| --- | --- |
| `drabi game add` | Prompt for an ID, name and executable. Pass `--id`, `--name` and `--exe` for scripting. |
| `drabi game install <installer.exe>` | Run a Windows installer and register the detected application. |
| `drabi game uninstall <id>` | Confirm and run the registry uninstaller. Add `--purge` for a game-owned isolated prefix. |
| `drabi game list` | List saved games. |
| `drabi game show <id>`, `game edit <id>`, `game remove <id>` | View, edit or remove a game registration. The editor comes from `VISUAL`, `EDITOR` or `vi`. |
| `drabi game artwork <id>` | Refresh cached SteamGridDB covers, backgrounds, logos and icons. |
| `drabi game playtime <id>` | Show locally recorded seconds for a game with tracking enabled. |
| `drabi run <game-id-or-exe>` | Start a game or executable with the selected runtime and return its exit status. |
| `drabi game library` | Print JSON game metadata for frontend integrations such as Frabi. |
| `drabi game session start <id>`, `game session status` | Start and inspect a managed game in the current compositor session. |
| `drabi proton list`, `proton scan` | List local runners. `list` includes external registrations. |
| `drabi proton list --available` | List installable versions from GE, DW, UMU and Steam. Filter with `--source` and one of `ge`, `dw`, `umu` or `valve`. |
| `drabi proton search [query]` | Search one family with `--source`. Defaults to GE. |
| `drabi proton install <version-or-latest>` | Install an exact release or a family alias such as `dw`. Valve builds install through Steam. |
| `drabi proton update <version-or-family>` | Install the newest release from GE, DW or UMU alongside existing versions. Steam updates its own builds. |
| `drabi proton remove <version>` | Remove a version installed by drabi. |
| `drabi proton register <name> <path>`, `proton unregister <name>` | Add or remove a reference to a runner installed elsewhere. |
| `drabi wine scan`, `wine list` | Discover Wine executables, registered runners and managed Wine builds. |
| `drabi wine list --available`, `wine search [query]` | Browse public Kron4ek Wine releases for the host architecture. |
| `drabi wine install <version-or-latest>`, `wine update <version>` | Install a verified Wine build or a newer build of the same variant. |
| `drabi wine remove <version>` | Remove an unused Drabi-managed Wine build. Active or referenced builds are protected. |
| `drabi wine register <name> <path>`, `wine unregister <name>` | Register or remove a reference to Wine installed outside Drabi. |
| `drabi prefix list`, `prefix inspect [path]`, `prefix create [path]` | List, inspect or initialize Wine prefixes. |
| `drabi prefix winecfg [path]`, `prefix winetricks <verb>... [--prefix <path>]` | Use Wine configuration or Winetricks through the selected runtime and runner. |
| `drabi prefix regedit [path]`, `prefix control [path]` | Open Registry Editor or Control Panel in the selected prefix. |
| `drabi game create-shortcut <id>`, `game remove-shortcut <id>` | Create, refresh or remove an application-menu shortcut. Creation detects embedded icons and supports `--dry-run`. |
| `drabi doctor`, `update`, `version` | Check local setup, check for a new UMU Launcher, or print the drabi version. |

Use `--format json` on list and query commands to consume output from a script. Use `drabi <command> --help` for options, or `drabi completions zsh` to generate shell completions. See the [user guide](docs/user-guide.md) for runner selection, shared prefixes, menu shortcuts, graphics options, lifecycle hooks, playtime and troubleshooting.

## Publish a release

Update the package version in `Cargo.toml` and refresh `Cargo.lock`. Commit that change before tagging it. Use the version you intend to publish:

```sh
git tag -a v0.2.0 -m "Drabi v0.2.0"
git push origin v0.2.0
```

The [release workflow](.github/workflows/release.yml) runs on version tags. Both Ubuntu 22.04 builds must pass formatting, Clippy, Rust tests and distribution smoke tests. The publish job creates checksums and a release with generated notes. It preserves existing releases and assets. A tag such as `v0.2.0-rc.1` creates a prerelease. Ordinary branch pushes do not publish releases.

## Configuration and development

Game files live in `${XDG_CONFIG_HOME:-$HOME/.config}/drabi/games`. See [config.toml](examples/config.toml) for runtime-scoped defaults and [demo.toml](examples/demo.toml) for a game configuration. The file stem must match the saved game ID. UMU and managed Proton/Wine builds live in `${XDG_DATA_HOME:-$HOME/.local/share}/drabi`.

Set `[default].runtime` to `umu` or `wine`. Runner defaults and external registrations live under `[runtimes.umu]` and `[runtimes.wine]`; a saved game's `--runtime` and runner override the global selection. Existing flat runner settings and saved games remain UMU-compatible.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Use `cargo install --path . --locked` if you want to build and install from source. Run `python3 tests/distribution.py` for the offline installer and uninstaller smoke tests.

See [AGENTS.md](AGENTS.md) for the code map and [project context](docs/context.md) for behavior, verification and open questions.

## Contributing

All changes follow an issue-first, pull-request-based workflow. See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).
