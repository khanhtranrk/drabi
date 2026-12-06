use crate::{
    config::{Paths, Runtime, Settings, atomic_write, validate_id},
    wine_runner::{self, WineRunner},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn validate(path: &Path) -> Result<PathBuf> {
    ensure!(
        executable(&path.join("proton")),
        "Missing executable proton script in {}",
        path.display()
    );
    Ok(path.canonicalize()?)
}

pub fn scan(paths: &Paths) -> Result<BTreeMap<String, PathBuf>> {
    let root = paths.data.join("runners/proton");
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    let mut runners = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
            && let Ok(path) = validate(&entry.path())
        {
            runners.insert(name.to_string(), path);
        }
    }
    Ok(runners)
}

pub fn resolve(paths: &Paths, requested: Option<&str>) -> Result<PathBuf> {
    let settings = paths.settings()?;
    let managed = scan(paths)?;
    let umu = settings.runtime_settings(Runtime::Umu);
    if let Some(name) =
        requested.or_else(|| umu.and_then(|settings| settings.default.runner.as_deref()))
    {
        if name.contains('/') {
            return validate(&paths.absolute(Path::new(name))?);
        }
        if let Some(path) = umu.and_then(|settings| settings.external_runners.get(name)) {
            return validate(&paths.absolute(path)?);
        }
        return managed
            .get(name)
            .cloned()
            .or_else(|| {
                crate::releases::steam_runner(paths, name).and_then(|path| path.canonicalize().ok())
            })
            .with_context(|| format!("Unknown Proton runner {name:?}. Run drabi proton list"));
    }

    umu.into_iter()
        .flat_map(|settings| settings.external_runners.values())
        .find_map(|path| paths.absolute(path).and_then(|path| validate(&path)).ok())
        .or_else(|| managed.into_values().next())
        .or_else(|| {
            crate::releases::steam_runners(paths).find_map(|(_, path)| validate(&path).ok())
        })
        .context("No Proton runner found. Use drabi proton install latest")
}

pub enum ResolvedRunner {
    Proton(PathBuf),
    Wine(WineRunner),
}

impl ResolvedRunner {
    pub fn runner_path(&self) -> PathBuf {
        match self {
            Self::Proton(path) => path.clone(),
            Self::Wine(wine) => wine.runner_path(),
        }
    }
}

pub fn resolve_runtime(
    paths: &Paths,
    runtime: Runtime,
    requested: Option<&str>,
) -> Result<ResolvedRunner> {
    let settings = paths.settings()?;
    match runtime {
        Runtime::Umu => {
            let selected = requested.or_else(|| {
                settings
                    .runtime_settings(Runtime::Umu)
                    .and_then(|settings| settings.default.runner.as_deref())
            });
            if selected.is_some_and(|name| {
                !name.contains('/')
                    && !proton_runner_exists(paths, &settings, name)
                    && wine_runner_exists(paths, &settings, name)
            }) {
                anyhow::bail!("Runner {selected:?} belongs to Wine; use --runtime wine");
            }
            Ok(ResolvedRunner::Proton(resolve(paths, requested)?))
        }
        Runtime::Wine => {
            let wine_settings = settings.runtime_settings(Runtime::Wine);
            let managed = wine_runner::scan_managed(paths)?;
            let system = wine_runner::scan_system();
            let name = requested
                .or_else(|| wine_settings.and_then(|settings| settings.default.runner.as_deref()));
            if let Some(name) = name {
                if name.contains('/') {
                    return Ok(ResolvedRunner::Wine(WineRunner::from_path(
                        &paths.absolute(Path::new(name))?,
                    )?));
                }
                if let Some(path) =
                    wine_settings.and_then(|settings| settings.external_runners.get(name))
                {
                    return Ok(ResolvedRunner::Wine(WineRunner::from_path(
                        &paths.absolute(path)?,
                    )?));
                }
                if let Some(path) = managed.get(name) {
                    return Ok(ResolvedRunner::Wine(WineRunner::from_path(path)?));
                }
                if let Some(path) = system.get(name) {
                    return Ok(ResolvedRunner::Wine(WineRunner::from_path(path)?));
                }
                if proton_runner_exists(paths, &settings, name) {
                    anyhow::bail!("Runner {name:?} belongs to Proton; use --runtime umu");
                }
                anyhow::bail!("Unknown Wine runner {name:?}. Run drabi wine scan");
            }
            wine_settings
                .into_iter()
                .flat_map(|settings| settings.external_runners.values())
                .find_map(|path| {
                    let path = paths.absolute(path).ok()?;
                    WineRunner::from_path(&path).ok()
                })
                .or_else(|| {
                    managed
                        .into_values()
                        .find_map(|path| WineRunner::from_path(&path).ok())
                })
                .or_else(|| {
                    system
                        .into_values()
                        .find_map(|path| WineRunner::from_path(&path).ok())
                })
                .map(ResolvedRunner::Wine)
                .context("No Wine runner found. Run drabi wine scan")
        }
    }
}

