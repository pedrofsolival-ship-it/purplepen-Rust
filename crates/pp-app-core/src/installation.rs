//! How the running program was installed, which file of a release updates it, and how that file is installed: the
//! automatic update of Linux and macOS (the installer of Windows is in [`crate::updater`]).
//!
//! | Installation | File of the release | Installation |
//! |---|---|---|
//! | Windows | `purplepen-rs-setup-X.Y.Z.exe` | the installer in silent mode ([`crate::updater::launch_installer`]) |
//! | AppImage (`APPIMAGE` set by its runtime) | `PurplePen-rs-X.Y.Z-x86_64.AppImage` | the file replaces the AppImage at once; the new one starts once the program has closed |
//! | `.deb` (`/usr/bin/purple-pen`) | `purple-pen-rs_X.Y.Z_amd64.deb` | once the program has closed: `pkexec apt-get install`, then the program starts again; without `pkexec` (or if it fails), the `.deb` is opened with the software installer of the system |
//! | `PurplePen.app` (macOS, processor of Apple) | `PurplePen-rs-X.Y.Z-mac-arm64.dmg` | once the program and its launcher have closed: the image is mounted, the `.app` replaced (the old one is put back if the copy fails) and opened again; if anything fails, the image is opened in the Finder |
//! | any other (a build of development, a copy by hand) | none | the dialog shows the address of the release |
//!
//! The steps after the program closes run in a small script of `sh`, started detached, that waits for the process to
//! end. The scripts are text of this module ([`APPIMAGE_SCRIPT`], [`DEB_SCRIPT`], [`MAC_SCRIPT`]); their arguments
//! are passed apart, never inside the text.

use crate::updater::{ReleaseAsset, UpdateError};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// How the running program was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installation {
    /// Windows (the installer of Inno Setup).
    Windows,
    /// An AppImage: the path of its file.
    AppImage(PathBuf),
    /// The `.deb` package (`/usr/bin/purple-pen`).
    Deb,
    /// A `PurplePen.app` of macOS: the path of the bundle.
    MacApp(PathBuf),
    /// Anything else: no automatic installation.
    Other,
}

/// The executable that the `.deb` package installs.
pub const DEB_EXECUTABLE: &str = "/usr/bin/purple-pen";

/// How a program with the executable `exe` was installed, where `appimage` is the value of the variable `APPIMAGE` (set
/// by the runtime of an AppImage to the path of its file).
pub fn detect(exe: &Path, appimage: Option<&OsStr>) -> Installation {
    if cfg!(windows) {
        return Installation::Windows;
    }
    if cfg!(target_os = "macos") {
        let bundle = exe.parent().and_then(Path::parent).and_then(Path::parent);
        let in_bundle = exe.parent().is_some_and(|p| p.ends_with("Contents/MacOS"));
        return match bundle {
            Some(b) if in_bundle && b.extension().is_some_and(|e| e == "app") => Installation::MacApp(b.to_path_buf()),
            _ => Installation::Other,
        };
    }
    if let Some(file) = appimage.filter(|a| !a.is_empty()).map(PathBuf::from) {
        return Installation::AppImage(file);
    }
    if exe == Path::new(DEB_EXECUTABLE) { Installation::Deb } else { Installation::Other }
}

/// The installation of this process.
pub fn current() -> Installation {
    let exe = std::env::current_exe().unwrap_or_default();
    detect(&exe, std::env::var_os("APPIMAGE").as_deref())
}

/// The file of a release that updates `installation`: one with a SHA-256 whose name matches it (case-insensitive).
pub fn choose_asset<'a>(installation: &Installation, assets: &'a [ReleaseAsset]) -> Option<&'a ReleaseAsset> {
    let matches = |name: &str| -> bool {
        match installation {
            Installation::Windows => name.starts_with("purplepen-rs-setup-") && name.ends_with(".exe"),
            Installation::AppImage(_) => name.starts_with("purplepen-rs-") && name.ends_with("-x86_64.appimage"),
            Installation::Deb => name.starts_with("purple-pen-rs_") && name.ends_with("_amd64.deb"),
            Installation::MacApp(_) => {
                let arch = if cfg!(target_arch = "aarch64") { "-mac-arm64.dmg" } else { "-mac-x64.dmg" };
                name.starts_with("purplepen-rs-") && name.ends_with(arch)
            }
            Installation::Other => false,
        }
    };
    assets.iter().find(|a| a.sha256.is_some() && matches(&a.name.to_ascii_lowercase()))
}

