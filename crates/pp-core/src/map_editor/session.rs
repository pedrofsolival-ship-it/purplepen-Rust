//! A session of editing the objects of an OCAD or Open Orienteering Mapper map. The session reads its own copy of the
//! map file and keeps every change in the undo manager of that map, without a practical limit. The map display never
//! shares this copy: after each change it gets a fresh snapshot ([`MapEditSession::snapshot`]), written and read
//! back, so that drawing on other threads is never blocked. Saving writes the copy into the map file, with a dated
//! backup of the file at the first save ([`super::save`]).

use super::nodes::EditPath;
use super::save::{MapSaveError, save_map_with_backup, today};
use crate::map_display::MapServices;
use pp_graphics::geometry::{Matrix, PointF, RectangleF};
use pp_map::map::undo::UndoMgr;
use pp_map::map::{FileLoader, Map};
use pp_map::ocad::io::{self, MapFileFormat};
use pp_map::render_options::MapHitTestOptions;
use pp_map::sym_def::SymDefHandle;
/// The identity of a symbol definition of the map.
pub use pp_map::sym_def::SymDefId;
use pp_map::sym_path::{SymPath, SymPathWithHoles};
use pp_map::symbol::{AreaSymbol, LineLikeSymbol, LineSymbol, PointSymbol, Symbol, SymbolId};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The number of commands the undo manager keeps: no practical limit.
const UNDO_COMMANDS: usize = 100_000;

/// The outline of an object, to highlight it: its points, and whether the outline is closed.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectOutline {
    /// The points, in map coordinates.
    pub points: Vec<PointF>,
    /// The last point joins the first one.
    pub closed: bool,
}

/// The kinds of objects that can be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawKind {
    /// A point symbol, placed with one click.
    Point,
    /// A line, drawn point by point.
    Line,
    /// An area, drawn point by point and closed.
    Area,
}

/// A symbol of the map that objects can be drawn with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawableSymbol {
    /// The identity of the definition.
    pub id: SymDefId,
    /// The symbol number, such as «403.0».
    pub number: String,
    /// The name, such as «Rough open land».
    pub name: String,
    /// The kind of objects it draws.
    pub kind: DrawKind,
}

/// An editing session of the objects of a map.
pub struct MapEditSession {
    /// The copy of the map being edited, with its undo manager.
    map: Map,
    /// The map file.
    path: PathBuf,
    /// The format of the map file, kept when saving.
    format: MapFileFormat,
    /// The loader of the files the map refers to (its templates), for the snapshots.
    file_loader: Arc<dyn FileLoader>,
    /// The backup of the map file was made in this session.
    backup_done: bool,
    /// The selected objects.
    selection: Vec<SymbolId>,
}

impl std::fmt::Debug for MapEditSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapEditSession")
            .field("path", &self.path)
            .field("selection", &self.selection)
            .finish_non_exhaustive()
    }
}

impl MapEditSession {
    /// Opens a session on a map file.
    pub fn open(path: &Path, services: &MapServices) -> Result<MapEditSession, MapSaveError> {
        let directory = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let file_loader = services.file_loader_provider.get_file_loader_for_directory(&directory);
        let mut map = Map::with_file_loader(Arc::clone(&services.text_metrics), Some(Arc::clone(&file_loader)));
        let format = io::read_file(&path.to_string_lossy(), &mut map).map_err(|e| MapSaveError(e.message))?;
        map.set_undo_mgr(Some(UndoMgr::new(UNDO_COMMANDS)));
        Ok(MapEditSession {
            map,
            path: path.to_path_buf(),
            format,
            file_loader,
            backup_done: false,
            selection: Vec::new(),
        })
    }

    /// The map file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The map being edited.
    pub fn map(&self) -> &Map {
        &self.map
    }

