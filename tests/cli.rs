use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_drabi"));
        command
            .env("HOME", self.0.path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_DATA_HOME", self.path("data"))
            .env("UMU_NO_PROTON", "1")
            .env_remove("STEAMGRIDDB_API_KEY")
            .args(args);
        command
    }

    fn drabi(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn drabi_with_path(&self, args: &[&str], path: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("HOME", self.0.path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_DATA_HOME", self.path("data"))
            .env("UMU_NO_PROTON", "1")
            .env("PATH", path)
            .args(args)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> Output {
        let output = self.drabi(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn register_wine_game(sandbox: &Sandbox, wine: &Path, prefix: &Path) {
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    sandbox.ok(&["wine", "register", "selected", wine.to_str().unwrap()]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);
}

fn wait_for_file(path: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if path.exists() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    path.exists()
}

fn wait_for_child(
    child: &mut std::process::Child,
    timeout: Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn prepare_waiting_wine_game(sandbox: &Sandbox, prefix: &Path) {
    let selected = sandbox.path("selected");
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    executable(&selected.join("wine"), "#!/bin/sh\nexit 0\n");
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-w" ] && [ ! -e "$HOME/wineserver-waiting" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ] && [ -d "$HOME" ]; do /bin/sleep 0.01; done
fi
"#,
            waiting = waiting,
            client_done = client_done
        ),
    );
    register_wine_game(sandbox, &selected.join("wine"), prefix);
}

fn launch_waiting_wine_game(sandbox: &Sandbox) -> std::process::Child {
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    let child = sandbox.command(&["run", "demo"]).spawn().unwrap();
    if !wait_for_file(&waiting, Duration::from_secs(3)) {
        fs::write(&client_done, "").unwrap();
        let output = child.wait_with_output().unwrap();
        panic!(
            "Wine lifecycle did not reach wineserver -w ({}): stdout={}, stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    child
}

fn start_waiting_wine_game(sandbox: &Sandbox, prefix: &Path) -> std::process::Child {
    prepare_waiting_wine_game(sandbox, prefix);
    launch_waiting_wine_game(sandbox)
}

fn add_post_exit_hook(sandbox: &Sandbox) -> PathBuf {
    let hook = sandbox.path("post-exit");
    executable(
        &hook,
        "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > \"$HOME/hook-done\"\n",
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut body = fs::read_to_string(&game).unwrap();
    body.push_str(&format!(
        "\n[lifecycle]\npost_exit = [{:?}]\n",
        hook.to_str().unwrap()
    ));
    fs::write(game, body).unwrap();
    hook
}

#[test]
fn wineserver_is_resolved_from_the_selected_runner() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let decoy_path = sandbox.path("decoy-path");
    let prefix = sandbox.path("prefix");
    executable(
        &selected.join("wine"),
        "#!/bin/sh\nprintf 'launcher\\n' >> \"$HOME/selected-server\"\nexit 19\n",
    );
    executable(
        &selected.join("wineserver"),
        "#!/bin/sh\nprintf '%s|%s\\n' \"$1\" \"$WINEPREFIX\" >> \"$HOME/selected-server\"\n",
    );
    executable(
        &decoy_path.join("wineserver"),
        "#!/bin/sh\necho wrong > \"$HOME/decoy-server\"\n",
    );
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);

    let output = sandbox.drabi_with_path(&["run", "demo"], &decoy_path);

    assert_eq!(output.status.code(), Some(19));
    assert_eq!(
        fs::read_to_string(sandbox.path("selected-server")).unwrap(),
        format!("launcher\n-w|{}\n", prefix.display())
    );
    assert!(!sandbox.path("decoy-server").exists());
}

fn prepare_wineserver_environment_game(sandbox: &Sandbox, prefix: &Path) -> PathBuf {
    let selected = sandbox.path("selected");
    let wine = selected.join("wine");
    let wineserver = selected.join("wineserver");
    executable(
        &wine,
        "#!/bin/sh\nprintf '%s' \"$WINESERVER\" > \"$HOME/launcher-wineserver\"\nexit 0\n",
    );
    executable(&wineserver, "#!/bin/sh\nexit 0\n");
    register_wine_game(sandbox, &wine, prefix);
    wineserver
}

#[test]
fn managed_wine_uses_selected_wineserver_over_inherited_environment() {
    let sandbox = Sandbox::new();
    let expected = prepare_wineserver_environment_game(&sandbox, &sandbox.path("prefix"));
    let inherited = sandbox.path("inherited-wineserver");

    let output = sandbox
        .command(&["run", "demo"])
        .env("WINESERVER", inherited)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(sandbox.path("launcher-wineserver")).unwrap(),
        expected.to_str().unwrap()
    );
}

#[test]
fn managed_wine_uses_selected_wineserver_over_game_environment() {
    let sandbox = Sandbox::new();
    let expected = prepare_wineserver_environment_game(&sandbox, &sandbox.path("prefix"));
    let configured = sandbox.path("game-configured-wineserver");
    let game = sandbox.path("config/drabi/games/demo.toml");
    let configuration = fs::read_to_string(&game).unwrap();
    let environment = format!(
        "[environment]\nWINESERVER = {:?}\n",
        configured.to_str().unwrap()
    );
    assert!(configuration.contains("[environment]\n"));
    fs::write(
        game,
        configuration.replacen("[environment]\n", &environment, 1),
    )
    .unwrap();

    let output = sandbox.drabi(&["run", "demo"]);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(sandbox.path("launcher-wineserver")).unwrap(),
        expected.to_str().unwrap()
    );
}

#[test]
fn managed_wine_waits_for_server_after_launcher_exits() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let launcher_exited = sandbox.path("launcher-exited");
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    executable(
        &selected.join("wine"),
        &format!(
            "#!/bin/sh\nprintf 'launcher\\n' >> \"$HOME/server-events\"\n: > {:?}\nexit 23\n",
            launcher_exited
        ),
    );
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s|%s\n' "$1" "$WINEPREFIX" >> "$HOME/server-events"
if [ "$1" = "-w" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
fi
"#,
            waiting = waiting,
            client_done = client_done
        ),
    );
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);

    let hook = sandbox.path("post-exit");
    executable(
        &hook,
        "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > \"$HOME/hook-done\"\n",
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut body = fs::read_to_string(&game).unwrap();
    body.push_str(&format!(
        "\n[lifecycle]\ntrack_playtime = true\npost_exit = [{:?}]\n",
        hook.to_str().unwrap()
    ));
    fs::write(game, body).unwrap();

    let mut command = sandbox.command(&["run", "demo"]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let runtime_wait_started = wait_for_file(&launcher_exited, Duration::from_secs(3))
        && wait_for_file(&waiting, Duration::from_secs(3));
    if !runtime_wait_started {
        fs::write(&client_done, "").unwrap();
        let output = child.wait_with_output().unwrap();
        panic!(
            "Wine lifecycle did not reach wineserver -w: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    assert!(
        child.try_wait().unwrap().is_none(),
        "Drabi returned before the Wine client ended"
    );
    assert!(!sandbox.path("hook-done").exists());
    assert!(!sandbox.path("data/drabi/playtime/demo").exists());
    fs::write(&client_done, "").unwrap();

    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(23));
    assert_eq!(fs::read_to_string(sandbox.path("hook-done")).unwrap(), "23");
    assert!(sandbox.path("data/drabi/playtime/demo").is_file());
    assert_eq!(
        fs::read_to_string(sandbox.path("server-events")).unwrap(),
        format!("launcher\n-w|{}\n", prefix.display())
    );
}

#[test]
fn managed_wine_cleanup_stays_on_leased_prefix_after_alias_retarget() {
    use std::os::unix::fs::symlink;

    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix_a = sandbox.path("prefix-a");
    let prefix_b = sandbox.path("prefix-b");
    let alias = sandbox.path("prefix-alias");
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    fs::create_dir(&prefix_a).unwrap();
    fs::create_dir(&prefix_b).unwrap();
    symlink(&prefix_a, &alias).unwrap();
    executable(&selected.join("wine"), "#!/bin/sh\nexit 0\n");
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s|%s\n' "$1" "$WINEPREFIX" >> "$HOME/server-prefixes"
if [ "$1" = "-w" ] && [ ! -e "$HOME/wineserver-waiting" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
fi
"#,
            waiting = waiting,
            client_done = client_done
        ),
    );
    register_wine_game(&sandbox, &selected.join("wine"), &alias);

    let child = launch_waiting_wine_game(&sandbox);
    fs::remove_file(&alias).unwrap();
    symlink(&prefix_b, &alias).unwrap();
    fs::write(&client_done, "").unwrap();

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let prefix_a = prefix_a.canonicalize().unwrap();
    assert_eq!(
        fs::read_to_string(sandbox.path("server-prefixes")).unwrap(),
        format!("-w|{}\n", prefix_a.display())
    );
}

#[test]
fn managed_wine_fails_closed_when_bound_prefix_is_replaced() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let original = sandbox.path("prefix-original");
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    let returned = sandbox.path("wineserver-returned");
    prepare_waiting_wine_game(&sandbox, &prefix);
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-w" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
    : > {returned:?}
fi
"#,
            waiting = waiting,
            client_done = client_done,
            returned = returned
        ),
    );

    let mut child = launch_waiting_wine_game(&sandbox);
    fs::rename(&prefix, &original).unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    fs::write(&client_done, "").unwrap();
    assert!(wait_for_file(&returned, Duration::from_secs(3)));
    let still_waiting_for_identity =
        wait_for_child(&mut child, Duration::from_millis(150)).is_none();

    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::remove_dir_all(&prefix).unwrap();
    fs::rename(&original, &prefix).unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(
        still_waiting_for_identity,
        "Wine lifecycle accepted wineserver -w for a replacement prefix"
    );
    assert!(!operation.status.success());
    assert!(
        String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn managed_wine_startup_prefix_drift_keeps_lease_until_identity_returns() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let original = sandbox.path("prefix-original");
    let startup_waiting = sandbox.path("startup-waiting");
    let release_startup = sandbox.path("release-startup");
    let server_waiting = sandbox.path("server-waiting");
    let client_done = sandbox.path("client-done");
    let stderr_path = sandbox.path("drabi-stderr");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    executable(
        &selected.join("wine"),
        "#!/bin/sh\n: > \"$HOME/launcher-started\"\nexit 0\n",
    );
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/server-events"
if [ "$1" = "-w" ]; then
    if [ -e "$HOME/hold-wait" ]; then
        : > {server_waiting:?}
        while [ ! -e {client_done:?} ] && [ -d "$HOME" ]; do /bin/sleep 0.01; done
    fi
fi
"#,
            server_waiting = server_waiting,
            client_done = client_done
        ),
    );
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);

    let pre_launch = sandbox.path("pre-launch");
    executable(
        &pre_launch,
        &format!(
            "#!/bin/sh\n: > {:?}\nwhile [ ! -e {:?} ]; do /bin/sleep 0.01; done\n",
            startup_waiting, release_startup
        ),
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut configuration = fs::read_to_string(&game).unwrap();
    configuration.push_str(&format!(
        "\n[lifecycle]\npre_launch = [{:?}]\n",
        pre_launch.to_str().unwrap()
    ));
    fs::write(game, configuration).unwrap();

    let mut command = sandbox.command(&["run", "demo"]);
    command.stderr(Stdio::from(fs::File::create(&stderr_path).unwrap()));
    let mut child = command.spawn().unwrap();
    assert!(wait_for_file(&startup_waiting, Duration::from_secs(3)));
    fs::rename(&prefix, &original).unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    fs::write(&release_startup, "").unwrap();
    let identity_rejected = {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if fs::read_to_string(&stderr_path)
                .unwrap_or_default()
                .contains("cannot verify leased Wine prefix before cleanup")
            {
                break true;
            }
            if server_waiting.exists() || Instant::now() >= deadline {
                break false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    };
    let still_waiting_for_identity = child.try_wait().unwrap().is_none();
    let launcher_not_started = !sandbox.path("launcher-started").exists();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("hold-wait"), "").unwrap();
    fs::remove_dir_all(&prefix).unwrap();
    fs::rename(&original, &prefix).unwrap();
    let reached_shutdown_wait = wait_for_file(&server_waiting, Duration::from_secs(3));
    fs::write(&client_done, "").unwrap();
    let status = child.wait().unwrap();

    assert!(
        identity_rejected,
        "worker did not reject the changed prefix identity"
    );
    assert!(
        still_waiting_for_identity,
        "worker released its lease after startup prefix identity drift"
    );
    assert!(
        launcher_not_started,
        "Wine launcher started against the replacement prefix"
    );
    assert!(!operation.status.success());
    assert!(
        String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
    assert!(
        reached_shutdown_wait,
        "worker did not resume cleanup when the leased identity returned"
    );
    assert_eq!(status.code(), Some(1));
}

#[test]
fn managed_wine_worker_holds_prefix_lease_after_frontend_sigkill() {
    use std::os::unix::process::ExitStatusExt;

    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    prepare_waiting_wine_game(&sandbox, &prefix);
    let mut child = launch_waiting_wine_game(&sandbox);

    assert_eq!(
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGKILL) },
        0
    );
    assert!(child.wait().unwrap().signal() == Some(libc::SIGKILL));

    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);
    let lease_was_held = !operation.status.success()
        && String::from_utf8_lossy(&operation.stderr).contains("already in use");
    fs::write(sandbox.path("client-done"), "").unwrap();
    assert!(
        lease_was_held,
        "prefix lease was released after front-end SIGKILL: {}",
        String::from_utf8_lossy(&operation.stderr)
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let operation = sandbox.drabi(&[
            "prefix",
            "winecfg",
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            "selected",
        ]);
        if operation.status.success() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "surviving Wine worker did not release its lease after server shutdown: {}",
            String::from_utf8_lossy(&operation.stderr)
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn detached_wine_holds_prefix_and_runner_leases_until_server_exit() {
    let sandbox = Sandbox::new();
    let runner_name = "wine-detached";
    let runner = sandbox.path("data/drabi/runners/wine/wine-detached");
    let wine = runner.join("bin/wine");
    let wineserver = runner.join("bin/wineserver");
    executable(&wine, "#!/bin/sh\n: > \"$HOME/launcher-exited\"\nexit 0\n");
    executable(
        &wineserver,
        r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/server-events"
if [ "$1" = "-w" ] && [ ! -e "$HOME/client-done" ]; then
    : > "$HOME/server-waiting"
    while [ ! -e "$HOME/client-done" ]; do /bin/sleep 0.01; done
fi
if [ "$1" = "-w" ]; then : > "$HOME/server-finished"; fi
"#,
    );
    fs::write(runner.join(".drabi-managed"), runner_name).unwrap();
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();

    let output = sandbox
        .command(&[
            "run",
            exe.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            runner_name,
            "--prefix",
            prefix.to_str().unwrap(),
            "--detached",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("Started PID"));
    if !wait_for_file(&sandbox.path("server-waiting"), Duration::from_secs(3)) {
        fs::write(sandbox.path("client-done"), "").unwrap();
        panic!(
            "detached Wine worker did not reach wineserver -w: {}",
            fs::read_to_string(sandbox.path("server-events")).unwrap_or_default()
        );
    }

    let prefix_operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        runner_name,
    ]);
    let runner_removal = sandbox.drabi(&["wine", "remove", runner_name]);
    assert!(
        !prefix_operation.status.success()
            && String::from_utf8_lossy(&prefix_operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&prefix_operation.stderr)
    );
    assert!(
        !runner_removal.status.success()
            && String::from_utf8_lossy(&runner_removal.stderr).contains("currently in use"),
        "{}",
        String::from_utf8_lossy(&runner_removal.stderr)
    );

    fs::write(sandbox.path("client-done"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let operation = sandbox.drabi(&[
            "prefix",
            "winecfg",
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            runner_name,
        ]);
        if operation.status.success() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "detached Wine worker retained the prefix lease after server shutdown: {}",
            String::from_utf8_lossy(&operation.stderr)
        );
        thread::sleep(Duration::from_millis(10));
    }

    let removed = sandbox.drabi(&["wine", "remove", runner_name]);
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
}

