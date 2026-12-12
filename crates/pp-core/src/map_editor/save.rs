//! Saving an edited map into its own file, with a dated backup of the original and an atomic replacement.

use pp_map::map::Map;
use pp_map::ocad::io::{self, MapFileFormat};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// An error of the save: the message says what failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSaveError(pub String);

impl std::fmt::Display for MapSaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MapSaveError {}

/// The date of today (UTC) as `YYYY-MM-DD`.
pub fn today() -> String {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Days to the civil date (the algorithm of Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The path of the backup of a map for a date: `Map.ocd` gives `Map.2026-12-12.ocd.bak`, and, when that file
/// already exists, `Map.2026-12-12-2.ocd.bak` and so on, so that no backup is ever overwritten.
pub fn backup_path(map_path: &Path, date: &str) -> PathBuf {
    let stem = map_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = map_path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dir = map_path.parent().unwrap_or_else(|| Path::new(""));
    let mut n = 1;
    loop {
        let suffix = if n == 1 { String::new() } else { format!("-{n}") };
        let candidate = dir.join(format!("{stem}.{date}{suffix}{ext}.bak"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Writes bytes into a file atomically: into a temporary file of the same directory, then renamed over it.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), MapSaveError> {
    let dir = path.parent().unwrap_or_else(|| Path::new(""));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = fs::write(&temp, bytes).and_then(|()| fs::rename(&temp, path));
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(MapSaveError(format!("{}: {e}", path.display())));
    }
    Ok(())
}

/// Saves a map into its own file, in the format it was read in (OCAD or Open Orienteering Mapper, encrypted if
/// the file was). The first save of a session (`backup_done` false) first copies the file to a dated backup and
/// sets `backup_done`; the backup made is returned.
pub fn save_map_with_backup(
    map: &Map,
    map_path: &Path,
    file_format: MapFileFormat,
    backup_done: &mut bool,
    date: &str,
) -> Result<Option<PathBuf>, MapSaveError> {
    let filename = map_path.to_string_lossy();
    let original = fs::read(map_path).map_err(|e| MapSaveError(format!("{}: {e}", map_path.display())))?;
    let bytes = if io::is_encrypted(&original) {
        io::write_to_bytes_encrypted(map, &filename, file_format)
    } else {
        io::write_to_bytes(map, &filename, file_format)
    }
    .map_err(|e| MapSaveError(e.to_string()))?;

    let mut backup = None;
    if !*backup_done {
        let path = backup_path(map_path, date);
        fs::write(&path, &original).map_err(|e| MapSaveError(format!("{}: {e}", path.display())))?;
        *backup_done = true;
        backup = Some(path);
    }
    write_atomically(map_path, &bytes)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_is_a_date() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
        assert_eq!(&d[4..5], "-");
    }

    #[test]
    fn backups_are_never_overwritten() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("pp-backup-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let map = dir.join("Mapa.ocd");
        let first = backup_path(&map, "2026-12-12");
        assert_eq!(first, dir.join("Mapa.2026-12-12.ocd.bak"));
        fs::write(&first, b"x")?;
        assert_eq!(backup_path(&map, "2026-12-12"), dir.join("Mapa.2026-12-12-2.ocd.bak"));

        write_atomically(&map, b"one")?;
        write_atomically(&map, b"two")?;
        assert_eq!(fs::read(&map)?, b"two");
        fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
