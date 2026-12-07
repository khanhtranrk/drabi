use crate::config::{Paths, atomic_write};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{Read, Write},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::{Duration, Instant},
};

static STOP: AtomicI32 = AtomicI32::new(0);
const WINE_WORKER_READY_TIMEOUT: Duration = Duration::from_secs(30);
const WINE_CONTROL_TIMEOUT: Duration = Duration::from_secs(30);
const WINE_RETRY_NOTICE_INTERVAL: Duration = Duration::from_secs(30);

extern "C" fn request_stop(signal: libc::c_int) {
    STOP.store(signal, Ordering::Relaxed);
}

pub fn install_shutdown_handler() -> Result<()> {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = request_stop as *const () as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        if unsafe { libc::sigaction(signal, &action, std::ptr::null_mut()) } == -1 {
            return Err(std::io::Error::last_os_error()).context("Installing shutdown handler");
        }
    }
    Ok(())
}

pub fn shutdown_code() -> Option<i32> {
    let signal = STOP.load(Ordering::Relaxed);
    (signal != 0).then_some(128 + signal)
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lifecycle {
    pub detached: bool,
    pub track_playtime: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pre_launch: Vec<String>,
    pub post_exit: Vec<String>,
}

impl Lifecycle {
    pub fn validate_mode(&self, detached: bool) -> Result<()> {
        anyhow::ensure!(
            !detached || self.is_empty_except_mode(),
            "Playtime and lifecycle hooks require a managed launch. Use --managed"
        );
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        !self.detached && self.is_empty_except_mode()
    }

    fn is_empty_except_mode(&self) -> bool {
        !self.track_playtime && self.pre_launch.is_empty() && self.post_exit.is_empty()
    }

    pub fn validate_hooks(&self) -> Result<()> {
        for (name, argv) in [
            ("pre_launch", &self.pre_launch),
            ("post_exit", &self.post_exit),
        ] {
            if let Some(program) = argv.first() {
                anyhow::ensure!(
                    !program.is_empty() && argv.iter().all(|arg| !arg.contains('\0')),
                    "Invalid {name} argv. Provide a non-empty executable and arguments without NUL bytes"
                );
            }
        }
        Ok(())
    }
}

pub fn playtime(paths: &Paths, id: &str) -> Result<u64> {
    paths.game_path(id)?;
    match fs::read_to_string(paths.data.join("playtime").join(id)) {
        Ok(raw) => raw.trim().parse().context("Invalid saved playtime"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.into()),
    }
}

pub fn record(paths: &Paths, id: &str, elapsed: u64) -> Result<()> {
    let _lock = paths.lock_config()?;
    let total = playtime(paths, id)?.saturating_add(elapsed);
    atomic_write(
        &paths.data.join("playtime").join(id),
        &format!("{total}\n"),
        true,
    )
}

pub fn last_played(paths: &Paths, id: &str) -> Option<u64> {
    paths.game_path(id).ok()?;
    fs::read_to_string(paths.data.join("recent").join(id))
        .ok()?
        .trim()
        .parse()
        .ok()
}

pub fn note_launch(paths: &Paths, id: Option<&str>) {
    if let Some(id) = id
        && let Err(error) = write_recent(paths, id)
    {
        eprintln!("warning: could not record recent game: {error:#}");
    }
}

fn write_recent(paths: &Paths, id: &str) -> Result<()> {
    let _lock = paths.lock_config()?;
    if paths.game_path(id)?.is_file() {
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        atomic_write(
            &paths.data.join("recent").join(id),
            &time.as_millis().to_string(),
            true,
        )?;
    }
    Ok(())
}

// Call under the configuration lock after deleting the registration.
pub fn forget_recent(paths: &Paths, id: &str) {
    if let Err(error) = fs::remove_file(paths.data.join("recent").join(id))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("warning: could not remove recent history for {id:?}: {error}");
    }
}

pub enum DetachedWaiter {
    Launcher,
    Wine {
        wineserver: PathBuf,
        identity: crate::prefixes::PrefixIdentity,
    },
}