#[test]
fn wine_prefix_operations_fail_while_managed_session_owns_prefix() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    let child = start_waiting_wine_game(&sandbox, &prefix);

    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("client-done"), "").unwrap();
    assert!(child.wait_with_output().unwrap().status.success());
    assert!(!operation.status.success());
    assert!(
        String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
}

#[test]
fn wine_prefix_alias_conflicts_with_active_session() {
    use std::os::unix::fs::symlink;

    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    let child = start_waiting_wine_game(&sandbox, &prefix);
    let alias = sandbox.path("prefix-alias");
    symlink(&prefix, &alias).unwrap();

    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        alias.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("client-done"), "").unwrap();
    assert!(child.wait_with_output().unwrap().status.success());
    assert!(!operation.status.success());
    assert!(
        String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
}

#[test]
fn managed_wine_signal_waits_for_runtime() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    prepare_waiting_wine_game(&sandbox, &prefix);
    add_post_exit_hook(&sandbox);
    let mut child = launch_waiting_wine_game(&sandbox);

    assert_eq!(
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) },
        0
    );
    thread::sleep(Duration::from_millis(50));
    let stayed_alive = child.try_wait().unwrap().is_none();
    let hook_delayed = !sandbox.path("hook-done").exists();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("client-done"), "").unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(143));
    assert!(stayed_alive, "Drabi exited before the Wine server");
    assert!(hook_delayed, "post_exit ran before the Wine server ended");
    assert!(!operation.status.success());
    assert!(String::from_utf8_lossy(&operation.stderr).contains("already in use"));
    assert_eq!(
        fs::read_to_string(sandbox.path("hook-done")).unwrap(),
        "143"
    );
}

#[test]
fn managed_wine_signal_escalates_unresponsive_launcher_but_waits_for_server() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    prepare_waiting_wine_game(&sandbox, &prefix);
    add_post_exit_hook(&sandbox);
    let launcher_pid = sandbox.path("launcher-pid");
    executable(
        &sandbox.path("selected/wine"),
        &format!(
            "#!/bin/sh\ntrap '' TERM\nprintf '%s' \"$$\" > {launcher_pid:?}\nwhile :; do /bin/sleep 0.01; done\n",
            launcher_pid = launcher_pid
        ),
    );

    let mut child = sandbox.command(&["run", "demo"]).spawn().unwrap();
    let launcher_started = wait_for_file(&launcher_pid, Duration::from_secs(3));
    if !launcher_started {
        let _ = child.kill();
        let output = child.wait().unwrap();
        panic!("Wine launcher did not start (Drabi exited with {output})");
    }

    assert_eq!(
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) },
        0
    );
    let server_waiting = wait_for_file(&sandbox.path("wineserver-waiting"), Duration::from_secs(8));
    if !server_waiting {
        let pid = fs::read_to_string(&launcher_pid).unwrap().parse().unwrap();
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
        fs::write(sandbox.path("client-done"), "").unwrap();
        if wait_for_child(&mut child, Duration::from_secs(3)).is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        panic!("Wine launcher was not escalated after shutdown signal");
    }

    let stayed_alive = child.try_wait().unwrap().is_none();
    let hook_delayed = !sandbox.path("hook-done").exists();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("client-done"), "").unwrap();
    let Some(status) = wait_for_child(&mut child, Duration::from_secs(3)) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("Drabi did not exit after wineserver shutdown");
    };
    assert_eq!(status.code(), Some(143));
    assert!(stayed_alive, "Drabi exited before the Wine server");
    assert!(hook_delayed, "post_exit ran before the Wine server ended");
    assert!(!operation.status.success());
    assert!(String::from_utf8_lossy(&operation.stderr).contains("already in use"));
    assert_eq!(
        fs::read_to_string(sandbox.path("hook-done")).unwrap(),
        "143"
    );
}

#[test]
fn managed_wine_signal_during_pre_launch_keeps_prefix_lease() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    prepare_waiting_wine_game(&sandbox, &prefix);

    let pre_launch = sandbox.path("pre-launch");
    executable(
        &pre_launch,
        "#!/bin/sh\nprintf started > \"$HOME/pre-started\"\nwhile [ ! -e \"$HOME/pre-continue\" ]; do /bin/sleep 0.01; done\n",
    );
    let post_exit = sandbox.path("post-exit");
    executable(
        &post_exit,
        "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > \"$HOME/hook-done\"\n",
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut configuration = fs::read_to_string(&game).unwrap();
    configuration.push_str(&format!(
        "\n[lifecycle]\npre_launch = [{:?}]\npost_exit = [{:?}]\n",
        pre_launch.to_str().unwrap(),
        post_exit.to_str().unwrap()
    ));
    fs::write(game, configuration).unwrap();

    let mut child = sandbox
        .command(&["run", "demo"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    assert!(wait_for_file(
        &sandbox.path("pre-started"),
        Duration::from_secs(3)
    ));
    assert_eq!(
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) },
        0
    );
    thread::sleep(Duration::from_millis(50));
    let survived_signal = child.try_wait().unwrap().is_none();
    let hook_delayed = !sandbox.path("hook-done").exists();

    let mut operation = sandbox
        .command(&[
            "prefix",
            "winecfg",
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            "selected",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(50));
    let operation_returned_while_hook_blocked = operation.try_wait().unwrap().is_some();

    fs::write(sandbox.path("pre-continue"), "").unwrap();
    let server_wait_started =
        wait_for_file(&sandbox.path("wineserver-waiting"), Duration::from_secs(3));
    fs::write(sandbox.path("client-done"), "").unwrap();
    let output = child.wait_with_output().unwrap();
    let operation = operation.wait_with_output().unwrap();

    assert!(survived_signal, "Drabi exited during the pre_launch hook");
    assert!(hook_delayed, "post_exit ran while pre_launch was blocked");
    assert!(
        operation_returned_while_hook_blocked,
        "a conflicting prefix operation did not fail fast"
    );
    assert!(
        server_wait_started,
        "Drabi did not wait for wineserver after the hook completed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(143));
    assert!(
        !operation.status.success()
            && String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
    assert_eq!(
        fs::read_to_string(sandbox.path("hook-done")).unwrap(),
        "143"
    );
}

#[test]
fn session_supervisor_signal_keeps_lease_until_child_exit() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("prefix");
    prepare_waiting_wine_game(&sandbox, &prefix);
    add_post_exit_hook(&sandbox);

    let started = sandbox.ok(&["game", "session", "start", "demo"]);
    let supervisor_pid = String::from_utf8_lossy(&started.stdout)
        .split_whitespace()
        .nth(2)
        .unwrap()
        .trim_end_matches('.')
        .parse::<libc::pid_t>()
        .unwrap();
    assert!(wait_for_file(
        &sandbox.path("wineserver-waiting"),
        Duration::from_secs(3)
    ));
    assert_eq!(unsafe { libc::kill(supervisor_pid, libc::SIGTERM) }, 0);
    thread::sleep(Duration::from_millis(50));
    let status = sandbox.ok(&["game", "session", "status"]);
    let session_held = serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap()
        == serde_json::json!({"game":"demo"});
    let hook_delayed = !sandbox.path("hook-done").exists();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(sandbox.path("client-done"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = sandbox.ok(&["game", "session", "status"]);
        if serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap() == "idle" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Session supervisor retained its lock"
        );
        thread::sleep(Duration::from_millis(10));
    }

    assert!(
        session_held,
        "A signal released the session lock before runtime exit"
    );
    assert!(hook_delayed, "post_exit ran before the Wine server ended");
    assert!(!operation.status.success());
    assert!(String::from_utf8_lossy(&operation.stderr).contains("already in use"));
    assert_eq!(fs::read_to_string(sandbox.path("hook-done")).unwrap(), "0");
}

#[test]
fn newly_created_prefix_identity_is_pinned_before_shutdown_wait() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("new-prefix");
    let original = sandbox.path("prefix-original");
    let replaced = sandbox.path("prefix-replaced");
    let waiting = sandbox.path("wineserver-waiting");
    let client_done = sandbox.path("client-done");
    let stderr_path = sandbox.path("drabi-stderr");
    executable(&selected.join("bin/wine"), "#!/bin/sh\nexit 0\n");
    executable(
        &selected.join("bin/wineboot"),
        "#!/bin/sh\nmkdir -p \"$WINEPREFIX/drive_c\"\ntouch \"$WINEPREFIX/system.reg\"\n",
    );
    executable(
        &selected.join("bin/wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/server-events"
if [ "$1" = "-w" ] && [ ! -e "$HOME/prefix-replaced-once" ]; then
    : > "$HOME/prefix-replaced-once"
    mv "$WINEPREFIX" {original:?}
    mkdir "$WINEPREFIX"
    : > {replaced:?}
elif [ "$1" = "-w" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
fi
"#,
            original = original,
            replaced = replaced,
            waiting = waiting,
            client_done = client_done
        ),
    );
    sandbox.ok(&["wine", "register", "selected", selected.to_str().unwrap()]);

    let mut command = sandbox.command(&[
        "prefix",
        "create",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);
    command.stderr(Stdio::from(fs::File::create(&stderr_path).unwrap()));
    let mut child = command.spawn().unwrap();
    assert!(!prefix.exists(), "test must start with an uncreated prefix");
    if !wait_for_file(&replaced, Duration::from_secs(5)) {
        let _ = child.kill();
        let _ = child.wait();
        panic!("wineserver did not replace the created prefix");
    }
    let identity_rejected = {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if fs::read_to_string(&stderr_path)
                .unwrap_or_default()
                .contains("leased Wine prefix changed during shutdown confirmation")
            {
                break true;
            }
            if waiting.exists() || Instant::now() >= deadline {
                break false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    };
    let shutdown_started_before_restore = waiting.exists();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::remove_dir_all(&prefix).unwrap();
    fs::rename(&original, &prefix).unwrap();
    let shutdown_waiting = wait_for_file(&waiting, Duration::from_secs(5));
    fs::write(&client_done, "").unwrap();
    let Some(status) = wait_for_child(&mut child, Duration::from_secs(5)) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("Wine lifecycle did not finish after prefix identity restoration");
    };

    assert!(
        identity_rejected,
        "Wine lifecycle did not detect prefix identity drift"
    );
    assert!(
        !shutdown_started_before_restore,
        "wineserver -w ran against a replacement prefix identity"
    );
    assert!(
        shutdown_waiting,
        "Wine lifecycle did not retry shutdown confirmation"
    );
    assert!(status.success());
    assert!(
        !operation.status.success()
            && String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
}

#[test]
fn wineserver_control_failure_does_not_complete_the_session() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let client_done = sandbox.path("client-done");
    let waiting = sandbox.path("wineserver-waiting");
    let third_failure = sandbox.path("third-wait-failure");
    let recovered = sandbox.path("recover-wineserver");
    let stderr_path = sandbox.path("drabi-stderr");
    executable(&selected.join("wine"), "#!/bin/sh\nexit 0\n");
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/server-events"
if [ "$1" = "-w" ] && [ ! -e {recovered:?} ]; then
    count=$(cat "$HOME/wait-failure-count" 2>/dev/null || echo 0)
    count=$((count + 1))
    printf '%s\n' "$count" > "$HOME/wait-failure-count"
    if [ "$count" = 3 ]; then : > {third_failure:?}; fi
    exit 1
fi
if [ "$1" = "-w" ]; then
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
fi
"#,
            waiting = waiting,
            client_done = client_done,
            third_failure = third_failure,
            recovered = recovered
        ),
    );
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);

    let mut command = sandbox.command(&["run", "demo"]);
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::from(fs::File::create(&stderr_path).unwrap()));
    let mut child = command.spawn().unwrap();
    let repeated_failures = wait_for_file(&third_failure, Duration::from_secs(5));
    if !repeated_failures {
        fs::write(&recovered, "").unwrap();
        fs::write(&client_done, "").unwrap();
        let output = child.wait_with_output().unwrap();
        panic!(
            "Wine lifecycle did not retry wineserver wait: {}",
            output.status
        );
    }

    let diagnostics = fs::read_to_string(&stderr_path).unwrap();
    let notice_count = diagnostics.matches("Wine server recovery required").count();
    let actionable = diagnostics.contains(&selected.join("wineserver").display().to_string())
        && diagnostics.contains(&prefix.display().to_string())
        && diagnostics.contains("Do not kill Drabi")
        && diagnostics.contains("remove or replace the prefix");
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(&recovered, "").unwrap();
    let retried_and_waiting = wait_for_file(&waiting, Duration::from_secs(3));
    if !retried_and_waiting {
        fs::write(&client_done, "").unwrap();
        let output = child.wait_with_output().unwrap();
        panic!(
            "Wine lifecycle did not reach wineserver wait after recovery: {}",
            output.status
        );
    }
    assert!(child.try_wait().unwrap().is_none());
    fs::write(&client_done, "").unwrap();

    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let events = fs::read_to_string(sandbox.path("server-events")).unwrap();
    assert!(events.lines().all(|line| line == "-w"));
    assert_eq!(notice_count, 1, "{diagnostics}");
    assert!(actionable, "{diagnostics}");
    assert!(
        !operation.status.success()
            && String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
}