    /// A copy of the map for drawing, written and read back.
    pub fn snapshot(&self) -> Result<Map, MapSaveError> {
        let filename = self.path.to_string_lossy();
        let bytes = io::write_to_bytes(&self.map, &filename, self.format).map_err(|e| MapSaveError(e.message))?;
        let mut copy =
            Map::with_file_loader(Arc::clone(self.map.text_metrics_provider()), Some(Arc::clone(&self.file_loader)));
        io::read_file_bytes(&bytes, &filename, &mut copy).map_err(|e| MapSaveError(e.message))?;
        Ok(copy)
    }

    /// The map has changes that are not saved.
    pub fn is_dirty(&self) -> bool {
        self.map.undo_mgr().is_some_and(UndoMgr::is_dirty)
    }

    /// Saves the map into its file (a dated backup of the file is made at the first save of the session); gives the
    /// backup made, if any.
    pub fn save(&mut self) -> Result<Option<PathBuf>, MapSaveError> {
        let backup = save_map_with_backup(&self.map, &self.path, self.format, &mut self.backup_done, &today())?;
        if let Some(mgr) = self.map.undo_mgr_mut() {
            mgr.mark_clean().map_err(|e| MapSaveError(e.to_string()))?;
        }
        Ok(backup)
    }

    // ---- Selection ----

    /// The object nearest to a point within a distance, among the visible ones.
    pub fn hit_test(&self, point: PointF, distance: f32) -> Option<SymbolId> {
        let hits = self.map.hit_test(point, distance, &MapHitTestOptions::default())?;
        hits.first().map(|hit| hit.symbol.id())
    }

    /// The selected objects.
    pub fn selection(&self) -> &[SymbolId] {
        &self.selection
    }

    /// Selects objects; `add` adds them to the selection (or removes those already selected).
    pub fn select(&mut self, ids: &[SymbolId], add: bool) {
        if !add {
            self.selection.clear();
        }
        for id in ids {
            if let Some(i) = self.selection.iter().position(|s| s == id) {
                if add {
                    self.selection.remove(i);
                }
            } else {
                self.selection.push(*id);
            }
        }
    }

    /// Clears the selection.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// An object of the map.
    fn object(&self, id: SymbolId) -> Option<&dyn Symbol> {
        self.map.all_symbols().iter().find(|s| s.id() == id).map(AsRef::as_ref)
    }

    /// Drops from the selection the objects no longer in the map (after an undo, for example).
    fn prune_selection(&mut self) {
        let ids: Vec<SymbolId> = self.map.all_symbols().iter().map(|s| s.id()).collect();
        self.selection.retain(|id| ids.contains(id));
    }

    /// The outlines of the selected objects: the path of a line, the outer boundary of an area, a small square
    /// around a point, the bounding box of the others.
    pub fn selection_outlines(&self) -> Vec<ObjectOutline> {
        self.selection.iter().filter_map(|id| self.object(*id)).map(outline_of).collect()
    }

    /// The bounding box of the selected objects.
    pub fn selection_bounds(&self) -> Option<RectangleF> {
        self.selection.iter().filter_map(|id| self.object(*id)).map(Symbol::bounding_box).reduce(RectangleF::union)
    }

    /// The selected objects as «symbol number name», one per object, for the panel.
    pub fn selection_names(&self) -> Vec<String> {
        self.selection
            .iter()
            .filter_map(|id| self.object(*id))
            .map(|s| {
                let def = s.definition();
                let base = def.sym_def().base();
                format!("{} {}", base.symbol_id(), base.name())
            })
            .collect()
    }

    // ---- Changes ----

    /// Replaces the selected objects by new ones made from each of them, as one undoable command, and selects the
    /// new objects. An object that cannot be made again is left as it is.
    fn replace_selection(
        &mut self,
        command: &str,
        make: impl Fn(&dyn Symbol) -> Option<Box<dyn Symbol>>,
    ) -> Result<(), MapSaveError> {
        let replacements: Vec<(SymbolId, Box<dyn Symbol>)> = self
            .selection
            .iter()
            .filter_map(|id| self.object(*id).and_then(|s| make(s).map(|new| (*id, new))))
            .collect();
        if replacements.is_empty() {
            return Ok(());
        }
        let mut new_selection = Vec::new();
        {
            let mut w = self.map.undoable_write(command);
            for (old, new) in replacements {
                w.remove_symbol(old).map_err(|e| MapSaveError(e.to_string()))?;
                new_selection.push(w.add_symbol(new).map_err(|e| MapSaveError(e.to_string()))?);
            }
        }
        self.selection = new_selection;
        Ok(())
    }