pub fn detach(
    paths: &Paths,
    mut command: Command,
    leases: Vec<File>,
    waiter: DetachedWaiter,
) -> Result<i32> {
    let lease_fds = leases.iter().map(AsRawFd::as_raw_fd).collect::<Vec<_>>();
    if !lease_fds.is_empty() || matches!(&waiter, DetachedWaiter::Wine { .. }) {
        let mut supervisor = Command::new(std::env::current_exe()?);
        match &waiter {
            DetachedWaiter::Launcher => {
                supervisor.arg("__wait-runner");
            }
            DetachedWaiter::Wine {
                wineserver,
                identity,
            } => {
                supervisor.arg("__wait-wine");
                configure_wine_worker(&mut supervisor, wineserver, identity, None);
            }
        }
        for fd in &lease_fds {
            supervisor.arg("--lease-fd").arg(fd.to_string());
        }
        supervisor
            .arg("--")
            .arg(command.get_program())
            .args(command.get_args());
        if let Some(directory) = command.get_current_dir() {
            supervisor.current_dir(directory);
        }
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => {
                    supervisor.env(key, value);
                }
                None => {
                    supervisor.env_remove(key);
                }
            }
        }
        command = supervisor;
    }
    let directory = paths.data.join("logs");
    fs::create_dir_all(&directory)?;
    let log = tempfile::Builder::new()
        .prefix("launch-")
        .suffix(".log")
        .tempfile_in(directory)?;
    let stderr = log.as_file().try_clone()?;
    command
        .stdin(Stdio::null())
        .stdout(log.as_file().try_clone()?)
        .stderr(stderr);
    // setsid and fcntl are async-signal-safe. Only the supervisor inherits the lease.
    unsafe {
        command.pre_exec(move || {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            for fd in &lease_fds {
                if libc::fcntl(*fd, libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let (_, path) = log.keep()?;
    match command.spawn() {
        Ok(child) => {
            println!("Started PID {}. Log at {}", child.id(), path.display());
            Ok(0)
        }
        Err(error) => {
            let _ = fs::remove_file(path);
            Err(error).context("Starting a detached launch")
        }
    }
}

fn protect_lease_fds(fds: &[i32]) -> Result<()> {
    for fd in fds {
        if unsafe { libc::fcntl(*fd, libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
            return Err(std::io::Error::last_os_error())
                .context("Protecting an inherited lifecycle lease");
        }
    }
    Ok(())
}

fn configure_wine_worker(
    worker: &mut Command,
    wineserver: &Path,
    identity: &crate::prefixes::PrefixIdentity,
    game_id: Option<&str>,
) {
    worker
        .arg("--wineserver")
        .arg(wineserver)
        .arg("--prefix-identity")
        .arg(identity.path());
    if let Some((device, inode)) = identity.filesystem() {
        worker
            .arg("--prefix-device")
            .arg(device.to_string())
            .arg("--prefix-inode")
            .arg(inode.to_string());
    }
    if let Some(game_id) = game_id {
        worker.arg("--game-id").arg(game_id);
    }
}

pub fn run_wine_managed(
    command: &Command,
    wineserver: &Path,
    identity: crate::prefixes::PrefixIdentity,
    leases: Vec<File>,
    game_id: Option<&str>,
    interrupted: impl Fn() -> Option<i32>,
) -> Result<i32> {
    install_shutdown_handler()?;
    let mut pipe = [-1; 2];
    if unsafe { libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC) } == -1 {
        return Err(std::io::Error::last_os_error()).context("Creating the Wine worker handshake");
    }
    let mut ready_reader = unsafe { File::from_raw_fd(pipe[0]) };
    let ready_writer = unsafe { File::from_raw_fd(pipe[1]) };
    let ready_fd = ready_writer.as_raw_fd();
    let lease_fds = leases.iter().map(AsRawFd::as_raw_fd).collect::<Vec<_>>();
    let mut worker = Command::new(std::env::current_exe()?);
    worker.arg("__wait-wine");
    configure_wine_worker(&mut worker, wineserver, &identity, game_id);
    worker.arg("--ready-fd").arg(ready_fd.to_string());
    for fd in &lease_fds {
        worker.arg("--lease-fd").arg(fd.to_string());
    }
    worker
        .arg("--")
        .arg(command.get_program())
        .args(command.get_args());
    if let Some(directory) = command.get_current_dir() {
        worker.current_dir(directory);
    }
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => {
                worker.env(key, value);
            }
            None => {
                worker.env_remove(key);
            }
        }
    }
    worker.process_group(0);
    unsafe {
        worker.pre_exec(move || {
            for fd in lease_fds.iter().copied().chain(std::iter::once(ready_fd)) {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let mut child = worker.spawn().context("Starting the managed Wine worker")?;
    drop(ready_writer);
    await_wine_worker_ready(&mut child, &mut ready_reader, WINE_WORKER_READY_TIMEOUT)?;

    let mut forwarded = None;
    loop {
        if let Some(status) = child
            .try_wait()
            .context("Checking the managed Wine worker status")?
        {
            return Ok(interrupted()
                .or_else(shutdown_code)
                .unwrap_or_else(|| crate::launch::status_code(status)));
        }
        if forwarded.is_none()
            && let Some(code) = interrupted().or_else(shutdown_code)
        {
            let signal = code.saturating_sub(128) as libc::c_int;
            signal_process(child.id(), signal)
                .context("Forwarding shutdown signal to the managed Wine worker")?;
            forwarded = Some(code);
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn await_wine_worker_ready(
    child: &mut std::process::Child,
    reader: &mut File,
    timeout: Duration,
) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                anyhow::bail!("Managed Wine worker exited before readiness with {status}");
            }
            Ok(None) => {}
            Err(error) => {
                stop_unready_worker(child);
                return Err(error).context("Checking the managed Wine worker before readiness");
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            let status = stop_unready_worker(child);
            anyhow::bail!(
                "Timed out after {timeout:?} waiting for managed Wine worker readiness; worker stopped with {status}"
            );
        }

        let mut descriptor = libc::pollfd {
            fd: reader.as_raw_fd(),
            events: libc::POLLIN | libc::POLLHUP,
            revents: 0,
        };
        let poll_timeout_ms = remaining.as_millis().clamp(1, 100) as libc::c_int;
        let result = unsafe { libc::poll(&mut descriptor, 1, poll_timeout_ms) };
        if result == -1 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            stop_unready_worker(child);
            return Err(error).context("Waiting for the managed Wine worker readiness pipe");
        }
        if result == 0 {
            continue;
        }

        let mut ready = [0];
        match reader.read(&mut ready) {
            Ok(1) => return Ok(()),
            Ok(_) => {
                let status = stop_unready_worker(child);
                anyhow::bail!(
                    "Managed Wine worker exited before readiness after closing its readiness pipe with {status}"
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                stop_unready_worker(child);
                return Err(error).context("Reading the managed Wine worker readiness pipe");
            }
        }
    }
}

fn stop_unready_worker(child: &mut std::process::Child) -> ExitStatus {
    if let Err(error) = child.kill() {
        eprintln!("warning: could not stop unready Wine worker; retaining ownership: {error}");
    }
    match child.wait() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("warning: could not reap unready Wine worker; retaining ownership: {error}");
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => return status,
                    Ok(None) | Err(_) => thread::sleep(Duration::from_millis(100)),
                }
            }
        }
    }
}

pub fn notify_worker_ready(fd: i32) -> Result<()> {
    let mut ready = unsafe { File::from_raw_fd(fd) };
    ready
        .write_all(&[1])
        .context("Notifying the managed Wine worker parent")
}

pub fn wait_runner(fds: &[i32], argv: &[OsString]) -> Result<i32> {
    install_shutdown_handler()?;
    let (program, args) = argv.split_first().context("Missing program")?;
    // The supervisor keeps the inherited lease while waiting. The game gets no descriptor.
    protect_lease_fds(fds)?;
    let mut command = Command::new(program);
    command.args(args);
    let status = command
        .status()
        .context("Starting the detached launch supervisor child")?;
    use std::os::unix::process::ExitStatusExt;
    if let Some(signal) = status.signal() {
        return Ok(128 + signal);
    }
    let code = status
        .code()
        .context("Detached launch ended without an exit code or signal")?;
    Ok(shutdown_code().unwrap_or(code))
}

pub fn wait_wine_detached(
    fds: &[i32],
    wineserver: &Path,
    identity: crate::prefixes::PrefixIdentity,
    argv: &[OsString],
    on_start: impl FnOnce(),
) -> Result<i32> {
    let (program, args) = argv.split_first().context("Missing program")?;
    protect_lease_fds(fds)?;
    let mut command = Command::new(program);
    command.args(args);
    wait_wine(&mut command, wineserver, &identity, on_start, shutdown_code)
}

pub fn wait_wine(
    command: &mut Command,
    wineserver: &std::path::Path,
    identity: &crate::prefixes::PrefixIdentity,
    on_start: impl FnOnce(),
    interrupted: impl Fn() -> Option<i32>,
) -> Result<i32> {
    wait_wine_with_timeout(
        command,
        wineserver,
        identity,
        on_start,
        interrupted,
        WINE_CONTROL_TIMEOUT,
        Duration::from_secs(1),
    )
}

fn wait_wine_with_timeout(
    command: &mut Command,
    wineserver: &Path,
    identity: &crate::prefixes::PrefixIdentity,
    on_start: impl FnOnce(),
    interrupted: impl Fn() -> Option<i32>,
    control_timeout: Duration,
    retry_delay: Duration,
) -> Result<i32> {
    command.env("WINESERVER", wineserver);
    install_shutdown_handler()?;
    identity.verify_or_pin_created()?;
    let mut last_retry_notice = None;
    let persistent = loop {
        match run_wineserver(command, wineserver, "-p", control_timeout) {
            Ok(()) => break Ok(()),
            Err(error) if error.downcast_ref::<WineserverTimeout>().is_some() => {
                report_wineserver_retry(
                    &mut last_retry_notice,
                    wineserver,
                    identity.path(),
                    "-p",
                    &error,
                );
                thread::sleep(retry_delay);
            }
            Err(error) => {
                break Err(error).context("Starting the selected Wine server persistently");
            }
        }
    };
    let startup_identity = persistent.and_then(|()| {
        identity
            .verify_or_pin_created()
            .context("Verifying the leased Wine prefix after server startup")
    });
    command.process_group(0);

    let interrupted_before_start = interrupted().or_else(shutdown_code);
    let launched = if let Err(error) = startup_identity {
        Err(error)
    } else if interrupted_before_start.is_some() {
        Ok(None)
    } else if let Err(error) = identity.verify_or_pin_created() {
        Err(error).context("Verifying the leased Wine prefix before launch")
    } else {
        match command.spawn() {
            Ok(mut child) => {
                on_start();
                wait_wine_launcher(&mut child, &interrupted).map(Some)
            }
            Err(error) => Err(error).context("Starting Wine"),
        }
    };

    loop {
        if let Err(error) = identity.verify_or_pin_created() {
            eprintln!("warning: cannot verify leased Wine prefix before cleanup: {error:#}");
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        if let Err(error) = run_wineserver(command, wineserver, "-p0", control_timeout) {
            report_wineserver_retry(
                &mut last_retry_notice,
                wineserver,
                identity.path(),
                "-p0",
                &error,
            );
            thread::sleep(retry_delay);
            continue;
        }
        if let Err(error) = identity.verify_or_pin_created() {
            eprintln!("warning: leased Wine prefix changed during cleanup: {error:#}");
            thread::sleep(retry_delay);
            continue;
        }
        match run_wineserver(command, wineserver, "-w", control_timeout) {
            Ok(()) => {
                if let Err(error) = identity.verify() {
                    eprintln!(
                        "warning: leased Wine prefix changed during shutdown confirmation: {error:#}"
                    );
                    thread::sleep(retry_delay);
                    continue;
                }
                break;
            }
            Err(error) => {
                report_wineserver_retry(
                    &mut last_retry_notice,
                    wineserver,
                    identity.path(),
                    "-w",
                    &error,
                );
                thread::sleep(retry_delay);
            }
        }
    }

    let Some(status) = launched? else {
        return interrupted_before_start.context("Wine launch was interrupted without a signal");
    };
    let (status, interruption) = status;
    Ok(interruption
        .or_else(|| interrupted().or_else(shutdown_code))
        .unwrap_or_else(|| crate::launch::status_code(status)))
}

fn wait_wine_launcher(
    child: &mut std::process::Child,
    interrupted: &impl Fn() -> Option<i32>,
) -> Result<(ExitStatus, Option<i32>)> {
    let mut interruption = None;
    let mut escalation_deadline = None;
    let mut escalated = false;
    let mut signal_error = None;

    loop {
        let status = match child.try_wait() {
            Ok(status) => status,
            Err(error) => {
                let _ = signal_process_group(child.id(), libc::SIGKILL);
                let _ = child.kill();
                child
                    .wait()
                    .context("Waiting for the Wine launcher after status polling failed")?;
                return Err(error).context("Checking the Wine launcher status");
            }
        };
        if let Some(status) = status {
            if let Some(error) = signal_error {
                return Err(error);
            }
            if interruption.is_none() {
                interruption = interrupted().or_else(shutdown_code);
            }
            return Ok((status, interruption));
        }

        if interruption.is_none()
            && let Some(code) = interrupted().or_else(shutdown_code)
        {
            interruption = Some(code);
            escalation_deadline = Some(Instant::now() + Duration::from_secs(5));
            let signal = code.saturating_sub(128) as libc::c_int;
            if let Err(error) = signal_process_group(child.id(), signal) {
                signal_error = Some(error.context("Forwarding shutdown signal to Wine launcher"));
                let _ = signal_process_group(child.id(), libc::SIGKILL);
                let _ = child.kill();
                escalated = true;
            }
        }

        if !escalated && escalation_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            if let Err(error) = signal_process_group(child.id(), libc::SIGKILL) {
                signal_error = Some(error.context("Escalating shutdown of Wine launcher"));
                let _ = child.kill();
            }
            escalated = true;
        }

        thread::sleep(Duration::from_millis(20));
    }
}

fn signal_process_group(pid: u32, signal: libc::c_int) -> Result<()> {
    if unsafe { libc::kill(-(pid as libc::pid_t), signal) } == -1 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error).context("Sending signal to Wine launcher process group");
        }
    }
    Ok(())
}