#[test]
fn wineserver_recovers_after_repeated_cleanup_failures() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let client_done = sandbox.path("client-done");
    let waiting = sandbox.path("wineserver-waiting");
    executable(&selected.join("wine"), "#!/bin/sh\nexit 0\n");
    executable(
        &selected.join("wineserver"),
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/server-events"
if [ "$1" = "-w" ]; then
    if [ ! -e "$HOME/wait-failed-once" ]; then
        : > "$HOME/wait-failed-once"
        exit 1
    fi
    if [ ! -e "$HOME/wait-failed-twice" ]; then
        : > "$HOME/wait-failed-twice"
        exit 1
    fi
    : > {waiting:?}
    while [ ! -e {client_done:?} ]; do /bin/sleep 0.01; done
fi
"#,
            waiting = waiting,
            client_done = client_done
        ),
    );
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);

    let mut child = sandbox.command(&["run", "demo"]).spawn().unwrap();
    if !wait_for_file(&waiting, Duration::from_secs(8)) {
        fs::write(&client_done, "").unwrap();
        if wait_for_child(&mut child, Duration::from_secs(3)).is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        panic!("Wine lifecycle did not recover from repeated cleanup failures");
    }

    let events = fs::read_to_string(sandbox.path("server-events")).unwrap();
    assert!(events.lines().all(|line| line == "-w"));
    let wait_attempts = events.lines().filter(|line| *line == "-w").count();
    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);

    fs::write(&client_done, "").unwrap();
    let Some(status) = wait_for_child(&mut child, Duration::from_secs(3)) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("Wine lifecycle retained ownership after server shutdown");
    };
    assert!(status.success());
    assert_eq!(wait_attempts, 3);
    assert!(
        !operation.status.success()
            && String::from_utf8_lossy(&operation.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );

    let operation = sandbox.drabi(&[
        "prefix",
        "winecfg",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "selected",
    ]);
    assert!(
        operation.status.success(),
        "{}",
        String::from_utf8_lossy(&operation.stderr)
    );
}

#[test]
fn runs_registered_game_and_installer_with_explicit_prefix() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("External Runner");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&["proton", "register", "ge", proton.to_str().unwrap()]);

    let exe = sandbox.path("Game Setup.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("Game Prefix");
    let prefix_arg = prefix.to_str().unwrap();
    let exe_arg = exe.to_str().unwrap();

    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo Game",
        "--exe",
        exe_arg,
        "--prefix",
        prefix_arg,
    ]);
    assert!(!prefix.exists());
    let output = sandbox.drabi(&["run", "demo", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("prefix create"));
    assert!(!sandbox.path("data").exists());

    let umu_root = sandbox.path("data/drabi/umu");
    executable(
        &umu_root.join("active/umu-run"),
        r#"#!/bin/sh
set -eu
test -z "${UMU_NO_PROTON:-}"
if [ -z "$1" ]; then
    mkdir -p "$WINEPREFIX/drive_c"
    touch "$WINEPREFIX/system.reg"
    exit 1
fi
printf '%s\n' "$PWD" "$PROTONPATH" "$WINEPREFIX" "$GAMEID" "$STORE" "$EXAMPLE" "$#"
printf '<%s>\n' "$@"
exit 23
"#,
    );

    let output = sandbox.drabi(&["run", "demo"]);
    assert!(!output.status.success());
    assert!(!prefix.exists());

    sandbox.ok(&["prefix", "create", prefix_arg]);
    sandbox.ok(&["prefix", "inspect", prefix_arg]);
    let preview = sandbox.ok(&["run", "demo", "--dry-run", "--env", "EXAMPLE=with=equals"]);
    let preview = String::from_utf8(preview.stdout).unwrap();
    assert!(preview.contains("Command argv:"));
    assert!(preview.contains("Additional environment keys: [\"EXAMPLE\"]"));
    assert!(!preview.contains("with=equals"));

    let preview = sandbox.ok(&[
        "run",
        "demo",
        "--dry-run",
        "--show-env",
        "--env",
        "EXAMPLE=with=equals",
    ]);
    let preview = String::from_utf8(preview.stdout).unwrap();
    assert!(preview.contains("EXAMPLE=\"with=equals\""));
    assert!(preview.contains("\"UMU_NO_PROTON\""));

    for target in ["demo", exe_arg] {
        let output = sandbox.drabi(&[
            "run",
            target,
            "--prefix",
            prefix_arg,
            "--game-id",
            "umu-demo",
            "--store",
            "gog",
            "--arg=/S",
            "--arg=two words",
            "--env",
            "EXAMPLE=with=equals",
        ]);
        assert_eq!(output.status.code(), Some(23));
        let lines = String::from_utf8(output.stdout).unwrap();
        assert_eq!(
            lines,
            format!(
                "{}\n{}\n{prefix_arg}\numu-demo\ngog\nwith=equals\n3\n<{exe_arg}>\n</S>\n<two words>\n",
                sandbox.0.path().display(),
                proton.display()
            )
        );
    }

    sandbox.ok(&["game", "remove", "demo"]);
    sandbox.ok(&["proton", "unregister", "ge"]);
    assert!(!sandbox.path("config/drabi/games/demo.toml").exists());
    assert!(exe.is_file());
    assert!(prefix.join("system.reg").is_file());
    assert!(proton.join("proton").is_file());
}

#[test]
fn invalid_edits_preserve_the_registration() {
    let sandbox = Sandbox::new();
    let exe = sandbox.path("Game.exe");
    let editor = sandbox.path("editor");
    let registration = sandbox.path("config/drabi/games/demo.toml");
    fs::write(&exe, "").unwrap();
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo Game",
        "--exe",
        exe.to_str().unwrap(),
    ]);
    let original = fs::read_to_string(&registration).unwrap();
    executable(&editor, "#!/bin/sh\nprintf 'broken = [' > \"$1\"\n");
    let output = Command::new(env!("CARGO_BIN_EXE_drabi"))
        .env("XDG_CONFIG_HOME", sandbox.path("config"))
        .env("VISUAL", editor)
        .args(["game", "edit", "demo"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Edited copy is available"));
    assert_eq!(fs::read_to_string(registration).unwrap(), original);
    let listing = sandbox.ok(&["game", "list"]);
    let text = String::from_utf8(listing.stdout).unwrap();
    assert!(text.contains("Demo Game"));
    assert!(text.contains('│'));
    assert!(!text.contains('\t'));
    let listing = sandbox.ok(&["game", "list", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&listing.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!([{ "id": "demo", "name": "Demo Game" }])
    );
    let shown = sandbox.ok(&["game", "show", "demo", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(json["game"]["name"], "Demo Game");
}

#[test]
fn only_explicit_update_checks_for_a_new_umu_when_one_is_active() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("Runner");
    let exe = sandbox.path("Game.exe");
    let prefix = sandbox.path("Prefix");
    let tools = sandbox.path("bin");
    let umu = sandbox.path("data/drabi/umu");

    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    executable(&tools.join("curl"), "#!/bin/sh\nexit 7\n");
    executable(&umu.join("active/umu-run"), "#!/bin/sh\nexit 0\n");
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    sandbox.ok(&["proton", "register", "ge", proton.to_str().unwrap()]);

    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("PATH", &tools)
            .args(args)
            .output()
            .unwrap()
    };
    let run = || {
        invoke(&[
            "run",
            exe.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ])
    };
    let first = run();
    assert!(first.status.success());
    assert!(first.stderr.is_empty());
    assert!(!umu.join(".install.lock").exists());

    let update = invoke(&["update"]);
    assert!(!update.status.success());
    assert!(
        String::from_utf8_lossy(&update.stderr).contains("Fetching UMU release metadata failed")
    );
    assert!(run().status.success());

    fs::rename(umu.join("active"), umu.join("version-fixture")).unwrap();
    executable(
        &tools.join("curl"),
        r#"#!/bin/sh
printf '%s\n' '{"tag_name":"fixture","assets":[]}'
"#,
    );
    assert!(run().status.success());
    assert_eq!(
        fs::read_link(umu.join("active")).unwrap(),
        Path::new("version-fixture")
    );
}

#[test]
fn creates_updates_and_removes_desktop_entries() {
    let sandbox = Sandbox::new();
    let exe = sandbox.path("Game.exe");
    let icon = sandbox.path("Game icon.png");
    fs::write(&exe, "").unwrap();
    fs::write(&icon, "").unwrap();
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo Game",
        "--exe",
        exe.to_str().unwrap(),
    ]);
    let entry = sandbox.path("data/applications/drabi-demo.desktop");
    let preview = sandbox.ok(&["game", "create-shortcut", "demo", "--dry-run"]);
    assert!(String::from_utf8_lossy(&preview.stdout).contains("Icon: desktop default"));
    let preview = sandbox.ok(&[
        "game",
        "create-shortcut",
        "demo",
        "--icon",
        icon.to_str().unwrap(),
        "--dry-run",
    ]);
    assert!(String::from_utf8_lossy(&preview.stdout).contains("Icon="));
    assert!(!sandbox.path("data").exists());
    sandbox.ok(&[
        "game",
        "create-shortcut",
        "demo",
        "--icon",
        icon.to_str().unwrap(),
    ]);
    let initial = fs::read_to_string(&entry).unwrap();
    assert!(initial.contains("Name=Demo Game\n"));
    assert!(initial.contains(" run demo\n"));
    assert!(initial.contains("Icon="));
    sandbox.ok(&["game", "create-shortcut", "demo", "--name", "Updated"]);
    assert!(
        fs::read_to_string(&entry)
            .unwrap()
            .contains("Name=Updated\n")
    );
    sandbox.ok(&["game", "remove-shortcut", "demo"]);
    assert!(!entry.exists());
    assert!(sandbox.path("config/drabi/games/demo.toml").exists());
    assert!(exe.is_file());
}

#[test]
fn saves_playtime_only_when_enabled_and_runs_a_post_exit_command() {
    let sandbox = Sandbox::new();
    let runner = sandbox.path("runner");
    let prefix = sandbox.path("prefix");
    let exe = sandbox.path("Game.exe");
    let umu = sandbox.path("data/drabi/umu");
    executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    executable(&umu.join("active/umu-run"), "#!/bin/sh\nexit 17\n");
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    sandbox.ok(&["proton", "register", "runner", runner.to_str().unwrap()]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
    ]);
    assert_eq!(sandbox.drabi(&["run", "demo"]).status.code(), Some(17));
    let record = sandbox.path("data/drabi/playtime/demo");
    assert!(!record.exists());

    let exit_hook = sandbox.path("exit hook");
    executable(
        &exit_hook,
        "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > 'result'\n",
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut body = fs::read_to_string(&game).unwrap();
    body.push_str(&format!(
        "\n[lifecycle]\ntrack_playtime = true\npost_exit = [{:?}]\n",
        exit_hook.to_str().unwrap()
    ));
    fs::write(game, body).unwrap();

    let output = sandbox.drabi(&["run", "demo", "--detached"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("require a managed launch"));
    assert_eq!(sandbox.drabi(&["run", "demo"]).status.code(), Some(17));
    assert!(record.is_file());
    assert_eq!(fs::read_to_string(sandbox.path("result")).unwrap(), "17");
}

#[test]
fn managed_hooks_run_in_order_and_clean_up_after_failures() {
    let sandbox = Sandbox::new();
    let runner = sandbox.path("runner");
    let prefix = sandbox.path("prefix");
    let exe = sandbox.path("Game.exe");
    let directory = sandbox.path("working directory");
    let umu = sandbox.path("data/drabi/umu");
    let launcher = umu.join("active/umu-run");
    let pre = sandbox.path("pre hook");
    let post = sandbox.path("post hook");
    executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(&directory).unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    sandbox.ok(&["proton", "register", "runner", runner.to_str().unwrap()]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
        "--working-dir",
        directory.to_str().unwrap(),
    ]);
    executable(
        &pre,
        r#"#!/bin/sh
printf 'pre:%s:%s:%s\n' "$1" "$GAMEID" "$MODE" >> events
if [ "$MODE" = pre-failure ]; then
    echo 'pre hook diagnostic' >&2
    exit 23
fi
"#,
    );
    executable(
        &post,
        r#"#!/bin/sh
printf 'post:%s:%s\n' "$DRABI_EXIT_CODE" "$MODE" >> events
"#,
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let original = fs::read_to_string(&game).unwrap();
    let body = format!(
        "{original}\n[lifecycle]\ndetached = true\ntrack_playtime = true\npre_launch = [{:?}, \"literal ; argument\"]\npost_exit = [{:?}]\n",
        pre.to_str().unwrap(),
        post.to_str().unwrap()
    );
    fs::write(&game, &body).unwrap();
    let normal_launcher = r#"#!/bin/sh
printf 'game:%s\n' "$MODE" >> events
case "$MODE" in
    game-failure) exit 17 ;;
    game-signal) kill -TERM "$$" ;;
esac
"#;
    executable(&launcher, normal_launcher);

    let events = directory.join("events");
    let playtime = sandbox.path("data/drabi/playtime/demo");
    let rejected = sandbox.drabi(&["run", "demo"]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("require a managed launch"));
    sandbox.ok(&["run", "demo", "--managed", "--dry-run"]);
    assert!(!events.exists());

    for (mode, status, game_ran, cleanup_code, diagnostic) in [
        ("pre-failure", 23, false, 23, "pre hook diagnostic"),
        (
            "startup-failure",
            1,
            false,
            125,
            "Starting the managed UMU launcher",
        ),
        ("success", 0, true, 0, ""),
        ("game-failure", 17, true, 17, ""),
        ("game-signal", 143, true, 143, ""),
    ] {
        executable(
            &launcher,
            if mode == "startup-failure" {
                "#!/drabi-missing-interpreter\n"
            } else {
                normal_launcher
            },
        );
        let output = sandbox.drabi(&["run", "demo", "--managed", "--env", &format!("MODE={mode}")]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(status), "{mode}: {stderr}");
        assert!(stderr.contains(diagnostic), "{mode}: {stderr}");
        if mode == "pre-failure" {
            assert!(stderr.contains("pre_launch hook exited with exit status: 23"));
        }
        let mut expected = format!("pre:literal ; argument:umu-default:{mode}\n");
        if game_ran {
            expected.push_str(&format!("game:{mode}\n"));
        }
        expected.push_str(&format!("post:{cleanup_code}:{mode}\n"));
        assert_eq!(fs::read_to_string(&events).unwrap(), expected, "{mode}");
        assert_eq!(playtime.exists(), game_ran, "{mode}");
        fs::remove_file(&events).unwrap();
        if game_ran {
            fs::remove_file(&playtime).unwrap();
        }
    }

    for invalid in ["\"pre hook --flag\"", "[\"\"]"] {
        fs::write(
            &game,
            format!("{original}\n[lifecycle]\npre_launch = {invalid}\n"),
        )
        .unwrap();
        assert!(
            !sandbox
                .drabi(&["run", "demo", "--dry-run"])
                .status
                .success()
        );
    }
}

