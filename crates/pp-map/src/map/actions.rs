//! The undo actions of the map (the `#region Undo actions` of `Map.cs`).
//!
//! Each action is data: the values before and after the change (or, for symbols, the symbol that is out of the
//! map), and it applies itself to the [`Map`] that [`UndoMgr`](super::undo::UndoMgr) passes in. The map runs the
//! actions with its undo manager taken out, so what they do is not recorded again, as in C# where
//! `RecordAction` ignores calls inside an undo or redo.
//!
//! Differences from C#:
//!
//! - one enum [`MapAction`] instead of the `ChangeMapAction<T>` classes;
//! - `Modify(from, to)` is `undo` (set the value from before) and `redo` (set the value from after); the
//!   `Debug.Assert` checks that the map has the value `from` are not made;
//! - adding or removing a symbol or a definition toggles it: a symbol that an action took out of the map is held
//!   by the action and put back by the next undo or redo, so it keeps its identity (the C# action holds the
//!   object and `RemoveSymbol` leaves it intact);
//! - `HideLayout` records [`MapAction::HideLayout`]; the C# code records `ChangeHideTemplatesAction` there, which
//!   undoes the wrong property (a bug of the original, not reproduced).

use super::undo::UndoableAction;
use super::{ColorMatrix, GpsReferenceInfo, Map, RealWorldCoords, TemplateInfo};
use crate::sym_def::SymDefHandle;
use crate::symbol::{Symbol, SymbolId};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::RectangleF;
use pp_graphics::sym_color::SymColor;

/// The values of a color at one time (the copy of a `SymColor` that `ChangeColorTableAction` keeps).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorSnapshot {
    /// The name.
    pub name: Option<String>,
    /// The OCAD number.
    pub ocad_id: i16,
    /// The CMYK value.
    pub cmyk: CmykColor,
    /// Whether the color overprints.
    pub overprint: bool,
}

impl ColorSnapshot {
    /// The values of a color of a normal layer.
    pub fn of(color: &SymColor) -> ColorSnapshot {
        ColorSnapshot {
            name: color.name().map(str::to_string),
            ocad_id: color.ocad_id(),
            cmyk: color.cmyk_color().unwrap_or_default(),
            overprint: color.overprint(),
        }
    }
}

/// One undoable change of a map.
pub(super) enum MapAction {
    /// `ChangeFileInformationAction`.
    FileInformation { before: Option<String>, after: Option<String> },
    /// `ChangeMapScaleAction`.
    MapScale { before: f32, after: f32 },
    /// `ChangePrintScaleAction`.
    PrintScale { before: f32, after: f32 },
    /// `ChangePrintAreaAction`.
    PrintArea { before: RectangleF, after: RectangleF },
    /// `ChangeTemplatesAction`.
    Templates { before: Option<Vec<TemplateInfo>>, after: Option<Vec<TemplateInfo>> },
    /// `ChangeHideTemplatesAction`.
    HideTemplates { before: bool, after: bool },
    /// `ChangeHideLayoutAction`.
    HideLayout { before: bool, after: bool },
    /// `ChangeGpsReferenceInfoAction`.
    GpsReferenceInfo { before: GpsReferenceInfo, after: GpsReferenceInfo },
    /// `ChangeMetricAction`.
    Metric { before: bool, after: bool },
    /// `ChangeRealWorldCoordsAction`.
    RealWorldCoords { before: RealWorldCoords, after: RealWorldCoords },
    /// `ChangeColorMatrixAction`.
    ColorMatrix { before: Option<ColorMatrix>, after: Option<ColorMatrix> },
    /// `ChangeColorTableAction`: `from` is `None` for an insertion, `to` is `None` for a removal.
    ColorTable { index: usize, from: Option<ColorSnapshot>, to: Option<ColorSnapshot> },
    /// `SymbolChangeAction`: a symbol (or hole) that is in the map, or out of it and held here.
    SymbolToggle { id: SymbolId, held: Option<Box<dyn Symbol>> },
    /// `SymdefChangeAction`: a definition that the map has, or not, depending on `in_map`.
    SymdefToggle { symdef: SymDefHandle, in_map: bool },
    /// `SymdefVisibleAction`.
    SymdefVisible { symdef: SymDefHandle, before: bool, after: bool },
}

