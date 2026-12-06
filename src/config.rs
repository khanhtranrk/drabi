use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub home: PathBuf,
}

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    #[default]
    Umu,
    Wine,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(skip_serializing_if = "DefaultSettings::is_empty")]
    pub default: DefaultSettings,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub runtimes: BTreeMap<Runtime, RuntimeSettings>,
    #[serde(rename = "default_runner", skip_serializing)]
    legacy_default_runner: Option<String>,
    #[serde(rename = "default_prefix", skip_serializing)]
    legacy_default_prefix: Option<PathBuf>,
    #[serde(rename = "external_runners", skip_serializing)]
    legacy_external_runners: BTreeMap<String, PathBuf>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DefaultSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<Runtime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<PathBuf>,
}

impl DefaultSettings {
    fn is_empty(&self) -> bool {
        self.runtime.is_none() && self.prefix.is_none()
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuntimeSettings {
    #[serde(skip_serializing_if = "RuntimeDefaults::is_empty")]
    pub default: RuntimeDefaults,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub external_runners: BTreeMap<String, PathBuf>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuntimeDefaults {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl RuntimeDefaults {
    fn is_empty(&self) -> bool {
        self.runner.is_none()
    }
}

impl Settings {
    pub fn default_runtime(&self) -> Runtime {
        self.default.runtime.unwrap_or_default()
    }

    pub fn default_prefix(&self) -> Option<&Path> {
        self.default
            .prefix
            .as_deref()
            .or(self.legacy_default_prefix.as_deref())
    }

    pub fn runtime_settings(&self, runtime: Runtime) -> Option<&RuntimeSettings> {
        self.runtimes.get(&runtime)
    }

    pub fn runtime_settings_mut(&mut self, runtime: Runtime) -> &mut RuntimeSettings {
        self.runtimes.entry(runtime).or_default()
    }

    fn migrate_legacy(&mut self) {
        let legacy_runner = self.legacy_default_runner.take();
        let legacy_prefix = self.legacy_default_prefix.take();
        let legacy_runners = std::mem::take(&mut self.legacy_external_runners);
        if self.default.prefix.is_none() {
            self.default.prefix = legacy_prefix;
        }
        let umu = self.runtimes.entry(Runtime::Umu).or_default();
        if umu.default.runner.is_none() {
            umu.default.runner = legacy_runner;
        }
        for (name, path) in legacy_runners {
            umu.external_runners.entry(name).or_insert(path);
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameFile {
    pub game: Game,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<Runtime>,
    pub runner: Option<Runner>,
    pub prefix: Option<Prefix>,
    #[serde(default)]
    pub umu: Umu,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Desktop::is_empty")]
    pub desktop: Desktop,
    #[serde(
        default,
        skip_serializing_if = "crate::performance::Performance::is_empty"
    )]
    pub performance: crate::performance::Performance,
    #[serde(
        default,
        skip_serializing_if = "crate::performance::Gamescope::is_empty"
    )]
    pub gamescope: crate::performance::Gamescope,
    #[serde(default, skip_serializing_if = "crate::lifecycle::Lifecycle::is_empty")]
    pub lifecycle: crate::lifecycle::Lifecycle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<Installation>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    pub registry_key: Option<String>,
    pub publisher: Option<String>,
    pub version: Option<String>,
}

impl GameFile {
    pub fn new(
        game: Game,
        runner: Option<Runner>,
        prefix: Option<Prefix>,
        runtime: Runtime,
    ) -> Self {
        Self {
            game,
            runtime: Some(runtime),
            runner,
            prefix,
            umu: Default::default(),
            environment: Default::default(),
            desktop: Default::default(),
            performance: Default::default(),
            gamescope: Default::default(),
            lifecycle: Default::default(),
            installation: None,
        }
    }

    pub fn register(&self, paths: &Paths) -> Result<()> {
        let path = paths.game_path(&self.game.id)?;
        let raw = toml::to_string_pretty(self)?;
        parse_game(&raw, &self.game.id)?;
        let _lock = paths.lock_config()?;
        atomic_write(&path, &raw, false)
            .with_context(|| format!("Registering {}", self.game.id))?;
        println!("Registered {}", self.game.id);
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub arguments: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Runner {
    pub name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Prefix {
    pub path: PathBuf,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Umu {
    pub game_id: Option<String>,
    pub store: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Desktop {
    pub name: Option<String>,
    pub icon: Option<PathBuf>,
}

impl Desktop {
    fn is_empty(&self) -> bool {
        self.name.is_none() && self.icon.is_none()
    }
}

impl Paths {
    pub fn load() -> Result<Self> {
        let dirs = BaseDirs::new().context("Cannot determine home directory")?;
        Ok(Self {
            config: dirs.config_dir().join("drabi"),
            data: dirs.data_dir().join("drabi"),
            home: dirs.home_dir().to_owned(),
        })
    }

    pub fn absolute(&self, path: &Path) -> Result<PathBuf> {
        let path = match path.strip_prefix("~") {
            Ok(rest) => self.home.join(rest),
            Err(_) => path.to_owned(),
        };
        Ok(std::path::absolute(path)?)
    }

    pub fn game_path(&self, id: &str) -> Result<PathBuf> {
        validate_id(id)?;
        Ok(self.config.join("games").join(format!("{id}.toml")))
    }

    pub fn lock_config(&self) -> Result<File> {
        fs::create_dir_all(&self.config)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.config.join(".config.lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    pub fn settings(&self) -> Result<Settings> {
        match fs::read_to_string(self.config.join("config.toml")) {
            Ok(raw) => {
                let mut settings: Settings = toml::from_str(&raw).context("Invalid config.toml")?;
                settings.migrate_legacy();
                Ok(settings)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn load_game(&self, id: &str) -> Result<GameFile> {
        let path = self.game_path(id)?;
        let raw =
            fs::read_to_string(&path).with_context(|| format!("Reading {}", path.display()))?;
        parse_game(&raw, id)
    }
}

pub fn validate_id(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 80
            && id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_')),
        "Invalid ID {id:?}. Use 1–80 ASCII letters, digits, hyphens or underscores"
    );
    Ok(())
}

pub fn parse_game(raw: &str, id: &str) -> Result<GameFile> {
    let file: GameFile = toml::from_str(raw).with_context(|| format!("Invalid TOML for {id}"))?;
    ensure!(file.game.id == id, "Game ID must match the filename ({id})");
    ensure!(!file.game.name.trim().is_empty(), "Game name is required");
    for path in std::iter::once(&file.game.exe)
        .chain(file.game.working_dir.iter())
        .chain(file.prefix.iter().map(|prefix| &prefix.path))
    {
        ensure!(
            path.is_absolute() || path.starts_with("~"),
            "Expected an absolute or ~/ path, got {}",
            path.display()
        );
    }
    file.lifecycle.validate_hooks()?;
    for (key, value) in &file.environment {
        validate_env(key, value)?;
    }
    Ok(file)
}

pub fn validate_env(key: &str, value: &str) -> Result<()> {
    ensure!(
        !key.is_empty() && !key.contains(['=', '\0']) && !value.contains('\0'),
        "Invalid environment entry for {key:?}"
    );
    if key.starts_with("UMU_")
        || matches!(
            key,
            "PROTONPATH"
                | "WINEPREFIX"
                | "GAMEID"
                | "STORE"
                | "PROTON_VERB"
                | "STEAM_COMPAT_DATA_PATH"
                | "STEAM_COMPAT_INSTALL_PATH"
        )
    {
        bail!("{key} is managed by drabi. Use the corresponding launch option");
    }
    Ok(())
}

pub fn atomic_write(path: &Path, body: &str, replace: bool) -> Result<()> {
    atomic_write_bytes(path, body.as_bytes(), replace)
}

pub fn atomic_write_bytes(path: &Path, body: &[u8], replace: bool) -> Result<()> {
    let directory = path.parent().context("Path has no parent")?;
    fs::create_dir_all(directory)?;
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    staged.write_all(body)?;
    staged.as_file().sync_all()?;
    if replace {
        staged.persist(path)?;
    } else {
        staged.persist_noclobber(path)?;
    }
    Ok(())
}
