//! Editing the objects of the map from the controller (not in the C# Purple Pen): the session of
//! [`MapEditSession`], the mode that selects and moves objects ([`MapEditMode`]), and the routing of undo, redo,
//! delete and save to the map while a session is open. Every change gives the map display a fresh snapshot of the
//! edited map.

use super::modes::{MapDrawMode, MapEditMode};
use super::{Controller, ControllerError, ControllerResult, command_name_text};
use crate::event_db::MapType;
use crate::map_editor::nodes::EditPath;
use crate::map_editor::session::{DrawKind, DrawableSymbol, MapEditSession, ObjectOutline};
use pp_graphics::geometry::PointF;
use pp_map::sym_def::SymDefId;
use std::path::{Path, PathBuf};

/// What the map panel shows of the session.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapEditSummary {
    /// A session is open.
    pub editing: bool,
    /// The objects of the map can be edited: an OCAD or Open Orienteering Mapper map is open.
    pub can_edit: bool,
    /// The name of the map file.
    pub file_name: String,
    /// The map has changes that are not saved.
    pub dirty: bool,
    /// The selection mode is the current mode.
    pub selecting: bool,
    /// The selected objects, as «number name».
    pub selection: Vec<String>,
    /// The names of the change to undo and to redo.
    pub undo_name: Option<String>,
    /// See `undo_name`.
    pub redo_name: Option<String>,
    /// The symbols that objects can be drawn with.
    pub symbols: Vec<DrawableSymbol>,
    /// The object being drawn: its symbol, kind and number of points placed.
    pub drawing: Option<(SymDefId, DrawKind, usize)>,
    /// One line or area is selected, with this many nodes.
    pub selected_nodes: Option<usize>,
}

/// An error of the session as an error of the controller.
fn err(e: impl std::fmt::Display) -> ControllerError {
    ControllerError(e.to_string())
}

impl Controller {
    /// The objects of the map can be edited: the map is an OCAD or Open Orienteering Mapper file that exists.
    pub fn can_edit_map_objects(&mut self) -> bool {
        self.map_type() == MapType::OCAD && self.map_file_name().is_some_and(|f| Path::new(&f).is_file())
    }

    /// A session of editing the map is open.
    pub fn is_editing_map(&self) -> bool {
        self.map_edit.is_some()
    }

    /// The session, if one is open.
    pub fn map_edit_session(&self) -> Option<&MapEditSession> {
        self.map_edit.as_ref()
    }

    /// Opens a session on the map file (if none is open) and starts selecting objects.
    pub fn begin_map_editing(&mut self) -> ControllerResult<()> {
        if self.map_edit.is_none() {
            if !self.can_edit_map_objects() {
                return Err(ControllerError("The map is not an OCAD or OpenOrienteering Mapper file".to_string()));
            }
            let file = self.map_file_name().unwrap_or_default();
            let services = self.services().map.clone();
            self.map_edit = Some(MapEditSession::open(Path::new(&file), &services).map_err(err)?);
        }
        self.set_command_mode(Some(Box::new(MapEditMode::default())));
        self.force_change_update(false);
        Ok(())
    }

    /// Closes the session. The changes not saved are dropped and the map is read again from its file.
    pub fn end_map_editing(&mut self) {
        if self.map_edit.take().is_some() {
            if self.is_map_edit_mode() {
                self.default_command_mode();
            }
            if let Err(e) = self.doc.force_map_reload() {
                self.post_delayed_error_message(e.message());
            }
            self.force_change_update(false);
        }
    }

    /// The selection mode of the map is the current mode.
    pub fn is_map_edit_mode(&self) -> bool {
        self.modes.current.as_ref().is_some_and(|m| m.is_map_edit_mode())
    }

    /// Saves the edited map into its file; gives the backup made at the first save of the session. The map
    /// display keeps the edited map, and the change of the file is not taken for a change from outside.
    pub fn save_map_edits(&mut self) -> ControllerResult<Option<PathBuf>> {
        let Some(session) = self.map_edit.as_mut() else { return Ok(None) };
        let backup = session.save().map_err(err)?;
        let path = session.path().to_string_lossy().into_owned();
        self.map_file_last_write = super::last_write_time(&path);
        self.force_change_update(false);
        Ok(backup)
    }

