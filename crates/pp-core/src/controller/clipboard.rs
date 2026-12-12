//! Copying, pasting and duplicating the items of the event (not in the C# Purple Pen): lines, rectangles, ellipses,
//! texts, images and the other specials. The copy keeps everything of the item (color, width, text, image, the
//! courses it shows in); each paste is one command that adds the copy a little to the right of and below the
//! previous one, and selects it. The descriptions are not copied, as there is one per course.

use super::{Controller, ControllerResult, command_name_text};
use crate::event_db::{Special, SpecialKind};
use crate::geometry::PointF;
use crate::selection_info::SelectionKind;

/// The offset of each paste, in millimeters on the map.
pub const PASTE_OFFSET: f32 = 3.0;

/// The undo cookie of a paste.
const PASTE_COOKIE: i32 = 9301;

/// The copied item and the number of times it was pasted.
#[derive(Debug, Clone)]
pub struct Clipboard {
    /// The item, as it was when copied.
    pub special: Special,
    /// The pastes since the copy.
    pub pastes: u32,
}

impl Controller {
    /// The selected item can be copied: a special, other than descriptions, in the default mode.
    pub fn can_copy_selection(&mut self) -> ControllerResult<bool> {
        if !self.is_default_mode() {
            return Ok(false);
        }
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Special {
            return Ok(false);
        }
        Ok(self.event_db().get_special(selection.selected_special)?.kind != SpecialKind::Descriptions)
    }

    /// Copies the selected item; false when there is nothing to copy.
    pub fn copy_selection(&mut self) -> ControllerResult<bool> {
        if !self.can_copy_selection()? {
            return Ok(false);
        }
        let id = self.selection()?.selected_special;
        let special = (*self.event_db().get_special(id)?).clone();
        self.clipboard = Some(Clipboard { special, pastes: 0 });
        Ok(true)
    }

    /// An item has been copied and an event is open.
    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }

    /// Adds a copy of the copied item, moved a little further at each paste, shown in the active course, and
    /// selects it.
    pub fn paste(&mut self) -> ControllerResult<()> {
        let Some(clipboard) = self.clipboard.as_mut() else { return Ok(()) };
        clipboard.pastes += 1;
        let offset = PASTE_OFFSET * clipboard.pastes as f32;
        let mut special = clipboard.special.clone();
        special.locations = special.locations.iter().map(|p| PointF::new(p.x + offset, p.y - offset)).collect();

        // The copy shows in the active course, even if the original does not.
        let active = self.selection()?.active_course_designator;
        if !special.all_courses && !active.is_all_controls() {
            let courses = special.courses.get_or_insert_with(Vec::new);
            if !courses.iter().any(|c| c.course_id() == active.course_id()) {
                courses.push(active.with_all_parts());
            }
        }

        self.cancel_mode();
        let id = self.command(PASTE_COOKIE, command_name_text::PASTE(), |db| Ok(db.add_special(&special)?))?;
        self.selection_mgr().select_special(id)?;
        Ok(())
    }

    /// Copies the selected item and pastes it at once (the clipboard keeps the copy).
    pub fn duplicate_selection(&mut self) -> ControllerResult<()> {
        if self.copy_selection()? {
            self.paste()?;
        }
        Ok(())
    }
}