/// Waits for the processes given before `--` to end. Shared by the scripts.
const WAIT: &str = r#"
while [ "$1" != "--" ]; do
  while kill -0 "$1" 2>/dev/null; do sleep 0.5; done
  shift
done
shift
"#;

/// Arguments: the processes to wait for, `--`, the AppImage. Starts the (already replaced) AppImage.
pub const APPIMAGE_SCRIPT: &str = r#"exec "$1""#;

/// Arguments: the processes to wait for, `--`, the `.deb`, the command that elevates (`pkexec`). Installs the package
/// with `apt-get` and starts the program again; otherwise opens the package with the software installer.
pub const DEB_SCRIPT: &str = r#"deb="$1"; elevate="$2"
if [ -n "$elevate" ] && command -v "${elevate%% *}" >/dev/null 2>&1 && $elevate apt-get install -y "$deb"; then
  exec /usr/bin/purple-pen
fi
exec xdg-open "$deb""#;

/// Arguments: the processes to wait for, `--`, the `.dmg`, the `.app`. Replaces the `.app` by the one of the image and
/// opens it; the old one is put back if the copy fails; when anything fails, opens the image in the Finder.
pub const MAC_SCRIPT: &str = r#"dmg="$1"; app="$2"; ok=""
mnt="$(mktemp -d)" || exec open "$dmg"
if hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg" >/dev/null; then
  if [ -d "$mnt/PurplePen.app" ] && rm -rf "$app.old" && mv "$app" "$app.old"; then
    if ditto "$mnt/PurplePen.app" "$app"; then
      rm -rf "$app.old"; ok=1
    else
      rm -rf "$app"; mv "$app.old" "$app"
    fi
  fi
  hdiutil detach "$mnt" >/dev/null 2>&1 || hdiutil detach -force "$mnt" >/dev/null 2>&1
fi
rmdir "$mnt" 2>/dev/null
if [ -n "$ok" ]; then exec open "$app"; fi
exec open "$dmg""#;

/// Starts `script` in `sh`, detached, once the processes `wait_for` have ended, with `args`.
pub fn run_after_exit(script: &str, wait_for: &[u32], args: &[&OsStr]) -> Result<(), UpdateError> {
    let mut command = std::process::Command::new("/bin/sh");
    command.arg("-c").arg(format!("{WAIT}{script}")).arg("sh");
    command.args(wait_for.iter().map(u32::to_string)).arg("--").args(args);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| UpdateError::Io(e.to_string()))
}

/// Replaces the AppImage `target` by the downloaded `file` (a copy in the same folder, made executable, then renamed
/// over it: the running program keeps the old file open), and starts it once the processes `wait_for` have ended.
pub fn install_appimage(file: &Path, target: &Path, wait_for: &[u32]) -> Result<(), UpdateError> {
    let io = |e: std::io::Error| UpdateError::Io(format!("{}: {e}", target.display()));
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temporary = target.with_file_name(format!(".{name}.new"));
    std::fs::copy(file, &temporary).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
    }
    if let Err(e) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(io(e));
    }
    run_after_exit(APPIMAGE_SCRIPT, wait_for, &[target.as_os_str()])
}

/// The processes that the installation waits for: this one and, on macOS, its parent (the launcher of the `.app`,
/// which stays while a window of the program is open).
#[cfg(target_os = "macos")]
pub fn processes_to_wait_for() -> Vec<u32> {
    vec![std::process::id(), std::os::unix::process::parent_id()]
}

/// The processes that the installation waits for: this one.
#[cfg(not(target_os = "macos"))]
pub fn processes_to_wait_for() -> Vec<u32> {
    vec![std::process::id()]
}