    /// Gives the map display a snapshot of the edited map.
    fn publish_map_snapshot(&mut self) -> ControllerResult<()> {
        let Some(session) = self.map_edit.as_ref() else { return Ok(()) };
        let snapshot = session.snapshot().map_err(err)?;
        self.doc.map_display_mut().replace_map(snapshot);
        self.force_change_update(false);
        Ok(())
    }

    /// Runs a change on the session, then shows the edited map.
    fn change_map(&mut self, f: impl FnOnce(&mut MapEditSession) -> ControllerResult<()>) -> ControllerResult<()> {
        let Some(session) = self.map_edit.as_mut() else { return Ok(()) };
        f(session)?;
        self.publish_map_snapshot()
    }

    /// Moves the selected objects of the map.
    pub fn move_map_selection(&mut self, dx: f32, dy: f32) -> ControllerResult<()> {
        let name = command_name_text::MOVE_MAP_OBJECTS();
        self.change_map(|s| s.move_selection(dx, dy, name).map_err(err))
    }

    /// Deletes the selected objects of the map.
    pub fn delete_map_selection(&mut self) -> ControllerResult<()> {
        let name = command_name_text::DELETE_MAP_OBJECTS();
        self.change_map(|s| s.delete_selection(name).map_err(err))
    }

    /// Undoes the last change of the map.
    pub fn undo_map_edit(&mut self) -> ControllerResult<()> {
        self.change_map(|s| s.undo().map_err(err))
    }

    /// Redoes the last change of the map undone.
    pub fn redo_map_edit(&mut self) -> ControllerResult<()> {
        self.change_map(|s| s.redo().map_err(err))
    }

    /// Gives the selected line or area a new path (its nodes edited).
    pub fn set_map_selected_path(&mut self, path: &EditPath) -> ControllerResult<()> {
        let name = command_name_text::EDIT_MAP_NODES();
        self.change_map(|s| s.set_selected_path(path, name).map_err(err))
    }

    /// Adds an object of a symbol through points and selects it.
    pub fn add_map_object(&mut self, symdef: SymDefId, points: &[PointF]) -> ControllerResult<()> {
        let name = command_name_text::ADD_MAP_OBJECT();
        self.change_map(|s| s.add_object(symdef, points, name).map_err(err))
    }

    /// Starts drawing objects of a symbol; the session must be open.
    pub fn begin_map_drawing(&mut self, symdef: SymDefId) -> ControllerResult<()> {
        let Some(session) = self.map_edit.as_ref() else { return Ok(()) };
        let Some(symbol) = session.drawable_symbols().into_iter().find(|s| s.id == symdef) else { return Ok(()) };
        self.set_command_mode(Some(Box::new(MapDrawMode::new(symdef, symbol.kind))));
        self.force_change_update(false);
        Ok(())
    }

    /// Ends the object being drawn (it is added if it has enough points).
    pub fn finish_map_drawing(&mut self) {
        if let Some(mut mode) = self.modes.current.take() {
            mode.finish_map_drawing(self);
            self.modes.current = Some(mode);
        }
        self.force_change_update(false);
    }

    /// The outlines of the selected objects of the map.
    pub fn map_selection_outlines(&self) -> Vec<ObjectOutline> {
        self.map_edit.as_ref().map(MapEditSession::selection_outlines).unwrap_or_default()
    }

    /// The state of the session for the map panel.
    pub fn map_edit_summary(&mut self) -> MapEditSummary {
        let can_edit = self.can_edit_map_objects();
        let selecting = self.is_map_edit_mode();
        let drawing = self.modes.current.as_ref().and_then(|m| m.map_drawing());
        match &self.map_edit {
            None => MapEditSummary { can_edit, ..MapEditSummary::default() },
            Some(s) => MapEditSummary {
                editing: true,
                can_edit,
                file_name: s.path().file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                dirty: s.is_dirty(),
                selecting,
                selection: s.selection_names(),
                undo_name: s.undo_name(),
                redo_name: s.redo_name(),
                symbols: s.drawable_symbols(),
                drawing,
                selected_nodes: s.selected_path().map(|(_, p)| p.nodes.len()),
            },
        }
    }
}
