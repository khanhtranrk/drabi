use crate::{config::Paths, runner};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct WineRunner {
    pub executable: PathBuf,
    helpers_dir: Option<PathBuf>,
}

impl WineRunner {
    pub fn from_path(path: &Path) -> Result<Self> {
        if path.is_dir() {
            let root = path
                .canonicalize()
                .with_context(|| format!("Resolving Wine build root {}", path.display()))?;
            let helpers_dir = root.join("bin");
            let executable = ["wine", "wine64"]
                .into_iter()
                .map(|name| helpers_dir.join(name))
                .find(|path| runner::executable(path))
                .with_context(|| format!("Missing executable bin/wine in {}", root.display()))?;
            Ok(Self {
                executable: executable.canonicalize()?,
                helpers_dir: Some(helpers_dir),
            })
        } else {
            ensure!(
                runner::executable(path),
                "Wine runner is not an executable file: {}",
                path.display()
            );
            Ok(Self {
                executable: path.canonicalize()?,
                helpers_dir: None,
            })
        }
    }

    pub fn registration_path(path: &Path) -> Result<PathBuf> {
        if path.is_dir() {
            let root = path.canonicalize()?;
            Self::from_path(&root)?;
            Ok(root)
        } else {
            Ok(Self::from_path(path)?.executable)
        }
    }

    pub fn runner_path(&self) -> PathBuf {
        self.helpers_dir
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(&self.executable)
            .to_owned()
    }

    pub fn helper(&self, name: &str) -> Option<PathBuf> {
        if let Some(directory) = &self.helpers_dir {
            let candidate = directory.join(name);
            if runner::executable(&candidate) {
                return Some(candidate);
            }
            if name != "winetricks" {
                return None;
            }
        }
        env::var_os("PATH")
            .into_iter()
            .flat_map(|path| env::split_paths(&path).collect::<Vec<_>>())
            .map(|directory| directory.join(name))
            .find(|candidate| runner::executable(candidate))
    }

    pub fn wineserver(&self) -> Result<PathBuf> {
        let directory = self
            .helpers_dir
            .as_deref()
            .or_else(|| self.executable.parent())
            .context("Cannot determine the selected Wine runner directory")?;
        let wineserver = directory.join("wineserver");
        ensure!(
            runner::executable(&wineserver),
            "Missing executable wineserver beside the selected Wine runner at {}",
            wineserver.display()
        );
        wineserver
            .canonicalize()
            .with_context(|| format!("Resolving selected wineserver at {}", wineserver.display()))
    }
}

pub fn scan_managed(paths: &Paths) -> Result<BTreeMap<String, PathBuf>> {
    let root = paths.data.join("runners/wine");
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
            && WineRunner::from_path(&entry.path()).is_ok()
        {
            runners.insert(name.to_owned(), entry.path().canonicalize()?);
        }
    }
    Ok(runners)
}

pub fn scan_system() -> BTreeMap<String, PathBuf> {
    let names = [
        "wine",
        "wine64",
        "wine-stable",
        "wine-devel",
        "wine-staging",
    ];
    let mut runners = BTreeMap::new();
    for directory in env::var_os("PATH")
        .into_iter()
        .flat_map(|path| env::split_paths(&path).collect::<Vec<_>>())
    {
        for name in names {
            let path = directory.join(name);
            if runner::executable(&path)
                && let Ok(path) = path.canonicalize()
            {
                runners.entry(name.to_owned()).or_insert(path);
            }
        }
    }
    runners
}