impl MapAction {
    /// Applies the change that goes from the value after to the value before (`Undo`), or the reverse (`Redo`).
    fn apply(&mut self, map: &mut Map, undo: bool) {
        match self {
            MapAction::FileInformation { before, after } => {
                map.set_file_information(if undo { before.clone() } else { after.clone() });
            }
            MapAction::MapScale { before, after } => map.set_map_scale(if undo { *before } else { *after }),
            MapAction::PrintScale { before, after } => map.set_print_scale(if undo { *before } else { *after }),
            MapAction::PrintArea { before, after } => map.set_print_area(if undo { *before } else { *after }),
            MapAction::Templates { before, after } => {
                map.set_templates(if undo { before.clone() } else { after.clone() });
            }
            MapAction::HideTemplates { before, after } => map.set_hide_templates(if undo { *before } else { *after }),
            MapAction::HideLayout { before, after } => map.set_hide_layout(if undo { *before } else { *after }),
            MapAction::GpsReferenceInfo { before, after } => {
                map.set_gps_reference_info(if undo { before.clone() } else { after.clone() });
            }
            MapAction::Metric { before, after } => map.set_use_euclidean_metric(if undo { *before } else { *after }),
            MapAction::RealWorldCoords { before, after } => {
                map.set_real_world_coords(if undo { before.clone() } else { after.clone() });
            }
            MapAction::ColorMatrix { before, after } => {
                map.set_color_matrix(if undo { before.clone() } else { after.clone() });
            }
            MapAction::ColorTable { index, from, to } => {
                let (from, to) = if undo { (&*to, &*from) } else { (&*from, &*to) };
                let result = match (from, to) {
                    // Inserting at index.
                    (None, Some(to)) => map
                        .add_color_at_index(
                            *index,
                            to.name.clone(),
                            to.ocad_id,
                            to.cmyk.cyan,
                            to.cmyk.magenta,
                            to.cmyk.yellow,
                            to.cmyk.black,
                            to.overprint,
                        )
                        .map(|_| ()),
                    // Deleting at index.
                    (Some(_), None) => map.remove_color_at_index(*index).map(|_| ()),
                    // Changing the color.
                    (Some(_), Some(to)) => map.change_color_at_index(
                        *index,
                        to.name.clone(),
                        to.ocad_id,
                        to.cmyk.cyan,
                        to.cmyk.magenta,
                        to.cmyk.yellow,
                        to.cmyk.black,
                        to.overprint,
                    ),
                    (None, None) => Ok(()),
                };
                debug_assert!(result.is_ok(), "The color table does not match the undo action");
            }
            MapAction::SymbolToggle { id, held } => match held.take() {
                // The symbol is out of the map: put it back.
                Some(symbol) => {
                    let result = map.add_symbol(symbol);
                    debug_assert!(result.is_ok(), "The symbol cannot be put back in the map");
                }
                // The symbol is in the map: take it out and hold it.
                None => {
                    *held = map.remove_symbol(*id).ok().flatten();
                    debug_assert!(held.is_some(), "The symbol is not in the map");
                }
            },
            MapAction::SymdefToggle { symdef, in_map } => {
                let result = if *in_map { map.remove_symdef(symdef) } else { map.add_symdef(symdef.clone()) };
                debug_assert!(result.is_ok(), "The definition does not match the undo action");
                *in_map = !*in_map;
            }
            MapAction::SymdefVisible { symdef, before, after } => {
                map.set_symdef_visible(symdef, if undo { *before } else { *after });
            }
        }
    }
}

impl UndoableAction<Map> for MapAction {
    /// Undoes the change.
    fn undo(&mut self, target: &mut Map) {
        self.apply(target, true);
    }

    /// Redoes the change.
    fn redo(&mut self, target: &mut Map) {
        self.apply(target, false);
    }
}