#[test]
fn post_exit_runs_when_umu_launcher_cannot_start_without_pre_launch_hook() {
    let sandbox = Sandbox::new();
    let runner = sandbox.path("runner");
    let prefix = sandbox.path("prefix");
    let exe = sandbox.path("Game.exe");
    let umu_launcher = sandbox.path("data/drabi/umu/active/umu-run");
    let post_exit = sandbox.path("post-exit");
    let result = sandbox.path("post-exit-result");
    executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    sandbox.ok(&["proton", "register", "runner", runner.to_str().unwrap()]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
    ]);
    executable(
        &post_exit,
        &format!(
            "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > {:?}\n",
            result
        ),
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut configuration = fs::read_to_string(&game).unwrap();
    assert!(!configuration.contains("pre_launch"), "{configuration}");
    configuration.push_str(&format!(
        "\n[lifecycle]\npost_exit = [{:?}]\n",
        post_exit.to_str().unwrap()
    ));
    fs::write(game, &configuration).unwrap();
    executable(&umu_launcher, "#!/drabi-missing-interpreter\n");

    let output = sandbox.drabi(&["run", "demo"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Starting the managed UMU launcher"));
    assert_eq!(
        fs::read_to_string(result).unwrap(),
        "125",
        "launcher stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn wine_post_exit_receives_125_when_launcher_cannot_start() {
    let sandbox = Sandbox::new();
    let selected = sandbox.path("selected");
    let prefix = sandbox.path("prefix");
    let post_exit = sandbox.path("post-exit");
    let result = sandbox.path("post-exit-result");
    executable(&selected.join("wine"), "#!/drabi-missing-interpreter\n");
    executable(&selected.join("wineserver"), "#!/bin/sh\nexit 0\n");
    register_wine_game(&sandbox, &selected.join("wine"), &prefix);
    executable(
        &post_exit,
        &format!(
            "#!/bin/sh\nprintf '%s' \"$DRABI_EXIT_CODE\" > {:?}\n",
            result
        ),
    );
    let game = sandbox.path("config/drabi/games/demo.toml");
    let mut configuration = fs::read_to_string(&game).unwrap();
    assert!(!configuration.contains("pre_launch"), "{configuration}");
    configuration.push_str(&format!(
        "\n[lifecycle]\npost_exit = [{:?}]\n",
        post_exit.to_str().unwrap()
    ));
    fs::write(game, configuration).unwrap();

    let output = sandbox.drabi(&["run", "demo"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Starting Wine"));
    assert_eq!(fs::read_to_string(result).unwrap(), "125");
}

#[test]
fn manages_verified_proton_releases_and_preserves_other_runners() {
    for (source, repo, tag, suffix) in [
        (
            "ge",
            "GloriousEggroll/proton-ge-custom",
            "GE-Proton99-1",
            "gz",
        ),
        ("dw", "dawn-winery/dwproton-mirror", "dwproton-99.0-1", "xz"),
        (
            "umu",
            "Open-Wine-Components/umu-proton",
            "UMU-Proton-99.0-1",
            "gz",
        ),
    ] {
        check_runner_release(source, repo, tag, suffix);
    }
}

fn check_runner_release(source: &str, repo: &str, tag: &str, suffix: &str) {
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let sandbox = Sandbox::new();
    let asset = format!("{tag}-{}.tar.{suffix}", std::env::consts::ARCH);
    let script = b"#!/bin/sh\nexit 0\n";
    let mut header = tar::Header::new_gnu();
    header.set_size(script.len() as u64);
    header.set_mode(0o755);
    let mut archive = tar::Builder::new(Vec::new());
    archive
        .append_data(&mut header, format!("{tag}/proton"), &script[..])
        .unwrap();
    let archive = archive.into_inner().unwrap();
    let compressed = if suffix == "xz" {
        let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 1);
        encoder.write_all(&archive).unwrap();
        encoder.finish().unwrap()
    } else {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(&archive).unwrap();
        encoder.finish().unwrap()
    };
    fs::write(sandbox.path("asset"), &compressed).unwrap();

    let release = serde_json::json!({
        "tag_name": tag, "prerelease": false, "assets": [{
            "name": asset,
            "browser_download_url": format!("https://github.com/{repo}/releases/download/{tag}/{asset}"),
            "digest": format!("sha256:{:x}", Sha256::digest(&compressed)),
        }]
    });
    fs::write(sandbox.path("release"), release.to_string()).unwrap();
    let legacy_tag = "ULWGL-Proton-8.0-5-3";
    let legacy = serde_json::json!({
        "tag_name": legacy_tag, "prerelease": false, "assets": [{
            "name": format!("{legacy_tag}-{}.tar.gz", std::env::consts::ARCH),
            "browser_download_url": "unused",
            "digest": "sha256:unused",
        }]
    });
    fs::write(sandbox.path("releases"), format!("[{release},{legacy}]")).unwrap();
    let tools = sandbox.path("tools");
    executable(
        &tools.join("curl"),
        r#"#!/bin/sh
set -eu
out=''
for arg do
    if [ "${previous:-}" = --output ]; then out=$arg; fi
    previous=$arg
done
case $previous in
    */releases\?*) /bin/cat "$HOME/releases";;
    */releases/latest|*/releases/tags/*) /bin/cat "$HOME/release";;
    */releases/download/*) /bin/cp "$HOME/asset" "$out";;
    *) exit 1;;
esac
"#,
    );
    let command = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("PATH", &tools)
            .args(args)
            .output()
            .unwrap();
        if args[1] == "remove" && args[2] != tag {
            assert!(!output.status.success());
        } else {
            assert!(
                output.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        String::from_utf8(output.stdout).unwrap()
    };

    let available = command(&["proton", "list", "--available", "--source", source]);
    assert!(available.contains("available"));
    assert!(!available.contains(legacy_tag));
    command(&["proton", "install", tag]);
    assert!(command(&["proton", "search", "--source", source]).contains("installed"));
    assert!(command(&["proton", "list"]).contains("managed"));
    command(&["proton", "update", tag]);
    let unmanaged = sandbox.path("data/drabi/runners/proton/GE-Proton99-2/proton");
    executable(&unmanaged, "#!/bin/sh\nexit 0\n");
    command(&["proton", "remove", "GE-Proton99-2"]);
    assert!(unmanaged.is_file());
    command(&["proton", "remove", tag]);
    assert!(
        !sandbox
            .path(&format!("data/drabi/runners/proton/{tag}"))
            .exists()
    );
}

#[test]
fn wine_available_filters_kron4ek_archives_for_the_host_architecture() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let releases = serde_json::json!([{
        "tag_name": "11.23",
        "draft": false,
        "prerelease": false,
        "assets": [
            {
                "name": "wine-11.23-amd64.tar.xz",
                "browser_download_url": "https://github.com/Kron4ek/Wine-Builds/releases/download/11.23/wine-11.23-amd64.tar.xz",
                "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            {
                "name": "wine-11.23-x86.tar.xz",
                "browser_download_url": "https://github.com/Kron4ek/Wine-Builds/releases/download/11.23/wine-11.23-x86.tar.xz",
                "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            }
        ]
    }]);
    fs::write(
        sandbox.path("releases"),
        serde_json::to_vec(&releases).unwrap(),
    )
    .unwrap();
    write_kron4ek_curl(&tools);

    let output =
        sandbox.drabi_with_path(&["wine", "list", "--available", "--format", "json"], &tools);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let expected_architecture = match std::env::consts::ARCH {
        "x86_64" => Some("amd64"),
        "x86" => Some("x86"),
        _ => None,
    };
    match expected_architecture {
        Some(architecture) => {
            assert_eq!(rows.as_array().unwrap().len(), 1);
            assert_eq!(rows[0]["architecture"], architecture);
        }
        None => assert_eq!(rows, serde_json::json!([])),
    }
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn manages_verified_kron4ek_wine_releases_and_guards_removal() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(&sandbox, true, None);
    write_kron4ek_curl(&tools);

    let available =
        sandbox.drabi_with_path(&["wine", "list", "--available", "--format", "json"], &tools);
    assert!(
        available.status.success(),
        "{}",
        String::from_utf8_lossy(&available.stderr)
    );
    let rows: serde_json::Value = serde_json::from_slice(&available.stdout).unwrap();
    let versions = rows
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["version"].as_str())
        .collect::<Vec<_>>();
    assert!(
        versions.contains(&version.as_str()),
        "available versions: {versions:?}\n{}",
        String::from_utf8_lossy(&available.stdout)
    );
    assert!(versions.iter().any(|name| name.contains("staging-tkg")));
    assert!(!versions.iter().any(|name| name.ends_with("-x86")));
    assert!(
        !String::from_utf8_lossy(&available.stderr)
            .contains("managed Wine-TkG downloads are unavailable")
    );

    let search = sandbox.drabi_with_path(
        &["wine", "search", "staging-tkg", "--format", "json"],
        &tools,
    );
    assert!(search.status.success());
    let rows: serde_json::Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(
        rows[0]["version"],
        format!("wine-11.23-staging-tkg-{}", kron4ek_arch())
    );

    let install = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    executable(
        &sandbox.path(&format!("data/drabi/runners/wine/{version}/bin/wineserver")),
        "#!/bin/sh\nexit 0\n",
    );
    let runner = sandbox.path(&format!("data/drabi/runners/wine/{version}"));
    assert!(runner.join("bin/wine").is_file());
    assert!(runner.join(".drabi-managed").is_file());
    assert!(
        String::from_utf8_lossy(&sandbox.drabi_with_path(&["wine", "list"], &tools).stdout)
            .contains("managed")
    );

    let config = sandbox.path("config/drabi/config.toml");
    fs::write(
        &config,
        format!("[runtimes.wine]\ndefault.runner = {version:?}\n"),
    )
    .unwrap();
    let protected = sandbox.drabi_with_path(&["wine", "remove", &version], &tools);
    assert!(!protected.status.success());
    assert!(String::from_utf8_lossy(&protected.stderr).contains("default runner"));
    assert!(runner.join("bin/wine").is_file());

    fs::write(&config, "[runtimes.wine]\n").unwrap();
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "wine-game",
        "--name",
        "Wine Game",
        "--exe",
        exe.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        &version,
    ]);
    let protected = sandbox.drabi_with_path(&["wine", "remove", &version], &tools);
    assert!(!protected.status.success());
    assert!(String::from_utf8_lossy(&protected.stderr).contains("game wine-game"));
    assert!(runner.join("bin/wine").is_file());

    sandbox.ok(&["game", "remove", "wine-game"]);
    let prefix = sandbox.path("prefix/user.reg");
    fs::create_dir_all(prefix.parent().unwrap()).unwrap();
    fs::write(&prefix, "prefix data").unwrap();
    let removed = sandbox.drabi_with_path(&["wine", "remove", &version], &tools);
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    assert!(!runner.exists());
    assert_eq!(fs::read_to_string(prefix).unwrap(), "prefix data");
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn rejects_kron4ek_wine_checksum_mismatch_without_publishing() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(
        &sandbox,
        true,
        Some("sha256:0000000000000000000000000000000000000000000000000000000000000000"),
    );
    write_kron4ek_curl(&tools);

    let output = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("SHA-256 mismatch"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !sandbox
            .path(&format!("data/drabi/runners/wine/{version}"))
            .exists()
    );
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn verifies_kron4ek_wine_checksum_file_when_asset_digest_is_unavailable() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(&sandbox, true, Some("missing"));
    write_kron4ek_curl(&tools);

    let output = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        sandbox
            .path(&format!("data/drabi/runners/wine/{version}/bin/wine"))
            .is_file()
    );
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn uses_host_winetricks_with_managed_wine_when_not_bundled() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let prefix = sandbox.path("prefix");
    let log = sandbox.path("winetricks-log");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(&sandbox, true, None);
    write_kron4ek_curl(&tools);
    let install = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    executable(
        &sandbox.path(&format!("data/drabi/runners/wine/{version}/bin/wineserver")),
        "#!/bin/sh\nexit 0\n",
    );
    executable(
        &tools.join("winetricks"),
        &format!(
            "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$WINEPREFIX\" \"$WINE\" \"$*\" > {:?}\n",
            log
        ),
    );
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    let output = sandbox.drabi_with_path(
        &[
            "prefix",
            "winetricks",
            "--prefix",
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            &version,
            "corefonts",
        ],
        &tools,
    );

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        format!(
            "{}|{}|corefonts\n",
            prefix.display(),
            sandbox
                .path(&format!("data/drabi/runners/wine/{version}/bin/wine"))
                .display()
        )
    );
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn reports_when_public_kron4ek_tkg_builds_are_unavailable() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    write_kron4ek_fixture(&sandbox, true, None);
    write_kron4ek_curl(&tools);
    let mut releases: serde_json::Value =
        serde_json::from_slice(&fs::read(sandbox.path("releases")).unwrap()).unwrap();
    releases[0]["assets"] = serde_json::Value::Array(
        releases[0]["assets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|asset| {
                !asset["name"]
                    .as_str()
                    .is_some_and(|name| name.contains("staging-tkg"))
            })
            .cloned()
            .collect(),
    );
    fs::write(sandbox.path("releases"), releases.to_string()).unwrap();

    let output = sandbox.drabi_with_path(
        &["wine", "search", "staging-tkg", "--format", "json"],
        &tools,
    );
    assert!(output.status.success());
    assert_eq!(output.stdout, b"[]\n");
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("managed Wine-TkG downloads are unavailable")
    );
}

#[test]
fn doctor_reports_python3_for_the_umu_runtime() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    executable(&tools.join("python3"), "#!/bin/sh\nexit 0\n");

    let output = sandbox.drabi_with_path(&["doctor"], &tools);
    assert!(String::from_utf8_lossy(&output.stdout).contains("python3: found"));
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn rejects_kron4ek_wine_archive_without_runner_helpers() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(&sandbox, false, None);
    write_kron4ek_curl(&tools);

    let output = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("bin/wine"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !sandbox
            .path(&format!("data/drabi/runners/wine/{version}"))
            .exists()
    );
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn prevents_removing_a_managed_wine_runner_during_launch() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let version = format!("wine-11.23-{}", kron4ek_arch());
    write_kron4ek_fixture(&sandbox, true, None);
    write_kron4ek_curl(&tools);
    let installed = sandbox.drabi_with_path(&["wine", "install", &version], &tools);
    assert!(
        installed.status.success(),
        "{}",
        String::from_utf8_lossy(&installed.stderr)
    );

    let runner = sandbox.path(&format!("data/drabi/runners/wine/{version}/bin/wine"));
    executable(
        &runner,
        "#!/bin/sh\n/bin/touch \"$HOME/runner-started\"\nwhile [ ! -e \"$HOME/release-runner\" ]; do /bin/sleep 0.02; done\n",
    );
    executable(
        &runner.with_file_name("wineserver"),
        "#!/bin/sh\nif [ \"$1\" = \"-w\" ]; then /bin/touch \"$HOME/wineserver-waiting\"; while [ ! -e \"$HOME/release-wineserver\" ]; do /bin/sleep 0.02; done; fi\n",
    );
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    let mut launch = Command::new(env!("CARGO_BIN_EXE_drabi"))
        .env("HOME", sandbox.0.path())
        .env("XDG_CONFIG_HOME", sandbox.path("config"))
        .env("XDG_DATA_HOME", sandbox.path("data"))
        .args([
            "run",
            exe.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            &version,
            "--prefix",
            prefix.to_str().unwrap(),
        ])
        .spawn()
        .unwrap();
    let ready = sandbox.path("runner-started");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !ready.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(ready.exists(), "Wine runner did not start");

    fs::write(sandbox.path("release-runner"), "").unwrap();
    if !wait_for_file(
        &sandbox.path("wineserver-waiting"),
        std::time::Duration::from_secs(5),
    ) {
        fs::write(sandbox.path("release-wineserver"), "").unwrap();
        let output = launch.wait_with_output().unwrap();
        panic!(
            "Wine lifecycle did not reach wineserver -w: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let removed = sandbox.drabi_with_path(&["wine", "remove", &version], &tools);
    assert!(
        !removed.status.success(),
        "runner was removed while a launch was active"
    );
    assert!(String::from_utf8_lossy(&removed.stderr).contains("currently in use"));
    assert!(runner.is_file());

    fs::write(sandbox.path("release-wineserver"), "").unwrap();
    assert!(launch.wait().unwrap().success());
}

#[test]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn updates_a_managed_wine_variant_without_its_old_release_metadata() {
    use sha2::{Digest, Sha256};

    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let arch = kron4ek_arch();
    write_kron4ek_fixture(&sandbox, true, None);
    write_kron4ek_curl(&tools);
    let new_asset = format!("wine-11.24-staging-tkg-{arch}.tar.xz");
    let digest = format!(
        "sha256:{:x}",
        Sha256::digest(fs::read(sandbox.path("asset")).unwrap())
    );
    let release = serde_json::json!([{
        "tag_name": "11.24",
        "draft": false,
        "prerelease": false,
        "assets": [{
            "name": new_asset,
            "browser_download_url": format!("https://github.com/Kron4ek/Wine-Builds/releases/download/11.24/{new_asset}"),
            "digest": digest
        }]
    }]);
    fs::write(sandbox.path("releases"), release.to_string()).unwrap();

    let old_name = format!("wine-11.0-staging-tkg-{arch}");
    let old_root = sandbox.path(&format!("data/drabi/runners/wine/{old_name}"));
    executable(&old_root.join("bin/wine"), "#!/bin/sh\nexit 0\n");
    executable(&old_root.join("bin/wineboot"), "#!/bin/sh\nexit 0\n");
    fs::write(old_root.join(".drabi-managed"), &old_name).unwrap();

    let output = sandbox.drabi_with_path(&["wine", "update", &old_name], &tools);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        sandbox
            .path(&format!(
                "data/drabi/runners/wine/wine-11.24-staging-tkg-{arch}/bin/wine"
            ))
            .is_file()
    );
    assert!(old_root.join("bin/wine").is_file());
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn kron4ek_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "x86" => "x86",
        _ => panic!("test expects a Kron4ek-supported host architecture"),
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn write_kron4ek_fixture(
    sandbox: &Sandbox,
    include_runner_helpers: bool,
    digest_override: Option<&str>,
) {
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let tag = "11.23";
    let arch = kron4ek_arch();
    let asset = format!("wine-{tag}-{arch}.tar.xz");
    let mut tar = tar::Builder::new(Vec::new());
    if include_runner_helpers {
        for (path, contents) in [
            (
                format!("wine-{tag}-{arch}/bin/wine"),
                b"#!/bin/sh\nexit 0\n".as_slice(),
            ),
            (
                format!("wine-{tag}-{arch}/bin/wineboot"),
                b"#!/bin/sh\nexit 0\n".as_slice(),
            ),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, path, contents).unwrap();
        }
    } else {
        let contents = b"not a Wine runner";
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, "wrong-layout/readme", &contents[..])
            .unwrap();
    }
    let tar = tar.into_inner().unwrap();
    let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 1);
    encoder.write_all(&tar).unwrap();
    let archive = encoder.finish().unwrap();
    let actual_digest = format!("{:x}", Sha256::digest(&archive));
    let digest = match digest_override {
        Some("missing") => serde_json::Value::Null,
        Some(digest) => serde_json::json!(digest),
        None => serde_json::json!(format!("sha256:{actual_digest}")),
    };
    fs::write(sandbox.path("asset"), &archive).unwrap();
    fs::write(
        sandbox.path("checksums"),
        format!("{actual_digest}  {asset}\n"),
    )
    .unwrap();
    let assets = serde_json::json!([
        {
            "name": asset,
            "browser_download_url": format!("https://github.com/Kron4ek/Wine-Builds/releases/download/{tag}/{asset}"),
            "digest": digest,
        },
        {
            "name": format!("wine-{tag}-staging-tkg-{arch}.tar.xz"),
            "browser_download_url": format!("https://github.com/Kron4ek/Wine-Builds/releases/download/{tag}/wine-{tag}-staging-tkg-{arch}.tar.xz"),
            "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        },
        {
            "name": format!("wine-{tag}-x86.tar.xz"),
            "browser_download_url": format!("https://github.com/Kron4ek/Wine-Builds/releases/download/{tag}/wine-{tag}-x86.tar.xz"),
            "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        },
        {
            "name": "sha256sums.txt",
            "browser_download_url": format!("https://github.com/Kron4ek/Wine-Builds/releases/download/{tag}/sha256sums.txt"),
            "digest": null,
        }
    ]);
    let release = serde_json::json!({
        "tag_name": tag,
        "name": format!("Wine {tag}"),
        "draft": false,
        "prerelease": false,
        "assets": assets,
    });
    fs::write(
        sandbox.path("releases"),
        serde_json::to_vec(&vec![release]).unwrap(),
    )
    .unwrap();
}

fn write_kron4ek_curl(tools: &Path) {
    executable(
        &tools.join("curl"),
        r#"#!/bin/sh
set -eu
out=''
url=''
previous=''
for arg do
    if [ "$previous" = --output ]; then out=$arg; fi
    url=$arg
    previous=$arg
done
case $url in
    */releases\?per_page=100) /bin/cat "$HOME/releases";;
    */releases/download/*/sha256sums.txt) /bin/cat "$HOME/checksums";;
    */releases/download/*) /bin/cp "$HOME/asset" "$out";;
    *) exit 1;;
esac
"#,
    );
}

#[test]
fn wraps_a_detached_launch_and_keeps_its_log() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("runner");
    let exe = sandbox.path("Game.exe");
    let prefix = sandbox.path("prefix");
    let tools = sandbox.path("tools");
    let umu = sandbox.path("data/drabi/umu");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    executable(
        &umu.join("active/umu-run"),
        "#!/bin/sh\nprintf 'launched %s\\n' \"$1\"\n",
    );
    executable(
        &tools.join("gamemoderun"),
        "#!/bin/sh\nprintf 'gamemode\\n'\nexec \"$@\"\n",
    );
    executable(&tools.join("mangoapp"), "#!/bin/sh\nexit 0\n");
    executable(
        &tools.join("gamescope"),
        "#!/bin/sh\nprintf 'gamescope %s\\n' \"$1\"\n[ \"$1\" = --mangoapp ] && [ \"$2\" = -- ] || exit 1\nshift 2\nexec \"$@\"\n",
    );
    fs::write(&exe, "").unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_drabi"))
        .env("XDG_CONFIG_HOME", sandbox.path("config"))
        .env("XDG_DATA_HOME", sandbox.path("data"))
        .env("PATH", &tools)
        .args([
            "run",
            exe.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
            "--runner",
            proton.to_str().unwrap(),
            "--detached",
            "--gamescope",
            "--mangohud",
            "--gamemode",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let log = stdout.split_once("Log at ").unwrap().1.trim();
    let expected = format!(
        "gamemode\ngamescope --mangoapp\nlaunched {}\n",
        exe.display()
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let contents = fs::read_to_string(log).unwrap();
        if contents == expected {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Unexpected log: {contents}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn lists_steam_tools_and_opens_their_install_request() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    executable(
        &tools.join("xdg-open"),
        "#!/bin/sh\nprintf '%s\\n' \"$1\"\n",
    );
    let listing = sandbox.ok(&[
        "proton",
        "list",
        "--available",
        "--source",
        "valve",
        "--format",
        "json",
    ]);
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&listing.stdout).unwrap();
    assert!(
        rows.iter()
            .any(|row| row["version"] == "proton-experimental"
                && row["status"] == "available"
                && row["steam_app_id"] == 1493710)
    );
    let output = Command::new(env!("CARGO_BIN_EXE_drabi"))
        .env("HOME", sandbox.0.path())
        .env("XDG_DATA_HOME", sandbox.path("data"))
        .env("PATH", &tools)
        .args(["proton", "install", "proton-experimental"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("steam://install/1493710"));

    executable(
        &sandbox.path("data/Steam/steamapps/common/Proton - Experimental/proton"),
        "#!/bin/sh\nexit 0\n",
    );
    let local = sandbox.ok(&["proton", "list", "--format", "json"]);
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&local.stdout).unwrap();
    assert!(
        rows.iter()
            .any(|row| row["name"] == "proton-experimental" && row["source"] == "steam")
    );
}

#[test]
fn rejects_foreign_prefix_symlinks_and_runs_winetricks_verbs_separately() {
    use std::os::unix::fs::symlink;
    let sandbox = Sandbox::new();
    let wine = sandbox.path("compat/pfx");
    fs::create_dir_all(wine.join("drive_c")).unwrap();
    fs::write(wine.join("system.reg"), "").unwrap();
    let foreign = sandbox.path("foreign");
    fs::create_dir(&foreign).unwrap();
    symlink(&wine, foreign.join("pfx")).unwrap();
    let runner = sandbox.path("runner");
    executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    let umu = sandbox.path("data/drabi/umu");
    executable(
        &umu.join("active/umu-run"),
        "#!/bin/sh\n[ \"$#\" = 2 ] || exit 99\nprintf '%s:%s\\n' \"$WINEPREFIX\" \"$2\"\n[ \"$2\" != first ]\n",
    );

    let compat = sandbox.path("compat");
    sandbox.ok(&["prefix", "inspect", compat.to_str().unwrap()]);
    symlink(".", wine.join("pfx")).unwrap();
    sandbox.ok(&["prefix", "inspect", wine.to_str().unwrap()]);
    let output = sandbox.drabi(&["prefix", "inspect", foreign.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("UMU would replace it"));
    let output = sandbox.drabi(&[
        "prefix",
        "winetricks",
        foreign.to_str().unwrap(),
        "second",
        "--runner",
        runner.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(fs::read_link(foreign.join("pfx")).unwrap(), wine);

    let output = sandbox.drabi(&[
        "prefix",
        "winetricks",
        compat.to_str().unwrap(),
        "first",
        "second",
        "--runner",
        runner.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{}:first\n{}:second\n", compat.display(), compat.display())
    );
}

#[test]
fn blocks_removal_during_managed_and_detached_launches() {
    for detached in [false, true] {
        let sandbox = Sandbox::new();
        let proton = sandbox.path("data/drabi/runners/proton/GE-Proton99-1");
        executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
        fs::write(proton.join(".drabi-managed"), "").unwrap();
        let exe = sandbox.path("Game.exe");
        fs::write(&exe, "").unwrap();
        let prefix = sandbox.path("prefix");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        fs::write(prefix.join("system.reg"), "").unwrap();
        let umu = sandbox.path("data/drabi/umu");
        executable(
            &umu.join("active/umu-run"),
            "#!/bin/sh\ntouch \"$HOME/started\"\nfor attempt in $(seq 1 100); do\n  [ -e \"$HOME/finish\" ] && exit 0\n  sleep .05\ndone\nexit 98\n",
        );
        let mut args = vec![
            "run",
            exe.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
            "--runner",
            "GE-Proton99-1",
        ];
        if detached {
            args.push("--detached");
        }
        let sandbox = &sandbox;
        std::thread::scope(|scope| {
            let child = scope.spawn(|| sandbox.drabi(&args));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            while !sandbox.path("started").exists() {
                assert!(std::time::Instant::now() < deadline, "Launch did not start");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let output = sandbox.drabi(&["proton", "remove", "GE-Proton99-1"]);
            fs::write(sandbox.path("finish"), "").unwrap();
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains("currently in use"));
            assert!(proton.join("proton").is_file());
            assert!(child.join().unwrap().status.success());
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        loop {
            let output = sandbox.drabi(&["proton", "remove", "GE-Proton99-1"]);
            if output.status.success() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{:?}", output);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

#[test]
fn uses_active_umu_when_the_update_lock_cannot_be_opened() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("runner");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    let prefix = sandbox.path("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let umu = sandbox.path("data/drabi/umu");
    executable(&umu.join("active/umu-run"), "#!/bin/sh\nexit 0\n");
    fs::create_dir(umu.join(".install.lock")).unwrap();
    let output = sandbox.ok(&[
        "run",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
        "--runner",
        proton.to_str().unwrap(),
    ]);
    assert!(output.stderr.is_empty());
    assert!(!sandbox.drabi(&["update"]).status.success());
}

#[test]
fn opens_registry_editor_and_control_panel_in_the_selected_prefix() {
    let sandbox = Sandbox::new();
    let prefix = sandbox.path("compat");
    fs::create_dir_all(prefix.join("pfx/drive_c")).unwrap();
    fs::write(prefix.join("pfx/system.reg"), "").unwrap();
    let proton = sandbox.path("runner");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    let umu = sandbox.path("data/drabi/umu");
    executable(
        &umu.join("active/umu-run"),
        "#!/bin/sh\n[ \"$#\" = 1 ] || exit 98\nprintf '%s\\n' \"$WINEPREFIX\" \"$PROTONPATH\" \"$1\"\n",
    );

    for (command, executable) in [("regedit", "regedit.exe"), ("control", "control.exe")] {
        let output = sandbox.ok(&[
            "prefix",
            command,
            prefix.to_str().unwrap(),
            "--runner",
            proton.to_str().unwrap(),
        ]);
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("{}\n{}\n{executable}\n", prefix.display(), proton.display())
        );

        let missing = sandbox.path("missing");
        let output = sandbox.drabi(&[
            "prefix",
            command,
            missing.to_str().unwrap(),
            "--runner",
            proton.to_str().unwrap(),
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("uninitialized"));
        assert!(!missing.exists());
    }
}

#[test]
fn loads_runtime_scoped_defaults_and_preserves_legacy_configurations() {
    let sandbox = Sandbox::new();
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let config = sandbox.path("config/drabi/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, include_str!("../examples/config.toml")).unwrap();
    let example_runners = sandbox.ok(&["proton", "list"]);
    assert!(String::from_utf8_lossy(&example_runners.stdout).contains("dw"));

    fs::write(
        &config,
        r#"
[default]
runtime = "wine"
prefix = "~/.wine-custom"

[runtimes.umu]
default.runner = "dw-11.0"

[runtimes.umu.external_runners]
"dw-11.0" = "~/proton"

[runtimes.wine]
default.runner = "wine-staging"

[runtimes.wine.external_runners]
wine-staging = "~/wine"
"#,
    )
    .unwrap();

    let runners = sandbox.ok(&["proton", "list"]);
    let runners = String::from_utf8(runners.stdout).unwrap();
    assert!(runners.contains("dw-11.0"));
    assert!(!runners.contains("wine-staging"));

    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "wine-game",
        "--name",
        "Wine Game",
        "--exe",
        exe.to_str().unwrap(),
    ]);
    let game = sandbox.ok(&["game", "show", "wine-game", "--format", "json"]);
    assert!(String::from_utf8_lossy(&game.stdout).contains("\"runtime\": \"wine\""));

    fs::write(
        &config,
        "default_runner = \"legacy-proton\"\ndefault_prefix = \"~/.wine\"\n[external_runners]\nlegacy-proton = \"~/proton\"\n",
    )
    .unwrap();
    let legacy_runners = sandbox.ok(&["proton", "list"]);
    assert!(String::from_utf8_lossy(&legacy_runners.stdout).contains("legacy-proton"));
    let additional_proton = sandbox.path("additional-proton");
    executable(&additional_proton.join("proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "additional",
        additional_proton.to_str().unwrap(),
    ]);
    let migrated_config = fs::read_to_string(&config).unwrap();
    assert!(migrated_config.contains("[default]"));
    assert!(migrated_config.contains("prefix = \"~/.wine\""));
    assert!(migrated_config.contains("legacy-proton"));
    assert!(!migrated_config.contains("default_runner ="));
    assert!(!migrated_config.contains("[external_runners]"));

    let legacy_game = sandbox.path("config/drabi/games/legacy-game.toml");
    fs::write(
        &legacy_game,
        format!(
            "[game]\nid = \"legacy-game\"\nname = \"Legacy Game\"\nexe = {:?}\n\n[runner]\nname = \"legacy-proton\"\n",
            exe
        ),
    )
    .unwrap();
    let legacy_game = sandbox.ok(&["game", "show", "legacy-game"]);
    assert!(String::from_utf8_lossy(&legacy_game.stdout).contains("name = \"legacy-proton\""));
}

#[test]
fn scans_and_registers_wine_builds_separately_from_proton() {
    let sandbox = Sandbox::new();
    let system_bin = sandbox.path("system-bin");
    let winehq = system_bin.join("wine-staging");
    executable(&winehq, "#!/bin/sh\nexit 0\n");
    let scan = sandbox.drabi_with_path(&["wine", "scan"], &system_bin);
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    assert!(String::from_utf8_lossy(&scan.stdout).contains("wine-staging"));

    let managed = sandbox.path("data/drabi/runners/wine/kron4ek-staging");
    let managed_wine = managed.join("bin/wine");
    executable(&managed_wine, "#!/bin/sh\nexit 0\n");
    let scan = sandbox.ok(&["wine", "scan"]);
    assert!(String::from_utf8_lossy(&scan.stdout).contains("kron4ek-staging"));

    let invalid_root = sandbox.path("not-a-wine-build");
    fs::create_dir_all(&invalid_root).unwrap();
    let rejected = sandbox.drabi(&[
        "wine",
        "register",
        "invalid-root",
        invalid_root.to_str().unwrap(),
    ]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("Missing executable bin/wine"));
    assert!(!sandbox.path("config/drabi/config.toml").exists());

    sandbox.ok(&["wine", "register", "winehq", managed.to_str().unwrap()]);
    sandbox.ok(&[
        "wine",
        "register",
        "winehq-binary",
        winehq.to_str().unwrap(),
    ]);
    let config = fs::read_to_string(sandbox.path("config/drabi/config.toml")).unwrap();
    assert!(config.contains("[runtimes.wine"));
    assert!(config.contains("winehq"));
    assert!(config.contains("winehq-binary"));
    let proton = sandbox.ok(&["proton", "list"]);
    assert!(!String::from_utf8_lossy(&proton.stdout).contains("winehq"));

    sandbox.ok(&["wine", "unregister", "winehq"]);
    sandbox.ok(&["wine", "unregister", "winehq-binary"]);
    let config = fs::read_to_string(sandbox.path("config/drabi/config.toml")).unwrap();
    assert!(!config.contains("winehq"));
}

#[test]
fn launches_with_wine_and_uses_wine_prefix_tools_without_umu() {
    let sandbox = Sandbox::new();
    let wine_root = sandbox.path("wine-build");
    let wine_log = sandbox.path("wine-invocations");
    executable(
        &wine_root.join("bin/wine"),
        &format!(
            "#!/bin/sh\nprintf 'wine:%s:%s\\n' \"$WINEPREFIX\" \"$*\" >> {:?}\nexit 19\n",
            wine_log
        ),
    );
    executable(
        &wine_root.join("bin/wineboot"),
        &format!(
            "#!/bin/sh\nprintf 'wineboot:%s:%s\\n' \"$WINEPREFIX\" \"$*\" >> {:?}\nmkdir -p \"$WINEPREFIX/drive_c\"\ntouch \"$WINEPREFIX/system.reg\"\n",
            wine_log
        ),
    );
    executable(&wine_root.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
    executable(
        &wine_root.join("bin/winetricks"),
        &format!(
            "#!/bin/sh\nprintf 'winetricks:%s:%s:%s\\n' \"$WINEPREFIX\" \"$WINE\" \"$*\" >> {:?}\n",
            wine_log
        ),
    );
    sandbox.ok(&[
        "wine",
        "register",
        "wine-build",
        wine_root.to_str().unwrap(),
    ]);
    let config = sandbox.path("config/drabi/config.toml");
    let config_body = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!("[default]\nruntime = \"wine\"\n\n{config_body}"),
    )
    .unwrap();

    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("prefix");
    let created = sandbox.ok(&[
        "prefix",
        "create",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "wine-build",
    ]);
    assert!(String::from_utf8_lossy(&created.stdout).contains("Created prefix"));
    assert!(
        fs::read_to_string(&wine_log)
            .unwrap()
            .contains(&format!("wineboot:{}:--init", prefix.display()))
    );
    fs::remove_file(&wine_log).unwrap();

    let dry_run = sandbox.ok(&[
        "run",
        exe.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "wine-build",
        "--prefix",
        prefix.to_str().unwrap(),
        "--dry-run",
    ]);
    let dry_run = String::from_utf8_lossy(&dry_run.stdout);
    assert!(dry_run.contains(&format!(
        "Command argv: [\"{}\"",
        wine_root.join("bin/wine").display()
    )));
    assert!(dry_run.contains(&format!("WINEPREFIX={}", prefix.display())));
    assert!(dry_run.contains("Runtime: wine"));
    assert!(!sandbox.path("data/drabi/umu").exists());
    assert!(!wine_log.exists());
    let global_runtime = sandbox.ok(&[
        "run",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
        "--dry-run",
    ]);
    assert!(String::from_utf8_lossy(&global_runtime.stdout).contains("Runtime: wine"));

    for (command, expected) in [
        ("winecfg", "winecfg"),
        ("regedit", "regedit"),
        ("control", "control"),
    ] {
        let output = sandbox.drabi(&[
            "prefix",
            command,
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            "wine-build",
        ]);
        assert_eq!(output.status.code(), Some(19));
        assert!(
            fs::read_to_string(&wine_log)
                .unwrap()
                .contains(&format!("wine:{}:{expected}", prefix.display()))
        );
    }

    sandbox.ok(&[
        "prefix",
        "winetricks",
        "--prefix",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "wine-build",
        "corefonts",
    ]);
    assert!(fs::read_to_string(&wine_log).unwrap().contains(&format!(
        "winetricks:{}:{}:corefonts",
        prefix.display(),
        wine_root.join("bin/wine").display()
    )));
    assert_eq!(
        sandbox
            .drabi(&[
                "run",
                exe.to_str().unwrap(),
                "--runtime",
                "wine",
                "--runner",
                "wine-build",
                "--prefix",
                prefix.to_str().unwrap(),
            ])
            .status
            .code(),
        Some(19)
    );
    assert!(!sandbox.path("data/drabi/umu").exists());
}

#[test]
fn external_wine_uses_wineboot_from_host_path() {
    let sandbox = Sandbox::new();
    let system_bin = sandbox.path("system-bin");
    let wine = system_bin.join("wine-staging");
    let log = sandbox.path("wineboot-log");
    executable(&wine, "#!/bin/sh\nexit 0\n");
    executable(
        &system_bin.join("wineboot"),
        &format!(
            "#!/bin/sh\nprintf '%s:%s\\n' \"$WINEPREFIX\" \"$*\" > {:?}\n/bin/mkdir -p \"$WINEPREFIX/drive_c\"\n/usr/bin/touch \"$WINEPREFIX/system.reg\"\n",
            log
        ),
    );
    executable(&system_bin.join("wineserver"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&["wine", "register", "system-wine", wine.to_str().unwrap()]);

    let prefix = sandbox.path("system-prefix");
    let output = sandbox.drabi_with_path(
        &[
            "prefix",
            "create",
            prefix.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            "system-wine",
        ],
        &system_bin,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        format!("{}:--init\n", prefix.display())
    );
    assert!(!sandbox.path("data/drabi/umu").exists());
}

#[test]
fn rejects_proton_and_wine_runner_runtime_mismatches_before_launch() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("proton");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    let wine_root = sandbox.path("wine-build");
    executable(&wine_root.join("bin/wine"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "proton-build",
        proton.to_str().unwrap(),
    ]);
    sandbox.ok(&[
        "wine",
        "register",
        "wine-build",
        wine_root.to_str().unwrap(),
    ]);
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();

    for (runtime, runner, expected) in [
        ("wine", "proton-build", "belongs to Proton"),
        ("umu", "wine-build", "belongs to Wine"),
    ] {
        let output = sandbox.drabi(&[
            "run",
            exe.to_str().unwrap(),
            "--runtime",
            runtime,
            "--runner",
            runner,
            "--prefix",
            prefix.to_str().unwrap(),
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
    assert!(!sandbox.path("data/drabi/umu").exists());
}

#[test]
fn persists_game_runtime_and_allows_explicit_runtime_override() {
    let sandbox = Sandbox::new();
    fs::create_dir_all(sandbox.path("config/drabi")).unwrap();
    fs::write(
        sandbox.path("config/drabi/config.toml"),
        "[default]\nruntime = \"wine\"\n",
    )
    .unwrap();
    let wine_root = sandbox.path("wine-build");
    executable(&wine_root.join("bin/wine"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "wine",
        "register",
        "wine-build",
        wine_root.to_str().unwrap(),
    ]);
    let proton = sandbox.path("proton-build");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "proton-build",
        proton.to_str().unwrap(),
    ]);

    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let prefix = sandbox.path("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "").unwrap();
    let mismatch = sandbox.drabi(&[
        "game",
        "add",
        "--id",
        "mismatch",
        "--name",
        "Mismatch",
        "--exe",
        exe.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "proton-build",
    ]);
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("belongs to Proton"));
    assert!(!sandbox.path("config/drabi/games/mismatch.toml").exists());

    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "wine-game",
        "--name",
        "Wine Game",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
        "--runtime",
        "wine",
        "--runner",
        "wine-build",
    ]);
    let game = sandbox.ok(&["game", "show", "wine-game", "--format", "json"]);
    let game: serde_json::Value = serde_json::from_slice(&game.stdout).unwrap();
    assert_eq!(game["runtime"], "wine");

    let saved = sandbox.ok(&["run", "wine-game", "--dry-run"]);
    let saved = String::from_utf8_lossy(&saved.stdout);
    assert!(saved.contains("Runtime: wine"));
    assert!(saved.contains(&wine_root.join("bin/wine").display().to_string()));

    let overridden = sandbox.ok(&[
        "run",
        "wine-game",
        "--runtime",
        "umu",
        "--runner",
        "proton-build",
        "--dry-run",
    ]);
    let overridden = String::from_utf8_lossy(&overridden.stdout);
    assert!(overridden.contains("Runtime: umu"));
    assert!(overridden.contains(&format!("PROTONPATH={}", proton.display())));

    let legacy_game = sandbox.path("config/drabi/games/legacy-game.toml");
    fs::write(
        &legacy_game,
        format!(
            "[game]\nid = \"legacy-game\"\nname = \"Legacy Game\"\nexe = {:?}\n\n[runner]\nname = \"proton-build\"\n\n[prefix]\npath = {:?}\n",
            exe, prefix
        ),
    )
    .unwrap();
    let legacy = sandbox.ok(&["run", "legacy-game", "--dry-run"]);
    let legacy = String::from_utf8_lossy(&legacy.stdout);
    assert!(legacy.contains("Runtime: umu"));
    assert!(legacy.contains(&format!("PROTONPATH={}", proton.display())));
}

#[test]
fn wine_install_and_uninstall_reuse_the_prefix_lease() {
    let sandbox = Sandbox::new();
    let wine_root = sandbox.path("wine-build");
    let wine_log = sandbox.path("wine.log");
    executable(
        &wine_root.join("bin/wine"),
        &format!(
            r#"#!/bin/sh
set -eu
case "$1" in
    */Setup.exe)
        mkdir -p "$WINEPREFIX/drive_c/Games/Sample"
        cp "$HOME/payload" "$WINEPREFIX/drive_c/Games/Sample/Sample.exe"
        cp "$HOME/payload" "$WINEPREFIX/drive_c/Games/Sample/unins000.exe"
        cp "$HOME/registry" "$WINEPREFIX/user.reg"
        printf 'installer:%s\n' "$WINEPREFIX" >> {:?}
        : > "$HOME/install-launch"
        ;;
    */unins000.exe)
        [ "$#" = 2 ] && [ "$2" = '/confirm=Sample Game' ]
        rm "$WINEPREFIX/user.reg" "$WINEPREFIX/drive_c/Games/Sample/Sample.exe"
        printf 'uninstaller:%s\n' "$WINEPREFIX" >> {:?}
        : > "$HOME/uninstall-launch"
        ;;
    *) exit 0 ;;
esac
"#,
            wine_log, wine_log
        ),
    );
    executable(
        &wine_root.join("bin/wineboot"),
        r#"#!/bin/sh
mkdir -p "$WINEPREFIX/drive_c"
printf 'WINE REGISTRY Version 2\n' > "$WINEPREFIX/system.reg"
"#,
    );
    executable(
        &wine_root.join("bin/wineserver"),
        r#"#!/bin/sh
if [ "$1" = "-w" ] && [ -e "$HOME/install-launch" ] && [ ! -e "$HOME/install-waiting" ]; then
    : > "$HOME/install-waiting"
    while [ ! -e "$HOME/install-runtime-done" ]; do /bin/sleep 0.01; done
elif [ "$1" = "-w" ] && [ -e "$HOME/uninstall-launch" ] && [ ! -e "$HOME/uninstall-waiting" ]; then
    : > "$HOME/uninstall-waiting"
    while [ ! -e "$HOME/uninstall-runtime-done" ]; do /bin/sleep 0.01; done
fi
"#,
    );
    sandbox.ok(&[
        "wine",
        "register",
        "wine-build",
        wine_root.to_str().unwrap(),
    ]);
    let other_runner = sandbox.path("other-wine");
    executable(&other_runner.join("bin/wine"), "#!/bin/sh\nexit 0\n");
    executable(&other_runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&["wine", "register", "other", other_runner.to_str().unwrap()]);
    fs::write(sandbox.path("Setup.exe"), "").unwrap();
    discovery_pe(&sandbox.path("payload"));
    fs::write(
        sandbox.path("registry"),
        r#"WINE REGISTRY Version 2
[Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Sample] 123
"DisplayName"="Sample Game"
"DisplayVersion"="1.2.3"
"Publisher"="Sample Studio"
"InstallLocation"="C:\\Games\\Sample"
"UninstallString"="\"C:\\Games\\Sample\\unins000.exe\" \"/confirm=Sample Game\""
"#,
    )
    .unwrap();

    let prefix = sandbox.path("Wine Prefix");
    let prefix_arg = prefix.to_str().unwrap().to_owned();
    let installer = sandbox.path("Setup.exe");
    let prefix_tool = || {
        sandbox.drabi(&[
            "prefix",
            "winecfg",
            &prefix_arg,
            "--runtime",
            "wine",
            "--runner",
            "other",
        ])
    };
    let install = sandbox
        .command(&[
            "game",
            "install",
            installer.to_str().unwrap(),
            "--runtime",
            "wine",
            "--runner",
            "wine-build",
            "--prefix",
            &prefix_arg,
            "--id",
            "wine-sample",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !wait_for_file(&sandbox.path("install-waiting"), Duration::from_secs(5)) {
        fs::write(sandbox.path("install-runtime-done"), "").unwrap();
        let output = install.wait_with_output().unwrap();
        panic!(
            "Installer did not reach wineserver -w: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let config_lock = std::fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(sandbox.path("config/drabi/.config.lock"))
        .unwrap();
    config_lock.lock().unwrap();
    fs::write(sandbox.path("install-runtime-done"), "").unwrap();
    thread::sleep(Duration::from_millis(50));
    let install_conflict = prefix_tool();
    drop(config_lock);
    let output = install.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !install_conflict.status.success()
            && String::from_utf8_lossy(&install_conflict.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&install_conflict.stderr)
    );
    let shown = sandbox.ok(&["game", "show", "wine-sample", "--format", "json"]);
    let game: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(game["runtime"], "wine");
    assert_eq!(
        game["runner"]["name"].as_str().unwrap(),
        wine_root.to_str().unwrap()
    );
    assert!(
        fs::read_to_string(&wine_log)
            .unwrap()
            .contains(&format!("installer:{}", prefix.display()))
    );

    let mut uninstall = sandbox
        .command(&["game", "uninstall", "wine-sample"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    uninstall.stdin.take().unwrap().write_all(b"yes\n").unwrap();
    if !wait_for_file(&sandbox.path("uninstall-waiting"), Duration::from_secs(5)) {
        fs::write(sandbox.path("uninstall-runtime-done"), "").unwrap();
        let output = uninstall.wait_with_output().unwrap();
        panic!(
            "Uninstaller did not reach wineserver -w: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let config_lock = std::fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(sandbox.path("config/drabi/.config.lock"))
        .unwrap();
    config_lock.lock().unwrap();
    fs::write(sandbox.path("uninstall-runtime-done"), "").unwrap();
    thread::sleep(Duration::from_millis(50));
    let uninstall_conflict = prefix_tool();
    drop(config_lock);
    let output = uninstall.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !uninstall_conflict.status.success()
            && String::from_utf8_lossy(&uninstall_conflict.stderr).contains("already in use"),
        "{}",
        String::from_utf8_lossy(&uninstall_conflict.stderr)
    );
    assert!(
        fs::read_to_string(&wine_log)
            .unwrap()
            .contains(&format!("uninstaller:{}", prefix.display()))
    );
    assert!(!sandbox.path("config/drabi/games/wine-sample.toml").exists());
    assert!(!sandbox.path("data/drabi/umu").exists());
}

#[test]
fn resolves_global_defaults_then_uses_the_first_available_runner() {
    let sandbox = Sandbox::new();
    let exe = sandbox.path("Game.exe");
    fs::write(&exe, "").unwrap();
    let config = sandbox.path("config/drabi/config.toml");
    let first = sandbox.path("first");
    let other = sandbox.path("other");
    for runner in [&first, &other] {
        executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    }
    for prefix in [".wine", "global", "game-prefix", "explicit"] {
        let prefix = sandbox.path(prefix);
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        fs::write(prefix.join("system.reg"), "").unwrap();
    }
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let external = "[external_runners]\nz-last = \"~/other\"\na-first = \"~/first\"\n";
    fs::write(&config, external).unwrap();
    let output = sandbox.ok(&["run", exe.to_str().unwrap(), "--dry-run"]);
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains(&format!("WINEPREFIX={}\n", sandbox.path(".wine").display())));
    assert!(output.contains(&format!("PROTONPATH={}\n", first.display())));

    fs::write(
        &config,
        format!("default_prefix = \"~/global\"\ndefault_runner = \"z-last\"\n{external}"),
    )
    .unwrap();
    let output = sandbox.ok(&["run", exe.to_str().unwrap(), "--dry-run"]);
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains(&format!(
        "WINEPREFIX={}\n",
        sandbox.path("global").display()
    )));
    assert!(output.contains(&format!("PROTONPATH={}\n", other.display())));

    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        exe.to_str().unwrap(),
        "--prefix",
        sandbox.path("game-prefix").to_str().unwrap(),
        "--runner",
        "a-first",
    ]);
    let output = sandbox.ok(&["run", "demo", "--dry-run"]);
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains(&format!(
        "WINEPREFIX={}\n",
        sandbox.path("game-prefix").display()
    )));
    assert!(output.contains(&format!("PROTONPATH={}\n", first.display())));

    let output = sandbox.ok(&[
        "run",
        "demo",
        "--dry-run",
        "--prefix",
        sandbox.path("explicit").to_str().unwrap(),
        "--runner",
        "z-last",
    ]);
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains(&format!(
        "WINEPREFIX={}\n",
        sandbox.path("explicit").display()
    )));
    assert!(output.contains(&format!("PROTONPATH={}\n", other.display())));
}

