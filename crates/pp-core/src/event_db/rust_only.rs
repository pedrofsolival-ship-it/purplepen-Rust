//! The data of an event that the C# Purple Pen does not know (new in Rust): it ignores them when it reads the file, and
//! they are lost when it saves it. To protect them, each time an event with such data is saved, a copy of the file is
//! kept beside it, `<name> (Rust).ppen`; an event that comes back without them still has the copy.

use super::{EventDB, Special};
use crate::misc_text;
use std::path::{Path, PathBuf};

/// How many of each kind of these data an event has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RustOnlyData {
    /// The route choices of the legs.
    pub routes: usize,
    /// The crops of the map, of the event, the courses and the parts.
    pub crops: usize,
    /// The settings of the terrain model are set.
    pub terrain: bool,
    /// The turned texts, images, rectangles and ellipses.
    pub turned: usize,
}

impl RustOnlyData {
    /// The data of an event.
    pub fn of(event_db: &EventDB) -> RustOnlyData {
        let event = event_db.get_event();
        let is_turned = |s: &Special| s.kind.can_turn() && s.orientation != 0.0;
        RustOnlyData {
            routes: event_db.all_legs().iter().filter_map(|l| l.routes.as_ref()).map(Vec::len).sum(),
            crops: usize::from(event.map_crop.is_some())
                + event_db
                    .all_courses()
                    .iter()
                    .map(|c| usize::from(c.map_crop.is_some()) + c.part_map_crops.len())
                    .sum::<usize>(),
            terrain: event.contour_interval > 0.0 || event.terrain_roles.is_some(),
            turned: event_db.all_specials().iter().filter(|s| is_turned(s)).count(),
        }
    }

    /// There are none.
    pub fn is_empty(&self) -> bool {
        *self == RustOnlyData::default()
    }

    /// The list for a message, in the language of the program.
    pub fn describe(&self) -> String {
        let count = |text: &str, n: usize| (n > 0).then(|| text.replace("{0}", &n.to_string()));
        [
            count(misc_text::RUST_ONLY_DATA_ROUTES(), self.routes),
            count(misc_text::RUST_ONLY_DATA_CROPS(), self.crops),
            self.terrain.then(|| misc_text::RUST_ONLY_DATA_TERRAIN().to_string()),
            count(misc_text::RUST_ONLY_DATA_TURNED(), self.turned),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// The end of the name of a copy.
const MARK: &str = " (Rust)";

/// The copy of an event file: `<name> (Rust).ppen` in the same folder; `None` for a file that is itself a copy.
pub fn copy_path(event_file: &Path) -> Option<PathBuf> {
    let stem = event_file.file_stem()?.to_str()?;
    if stem.ends_with(MARK) {
        return None;
    }
    Some(event_file.with_file_name(format!("{stem}{MARK}.ppen")))
}

/// Puts the copy of an event that lost the data under a name of its own (`<name> (Rust 2).ppen`, and so on), so that
/// the next saving does not replace it. The new name, or the old one if it cannot be changed; `None` without a copy.
pub fn set_copy_aside(event_file: &Path) -> Option<PathBuf> {
    let copy = copy_path(event_file).filter(|c| c.is_file())?;
    let stem = event_file.file_stem()?.to_str()?;
    let free = (2..1000).map(|n| event_file.with_file_name(format!("{stem} (Rust {n}).ppen"))).find(|p| !p.exists())?;
    Some(if std::fs::rename(&copy, &free).is_ok() { free } else { copy })
}