fn signal_process(pid: u32, signal: libc::c_int) -> Result<()> {
    if unsafe { libc::kill(pid as libc::pid_t, signal) } == -1 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error).context("Sending signal to Wine worker");
        }
    }
    Ok(())
}

#[derive(Debug)]
struct WineserverTimeout {
    argument: String,
}

fn should_report_wineserver_retry(last_notice: &mut Option<Instant>, now: Instant) -> bool {
    if last_notice
        .is_none_or(|last| now.saturating_duration_since(last) >= WINE_RETRY_NOTICE_INTERVAL)
    {
        *last_notice = Some(now);
        true
    } else {
        false
    }
}

fn report_wineserver_retry(
    last_notice: &mut Option<Instant>,
    wineserver: &Path,
    prefix: &Path,
    argument: &str,
    error: &anyhow::Error,
) {
    if should_report_wineserver_retry(last_notice, Instant::now()) {
        eprintln!(
            "warning: Wine server recovery required: {} {argument} failed for prefix {}: {error:#}. Restore the selected runner's wineserver executable and runtime dependencies, then keep Drabi running; it will retry. Do not kill Drabi or remove or replace the prefix: shutdown has not been confirmed and Drabi is retaining ownership.",
            wineserver.display(),
            prefix.display()
        );
    }
}

