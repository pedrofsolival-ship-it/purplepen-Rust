//! Automatic update from the stable releases of GitHub (replaces the `Updater`/`CoreUpdater` of C#, which read a
//! manifest from purple-pen.org).
//!
//! The logic has no user interface: [`check`] asks the GitHub API for the latest stable release and tells whether
//! it is newer than the running program; [`download`] fetches the installer, verifies its SHA-256 (the `digest` of
//! the asset published by GitHub) and [`launch_installer`] starts it with the Inno Setup command line.

use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The GitHub API address of the latest stable release (drafts and pre-releases are never returned by it).
pub const RELEASES_API_URL: &str = "https://api.github.com/repos/pedrofsolival-ship-it/purplepen-Rust/releases/latest";

/// The number of days that a downloaded installer is kept before [`download`] deletes it.
pub const DOWNLOAD_RETENTION_DAYS: u64 = 10;

/// The size of the chunks in which the installer is downloaded.
const CHUNK_SIZE: usize = 64 * 1024;

/// The version of the running program, `CARGO_PKG_VERSION`; the environment variable `PP_VERSAO_SIMULADA`, when set
/// and not empty, replaces it (a hook for tests, to simulate an older version).
pub fn current_version() -> String {
    match std::env::var("PP_VERSAO_SIMULADA") {
        Ok(value) if !value.is_empty() => value,
        _ => env!("CARGO_PKG_VERSION").to_string(),
    }
}

/// A version number: its numeric components (`1.2.3` is `[1, 2, 3]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(pub Vec<u64>);

/// Parses `v0.2.0`, `V1.2` or `0.1.0`: numeric components separated by '.'; a suffix after '-' or '+' (`1.0.0-beta`)
/// is ignored. `None` when there is no numeric component or a component is not a number.
pub fn parse_version(text: &str) -> Option<Version> {
    let text = text.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let core = text.split(['-', '+']).next().unwrap_or("");
    if core.is_empty() {
        return None;
    }
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse::<u64>().ok()).collect();
    parts.filter(|p| !p.is_empty()).map(Version)
}

/// True if `remote` is a higher version than `current` (numeric comparison; missing components count as 0, so
/// `0.1` equals `0.1.0`); false if either cannot be parsed.
pub fn is_newer(remote: &str, current: &str) -> bool {
    let (Some(Version(mut r)), Some(Version(mut c))) = (parse_version(remote), parse_version(current)) else {
        return false;
    };
    let len = r.len().max(c.len());
    r.resize(len, 0);
    c.resize(len, 0);
    r > c
}

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// The file name.
    pub name: String,
    /// The size in bytes.
    pub size: u64,
    /// The SHA-256 in lowercase hexadecimal, from the `digest` field (`sha256:...`) of the GitHub API.
    pub sha256: Option<String>,
    /// The address from which the file is downloaded (`browser_download_url`).
    pub download_url: String,
}

/// A release of GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// The tag of the release (for example `v0.2.0`).
    pub tag_name: String,
    /// The title of the release (the tag when it has none).
    pub name: String,
    /// The release notes (Markdown).
    pub body: String,
    /// The page of the release.
    pub html_url: String,
    /// The files attached to the release.
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// The version of the release: the tag without the leading `v` or `V`.
    pub fn version(&self) -> &str {
        self.tag_name.strip_prefix(['v', 'V']).unwrap_or(&self.tag_name)
    }
}

