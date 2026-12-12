//! The editor of the map (not in the C# Purple Pen). This first part saves an edited map back into its own file:
//! before the first save of a session the file is copied to a dated backup next to it, and the new content is
//! written to a temporary file that then replaces the map in one step, so that a failure never leaves a half
//! written map. The crop of the map, which never changes the map file, is in [`crate::event_db::map_crop`].

pub mod nodes;
pub mod save;
pub mod session;