impl std::fmt::Display for WineserverTimeout {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "wineserver {} timed out", self.argument)
    }
}

impl std::error::Error for WineserverTimeout {}

fn run_wineserver(
    launch: &Command,
    wineserver: &Path,
    argument: &str,
    timeout: Duration,
) -> Result<()> {
    let mut command = Command::new(wineserver);
    command.arg(argument).process_group(0);
    if let Some(directory) = launch.get_current_dir() {
        command.current_dir(directory);
    }
    for (key, value) in launch.get_envs() {
        match value {
            Some(value) => {
                command.env(key, value);
            }
            None => {
                command.env_remove(key);
            }
        }
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("Starting wineserver {argument}"))?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                anyhow::ensure!(
                    status.success(),
                    "wineserver {argument} exited with {status}"
                );
                return Ok(());
            }
            Ok(None) => {}
            Err(error) => {
                let _ = signal_process_group(child.id(), libc::SIGKILL);
                let _ = child.kill();
                let _ = child.wait();
                return Err(error).context("Checking wineserver control status");
            }
        }
        if Instant::now() >= deadline {
            if let Err(error) = signal_process_group(child.id(), libc::SIGKILL) {
                let _ = child.kill();
                child
                    .wait()
                    .context("Reaping wineserver control after group termination failed")?;
                return Err(error)
                    .context("Terminating timed out wineserver control process group");
            }
            child
                .wait()
                .context("Reaping timed out wineserver control process")?;
            return Err(WineserverTimeout {
                argument: argument.to_owned(),
            }
            .into());
        }
        thread::sleep(
            Duration::from_millis(10).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
}