/// The errors of the update.
#[derive(Debug)]
pub enum UpdateError {
    /// The server could not be reached, or the connection failed.
    Network(String),
    /// The server answered with an error status or with data that cannot be understood.
    BadResponse(String),
    /// The SHA-256 of the downloaded file is not the one published.
    Checksum {
        /// The SHA-256 published by GitHub.
        expected: String,
        /// The SHA-256 of the downloaded file.
        actual: String,
    },
    /// The user cancelled the download.
    Cancelled,
    /// A file or process operation failed.
    Io(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Network(m) => write!(f, "Network error: {m}"),
            UpdateError::BadResponse(m) => write!(f, "Bad response: {m}"),
            UpdateError::Checksum { expected, actual } => {
                write!(f, "Checksum mismatch (expected {expected}, got {actual})")
            }
            UpdateError::Cancelled => write!(f, "Cancelled"),
            UpdateError::Io(m) => write!(f, "I/O error: {m}"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// Maps an error of ureq: an error status is a bad response, the rest a network error.
fn map_ureq_error(error: ureq::Error) -> UpdateError {
    match error {
        ureq::Error::StatusCode(code) => UpdateError::BadResponse(format!("HTTP status {code}")),
        other => UpdateError::Network(other.to_string()),
    }
}

/// Parses the JSON of a release as the GitHub API returns it.
pub fn parse_release_json(text: &str) -> Result<ReleaseInfo, UpdateError> {
    let bad = |m: &str| UpdateError::BadResponse(m.to_string());
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| UpdateError::BadResponse(e.to_string()))?;
    let string = |key: &str| value.get(key).and_then(|v| v.as_str());
    let tag_name = string("tag_name").ok_or_else(|| bad("missing tag_name"))?.to_string();
    let name = string("name").filter(|n| !n.is_empty()).unwrap_or(&tag_name).to_string();
    let body = string("body").unwrap_or("").to_string();
    let html_url = string("html_url").unwrap_or("").to_string();
    let mut assets = Vec::new();
    if let Some(list) = value.get("assets").and_then(|a| a.as_array()) {
        for a in list {
            let asset_name = a.get("name").and_then(|v| v.as_str()).ok_or_else(|| bad("asset without name"))?;
            let download_url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .ok_or_else(|| bad("asset without browser_download_url"))?;
            let sha256 = a
                .get("digest")
                .and_then(|v| v.as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(str::to_ascii_lowercase);
            assets.push(ReleaseAsset {
                name: asset_name.to_string(),
                size: a.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
                sha256,
                download_url: download_url.to_string(),
            });
        }
    }
    Ok(ReleaseInfo { tag_name, name, body, html_url, assets })
}

/// The installer among the assets: the first file named `purplepen-rs-setup-*.exe` (case-insensitive) that has a
/// SHA-256.
pub fn choose_installer(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        name.starts_with("purplepen-rs-setup-") && name.ends_with(".exe") && a.sha256.is_some()
    })
}

/// The HTTP client: rustls with the ring provider and the WebPki root certificates, the user agent
/// `PurplePen-rs/<version>`, 15 s to connect, redirects followed (the default). `timeout_global` is the total time
/// allowed for a call (None: unlimited). Error statuses are returned as errors (the default of ureq 3).
fn agent(timeout_global: Option<Duration>) -> ureq::Agent {
    ureq::Agent::new_with_config(base_config().timeout_global(timeout_global).build())
}

/// The configuration shared by the calls (TLS, user agent, connect timeout).
// The deprecation of `ring::default_provider` only concerns post-quantum key exchange, which ring does not offer.
#[allow(deprecated)]
fn base_config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent(format!("PurplePen-rs/{}", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(15)))
}

