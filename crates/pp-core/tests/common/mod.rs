//! Helpers shared by the ported C# tests: the test data folder, a fresh temporary folder, the order-free
//! comparison of `TestUtil.TestEnumerableAnyOrder`, and the newline normalisation used for XML text.
//!
//! Not every test file uses every helper, so unused items are allowed here.

#![allow(dead_code)]

use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The folder of the test data (`TestUtil.GetTestFileDirectory()`): `reference/corpus-fase2/TestFiles` (not included),
/// reached from the crate folder of `pp-core`. Read only; the tests never write here.
fn test_file_directory() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let relative = manifest.join("../../reference/corpus-fase2/TestFiles");
    let canonical = fs::canonicalize(&relative).expect("the test data folder must exist");
    let text = canonical.to_string_lossy().into_owned();
    // Windows canonical paths carry the verbatim prefix; it is not part of the path.
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// The absolute path of a test data file (`TestUtil.GetTestFile`). Backslashes in the name are path separators,
/// as in the C# names such as `undo\simple1.ocd`.
pub fn test_file(name: &str) -> PathBuf {
    let mut path = test_file_directory();
    for part in name.split(['\\', '/']) {
        path.push(part);
    }
    path
}

/// The absolute path of a test data file as text, for APIs that take a file name.
pub fn test_file_str(name: &str) -> String {
    test_file(name).to_string_lossy().into_owned()
}

/// A fresh folder under the system temporary folder (not under the test data), removed when dropped. Tests that
/// write files write only here.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Creates an empty folder whose name contains `label`, the process id, the time and a per-process sequence
    /// number. The sequence number keeps two tests of the same binary, started in parallel within the clock
    /// resolution, from sharing (and then deleting) one folder.
    pub fn new(label: &str) -> TempDir {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before 1970").as_nanos();
        let path =
            std::env::temp_dir().join(format!("pp-core-tests-{label}-{}-{nanos}-{sequence}", std::process::id()));
        fs::create_dir_all(&path).expect("could not create the temporary folder");
        TempDir { path }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    /// Removes the folder and everything in it. A failure here is not a test failure.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Asserts that `actual` holds exactly the items of `expected`, with the same counts, in any order
/// (`TestUtil.TestEnumerableAnyOrder`). Each item matches one expected item that has not matched yet.
pub fn assert_any_order<T: PartialEq + Debug>(actual: Vec<T>, expected: Vec<T>) {
    assert_eq!(actual.len(), expected.len(), "the number of items differs");
    let mut found = vec![false; expected.len()];
    for item in &actual {
        let index = expected
            .iter()
            .enumerate()
            .position(|(i, candidate)| !found[i] && candidate == item)
            .unwrap_or_else(|| panic!("unexpected item {item:?}"));
        found[index] = true;
    }
}

/// Replaces each CRLF by LF. The C# expected texts of the XML tests are CRLF on Windows; the Rust writer uses
/// CRLF too, so both sides are compared with LF.
pub fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// A file of the C# test data folders that the phase 2 corpus does not copy (`descformatter`, `textifier`,
/// `desclocalize`): `reference/csharp/TestFiles` (not included), read only (`TestUtil.GetTestFile`).
pub fn completo_test_file(name: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let relative = manifest.join("../../reference/csharp/TestFiles");
    let canonical = fs::canonicalize(&relative).expect("the C# test data folder must exist");
    let text = canonical.to_string_lossy().into_owned();
    let mut path = PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text));
    for part in name.split(['\\', '/']) {
        path.push(part);
    }
    path
}

/// [`completo_test_file`] as text, for APIs that take a file name.
pub fn completo_test_file_str(name: &str) -> String {
    completo_test_file(name).to_string_lossy().into_owned()
}