pub fn run_hook(
    name: &str,
    argv: &[String],
    game: &Command,
    exit_code: Option<i32>,
) -> Result<Option<ExitStatus>> {
    let Some((program, arguments)) = argv.split_first() else {
        return Ok(None);
    };
    let mut hook = Command::new(program);
    hook.args(arguments);
    if let Some(directory) = game.get_current_dir() {
        hook.current_dir(directory);
    }
    for (key, value) in game.get_envs() {
        match value {
            Some(value) => hook.env(key, value),
            None => hook.env_remove(key),
        };
    }
    match exit_code {
        Some(code) => hook.env("DRABI_EXIT_CODE", code.to_string()),
        None => hook.env_remove("DRABI_EXIT_CODE"),
    };
    // Inherit stderr so hook diagnostics reach the same destination as game diagnostics.
    hook.status()
        .with_context(|| format!("Starting the {name} hook ({program:?})"))
        .map(Some)
}

pub fn post_exit(lifecycle: &Lifecycle, game: &Command, code: i32) {
    match run_hook("post_exit", &lifecycle.post_exit, game, Some(code)) {
        Ok(Some(status)) if !status.success() => {
            eprintln!("warning: post_exit hook exited with {status}");
        }
        Err(error) => eprintln!("warning: {error:#}"),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    fn executable(path: &Path, body: &str) {
        fs::write(path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn wine_identity(sandbox: &Path) -> crate::prefixes::PrefixIdentity {
        crate::prefixes::PrefixIdentity::from_transfer(sandbox.join("prefix"), None)
    }

    #[test]
    fn await_wine_worker_ready_reports_worker_exit_before_readiness() {
        let sandbox = tempfile::tempdir().unwrap();
        let command = Command::new("/bin/true");

        let error = run_wine_managed(
            &command,
            Path::new("/missing/wineserver"),
            wine_identity(sandbox.path()),
            Vec::new(),
            None,
            || None,
        )
        .unwrap_err();

        assert!(
            format!("{error:#}").contains("exited before readiness"),
            "unexpected worker startup error: {error:#}"
        );
    }

    #[test]
    fn await_wine_worker_ready_kills_and_reaps_worker_after_timeout() {
        let mut pipe = [-1; 2];
        assert_eq!(
            unsafe { libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC) },
            0
        );
        let mut reader = unsafe { File::from_raw_fd(pipe[0]) };
        let writer = unsafe { File::from_raw_fd(pipe[1]) };
        let mut child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let result =
                await_wine_worker_ready(&mut child, &mut reader, Duration::from_millis(25));
            let status = child.try_wait().unwrap();
            sender.send((result, status)).unwrap();
        });

        let result = receiver.recv_timeout(Duration::from_millis(250));
        if result.is_err() {
            assert_eq!(unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) }, 0);
        }
        drop(writer);
        let (result, status) = result.unwrap_or_else(|_| {
            receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("readiness waiter did not stop after test cleanup")
        });
        worker.join().unwrap();

        assert!(
            result
                .as_ref()
                .is_err_and(|error| format!("{error:#}").contains("Timed out")),
            "expected a readiness timeout, got {result:?}"
        );
        assert!(status.is_some(), "unready Wine worker was not reaped");
    }

    #[test]
    fn wineserver_startup_timeout_retries_before_launch() {
        let sandbox = tempfile::tempdir().unwrap();
        let wineserver = sandbox.path().join("wineserver");
        let launcher = sandbox.path().join("wine");
        executable(
            &wineserver,
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/events"
if [ "$1" = "-p" ]; then
    count=$(cat "$HOME/p-count" 2>/dev/null || echo 0)
    count=$((count + 1))
    printf '%s\n' "$count" > "$HOME/p-count"
    if [ "$count" = 1 ]; then /bin/sleep 10; fi
fi
"#,
        );
        executable(
            &launcher,
            "#!/bin/sh\nprintf 'launcher\\n' >> \"$HOME/events\"\nexit 0\n",
        );
        let mut command = Command::new(launcher);
        command.env("HOME", sandbox.path());

        wait_wine_with_timeout(
            &mut command,
            &wineserver,
            &wine_identity(sandbox.path()),
            || {},
            || None,
            Duration::from_millis(30),
            Duration::from_millis(10),
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(sandbox.path().join("events")).unwrap(),
            "-p\n-p\nlauncher\n-p0\n-w\n"
        );
    }

    #[test]
    fn wineserver_reset_timeout_retries_while_retaining_lifecycle() {
        let sandbox = tempfile::tempdir().unwrap();
        let wineserver = sandbox.path().join("wineserver");
        let launcher = sandbox.path().join("wine");
        executable(
            &wineserver,
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/events"
if [ "$1" = "-p0" ]; then
    count=$(cat "$HOME/p0-count" 2>/dev/null || echo 0)
    count=$((count + 1))
    printf '%s\n' "$count" > "$HOME/p0-count"
    if [ "$count" = 1 ]; then /bin/sleep 10; fi
fi
"#,
        );
        executable(&launcher, "#!/bin/sh\nexit 0\n");
        let mut command = Command::new(launcher);
        command.env("HOME", sandbox.path());

        wait_wine_with_timeout(
            &mut command,
            &wineserver,
            &wine_identity(sandbox.path()),
            || {},
            || None,
            Duration::from_millis(30),
            Duration::from_millis(10),
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(sandbox.path().join("events")).unwrap(),
            "-p\n-p0\n-p0\n-w\n"
        );
    }

    #[test]
    fn wineserver_wait_timeout_retries_without_completing_session() {
        let sandbox = tempfile::tempdir().unwrap();
        let wineserver = sandbox.path().join("wineserver");
        let launcher = sandbox.path().join("wine");
        executable(
            &wineserver,
            r#"#!/bin/sh
printf '%s\n' "$1" >> "$HOME/events"
if [ "$1" = "-w" ]; then
    count=$(cat "$HOME/w-count" 2>/dev/null || echo 0)
    count=$((count + 1))
    printf '%s\n' "$count" > "$HOME/w-count"
    if [ "$count" = 1 ]; then /bin/sleep 10; fi
fi
"#,
        );
        executable(&launcher, "#!/bin/sh\nexit 0\n");
        let mut command = Command::new(launcher);
        command.env("HOME", sandbox.path());

        wait_wine_with_timeout(
            &mut command,
            &wineserver,
            &wine_identity(sandbox.path()),
            || {},
            || None,
            Duration::from_millis(30),
            Duration::from_millis(10),
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(sandbox.path().join("events")).unwrap(),
            "-p\n-p0\n-w\n-p0\n-w\n"
        );
    }

    #[test]
    fn failed_wine_launcher_spawn_still_waits_for_server_shutdown() {
        let sandbox = tempfile::tempdir().unwrap();
        let wineserver = sandbox.path().join("wineserver");
        fs::write(
            &wineserver,
            "#!/bin/sh\nprintf '%s\\n' \"$1\" >> \"$HOME/server-events\"\n",
        )
        .unwrap();
        fs::set_permissions(&wineserver, fs::Permissions::from_mode(0o755)).unwrap();
        let mut command = Command::new(sandbox.path().join("missing-wine"));
        command
            .env("HOME", sandbox.path())
            .env("WINEPREFIX", sandbox.path().join("prefix"));

        let identity =
            crate::prefixes::PrefixIdentity::from_transfer(sandbox.path().join("prefix"), None);
        assert!(wait_wine(&mut command, &wineserver, &identity, || {}, || None).is_err());
        assert_eq!(
            fs::read_to_string(sandbox.path().join("server-events")).unwrap(),
            "-p\n-p0\n-w\n"
        );
    }
}