#[test]
fn prefix_commands_use_global_defaults_when_omitted() {
    let sandbox = Sandbox::new();
    let proton = sandbox.path("runner");
    executable(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
    let prefix = sandbox.path("default");
    let config = sandbox.path("config/drabi/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "default_prefix = \"~/default\"\ndefault_runner = \"dw\"\n[external_runners]\ndw = \"~/runner\"\n").unwrap();
    let umu = sandbox.path("data/drabi/umu");
    executable(
        &umu.join("active/umu-run"),
        "#!/bin/sh\nif [ -z \"$1\" ]; then mkdir -p \"$WINEPREFIX/drive_c\"; touch \"$WINEPREFIX/system.reg\"; exit 1; fi\nprintf '%s\\n' \"$WINEPREFIX\" \"$PROTONPATH\" \"$@\"\n",
    );

    sandbox.ok(&["prefix", "create"]);
    let output = sandbox.ok(&["prefix", "inspect"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains(prefix.to_str().unwrap()));
    let output = sandbox.ok(&["prefix", "list"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains(prefix.to_str().unwrap()));

    for cmd in ["winecfg", "regedit", "control"] {
        let output = sandbox.ok(&["prefix", cmd]);
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("{}\n{}\n{cmd}.exe\n", prefix.display(), proton.display())
        );
    }
    let output = sandbox.ok(&["prefix", "winetricks", "list-installed"]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "{}\n{}\nwinetricks\nlist-installed\n",
            prefix.display(),
            proton.display()
        )
    );

    let override_prefix = sandbox.path("override");
    sandbox.ok(&["prefix", "create", override_prefix.to_str().unwrap()]);
    let output = sandbox.ok(&[
        "prefix",
        "winetricks",
        "list-installed",
        "--prefix",
        override_prefix.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stdout).starts_with(override_prefix.to_str().unwrap()));
}

fn discovery_pe(path: &Path) {
    let mut data = vec![0u8; 512];
    data[..2].copy_from_slice(b"MZ");
    data[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
    data[64..68].copy_from_slice(b"PE\0\0");
    data[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
    data[84..86].copy_from_slice(&240u16.to_le_bytes());
    data[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
    data[144..148].copy_from_slice(&4096u32.to_le_bytes());
    data[148..152].copy_from_slice(&512u32.to_le_bytes());
    fs::write(path, data).unwrap();
}

fn discovery_shortcut(path: &Path, target: &str, directory: &str, arguments: &str) {
    let mut data = vec![0u8; 76];
    data[..4].copy_from_slice(&76u32.to_le_bytes());
    data[4..20].copy_from_slice(&[
        0x01, 0x14, 0x02, 0x00, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
    ]);
    data[20..24].copy_from_slice(&0xb8u32.to_le_bytes());
    data[60..64].copy_from_slice(&1u32.to_le_bytes());
    for value in [target, directory, arguments] {
        let utf16: Vec<_> = value.encode_utf16().collect();
        data.extend_from_slice(&(utf16.len() as u16).to_le_bytes());
        for unit in utf16 {
            data.extend_from_slice(&unit.to_le_bytes());
        }
    }
    data.extend_from_slice(&[0; 4]);
    fs::write(path, data).unwrap();
}

#[test]
fn installs_discovers_and_uninstalls_on_the_selected_prefix() {
    let sandbox = Sandbox::new();
    executable(&sandbox.path("runner/proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "dw",
        sandbox.path("runner").to_str().unwrap(),
    ]);
    let umu = sandbox.path("data/drabi/umu");
    let script = r#"#!/bin/sh
set -eu
if [ -z "$1" ]; then
    mkdir -p "$WINEPREFIX/drive_c"
    printf 'WINE REGISTRY Version 2\n' > "$WINEPREFIX/system.reg"
    exit 1
fi
case "$1" in
    */Setup.exe)
        mkdir -p "$WINEPREFIX/drive_c/Games/Sample" "$WINEPREFIX/drive_c/users/test/Desktop"
        for exe in Sample.exe Alternate.exe unins000.exe; do
            cp "$HOME/payload" "$WINEPREFIX/drive_c/Games/Sample/$exe"
        done
        cp "$HOME/link" "$WINEPREFIX/drive_c/users/test/Desktop/Sample Game.lnk"
        cp "$HOME/registry" "$WINEPREFIX/user.reg"
        ;;
    */unins000.exe)
        [ "$#" = 2 ] && [ "$2" = '/confirm=Sample Game' ]
        case "$(cat "$HOME/uninstall-mode")" in
            failure) exit 7 ;;
            unchanged) exit 0 ;;
        esac
        rm "$WINEPREFIX/user.reg" "$WINEPREFIX/drive_c/Games/Sample/Sample.exe"
        ;;
    */Cancelled.exe) exit 12 ;;
    */NoEvidence.exe) exit 0 ;;
    *) exit 99 ;;
