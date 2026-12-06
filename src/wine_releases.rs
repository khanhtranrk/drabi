use crate::{
    config::{Paths, Runtime},
    output, runner,
    runtime::curl,
    wine_runner::{self, WineRunner},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};
use xz2::read::XzDecoder;

const RELEASES: &str = "https://api.github.com/repos/Kron4ek/Wine-Builds/releases?per_page=100";
const DOWNLOADS: &str = "https://github.com/Kron4ek/Wine-Builds/releases/download/";
const MARKER: &str = ".drabi-managed";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Build {
    Vanilla,
    Staging,
    StagingTkg,
}

impl Build {
    fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Staging => "Staging",
            Self::StagingTkg => "Staging-TkG",
        }
    }
}

struct Candidate<'a> {
    release: &'a Release,
    asset: &'a Asset,
    id: String,
    build: Build,
    architecture: &'static str,
}

impl<'a> Candidate<'a> {
    fn parse(release: &'a Release, asset: &'a Asset) -> Option<Self> {
        if !valid_tag(&release.tag_name) || !asset.name.ends_with(".tar.xz") {
            return None;
        }
        let stem = asset.name.strip_suffix(".tar.xz")?;
        let prefix = format!("wine-{}", release.tag_name);
        let variant = stem.strip_prefix(&prefix)?;
        let (architecture, build_suffix) =
            supported_architectures()
                .into_iter()
                .find_map(|architecture| {
                    variant
                        .strip_suffix(&format!("-{architecture}"))
                        .map(|build| (architecture, build))
                })?;
        let build = match build_suffix {
            "" => Build::Vanilla,
            "-staging" => Build::Staging,
            "-staging-tkg" => Build::StagingTkg,
            _ => return None,
        };
        Some(Self {
            release,
            asset,
            id: stem.to_owned(),
            build,
            architecture,
        })
    }

    fn row(&self, installed: bool) -> ReleaseRow {
        ReleaseRow {
            version: self.id.clone(),
            build: self.build.label(),
            architecture: self.architecture,
            status: if installed { "installed" } else { "available" },
        }
    }
}

#[derive(Serialize)]
pub struct ReleaseRow {
    version: String,
    build: &'static str,
    architecture: &'static str,
    status: &'static str,
}

pub fn print_releases(format: output::Format, rows: &[ReleaseRow]) -> Result<()> {
    output::list(
        format,
        ["Runner", "Build", "Architecture", "Status"],
        rows,
        |row| {
            [
                row.version.clone(),
                row.build.into(),
                row.architecture.into(),
                row.status.into(),
            ]
        },
        "No matching Kron4ek Wine releases.",
    )
}

pub fn available(paths: &Paths, query: Option<&str>, limit: usize) -> Result<Vec<ReleaseRow>> {
    let query = query.unwrap_or_default().to_ascii_lowercase();
    let installed = wine_runner::scan_managed(paths)?;
    let releases = metadata()?;
    let mut rows = Vec::new();
    let mut tkg_available = false;
    for release in releases
        .iter()
        .filter(|release| !release.draft && !release.prerelease)
    {
        for asset in &release.assets {
            let Some(candidate) = Candidate::parse(release, asset) else {
                continue;
            };
            let verified = has_digest(release, asset);
            tkg_available |= candidate.build == Build::StagingTkg && verified;
            if candidate.id.to_ascii_lowercase().contains(&query) && verified && rows.len() < limit
            {
                rows.push(candidate.row(installed.contains_key(&candidate.id)));
            }
        }
    }
    if !tkg_available {
        eprintln!(
            "warning: managed Wine-TkG downloads are unavailable because no public Kron4ek TkG archive with a verifiable SHA-256 digest was found"
        );
    }
    Ok(rows)
}

pub fn install(paths: &Paths, name: &str) -> Result<()> {
    let releases = metadata()?;
    let candidate = select(&releases, name)?;
    install_candidate(paths, candidate)
}