fn wine_runner_exists(paths: &Paths, settings: &Settings, name: &str) -> bool {
    settings
        .runtime_settings(Runtime::Wine)
        .is_some_and(|settings| settings.external_runners.contains_key(name))
        || wine_runner::scan_managed(paths).is_ok_and(|runners| runners.contains_key(name))
        || wine_runner::scan_system().contains_key(name)
}

fn proton_runner_exists(paths: &Paths, settings: &Settings, name: &str) -> bool {
    settings
        .runtime_settings(Runtime::Umu)
        .is_some_and(|settings| settings.external_runners.contains_key(name))
        || scan(paths).is_ok_and(|runners| runners.contains_key(name))
        || crate::releases::steam_runner(paths, name).is_some()
}

pub fn update_registration(paths: &Paths, name: &str, path: Option<&Path>) -> Result<()> {
    validate_id(name)?;
    let _lock = paths.lock_config()?;
    let mut settings: Settings = paths.settings()?;
    let umu = settings.runtime_settings_mut(Runtime::Umu);
    if let Some(path) = path {
        ensure!(
            !scan(paths)?.contains_key(name),
            "A discovered runner already uses {name:?}"
        );
        ensure!(
            !umu.external_runners.contains_key(name),
            "Runner {name:?} is already registered"
        );
        umu.external_runners
            .insert(name.to_owned(), validate(&paths.absolute(path)?)?);
    } else {
        ensure!(
            umu.external_runners.remove(name).is_some(),
            "Unknown external runner {name:?}"
        );
        if umu.default.runner.as_deref() == Some(name) {
            umu.default.runner = None;
        }
    }
    atomic_write(
        &paths.config.join("config.toml"),
        &toml::to_string_pretty(&settings)?,
        true,
    )
}

pub fn update_wine_registration(paths: &Paths, name: &str, path: Option<&Path>) -> Result<()> {
    validate_id(name)?;
    let _lock = paths.lock_config()?;
    let mut settings: Settings = paths.settings()?;
    let wine = settings.runtime_settings_mut(Runtime::Wine);
    if let Some(path) = path {
        ensure!(
            !wine_runner::scan_managed(paths)?.contains_key(name),
            "A discovered Wine runner already uses {name:?}"
        );
        ensure!(
            !wine_runner::scan_system().contains_key(name),
            "A system Wine runner already uses {name:?}"
        );
        ensure!(
            !wine.external_runners.contains_key(name),
            "Wine runner {name:?} is already registered"
        );
        let path = paths.absolute(path)?;
        wine.external_runners
            .insert(name.to_owned(), WineRunner::registration_path(&path)?);
    } else {
        ensure!(
            wine.external_runners.remove(name).is_some(),
            "Unknown external Wine runner {name:?}"
        );
        if wine.default.runner.as_deref() == Some(name) {
            wine.default.runner = None;
        }
    }
    atomic_write(
        &paths.config.join("config.toml"),
        &toml::to_string_pretty(&settings)?,
        true,
    )
}