esac
"#;
    executable(&umu.join("active/umu-run"), script);
    fs::write(sandbox.path("Setup.exe"), "").unwrap();
    fs::write(sandbox.path("Cancelled.exe"), "").unwrap();
    fs::write(sandbox.path("NoEvidence.exe"), "").unwrap();
    discovery_pe(&sandbox.path("payload"));
    discovery_shortcut(
        &sandbox.path("link"),
        r"C:\GAMES\SAMPLE\Sample.exe",
        r"C:\Games\Sample",
        r#"--mode "two words""#,
    );
    fs::write(
        sandbox.path("registry"),
        r#"WINE REGISTRY Version 2
[Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Sample] 123
"DisplayName"="Sample Game"
"DisplayVersion"="1.2.3"
"Publisher"="Sample Studio"
"InstallLocation"="C:\\Games\\Sample"
"DisplayIcon"="C:\\Games\\Sample\\Alternate.exe,0"
"UninstallString"="\"C:\\Games\\Sample\\unins000.exe\" \"/confirm=Sample Game\""
"#,
    )
    .unwrap();

    for (file, error) in [
        ("Cancelled.exe", "status 12"),
        ("NoEvidence.exe", "No unique game executable"),
    ] {
        let result = sandbox.drabi(&[
            "game",
            "install",
            sandbox.path(file).to_str().unwrap(),
            "--isolated-prefix",
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(error));
    }
    sandbox.ok(&[
        "game",
        "install",
        sandbox.path("Setup.exe").to_str().unwrap(),
        "--isolated-prefix",
    ]);
    let id = "sample-game";
    let file = sandbox.ok(&["game", "show", id, "--format", "json"]);
    let game: serde_json::Value = serde_json::from_slice(&file.stdout).unwrap();
    let prefix = PathBuf::from(game["prefix"]["path"].as_str().unwrap());
    assert!(
        game["game"]["exe"]
            .as_str()
            .unwrap()
            .ends_with("/Sample.exe")
    );
    assert!(
        game["game"]["working_dir"]
            .as_str()
            .unwrap()
            .ends_with("/Games/Sample")
    );
    assert_eq!(
        game["game"]["arguments"],
        serde_json::json!(["--mode", "two words"])
    );
    assert_eq!(game["installation"]["publisher"], "Sample Studio");
    assert_eq!(game["installation"]["version"], "1.2.3");
    sandbox.ok(&["game", "create-shortcut", id]);
    let entry = sandbox.path("data/applications/drabi-sample-game.desktop");
    let config = sandbox.path("config/drabi/games/sample-game.toml");
    assert!(entry.is_file());

    let confirmed_uninstall = |answer: &str, purge: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_drabi"));
        command
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .args(["game", "uninstall", id]);
        if purge {
            command.arg("--purge");
        }
        let input = sandbox.path("uninstall-answer");
        fs::write(&input, answer).unwrap();
        command
            .stdin(fs::File::open(&input).unwrap())
            .output()
            .unwrap()
    };
    assert!(!confirmed_uninstall("no\n", false).status.success());
    for mode in ["failure", "unchanged"] {
        fs::write(sandbox.path("uninstall-mode"), mode).unwrap();
        assert!(!confirmed_uninstall("yes\n", false).status.success());
        assert!(entry.is_file() && config.is_file() && prefix.is_dir());
    }

    let exe = game["game"]["exe"].as_str().unwrap();
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "shared",
        "--name",
        "Shared",
        "--exe",
        exe,
        "--prefix",
        prefix.to_str().unwrap(),
    ]);
    let shared = confirmed_uninstall("yes\n", true);
    assert!(!shared.status.success());
    assert!(String::from_utf8_lossy(&shared.stderr).contains("shared"));
    sandbox.ok(&["game", "remove", "shared"]);
    fs::write(sandbox.path("uninstall-mode"), "success").unwrap();
    let removed = confirmed_uninstall("yes\n", true);
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    assert!(!entry.exists() && !config.exists() && !prefix.exists());
}