    /// Moves the selected objects by an offset in map coordinates, as one undoable command.
    pub fn move_selection(&mut self, dx: f32, dy: f32, command: &str) -> Result<(), MapSaveError> {
        if dx == 0.0 && dy == 0.0 {
            return Ok(());
        }
        let mut transform = Matrix::new();
        transform.translate(dx, dy);
        self.replace_selection(command, |s| s.clone_detached_with_transform(&transform).ok())
    }

    /// Deletes the selected objects, as one undoable command.
    pub fn delete_selection(&mut self, command: &str) -> Result<(), MapSaveError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        {
            let mut w = self.map.undoable_write(command);
            for id in &self.selection {
                w.remove_symbol(*id).map_err(|e| MapSaveError(e.to_string()))?;
            }
        }
        self.selection.clear();
        Ok(())
    }

    // ---- Nodes ----

    /// The path of the selected object, when exactly one line or area is selected, with its identity.
    pub fn selected_path(&self) -> Option<(SymbolId, EditPath)> {
        let [id] = self.selection.as_slice() else { return None };
        let symbol = self.object(*id)?;
        let any = symbol.as_any()?;
        if let Some(line) = any.downcast_ref::<LineSymbol>() {
            return Some((*id, EditPath::from_sym_path(line.path(), false)));
        }
        if any.downcast_ref::<AreaSymbol>().is_some() {
            let area = symbol.as_area_like()?;
            return Some((*id, EditPath::from_sym_path(area.area_base().main_path(), true)));
        }
        None
    }

    /// Gives the selected line or area a new path, as one undoable command (the holes of an area are kept).
    pub fn set_selected_path(&mut self, path: &EditPath, command: &str) -> Result<(), MapSaveError> {
        let Some(new_path) = path.to_sym_path() else { return Ok(()) };
        self.replace_selection(command, |symbol| {
            let any = symbol.as_any()?;
            if let Some(line) = any.downcast_ref::<LineSymbol>() {
                // The start/stop flags (of double lines) stay only when the points are the same in number.
                let old = line.path();
                let path = match old.start_stop_flags() {
                    Some(flags) if old.points().len() == new_path.points().len() => {
                        SymPath::with_flags(new_path.points(), new_path.point_kinds(), Some(flags)).ok()?
                    }
                    _ => new_path.clone(),
                };
                let new: Box<dyn Symbol> = line.clone_detached_with_path(&path);
                return Some(new);
            }
            if any.downcast_ref::<AreaSymbol>().is_some() {
                let area = symbol.as_area_like()?;
                let holes = area.area_base().path().holes().map(<[SymPath]>::to_vec);
                let new: Box<dyn Symbol> =
                    area.clone_detached_with_path(&SymPathWithHoles::new(new_path.clone(), holes));
                return Some(new);
            }
            None
        })
    }

    // ---- Drawing ----

    /// The symbols of the map that points, lines and areas can be drawn with, in the order of the map.
    pub fn drawable_symbols(&self) -> Vec<DrawableSymbol> {
        self.map
            .all_symdefs()
            .iter()
            .filter_map(|handle| {
                let kind = match handle {
                    SymDefHandle::Point(_) => DrawKind::Point,
                    SymDefHandle::Line(_) => DrawKind::Line,
                    SymDefHandle::Area(_) => DrawKind::Area,
                    _ => return None,
                };
                let base = handle.sym_def().base();
                Some(DrawableSymbol {
                    id: base.id(),
                    number: base.symbol_id().to_string(),
                    name: base.name().to_string(),
                    kind,
                })
            })
            .collect()
    }

    /// Adds an object of a symbol through points (one point for a point symbol; an area is closed), as one
    /// undoable command, and selects it.
    pub fn add_object(&mut self, symdef: SymDefId, points: &[PointF], command: &str) -> Result<(), MapSaveError> {
        let handle = self
            .map
            .all_symdefs()
            .iter()
            .find(|h| h.sym_def().base().id() == symdef)
            .cloned()
            .ok_or_else(|| MapSaveError("The symbol is not in the map".to_string()))?;
        let bad = |e: pp_graphics::errors::MapUsageException| MapSaveError(e.to_string());
        let object: Box<dyn Symbol> = match handle {
            SymDefHandle::Point(def) => {
                let location = *points.first().ok_or_else(|| MapSaveError("No point".to_string()))?;
                Box::new(PointSymbol::new(def, location, 0.0, None))
            }
            SymDefHandle::Line(def) => Box::new(LineSymbol::new(def, SymPath::new(points).map_err(bad)?)),
            SymDefHandle::Area(def) => {
                if points.len() < 3 {
                    return Err(MapSaveError("An area needs three points".to_string()));
                }
                let mut closed = points.to_vec();
                if closed.first() != closed.last() {
                    closed.push(points[0]);
                }
                let path = SymPathWithHoles::new(SymPath::new(&closed).map_err(bad)?, None);
                Box::new(AreaSymbol::new(def, path, 0.0, PointF::default()))
            }
            _ => return Err(MapSaveError("Objects cannot be drawn with this symbol".to_string())),
        };
        let id = self.map.undoable_write(command).add_symbol(object).map_err(|e| MapSaveError(e.to_string()))?;
        self.selection = vec![id];
        Ok(())
    }

    // ---- Undo ----

    /// There is a change to undo.
    pub fn can_undo(&self) -> bool {
        self.map.undo_mgr().is_some_and(UndoMgr::can_undo)
    }

    /// There is a change to redo.
    pub fn can_redo(&self) -> bool {
        self.map.undo_mgr().is_some_and(UndoMgr::can_redo)
    }

    /// The name of the change to undo.
    pub fn undo_name(&self) -> Option<String> {
        self.map.undo_mgr().filter(|m| m.can_undo()).and_then(|m| m.undo_name().ok())
    }

    /// The name of the change to redo.
    pub fn redo_name(&self) -> Option<String> {
        self.map.undo_mgr().filter(|m| m.can_redo()).and_then(|m| m.redo_name().ok())
    }

    /// Undoes the last change.
    pub fn undo(&mut self) -> Result<(), MapSaveError> {
        self.map.undo().map_err(|e| MapSaveError(e.to_string()))?;
        self.prune_selection();
        Ok(())
    }

    /// Redoes the last change undone.
    pub fn redo(&mut self) -> Result<(), MapSaveError> {
        self.map.redo().map_err(|e| MapSaveError(e.to_string()))?;
        self.prune_selection();
        Ok(())
    }
}