pub fn update(paths: &Paths, name: &str) -> Result<()> {
    let update_selection = if name == "latest" {
        None
    } else {
        ensure!(valid_runner_name(name), "Invalid Wine runner name");
        ensure!(
            is_managed(&root(paths).join(name)),
            "{name} is not managed by Drabi"
        );
        Some(parse_runner_id(name)?)
    };
    let releases = metadata()?;
    let candidate = if let Some((build, architecture)) = update_selection {
        releases
            .iter()
            .filter(|release| !release.draft && !release.prerelease)
            .flat_map(|release| {
                release
                    .assets
                    .iter()
                    .filter_map(move |asset| Candidate::parse(release, asset))
            })
            .find(|candidate| {
                candidate.build == build
                    && candidate.architecture == architecture
                    && has_digest(candidate.release, candidate.asset)
            })
            .context("No supported stable Kron4ek Wine build is available for this variant")?
    } else {
        select(&releases, "latest")?
    };
    install_candidate(paths, candidate)?;
    println!("Existing runner selections still point to their saved versions.");
    Ok(())
}

fn select<'a>(releases: &'a [Release], name: &str) -> Result<Candidate<'a>> {
    if name == "latest" {
        let builds = releases
            .iter()
            .filter(|release| !release.draft && !release.prerelease)
            .flat_map(|release| {
                release
                    .assets
                    .iter()
                    .filter_map(move |asset| Candidate::parse(release, asset))
            })
            .filter(|candidate| {
                candidate.build == Build::Vanilla && has_digest(candidate.release, candidate.asset)
            })
            .collect::<Vec<_>>();
        let preferred = match std::env::consts::ARCH {
            "x86_64" => "amd64",
            "x86" => "x86",
            _ => "",
        };
        return builds
            .iter()
            .find(|candidate| candidate.architecture == preferred)
            .or_else(|| builds.first())
            .map(|candidate| Candidate {
                release: candidate.release,
                asset: candidate.asset,
                id: candidate.id.clone(),
                build: candidate.build,
                architecture: candidate.architecture,
            })
            .context("No supported stable Kron4ek Wine build is available");
    }

    releases
        .iter()
        .filter(|release| !release.draft && !release.prerelease)
        .flat_map(|release| {
            release
                .assets
                .iter()
                .filter_map(move |asset| Candidate::parse(release, asset))
        })
        .find(|candidate| {
            (candidate.id == name || candidate.release.tag_name == name)
                && has_digest(candidate.release, candidate.asset)
        })
        .with_context(|| {
            format!("Unknown Kron4ek Wine build {name:?}. Run drabi wine list --available")
        })
}

fn metadata() -> Result<Vec<Release>> {
    let response = curl()
        .arg(RELEASES)
        .output()
        .context("Querying Kron4ek Wine releases with curl")?;
    ensure!(
        response.status.success(),
        "Kron4ek release query failed: {}",
        String::from_utf8_lossy(&response.stderr).trim()
    );
    serde_json::from_slice(&response.stdout).context("Reading Kron4ek Wine release metadata")
}

fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 80
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn supported_architectures() -> Vec<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => vec!["amd64-wow64", "amd64"],
        "x86" => vec!["x86"],
        _ => Vec::new(),
    }
}

fn has_digest(release: &Release, asset: &Asset) -> bool {
    asset
        .digest
        .as_deref()
        .is_some_and(|digest| parse_digest(digest).is_ok())
        || release
            .assets
            .iter()
            .any(|asset| asset.name == "sha256sums.txt")
}

fn parse_digest(value: &str) -> Result<&str> {
    let digest = value
        .strip_prefix("sha256:")
        .context("Kron4ek asset digest is not SHA-256")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "Invalid Kron4ek SHA-256 digest"
    );
    Ok(digest)
}

fn asset_url(release: &Release, asset: &Asset) -> Result<String> {
    ensure!(valid_tag(&release.tag_name), "Invalid Kron4ek release tag");
    ensure!(
        !asset.name.is_empty()
            && asset.name.len() <= 200
            && asset
                .name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')),
        "Invalid Kron4ek asset name"
    );
    let expected = format!("{DOWNLOADS}{}/{name}", release.tag_name, name = asset.name);
    ensure!(
        asset.browser_download_url == expected,
        "Unexpected Kron4ek download URL"
    );
    Ok(expected)
}