#[test]
fn game_help_and_completions_expose_the_new_namespace() {
    let sandbox = Sandbox::new();
    let help = sandbox.ok(&["game", "--help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    let completion = sandbox.ok(&["completions", "zsh"]);
    let completion = String::from_utf8(completion.stdout).unwrap();
    for command in ["install", "uninstall", "create-shortcut", "remove-shortcut"] {
        assert!(help.contains(command));
        assert!(completion.contains(command));
    }
    assert!(!sandbox.drabi(&["desktop", "--help"]).status.success());
}

#[test]
fn wine_help_and_completions_include_release_management() {
    let sandbox = Sandbox::new();
    let help = sandbox.ok(&["wine", "--help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    let completion = sandbox.ok(&["completions", "zsh"]);
    let completion = String::from_utf8(completion.stdout).unwrap();
    for command in ["list", "search", "install", "update", "remove"] {
        assert!(help.contains(command));
        assert!(completion.contains(command));
    }
}

#[test]
fn doctor_checks_the_selected_wine_runtime_without_requiring_umu() {
    let sandbox = Sandbox::new();
    let wine = sandbox.path("runners/wine-staging");
    let tools = sandbox.path("tools");
    executable(&wine, "#!/bin/sh\nexit 0\n");
    executable(&tools.join("curl"), "#!/bin/sh\nexit 0\n");
    executable(&tools.join("wineboot"), "#!/bin/sh\nexit 0\n");
    fs::create_dir_all(sandbox.path("config/drabi")).unwrap();
    fs::write(
        sandbox.path("config/drabi/config.toml"),
        format!(
            "[default]\nruntime = \"wine\"\n\n[runtimes.wine]\ndefault.runner = \"host-wine\"\nexternal_runners.host-wine = {:?}\n",
            wine
        ),
    )
    .unwrap();

    let output = sandbox.drabi_with_path(&["doctor"], &tools);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Runtime: wine"));
    assert!(stdout.contains("Wine:"));
    assert!(stdout.contains("UMU: not required"));
    assert!(!stdout.contains("python3:"));
}

#[test]
fn game_session_is_available_to_independent_launchers() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.path("Game.exe"), "").unwrap();
    fs::create_dir_all(sandbox.path("prefix/drive_c")).unwrap();
    fs::write(sandbox.path("prefix/system.reg"), "").unwrap();
    executable(&sandbox.path("runner/proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "runner",
        sandbox.path("runner").to_str().unwrap(),
    ]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        sandbox.path("Game.exe").to_str().unwrap(),
        "--prefix",
        sandbox.path("prefix").to_str().unwrap(),
    ]);
    let game = sandbox.path("config/drabi/games/demo.toml");
    let original = fs::read_to_string(&game).unwrap();
    let finished = sandbox.path("finish");
    let events = sandbox.path("events");
    executable(
        &sandbox.path("post"),
        "#!/bin/sh\necho \"post:$DRABI_EXIT_CODE\" >> events\n",
    );
    fs::write(&game, format!("{original}\n[gamescope]\nenabled = true\n[lifecycle]\ndetached = true\ntrack_playtime = true\npost_exit = [{:?}]\n", sandbox.path("post").to_str().unwrap())).unwrap();
    executable(
        &sandbox.path("data/drabi/umu/active/umu-run"),
        r#"#!/bin/sh
set -eu
echo game >> events
for attempt in $(seq 1 100); do
    if test -f finish; then exit 23; fi
    sleep 0.05
done
exit 24
"#,
    );
    let run = |display: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("XDG_RUNTIME_DIR", sandbox.path("runtime"))
            .env("WAYLAND_DISPLAY", display)
            .current_dir(sandbox.0.path())
            .args(args)
            .output()
            .unwrap()
    };
    let status = |display| {
        let output = run(display, &["game", "session", "status"]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let output = sandbox.ok(&["game", "library"]);
    let library: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(library[0]["name"], "Demo");
    assert_eq!(library[0]["playtime"], 0);
    assert_eq!(status("test-one"), "idle");
    assert!(
        !run("test-one", &["game", "session", "start", "../demo"])
            .status
            .success()
    );
    let output = run("test-one", &["game", "session", "start", "demo"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(status("test-one"), serde_json::json!({"game":"demo"}));
    assert_eq!(status("test-two"), "idle");
    let duplicate = run("test-one", &["game", "session", "start", "demo"]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already running"));
    fs::write(finished, "").unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while status("test-one") != "idle" {
        assert!(
            std::time::Instant::now() < deadline,
            "Game session did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert_eq!(fs::read_to_string(events).unwrap(), "game\npost:23\n");
    let output = sandbox.ok(&["game", "library"]);
    let library: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(library[0]["last_played"].as_u64().unwrap() > 0);
}

#[test]
fn artwork_is_fetched_after_registration_and_reused_offline() {
    let sandbox = Sandbox::new();
    let tools = sandbox.path("tools");
    let game = sandbox.path("A Game.exe");
    fs::write(&game, "").unwrap();
    let fixture = image::DynamicImage::new_rgba8(8, 12);
    fixture.save(sandbox.path("fixture.png")).unwrap();
    executable(
        &tools.join("curl"),
        r#"#!/bin/sh
set -eu
for url do :; done
case "$url" in
    https://www.steamgriddb.com/api/v2/*)
        test -z "${STEAMGRIDDB_API_KEY:-}"
        test "$(cat)" = 'header = "Authorization: Bearer fixture-key"'
        printf 'api:%s\n' "$url" >> "$HOME/requests"
        case "$url" in
            */search/autocomplete/A%20Game)
                echo '{"success":true,"data":[{"id":41,"name":"A Game"},{"id":42,"name":"A Game 2"}]}' ;;
            */grids/game/41\?*)
                echo '{"success":true,"data":[{"id":10,"url":"https://cdn.steamgriddb.com/grid/invalid","width":8,"height":12,"score":100},{"id":11,"url":"https://cdn2.steamgriddb.com/grid/test","width":8,"height":12}]}' ;;
            */heroes/game/41\?* | */logos/game/41\?* | */icons/game/41\?*)
                echo '{"success":true,"data":[]}' ;;
            *) exit 9 ;;
        esac ;;
    https://cdn.steamgriddb.com/* | https://cdn2.steamgriddb.com/*)
        printf 'cdn:%s\n' "$url" >> "$HOME/requests"
        case "$url" in
            */invalid) printf 'not an image' ;;
            */test) cat "$HOME/fixture.png" ;;
        esac ;;
    *) exit 9 ;;
esac
"#,
    );
    let run = |args: &[&str], with_key| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_drabi"));
        command
            .args(args)
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
            .env_remove("STEAMGRIDDB_API_KEY");
        if with_key {
            command.env("STEAMGRIDDB_API_KEY", "fixture-key");
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        output
    };
    run(
        &[
            "game",
            "add",
            "--id",
            "art",
            "--name",
            "A Game",
            "--exe",
            game.to_str().unwrap(),
        ],
        true,
    );
    let dir = sandbox.path("data/drabi/artwork/art");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("steamgriddb.json")).unwrap()).unwrap();
    assert_eq!(manifest["game_id"], 41);
    assert_eq!(manifest["assets"]["grid"]["id"], 11);
    assert_eq!(manifest["assets"].as_object().unwrap().len(), 1);
    assert!(image::open(dir.join("grid-11.jpg")).is_ok());
    let requests = sandbox.path("requests");
    let registered = fs::read_to_string(&requests).unwrap();
    assert_eq!(registered.lines().count(), 7);

    run(&["game", "create-shortcut", "art", "--dry-run"], true);
    run(&["game", "list"], false);
    assert_eq!(fs::read_to_string(&requests).unwrap(), registered);

    // The higher-scoring invalid candidate may be retried. The cached image is reused.
    run(&["game", "artwork", "art"], true);
    let refreshed = fs::read_to_string(&requests).unwrap();
    assert_eq!(
        refreshed
            .matches("cdn:https://cdn2.steamgriddb.com/grid/test")
            .count(),
        1
    );
    assert_eq!(refreshed.matches("search/autocomplete").count(), 1);
    let unrelated = dir.join("notes.txt");
    fs::write(&unrelated, "keep").unwrap();
    run(&["game", "remove", "art"], false);
    assert!(unrelated.is_file());
    assert!(!dir.join("steamgriddb.json").exists());
    assert!(!dir.join("grid-11.jpg").exists());
    assert!(game.is_file());
}

