//! `EventDBSaveTests.cs` (PurplePenViewModels.Tests): saving an event file replaces the file only by a complete
//! new version, and a failed save leaves neither a damaged file nor a temporary file.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)] // the literals of the C# tests

mod common;

use common::{file_names, new_temp_folder};
use pp_core::event_db::{EventDB, EventDbError};
use pp_core::undo::UndoMgr;

/// The folder of a test, removed at the end (`TearDown`).
struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `SaveCreatesFileWithoutLeavingTemporaryFile`.
#[test]
fn save_creates_file_without_leaving_temporary_file() {
    let folder = Folder(new_temp_folder("PurplePenSaveTests"));
    let mut event_db = EventDB::new(UndoMgr::new(10));
    let path = folder.0.join("event.ppen");

    event_db.save(&path.to_string_lossy()).unwrap();

    assert!(path.exists());
    assert!(std::fs::read_to_string(&path).unwrap().contains("<course-scribe-event"));
    assert_eq!(file_names(&folder.0), vec!["event.ppen".to_string()]);
}

/// `SaveReplacesExistingFile`.
#[test]
fn save_replaces_existing_file() {
    let folder = Folder(new_temp_folder("PurplePenSaveTests"));
    let mut event_db = EventDB::new(UndoMgr::new(10));
    let path = folder.0.join("event.ppen");
    std::fs::write(&path, "old contents that are not an event file").unwrap();

    event_db.save(&path.to_string_lossy()).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("old contents"));
    assert!(text.contains("<course-scribe-event"));
    assert_eq!(file_names(&folder.0), vec!["event.ppen".to_string()]);
}

/// `FailedSaveThrowsAndLeavesNoFiles`: the folder does not exist (C#: `DirectoryNotFoundException`).
#[test]
fn failed_save_throws_and_leaves_no_files() {
    let folder = Folder(new_temp_folder("PurplePenSaveTests"));
    let mut event_db = EventDB::new(UndoMgr::new(10));
    let path = folder.0.join("missing").join("event.ppen");

    let result = event_db.save(&path.to_string_lossy());
    assert!(matches!(&result, Err(EventDbError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound), "{result:?}");

    assert!(std::fs::read_dir(&folder.0).unwrap().next().is_none());
}