/// Asks the GitHub API for the latest stable release (20 s in total).
pub fn fetch_latest_release() -> Result<ReleaseInfo, UpdateError> {
    let mut response = agent(Some(Duration::from_secs(20)))
        .get(RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(map_ureq_error)?;
    let text = response.body_mut().read_to_string().map_err(map_ureq_error)?;
    parse_release_json(&text)
}

/// Looks for an update: the latest release if it is newer than [`current_version`], else `None`.
pub fn check() -> Result<Option<ReleaseInfo>, UpdateError> {
    let release = fetch_latest_release()?;
    Ok(is_newer(release.version(), &current_version()).then_some(release))
}

/// The directory of the downloaded installers: `PurplePen-rs/updates` in the temporary directory.
pub fn download_directory() -> PathBuf {
    std::env::temp_dir().join("PurplePen-rs").join("updates")
}

/// A file name that does not exist in `dir` (`FindNonexistantFile` of C#): `name`, then `stem(1).ext`,
/// `stem(2).ext`, and so on.
pub fn unused_file_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let as_path = Path::new(name);
    let stem = as_path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let extension = as_path.extension().and_then(|s| s.to_str());
    (1u64..)
        .map(|n| match extension {
            Some(ext) => dir.join(format!("{stem}({n}).{ext}")),
            None => dir.join(format!("{stem}({n})")),
        })
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Deletes the files of `dir` last modified more than `max_age` ago; errors are ignored.
pub fn delete_old_downloads(dir: &Path, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else { continue };
        if !metadata.is_file() {
            continue;
        }
        let old = metadata.modified().ok().and_then(|m| now.duration_since(m).ok()).is_some_and(|age| age > max_age);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Copies the reader to the writer in chunks of 64 KiB and returns the SHA-256 (lowercase hexadecimal) of what was
/// copied. After each chunk, `progress` receives the fraction done (None if `total` is 0) and returns false to
/// cancel.
fn copy_and_hash(
    reader: &mut impl Read,
    writer: &mut impl Write,
    total: u64,
    progress: &mut impl FnMut(Option<f64>) -> bool,
) -> Result<String, UpdateError> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK_SIZE];
    let mut done: u64 = 0;
    loop {
        let n = reader.read(&mut buffer).map_err(|e| UpdateError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        let chunk = &buffer[..n];
        hasher.update(chunk);
        writer.write_all(chunk).map_err(|e| UpdateError::Io(e.to_string()))?;
        done += n as u64;
        let fraction = (total > 0).then(|| (done as f64 / total as f64).min(1.0));
        if !progress(fraction) {
            return Err(UpdateError::Cancelled);
        }
    }
    writer.flush().map_err(|e| UpdateError::Io(e.to_string()))?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads the asset into `dir` and verifies its SHA-256; returns the path of the file.
///
/// The asset must have a SHA-256. Installers older than [`DOWNLOAD_RETENTION_DAYS`] are deleted first. The file
/// is written to an unused name; on any error, cancellation or checksum mismatch it is deleted. `progress` is
/// called after each chunk with the fraction done (the total is the Content-Length, else the size of the asset;
/// None if both are 0) and returns false to cancel.
///
/// Timeouts: there is no global (nor body) timeout, because an installer may take long on a slow line; only 15 s
/// to connect and 60 s per transport read (`timeout_per_read`), so a stalled connection fails but a slow one
/// continues.
pub fn download(
    asset: &ReleaseAsset,
    dir: &Path,
    mut progress: impl FnMut(Option<f64>) -> bool,
) -> Result<PathBuf, UpdateError> {
    let expected =
        asset.sha256.as_deref().ok_or_else(|| UpdateError::BadResponse("the asset has no SHA-256".to_string()))?;
    std::fs::create_dir_all(dir).map_err(|e| UpdateError::Io(e.to_string()))?;
    delete_old_downloads(dir, Duration::from_secs(DOWNLOAD_RETENTION_DAYS * 24 * 60 * 60));

    let config = base_config().timeout_per_read(Some(Duration::from_secs(60))).build();
    let mut response = ureq::Agent::new_with_config(config).get(&asset.download_url).call().map_err(map_ureq_error)?;
    let total = response.body().content_length().unwrap_or(asset.size);

    let path = unused_file_name(dir, &asset.name);
    let mut file = std::fs::File::create(&path).map_err(|e| UpdateError::Io(e.to_string()))?;
    let result = copy_and_hash(&mut response.body_mut().as_reader(), &mut file, total, &mut progress);
    drop(file);
    let outcome = result.and_then(|actual| {
        if actual.eq_ignore_ascii_case(expected) {
            Ok(())
        } else {
            Err(UpdateError::Checksum { expected: expected.to_ascii_lowercase(), actual })
        }
    });
    match outcome {
        Ok(()) => Ok(path),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
    }
}

/// The command line of the Inno Setup installer: silent, no message boxes, no restart, and
/// `/CURRENTUSER` if the program runs from the local application data of the user (`exe_dir` starts with
/// `local_app_data`), else `/ALLUSERS` (the installer elevates itself when it needs to).
pub fn install_arguments(exe_dir: &Path, local_app_data: Option<&Path>) -> Vec<String> {
    let mut args: Vec<String> = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"].map(String::from).to_vec();
    let per_user = local_app_data.is_some_and(|l| exe_dir.starts_with(l));
    args.push(if per_user { "/CURRENTUSER" } else { "/ALLUSERS" }.to_string());
    args
}

/// Starts the installer (without waiting for it) with the arguments of [`install_arguments`] for the directory of
/// the running program and the `LOCALAPPDATA` of the environment.
pub fn launch_installer(installer: &Path) -> Result<(), UpdateError> {
    let exe = std::env::current_exe().map_err(|e| UpdateError::Io(e.to_string()))?;
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let local_app_data = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    std::process::Command::new(installer)
        .args(install_arguments(&exe_dir, local_app_data.as_deref()))
        .spawn()
        .map(|_| ())
        .map_err(|e| UpdateError::Io(e.to_string()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "url": "https://api.github.com/repos/o/r/releases/1",
      "html_url": "https://github.com/o/r/releases/tag/v0.2.0",
      "tag_name": "v0.2.0",
      "name": null,
      "draft": false,
      "prerelease": false,
      "body": null,
      "assets": [
        {"name": "notes.txt", "size": 12, "digest": null,
         "browser_download_url": "https://github.com/o/r/releases/download/v0.2.0/notes.txt"},
        {"name": "PurplePen-rs-Setup-0.2.0.exe", "size": 1234,
         "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
         "browser_download_url": "https://github.com/o/r/releases/download/v0.2.0/PurplePen-rs-Setup-0.2.0.exe"}
      ]
    }"#;

    #[test]
    fn version_parsing() {
        assert_eq!(parse_version("v0.2.0"), Some(Version(vec![0, 2, 0])));
        assert_eq!(parse_version("V1.2"), Some(Version(vec![1, 2])));
        assert_eq!(parse_version("0.1.0"), Some(Version(vec![0, 1, 0])));
        assert_eq!(parse_version("1.0.0-beta"), Some(Version(vec![1, 0, 0])));
        assert_eq!(parse_version("1.0.0+build5"), Some(Version(vec![1, 0, 0])));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("v"), None);
        assert_eq!(parse_version("abc"), None);
        assert_eq!(parse_version("1..2"), None);
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0.1", "1.0.0"));
        assert!(!is_newer("0.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("x", "0.1.0"));
        assert!(!is_newer("0.2.0", "x"));
    }

    #[test]
    fn release_json() {
        let release = parse_release_json(SAMPLE).unwrap();
        assert_eq!(release.tag_name, "v0.2.0");
        assert_eq!(release.version(), "0.2.0");
        assert_eq!(release.name, "v0.2.0");
        assert_eq!(release.body, "");
        assert_eq!(release.html_url, "https://github.com/o/r/releases/tag/v0.2.0");
        assert_eq!(release.assets.len(), 2);
        assert_eq!(release.assets[0].sha256, None);
        assert_eq!(release.assets[1].size, 1234);
        assert_eq!(
            release.assets[1].sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(parse_release_json("not json").is_err());
        assert!(parse_release_json("{}").is_err());
    }

    #[test]
    fn installer_choice() {
        let release = parse_release_json(SAMPLE).unwrap();
        assert_eq!(choose_installer(&release.assets).map(|a| a.name.as_str()), Some("PurplePen-rs-Setup-0.2.0.exe"));
        let mut assets = release.assets;
        assets[1].sha256 = None;
        assert!(choose_installer(&assets).is_none());
    }

    #[test]
    fn unused_names() {
        let dir = std::env::temp_dir().join(format!("pp-updater-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unused_file_name(&dir, "a.exe"), dir.join("a.exe"));
        std::fs::write(dir.join("a.exe"), b"x").unwrap();
        assert_eq!(unused_file_name(&dir, "a.exe"), dir.join("a(1).exe"));
        std::fs::write(dir.join("a(1).exe"), b"x").unwrap();
        assert_eq!(unused_file_name(&dir, "a.exe"), dir.join("a(2).exe"));
        delete_old_downloads(&dir, Duration::from_secs(3600));
        assert!(dir.join("a.exe").exists());
        delete_old_downloads(&dir, Duration::ZERO);
        assert!(!dir.join("a.exe").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_args() {
        let local = Path::new("C:\\Users\\u\\AppData\\Local");
        let per_user = install_arguments(&local.join("Programs").join("PP"), Some(local));
        assert_eq!(per_user, ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER"]);
        let all = install_arguments(Path::new("C:\\Program Files\\PP"), Some(local));
        assert_eq!(all.last().map(String::as_str), Some("/ALLUSERS"));
        let none = install_arguments(Path::new("C:\\Program Files\\PP"), None);
        assert_eq!(none.last().map(String::as_str), Some("/ALLUSERS"));
    }

    #[test]
    fn hashing_and_cancel() {
        let mut out = Vec::new();
        let mut calls = Vec::new();
        let hash = copy_and_hash(&mut &b"abc"[..], &mut out, 3, &mut |p| {
            calls.push(p);
            true
        })
        .unwrap();
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(out, b"abc");
        assert_eq!(calls, [Some(1.0)]);

        let mut out = Vec::new();
        let data = vec![7u8; CHUNK_SIZE * 3];
        let mut count = 0;
        let result = copy_and_hash(&mut &data[..], &mut out, 0, &mut |p| {
            assert_eq!(p, None);
            count += 1;
            count < 2
        });
        assert!(matches!(result, Err(UpdateError::Cancelled)));
        assert_eq!(count, 2);
    }

    #[test]
    #[ignore]
    fn real_latest_release() {
        let release = fetch_latest_release().unwrap();
        assert!(release.tag_name.starts_with('v'));
        let installer = choose_installer(&release.assets).unwrap();
        assert_eq!(installer.sha256.as_deref().map(str::len), Some(64));
    }

    /// Downloads the installer of the latest release (about 13 MB) and checks it against the SHA-256 of GitHub.
    #[test]
    #[ignore = "network: downloads the installer of the latest release"]
    fn real_download() {
        let release = fetch_latest_release().unwrap();
        let installer = choose_installer(&release.assets).unwrap();
        let dir = std::env::temp_dir().join(format!("pp-updater-test-{}", std::process::id()));
        let mut calls = 0;
        let path = download(installer, &dir, |_| {
            calls += 1;
            true
        })
        .unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), installer.size);
        assert!(calls > 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
