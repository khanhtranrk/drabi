use crate::{
    config::{Paths, Runtime, atomic_write},
    launch, lifecycle, output, releases, runner, runtime,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    collections::BTreeSet,
    fs::{self, File},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(crate) struct PrefixIdentity {
    pub(crate) path: PathBuf,
    filesystem: Cell<Option<(u64, u64)>>,
}

impl PrefixIdentity {
    pub(crate) fn from_transfer(path: PathBuf, filesystem: Option<(u64, u64)>) -> Self {
        Self {
            path,
            filesystem: Cell::new(filesystem),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn filesystem(&self) -> Option<(u64, u64)> {
        self.filesystem.get()
    }

    pub(crate) fn verify(&self) -> Result<()> {
        let current = resolved_prefix_identity(self.path.clone(), &self.path)?;
        ensure!(
            current.path == self.path
                && self
                    .filesystem
                    .get()
                    .map_or(true, |expected| current.filesystem.get() == Some(expected)),
            "Wine prefix identity changed for {}",
            self.path.display()
        );
        Ok(())
    }

    pub(crate) fn verify_or_pin_created(&self) -> Result<()> {
        let current = resolved_prefix_identity(self.path.clone(), &self.path)?;
        ensure!(
            current.path == self.path,
            "Wine prefix identity changed for {}",
            self.path.display()
        );
        if let Some(expected) = self.filesystem.get() {
            ensure!(
                current.filesystem.get() == Some(expected),
                "Wine prefix identity changed for {}",
                self.path.display()
            );
        } else if let Some(filesystem) = current.filesystem.get() {
            self.filesystem.set(Some(filesystem));
        }
        Ok(())
    }

    pub(crate) fn pin_created_identity(&self) -> Result<()> {
        self.verify_or_pin_created()?;
        ensure!(
            self.filesystem.get().is_some(),
            "Wine prefix directory has not been created"
        );
        Ok(())
    }
}

pub struct PrefixLease {
    _lock: File,
    identity: PrefixIdentity,
}

impl PrefixLease {
    pub fn try_clone_file(&self) -> Result<File> {
        self._lock
            .try_clone()
            .context("Duplicating the Wine prefix lease")
    }

    pub fn path(&self) -> &Path {
        &self.identity.path
    }

    pub(crate) fn identity(&self) -> &PrefixIdentity {
        &self.identity
    }

    pub fn ensure_matches(&self, paths: &Paths, prefix: &Path) -> Result<()> {
        let requested = prefix_identity(paths, prefix)?;
        ensure!(
            requested.path == self.identity.path,
            "Wine prefix identity mismatch: lease is bound to {}, requested {}",
            self.identity.path.display(),
            requested.path.display()
        );
        if let Some(expected) = self.identity.filesystem.get() {
            ensure!(
                requested.filesystem.get() == Some(expected),
                "Wine prefix identity changed for {}",
                self.identity.path.display()
            );
        } else if let Some(filesystem) = requested.filesystem.get() {
            self.identity.filesystem.set(Some(filesystem));
        }
        Ok(())
    }

    pub fn verify(&self) -> Result<()> {
        self.identity.verify()
    }

    pub fn pin_created_identity(&self) -> Result<()> {
        self.identity.pin_created_identity()
    }
}

pub fn lease(paths: &Paths, prefix: &Path) -> Result<PrefixLease> {
    let identity = prefix_identity(paths, prefix)?;
    let mut hash = Sha256::new();
    hash.update(identity.path.as_os_str().as_bytes());
    let directory = paths.data.join("prefix-leases");
    fs::create_dir_all(&directory)?;
    let lock_path = directory.join(format!("{:x}.lock", hash.finalize()));
    let lock = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(lock_path)?;
    match lock.try_lock() {
        Ok(()) => Ok(PrefixLease {
            _lock: lock,
            identity,
        }),
        Err(std::fs::TryLockError::WouldBlock) => {
            bail!(
                "Wine prefix {} is already in use by another Drabi operation",
                prefix.display()
            )
        }
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

fn prefix_identity(paths: &Paths, prefix: &Path) -> Result<PrefixIdentity> {
    resolved_prefix_identity(paths.absolute(prefix)?, prefix)
}

fn resolved_prefix_identity(mut candidate: PathBuf, prefix: &Path) -> Result<PrefixIdentity> {
    let mut suffix = Vec::new();
    loop {
        match fs::canonicalize(&candidate) {
            Ok(mut identity) => {
                for component in suffix.into_iter().rev() {
                    if component == ".." {
                        identity.pop();
                    } else if component != "." {
                        identity.push(component);
                    }
                }
                let filesystem = match fs::metadata(&identity) {
                    Ok(metadata) => {
                        ensure!(
                            metadata.is_dir(),
                            "Wine prefix {} is not a directory",
                            prefix.display()
                        );
                        Some((metadata.dev(), metadata.ino()))
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                    Err(error) => {
                        return Err(error)
                            .with_context(|| format!("Inspecting {}", identity.display()));
                    }
                };
                return Ok(PrefixIdentity::from_transfer(identity, filesystem));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match fs::symlink_metadata(&candidate) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        bail!(
                            "Wine prefix path traverses dangling symlink {}",
                            candidate.display()
                        );
                    }
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(error)
                            .with_context(|| format!("Inspecting {}", candidate.display()));
                    }
                }
                let component = candidate
                    .components()
                    .next_back()
                    .context("Cannot normalize the Wine prefix path")?;
                match component {
                    std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                        return Err(error.into());
                    }
                    std::path::Component::CurDir => suffix.push(".".into()),
                    std::path::Component::ParentDir => suffix.push("..".into()),
                    std::path::Component::Normal(name) => suffix.push(name.to_owned()),
                }
                ensure!(
                    candidate.pop(),
                    "Cannot find an existing ancestor for Wine prefix {}",
                    prefix.display()
                );
            }
            Err(error) => return Err(error.into()),
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Registry {
    paths: BTreeSet<PathBuf>,
}

fn read(paths: &Paths) -> Result<Registry> {
    match fs::read_to_string(paths.config.join("prefixes.toml")) {
        Ok(raw) => Ok(toml::from_str(&raw)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(error) => Err(error.into()),
    }
}

pub fn remember(paths: &Paths, prefix: &Path) -> Result<()> {
    let _lock = paths.lock_config()?;
    let mut known = read(paths)?;
    if known.paths.insert(prefix.to_owned()) {
        atomic_write(
            &paths.config.join("prefixes.toml"),
            &toml::to_string_pretty(&known)?,
            true,
        )?;
    }
    Ok(())
}

pub fn list(paths: &Paths, format: output::Format) -> Result<()> {
    let mut known = read(paths)?.paths;
    known.insert(launch::prefix_path(paths, None)?);
    for id in crate::game_ids(paths)? {
        let game = paths.load_game(&id)?;
        known.insert(launch::prefix_path(
            paths,
            game.prefix.as_ref().map(|prefix| prefix.path.as_path()),
        )?);
    }
    let rows: Vec<_> = known
        .into_iter()
        .map(|path| match launch::initialized(&path) {
            Ok(initialized) => PrefixRow {
                path,
                status: if initialized {
                    "initialized"
                } else {
                    "missing_or_uninitialized"
                },
                error: None,
            },
            Err(error) => PrefixRow {
                path,
                status: "invalid",
                error: Some(format!("{error:#}")),
            },
        })
        .collect();
    output::list(
        format,
        ["Prefix", "Status"],
        &rows,
        |row| {
            [
                row.path.display().to_string(),
                row.error.as_ref().map_or_else(
                    || row.status.replace('_', " "),
                    |error| format!("invalid: {error}"),
                ),
            ]
        },
        "No known prefixes.",
    )
}

#[derive(Serialize)]
struct PrefixRow {
    path: PathBuf,
    status: &'static str,
    error: Option<String>,
}

pub fn inspect(paths: &Paths, path: Option<&Path>, format: output::Format) -> Result<()> {
    let path = launch::prefix_path(paths, path)?;
    launch::check_prefix(&path)?;
    if matches!(format, output::Format::Json) {
        output::json(&PrefixRow {
            path,
            status: "initialized",
            error: None,
        })?;
    } else {
        println!("Initialized prefix: {}", path.display());
    }
    Ok(())
}

pub fn winetricks(
    paths: &Paths,
    prefix: Option<&Path>,
    runtime: Option<Runtime>,
    selection: Option<&str>,
    arguments: &[String],
) -> Result<i32> {
    let (prefix, verbs) = match (prefix, arguments.split_first()) {
        (None, Some((first, rest)))
            if first.contains('/')
                || first == "~"
                || (!rest.is_empty() && Path::new(first).is_dir()) =>
        {
            (Some(Path::new(first)), rest)
        }
        _ => (prefix, arguments),
    };
    ensure!(!verbs.is_empty(), "Pass at least one Winetricks verb");
    tool(paths, prefix, runtime, selection, "winetricks", verbs)
}

pub fn tool(
    paths: &Paths,
    prefix: Option<&Path>,
    runtime: Option<Runtime>,
    selection: Option<&str>,
    tool: &str,
    verbs: &[String],
) -> Result<i32> {
    let prefix = launch::prefix_path(paths, prefix)?;
    let prefix_lease = lease(paths, &prefix)?;
    launch::check_prefix(&prefix)?;
    ensure!(
        verbs
            .iter()
            .all(|verb| !verb.starts_with('-') && !verb.is_empty()),
        "Pass Winetricks verb names"
    );
    let selected_runtime = runtime.unwrap_or(paths.settings()?.default_runtime());
    match runner::resolve_runtime(paths, selected_runtime, selection)? {
        runner::ResolvedRunner::Proton(proton) => {
            let umu = runtime::ensure_installed(paths)?;
            launch::check_prefix(&prefix)?;
            let _runner_lease = releases::lease(paths, &proton)?;
            if verbs.is_empty() {
                let mut command = launch::umu_command(&umu, &prefix, &proton);
                command.arg(tool);
                return launch::exit_code(command);
            }

            // UMU can skip the whole invocation if any supplied verb is already installed.
            let mut first_failure = 0;
            for verb in verbs {
                launch::check_prefix(&prefix)?;
                let mut command = launch::umu_command(&umu, &prefix, &proton);
                command.arg(tool).arg(verb);
                let code = launch::exit_code(command)?;
                if code != 0 {
                    eprintln!("warning: Winetricks verb {verb:?} exited with status {code}");
                    if first_failure == 0 {
                        first_failure = code;
                    }
                }
            }
            Ok(first_failure)
        }
        runner::ResolvedRunner::Wine(wine) => {
            let runner_lease = crate::wine_releases::lease(paths, &wine.runner_path())?;
            prefix_lease.verify()?;
            let prefix = prefix_lease.path();
            launch::check_prefix(prefix)?;
            let wineserver = wine.wineserver()?;
            if tool == "winetricks" {
                let executable = wine
                    .helper("winetricks")
                    .context("Winetricks was not found beside the Wine runner or in PATH")?;
                let mut first_failure = 0;
                for verb in verbs {
                    prefix_lease.verify()?;
                    launch::check_prefix(prefix)?;
                    let mut command = launch::wine_runtime_command(executable.as_os_str(), prefix);
                    command.env("WINE", &wine.executable).arg(verb);
                    command.env("WINEPREFIX", prefix);
                    let mut worker_leases = vec![prefix_lease.try_clone_file()?];
                    if let Some(runner_lease) = &runner_lease {
                        worker_leases.push(runner_lease.try_clone()?);
                    }
                    let code = lifecycle::run_wine_managed(
                        &command,
                        &wineserver,
                        prefix_lease.identity().clone(),
                        worker_leases,
                        None,
                        || None,
                    )?;
                    if code != 0 {
                        eprintln!("warning: Winetricks verb {verb:?} exited with status {code}");
                        if first_failure == 0 {
                            first_failure = code;
                        }
                    }
                }
                return Ok(first_failure);
            }
            let mut command = launch::wine_command(&wine, prefix);
            command.arg(tool.trim_end_matches(".exe")).args(verbs);
            command.env("WINEPREFIX", prefix);
            let mut worker_leases = vec![prefix_lease.try_clone_file()?];
            if let Some(runner_lease) = &runner_lease {
                worker_leases.push(runner_lease.try_clone()?);
            }
            lifecycle::run_wine_managed(
                &command,
                &wineserver,
                prefix_lease.identity().clone(),
                worker_leases,
                None,
                || None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(root: &Path) -> Paths {
        Paths {
            config: root.join("config"),
            data: root.join("data"),
            home: root.to_owned(),
        }
    }

    #[test]
    fn prefix_lease_coalesces_canonical_aliases() {
        use std::os::unix::fs::symlink;

        let sandbox = tempfile::tempdir().unwrap();
        let prefix = sandbox.path().join("prefix");
        fs::create_dir(&prefix).unwrap();
        let alias = sandbox.path().join("alias");
        symlink(&prefix, &alias).unwrap();

        let paths = paths(sandbox.path());
        let _owner = lease(&paths, &prefix).unwrap();
        assert!(lease(&paths, &alias).is_err());
    }

    #[test]
    fn prefix_lease_normalizes_not_yet_created_paths() {
        let sandbox = tempfile::tempdir().unwrap();
        let parent = sandbox.path().join("parent");
        fs::create_dir(&parent).unwrap();
        let paths = paths(sandbox.path());
        let requested = parent.join("missing/../created");
        let normalized = parent.join("created");

        let _owner = lease(&paths, &requested).unwrap();
        assert!(lease(&paths, &normalized).is_err());
    }

    #[test]
    fn prefix_lease_remains_stable_after_creation() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix = sandbox.path().join("prefix");

        let _owner = lease(&paths, &prefix).unwrap();
        fs::create_dir(&prefix).unwrap();

        assert!(lease(&paths, &prefix).is_err());
    }

    #[test]
    fn prefix_lease_rejects_dangling_symlink() {
        use std::os::unix::fs::symlink;

        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let target = sandbox.path().join("missing-target");
        let prefix = sandbox.path().join("prefix-link");
        symlink(&target, &prefix).unwrap();

        let error = match lease(&paths, &prefix) {
            Ok(_) => panic!("accepted a dangling prefix symlink"),
            Err(error) => error,
        };
        assert!(
            format!("{error:#}").contains("dangling symlink"),
            "{error:#}"
        );
    }

    #[test]
    fn prefix_lease_rejects_mismatched_identity() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix_a = sandbox.path().join("prefix-a");
        let prefix_b = sandbox.path().join("prefix-b");
        fs::create_dir(&prefix_a).unwrap();
        fs::create_dir(&prefix_b).unwrap();

        let owner = lease(&paths, &prefix_a).unwrap();

        assert!(owner.ensure_matches(&paths, &prefix_a).is_ok());
        let error = owner.ensure_matches(&paths, &prefix_b).unwrap_err();
        assert!(
            format!("{error:#}").contains("prefix identity"),
            "{error:#}"
        );
    }

    #[test]
    fn run_with_prefix_lease_rejects_a_different_prefix() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix_a = sandbox.path().join("prefix-a");
        let prefix_b = sandbox.path().join("prefix-b");
        fs::create_dir(&prefix_a).unwrap();
        fs::create_dir(&prefix_b).unwrap();
        let owner = lease(&paths, &prefix_a).unwrap();

        let error = launch::run_with_prefix_lease(
            &paths,
            "missing.exe",
            launch::Options {
                prefix: Some(prefix_b),
                ..Default::default()
            },
            &owner,
        )
        .unwrap_err();

        assert!(
            format!("{error:#}").contains("prefix identity"),
            "{error:#}"
        );
    }

    #[test]
    fn create_prefix_with_runtime_rejects_a_different_prefix_lease() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix_a = sandbox.path().join("prefix-a");
        let prefix_b = sandbox.path().join("prefix-b");
        fs::create_dir(&prefix_a).unwrap();
        let owner = lease(&paths, &prefix_a).unwrap();

        let error = launch::create_prefix_with_runtime_and_lease(
            &paths,
            Some(&prefix_b),
            Runtime::Wine,
            Some("missing"),
            &owner,
        )
        .unwrap_err();

        assert!(
            format!("{error:#}").contains("prefix identity"),
            "{error:#}"
        );
        assert!(!prefix_b.exists());
    }

    #[test]
    fn prefix_lease_detects_replaced_directory() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix = sandbox.path().join("prefix");
        let moved_prefix = sandbox.path().join("prefix-original");
        fs::create_dir(&prefix).unwrap();

        let owner = lease(&paths, &prefix).unwrap();
        fs::rename(&prefix, &moved_prefix).unwrap();
        fs::create_dir(&prefix).unwrap();

        let error = owner.verify().unwrap_err();
        assert!(
            format!("{error:#}").contains("prefix identity"),
            "{error:#}"
        );
    }

    #[test]
    fn prefix_lease_pins_canonical_path_after_alias_retarget() {
        use std::os::unix::fs::symlink;

        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix_a = sandbox.path().join("prefix-a");
        let prefix_b = sandbox.path().join("prefix-b");
        let alias = sandbox.path().join("prefix-alias");
        fs::create_dir(&prefix_a).unwrap();
        fs::create_dir(&prefix_b).unwrap();
        symlink(&prefix_a, &alias).unwrap();

        let owner = lease(&paths, &alias).unwrap();
        fs::remove_file(&alias).unwrap();
        symlink(&prefix_b, &alias).unwrap();

        assert_eq!(owner.path(), prefix_a);
        assert!(owner.ensure_matches(&paths, &alias).is_err());
    }

    #[test]
    fn prefix_lease_rejects_a_second_owner() {
        let sandbox = tempfile::tempdir().unwrap();
        let paths = paths(sandbox.path());
        let prefix = sandbox.path().join("prefix");

        let owner = lease(&paths, &prefix).unwrap();
        assert!(lease(&paths, &prefix).is_err());
        drop(owner);
        assert!(lease(&paths, &prefix).is_ok());
    }
}