/// The outline of an object.
fn outline_of(symbol: &dyn Symbol) -> ObjectOutline {
    if let Some(any) = symbol.as_any() {
        if let Some(line) = any.downcast_ref::<LineSymbol>() {
            return ObjectOutline { points: line.path().flattened_points().to_vec(), closed: false };
        }
        if any.downcast_ref::<AreaSymbol>().is_some()
            && let Some(area) = symbol.as_area_like()
        {
            let mut points = area.area_base().main_path().flattened_points().to_vec();
            points.pop();
            return ObjectOutline { points, closed: true };
        }
        if let Some(point) = any.downcast_ref::<PointSymbol>() {
            let p = point.location();
            let r = 1.0;
            return ObjectOutline {
                points: vec![
                    PointF::new(p.x - r, p.y - r),
                    PointF::new(p.x + r, p.y - r),
                    PointF::new(p.x + r, p.y + r),
                    PointF::new(p.x - r, p.y + r),
                ],
                closed: true,
            };
        }
    }
    let b = symbol.bounding_box();
    ObjectOutline {
        points: vec![
            PointF::new(b.left(), b.top()),
            PointF::new(b.right(), b.top()),
            PointF::new(b.right(), b.bottom()),
            PointF::new(b.left(), b.bottom()),
        ],
        closed: true,
    }
}