fn verify(release: &Release, asset: &Asset, archive: &Path) -> Result<()> {
    let expected = if let Some(digest) = &asset.digest {
        parse_digest(digest)?.to_owned()
    } else {
        let checksum = release
            .assets
            .iter()
            .find(|checksum| checksum.name == "sha256sums.txt")
            .context("Kron4ek release has no SHA-256 digest or checksum file")?;
        let url = asset_url(release, checksum)?;
        let response = curl()
            .arg(url)
            .output()
            .context("Downloading the Kron4ek SHA-256 checksums")?;
        ensure!(
            response.status.success(),
            "Kron4ek checksum download failed: {}",
            String::from_utf8_lossy(&response.stderr).trim()
        );
        let text = std::str::from_utf8(&response.stdout)?;
        let matches = text
            .lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                let digest = fields.next()?;
                let name = fields.next()?.trim_start_matches('*');
                (name == asset.name).then_some(digest)
            })
            .collect::<Vec<_>>();
        ensure!(
            matches.len() == 1,
            "Kron4ek checksum file has no unique entry for {}",
            asset.name
        );
        ensure!(
            matches[0].len() == 64 && matches[0].bytes().all(|byte| byte.is_ascii_hexdigit()),
            "Invalid Kron4ek SHA-256 checksum"
        );
        matches[0].to_owned()
    };
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(archive)?, &mut hasher)?;
    ensure!(
        format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(&expected),
        "Kron4ek Wine archive SHA-256 mismatch"
    );
    Ok(())
}

fn root(paths: &Paths) -> PathBuf {
    paths.data.join("runners/wine")
}

fn lock(paths: &Paths) -> Result<File> {
    fs::create_dir_all(root(paths))?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root(paths).join(".lock"))?;
    lock.lock()?;
    Ok(lock)
}

pub fn is_managed(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
        && fs::symlink_metadata(path.join(MARKER)).is_ok_and(|meta| meta.is_file())
}

fn install_candidate(paths: &Paths, candidate: Candidate<'_>) -> Result<()> {
    let release = candidate.release;
    let asset = candidate.asset;
    let url = asset_url(release, asset)?;
    let _lock = lock(paths)?;
    let target = root(paths).join(&candidate.id);
    if fs::symlink_metadata(&target).is_ok() {
        ensure!(
            is_managed(&target) && WineRunner::from_path(&target).is_ok(),
            "{} already exists. Move or inspect it before installing",
            target.display()
        );
        println!("{} is already installed", candidate.id);
        return Ok(());
    }
    ensure!(
        !paths
            .settings()?
            .runtime_settings(Runtime::Wine)
            .is_some_and(|settings| settings.external_runners.contains_key(&candidate.id)),
        "An external runner already uses {}",
        candidate.id
    );

    let stage = tempfile::tempdir_in(root(paths))?;
    let archive = stage.path().join(&asset.name);
    eprintln!("Downloading {}…", candidate.id);
    let status = curl()
        .args(["--max-time", "900", "--output"])
        .arg(&archive)
        .arg(url)
        .status()
        .context("Downloading the Kron4ek Wine archive")?;
    ensure!(status.success(), "Kron4ek Wine download failed ({status})");
    verify(release, asset, &archive)?;

    let extracted = stage.path().join("extracted");
    fs::create_dir(&extracted)?;
    let reader = XzDecoder::new(File::open(&archive)?);
    tar::Archive::new(reader).unpack(&extracted)?;
    let mut entries = fs::read_dir(&extracted)?;
    let directory = entries.next().context("Kron4ek Wine archive is empty")??;
    ensure!(
        entries.next().is_none() && directory.file_type()?.is_dir(),
        "Expected one top-level Kron4ek Wine directory"
    );
    let build_root = directory.path();
    let canonical_root = build_root.canonicalize()?;
    for helper in ["bin/wine", "bin/wineboot"] {
        let path = build_root.join(helper);
        ensure!(
            runner::executable(&path),
            "Kron4ek Wine archive has no executable {helper}"
        );
        ensure!(
            path.canonicalize()?.starts_with(&canonical_root),
            "Kron4ek Wine archive helper {helper} escapes its build directory"
        );
    }
    WineRunner::from_path(&build_root)?;

    let _config_lock = paths.lock_config()?;
    ensure!(
        !paths
            .settings()?
            .runtime_settings(Runtime::Wine)
            .is_some_and(|settings| settings.external_runners.contains_key(&candidate.id)),
        "An external runner already uses {}",
        candidate.id
    );
    fs::write(build_root.join(MARKER), &candidate.id)?;
    fs::rename(&build_root, &target)?;
    println!("Installed {} at {}", candidate.id, target.display());
    Ok(())
}