fn prepare_umu_session_fixture(sandbox: &Sandbox) -> PathBuf {
    fs::write(sandbox.path("Game.exe"), "").unwrap();
    fs::create_dir_all(sandbox.path("prefix/drive_c")).unwrap();
    fs::write(sandbox.path("prefix/system.reg"), "").unwrap();
    executable(&sandbox.path("runner/proton"), "#!/bin/sh\nexit 0\n");
    sandbox.ok(&[
        "proton",
        "register",
        "runner",
        sandbox.path("runner").to_str().unwrap(),
    ]);
    sandbox.ok(&[
        "game",
        "add",
        "--id",
        "demo",
        "--name",
        "Demo",
        "--exe",
        sandbox.path("Game.exe").to_str().unwrap(),
        "--prefix",
        sandbox.path("prefix").to_str().unwrap(),
    ]);
    let finish = sandbox.path("finish");
    executable(
        &sandbox.path("data/drabi/umu/active/umu-run"),
        &format!(
            "#!/bin/sh\nfor attempt in $(seq 1 200); do\n    if test -f {:?}; then exit 0; fi\n    sleep 0.05\ndone\nexit 1\n",
            finish
        ),
    );
    finish
}

#[test]
fn session_on_exit_runs_after_releasing_the_lock() {
    let sandbox = Sandbox::new();
    let finish = prepare_umu_session_fixture(&sandbox);
    let status_file = sandbox.path("status-at-exit");
    let args_file = sandbox.path("on-exit-args");
    executable(
        &sandbox.path("on-exit"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {:?}\n\"$DRABI_BIN\" game session status > {:?}\necho on-exit-log >&2\n",
            args_file, status_file
        ),
    );
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("XDG_RUNTIME_DIR", sandbox.path("runtime"))
            .env("WAYLAND_DISPLAY", "test-on-exit")
            .env("DRABI_BIN", env!("CARGO_BIN_EXE_drabi"))
            .current_dir(sandbox.0.path())
            .args(args)
            .output()
            .unwrap()
    };
    let status = || {
        let output = run(&["game", "session", "status"]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let output = run(&[
        "game",
        "session",
        "start",
        "--on-exit",
        sandbox.path("on-exit").to_str().unwrap(),
        "--on-exit-arg",
        "one",
        "--on-exit-arg",
        "--two",
        "--",
        "demo",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(status(), serde_json::json!({"game": "demo"}));
    fs::write(&finish, "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    while status() != serde_json::json!("idle") {
        assert!(Instant::now() < deadline, "session did not end");
        thread::sleep(Duration::from_millis(15));
    }
    let observed = loop {
        if let Ok(text) = fs::read_to_string(&status_file)
            && !text.trim().is_empty()
        {
            break text.trim().to_string();
        }
        assert!(Instant::now() < deadline, "on-exit did not run");
        thread::sleep(Duration::from_millis(15));
    };
    assert_eq!(observed, "\"idle\"");
    assert_eq!(fs::read_to_string(&args_file).unwrap(), "one\n--two\n");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let log_path = stdout.split("Log at ").nth(1).unwrap().trim();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if let Ok(log) = fs::read_to_string(log_path)
            && log.contains("on-exit-log")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "on-exit output missing from launch log"
        );
        thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn session_on_exit_does_not_run_when_start_fails() {
    let sandbox = Sandbox::new();
    let marker = sandbox.path("on-exit-ran");
    executable(&sandbox.path("on-exit"), "#!/bin/sh\ntouch \"$1\"\n");
    let output = sandbox.drabi(&[
        "game",
        "session",
        "start",
        "--on-exit",
        sandbox.path("on-exit").to_str().unwrap(),
        "--on-exit-arg",
        marker.to_str().unwrap(),
        "--",
        "missing",
    ]);
    assert!(!output.status.success());
    thread::sleep(Duration::from_millis(200));
    assert!(!marker.exists());
}

#[test]
fn session_on_exit_spawn_failure_does_not_fail_session() {
    let sandbox = Sandbox::new();
    let finish = prepare_umu_session_fixture(&sandbox);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drabi"))
            .env("HOME", sandbox.0.path())
            .env("XDG_CONFIG_HOME", sandbox.path("config"))
            .env("XDG_DATA_HOME", sandbox.path("data"))
            .env("XDG_RUNTIME_DIR", sandbox.path("runtime"))
            .env("WAYLAND_DISPLAY", "test-on-exit-failure")
            .current_dir(sandbox.0.path())
            .args(args)
            .output()
            .unwrap()
    };
    let output = run(&[
        "game",
        "session",
        "start",
        "--on-exit",
        "/nonexistent/on-exit-program",
        "--",
        "demo",
    ]);
    assert!(output.status.success(), "{output:?}");
    fs::write(&finish, "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let status = run(&["game", "session", "status"]);
        assert!(status.status.success(), "{status:?}");
        if serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap()
            == serde_json::json!("idle")
        {
            break;
        }
        assert!(Instant::now() < deadline, "session did not end");
        thread::sleep(Duration::from_millis(15));
    }
}