/// Installs the downloaded `file` for `installation` (see the module); the caller then closes the program.
pub fn install(installation: &Installation, file: &Path) -> Result<(), UpdateError> {
    let pids = processes_to_wait_for();
    match installation {
        Installation::Windows => crate::updater::launch_installer(file),
        Installation::AppImage(target) => install_appimage(file, target, &pids),
        Installation::Deb => run_after_exit(DEB_SCRIPT, &pids, &[file.as_os_str(), OsStr::new("pkexec")]),
        Installation::MacApp(bundle) => run_after_exit(MAC_SCRIPT, &pids, &[file.as_os_str(), bundle.as_os_str()]),
        Installation::Other => Err(UpdateError::Io("this installation cannot be updated automatically".to_string())),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset { name: name.to_string(), size: 1, sha256: Some("ab".repeat(32)), download_url: String::new() }
    }

    fn release() -> Vec<ReleaseAsset> {
        vec![
            asset("purplepen-rs-setup-0.3.0.exe"),
            asset("purple-pen-rs_0.3.0_amd64.deb"),
            asset("PurplePen-rs-0.3.0-x86_64.AppImage"),
            asset("PurplePen-rs-0.3.0-mac-arm64.dmg"),
        ]
    }

    #[test]
    fn each_installation_gets_its_file() {
        let assets = release();
        let name = |i: &Installation| choose_asset(i, &assets).map(|a| a.name.clone());
        assert_eq!(name(&Installation::Windows).as_deref(), Some("purplepen-rs-setup-0.3.0.exe"));
        assert_eq!(name(&Installation::Deb).as_deref(), Some("purple-pen-rs_0.3.0_amd64.deb"));
        assert_eq!(name(&Installation::AppImage("/a".into())).as_deref(), Some("PurplePen-rs-0.3.0-x86_64.AppImage"));
        let mac = if cfg!(target_arch = "aarch64") { Some("PurplePen-rs-0.3.0-mac-arm64.dmg") } else { None };
        assert_eq!(name(&Installation::MacApp("/A.app".into())).as_deref(), mac);
        assert_eq!(name(&Installation::Other), None);
        // A file without a SHA-256 is never chosen.
        let without = vec![ReleaseAsset { sha256: None, ..asset("purple-pen-rs_0.3.0_amd64.deb") }];
        assert_eq!(choose_asset(&Installation::Deb, &without), None);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn detection_on_linux() {
        let app = OsStr::new("/home/u/PurplePen.AppImage");
        assert_eq!(
            detect(Path::new("/tmp/.mount_x/usr/bin/purple-pen"), Some(app)),
            Installation::AppImage(app.into())
        );
        assert_eq!(detect(Path::new(DEB_EXECUTABLE), None), Installation::Deb);
        assert_eq!(detect(Path::new(DEB_EXECUTABLE), Some(OsStr::new(""))), Installation::Deb);
        assert_eq!(detect(Path::new("/home/u/purplepen-Rust/target/release/purple-pen"), None), Installation::Other);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn detection_on_macos() {
        assert_eq!(
            detect(Path::new("/Applications/PurplePen.app/Contents/MacOS/purple-pen"), None),
            Installation::MacApp("/Applications/PurplePen.app".into())
        );
        assert_eq!(detect(Path::new("/Users/u/purplepen-Rust/target/release/purple-pen"), None), Installation::Other);
    }

    /// A process that ends after `seconds`.
    #[cfg(unix)]
    fn short_process(seconds: &str) -> std::process::Child {
        std::process::Command::new("sleep").arg(seconds).spawn().unwrap()
    }

    #[cfg(unix)]
    fn folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("pp-installation-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[cfg(unix)]
    fn wait_for_file(file: &Path) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            file.exists()
        })
    }

    /// The AppImage is replaced at once, and the new one starts only after the program has closed.
    #[cfg(unix)]
    #[test]
    fn the_appimage_is_replaced_and_started_after_the_program() {
        let p = folder("appimage");
        let target = p.join("PurplePen.AppImage");
        std::fs::write(&target, "#!/bin/sh\necho velho > \"$(dirname \"$0\")/arrancou\"\n").unwrap();
        let downloaded = p.join("PurplePen-rs-0.3.0-x86_64.AppImage");
        std::fs::write(&downloaded, "#!/bin/sh\necho novo > \"$(dirname \"$0\")/arrancou\"\n").unwrap();
        let mut program = short_process("1");
        let pid = program.id();
        // Reaped as soon as it ends, as the real program is (a zombie would still answer `kill -0`).
        let reaper = std::thread::spawn(move || program.wait());
        let started = std::time::Instant::now();
        install_appimage(&downloaded, &target, &[pid]).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), std::fs::read(&downloaded).unwrap(), "replaced at once");
        let marker = p.join("arrancou");
        assert!(wait_for_file(&marker), "the new AppImage started");
        assert!(started.elapsed() >= std::time::Duration::from_millis(900), "only after the program closed");
        assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), "novo");
        let _ = reaper.join();
        let _ = std::fs::remove_dir_all(&p);
    }

    /// A folder that cannot be written: the error names the AppImage and nothing is left behind.
    #[cfg(unix)]
    #[test]
    fn an_appimage_that_cannot_be_replaced_is_an_error() {
        let p = folder("sem-escrita");
        let downloaded = p.join("novo.AppImage");
        std::fs::write(&downloaded, "x").unwrap();
        let target = p.join("nao-existe").join("PurplePen.AppImage");
        let result = install_appimage(&downloaded, &target, &[]);
        assert!(matches!(&result, Err(UpdateError::Io(m)) if m.contains("PurplePen.AppImage")), "{result:?}");
        let _ = std::fs::remove_dir_all(&p);
    }

    /// The script of the `.deb` with an elevating command given by the test (`PP_ENSAIO_DEB_ELEVAR`, for example
    /// `sudo -n` on the CI): installs `PP_ENSAIO_DEB` once the program has closed. Only with both variables.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_deb_is_installed_after_the_program() {
        let (Some(deb), Some(elevate)) = (std::env::var_os("PP_ENSAIO_DEB"), std::env::var_os("PP_ENSAIO_DEB_ELEVAR"))
        else {
            eprintln!("skipped: without PP_ENSAIO_DEB and PP_ENSAIO_DEB_ELEVAR");
            return;
        };
        let status = || {
            std::process::Command::new("dpkg-query")
                .args(["-W", "-f", "${Status} ${Version}", "purple-pen-rs"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        };
        let mut program = short_process("1");
        run_after_exit(DEB_SCRIPT, &[program.id()], &[deb.as_os_str(), elevate.as_os_str()]).unwrap();
        let _ = program.wait();
        let installed = (0..300).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            status().starts_with("install ok installed")
        });
        assert!(installed, "dpkg: {}", status());
    }

    /// The script of macOS on a copy of the `.app` (`PP_ENSAIO_APP`) and an image (`PP_ENSAIO_DMG`): the `.app` is
    /// replaced and opened. Only with both variables (the CI of macOS).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_app_is_replaced_and_opened_after_the_program() {
        let (Some(app), Some(dmg)) = (std::env::var_os("PP_ENSAIO_APP"), std::env::var_os("PP_ENSAIO_DMG")) else {
            eprintln!("skipped: without PP_ENSAIO_APP and PP_ENSAIO_DMG");
            return;
        };
        let app = PathBuf::from(app);
        let old_marker = app.join("Contents").join("velho.txt");
        std::fs::write(&old_marker, "velho").unwrap();
        let mut program = short_process("1");
        run_after_exit(MAC_SCRIPT, &[program.id()], &[dmg.as_os_str(), app.as_os_str()]).unwrap();
        let _ = program.wait();
        let replaced = (0..300).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            !old_marker.exists()
                && app.join("Contents/MacOS/purple-pen").exists()
                && !app.with_extension("app.old").exists()
        });
        assert!(replaced, "the .app was not replaced");
        let opened = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::process::Command::new("pgrep")
                .arg("-f")
                .arg(app.join("Contents/MacOS/purple-pen"))
                .status()
                .is_ok_and(|s| s.success())
        });
        let _ = std::process::Command::new("pkill").arg("-f").arg(app.join("Contents/MacOS")).status();
        assert!(opened, "the new .app was not opened");
    }
}