fn lease_file(paths: &Paths, name: &str) -> Result<File> {
    let leases = root(paths).join(".leases");
    fs::create_dir_all(&leases)?;
    File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(leases.join(name))
        .with_context(|| format!("Opening the Wine runner lease for {name}"))
}

pub fn lease(paths: &Paths, runner_path: &Path) -> Result<Option<File>> {
    let managed_root = match root(paths).canonicalize() {
        Ok(root) => root,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let runner = runner_path.canonicalize()?;
    let Some((name, managed)) = runner.ancestors().find_map(|ancestor| {
        let name = ancestor.file_name()?.to_str()?;
        (ancestor.parent() == Some(managed_root.as_path())
            && is_managed(ancestor)
            && ancestor.canonicalize().ok().as_deref() == Some(ancestor))
        .then_some((name, ancestor))
    }) else {
        return Ok(None);
    };
    let lease = lease_file(paths, name)?;
    lease
        .lock_shared()
        .with_context(|| format!("Waiting for Wine runner {name}"))?;
    WineRunner::from_path(&runner)?;
    ensure!(
        managed.canonicalize()? == managed,
        "Managed Wine runner {name} changed while acquiring its lease"
    );
    Ok(Some(lease))
}

pub fn remove(paths: &Paths, name: &str) -> Result<()> {
    ensure!(valid_runner_name(name), "Invalid Wine runner name");
    let _lock = lock(paths)?;
    let _config_lock = paths.lock_config()?;
    let path = root(paths).join(name);
    ensure!(
        fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) && is_managed(&path),
        "{name} is not managed by Drabi"
    );
    let lease = lease_file(paths, name)?;
    match lease.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => anyhow::bail!("{name} is currently in use"),
        Err(error) => return Err(error).context("Locking the Wine runner for removal"),
    }
    let canonical = path.canonicalize()?;
    let settings = paths.settings()?;
    let references = |selection: &str| {
        selection == name
            || (selection.contains('/')
                && paths
                    .absolute(Path::new(selection))
                    .and_then(|value| Ok(value.canonicalize()?))
                    .is_ok_and(|value| value.starts_with(&canonical)))
    };
    ensure!(
        !settings
            .runtime_settings(Runtime::Wine)
            .and_then(|settings| settings.default.runner.as_deref())
            .is_some_and(references),
        "{name} is selected as the default runner"
    );
    for (alias, location) in settings
        .runtime_settings(Runtime::Wine)
        .into_iter()
        .flat_map(|settings| settings.external_runners.iter())
    {
        ensure!(
            !paths
                .absolute(location)?
                .canonicalize()
                .is_ok_and(|value| value.starts_with(&canonical)),
            "{name} is referenced by external registration {alias}"
        );
    }
    for id in crate::game_ids(paths)? {
        let game = paths.load_game(&id)?;
        ensure!(
            game.runtime.unwrap_or_else(|| {
                if game.runner.is_some() {
                    Runtime::Umu
                } else {
                    settings.default_runtime()
                }
            }) != Runtime::Wine
                || !game
                    .runner
                    .as_ref()
                    .is_some_and(|runner| references(&runner.name)),
            "{name} is selected by game {id}"
        );
    }
    let trash = tempfile::tempdir_in(root(paths))?;
    fs::rename(&path, trash.path().join("runner"))?;
    trash.close()?;
    println!("Removed {name}");
    Ok(())
}

fn valid_runner_name(name: &str) -> bool {
    name.starts_with("wine-")
        && name.len() <= 200
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn parse_runner_id(name: &str) -> Result<(Build, &'static str)> {
    let name = name
        .strip_prefix("wine-")
        .context("Invalid Wine runner name")?;
    for architecture in supported_architectures() {
        let Some(version) = name.strip_suffix(&format!("-{architecture}")) else {
            continue;
        };
        for (suffix, build) in [
            ("-staging-tkg", Build::StagingTkg),
            ("-staging", Build::Staging),
            ("", Build::Vanilla),
        ] {
            if let Some(tag) = version.strip_suffix(suffix)
                && valid_tag(tag)
            {
                return Ok((build, architecture));
            }
        }
    }
    anyhow::bail!("Invalid Kron4ek Wine build name")
}
