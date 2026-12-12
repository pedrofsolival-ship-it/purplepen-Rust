//! The texts of `StatusBarText.resx` (neutral language, English): the status line texts of the command modes
//! (phase 5, batch 5.2b). The translations are not ported in this phase; the three sample entries of the resource
//! template (`Name1`, `Bitmap1`, `Icon1`) are left out.

#![allow(non_snake_case)]

/// `DefaultStatus`.
pub fn DEFAULT_STATUS() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DefaultStatus",
        "Left mouse button: select object;   Right mouse button: move map;   Scroll wheel: zoom in/out",
    )
}
/// `DefaultRectangle`.
pub fn DEFAULT_RECTANGLE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DefaultRectangle",
        "Left mouse button: move/size rectangle;   Right mouse button: move map;   Scroll wheel: zoom in/out",
    )
}
/// `DragObject`.
pub fn DRAG_OBJECT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DragObject",
        "Hold down left mouse button and drag to move selected object",
    )
}
/// `DragCorner`.
pub fn DRAG_CORNER() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DragCorner",
        "Hold down left mouse button and drag corner point to move it",
    )
}
/// `DraggingObject`.
pub fn DRAGGING_OBJECT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DraggingObject",
        "Move object to desired location and release mouse button",
    )
}
/// `DraggingCorner`.
pub fn DRAGGING_CORNER() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DraggingCorner",
        "Move corner point to desired location and release mouse button",
    )
}
/// `AddingControl`.
pub fn ADDING_CONTROL() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingControl", "Click left mouse button to place new control")
}
/// `AddingExistingControl`.
pub fn ADDING_EXISTING_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingControl",
        "Click left mouse button to add existing control \"{0}\" to course",
    )
}
/// `AddingStart`.
pub fn ADDING_START() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingStart", "Click left mouse button to place new start")
}
/// `AddingExistingStart`.
pub fn ADDING_EXISTING_START() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingStart",
        "Click left mouse button to add existing start to course",
    )
}
/// `AddingFinish`.
pub fn ADDING_FINISH() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingFinish", "Click left mouse button to place new finish")
}
/// `AddingExistingFinish`.
pub fn ADDING_EXISTING_FINISH() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingFinish",
        "Click left mouse button to add existing finish to course",
    )
}
/// `AddingCrossingPoint`.
pub fn ADDING_CROSSING_POINT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingCrossingPoint",
        "Click left mouse button to place new mandatory crossing point",
    )
}
/// `AddingExistingCrossingPoint`.
pub fn ADDING_EXISTING_CROSSING_POINT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingCrossingPoint",
        "Click left mouse button to add existing mandatory crossing point to course",
    )
}
/// `AddingObject`.
pub fn ADDING_OBJECT() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingObject", "Click left mouse button to place new object")
}
/// `AddingLegRoute`.
pub fn ADDING_LEG_ROUTE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingLegRoute",
        "Click to add a point to the route; double-click the mouse wheel to save it. Esc cancels.",
    )
}
/// `SelectingRouteChoice`.
pub fn SELECTING_ROUTE_CHOICE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "SelectingRouteChoice",
        "Click a route choice line to select it. Drag a point to move it or to add one; right-click a point to delete it; Delete removes the route. Esc ends.",
    )
}
/// `SelectedRouteChoice`: {0} route number, {1} number of routes, {2} length, {3} best route length, {4} leg line
/// length.
pub fn SELECTED_ROUTE_CHOICE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "SelectedRouteChoice",
        "Route {0} of {1}: {2}  |  best route: {3}  |  leg line: {4}",
    )
}
/// `AddingBend`.
pub fn ADDING_BEND() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingBend", "Click left mouse button at the location of the bend")
}
/// `AddingCorner`.
pub fn ADDING_CORNER() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingCorner", "Click left mouse button to add a new corner")
}
/// `DeletingBend`.
pub fn DELETING_BEND() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "DeletingBend", "Click left mouse button on a bend to remove it")
}
/// `DeletingCorner`.
pub fn DELETING_CORNER() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "DeletingCorner", "Click left mouse button on a corner to remove it")
}
/// `AddingControlGap`.
pub fn ADDING_CONTROL_GAP() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingControlGap",
        "Click left mouse button on the control circle to add a small gap; hold down left mouse button and drag to create a large gap",
    )
}
/// `RemovingControlGap`.
pub fn REMOVING_CONTROL_GAP() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "RemovingControlGap",
        "Click left mouse button on a gap in the control circle to remove it",
    )
}
/// `AddingLegGap`.
pub fn ADDING_LEG_GAP() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingLegGap",
        "Click left mouse button to create small gap; hold down left mouse button and drag to create a large gap in the leg",
    )
}
/// `RemovingLegGap`.
pub fn REMOVING_LEG_GAP() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "RemovingLegGap",
        "Click left mouse button on a gap in the leg to remove it",
    )
}
/// `SizeRectangle`.
pub fn SIZE_RECTANGLE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "SizeRectangle",
        "Hold down left mouse button and drag to size the selected object",
    )
}
/// `SizingRectangle`.
pub fn SIZING_RECTANGLE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "SizingRectangle",
        "Move edge(s) to desired location and release mouse button",
    )
}
/// `AddingDescription`.
pub fn ADDING_DESCRIPTION() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingDescription",
        "Hold down left mouse button and drag to create control descriptions",
    )
}
/// `RotatingObject`.
pub fn ROTATING_OBJECT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "RotatingObject",
        "Click left mouse button when the crossing point is rotated to the correct angle",
    )
}
/// `AddingLineArea`.
pub fn ADDING_LINE_AREA() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingLineArea",
        "Hold down left mouse button and drag to add a line segment; click the left mouse button to finish adding object",
    )
}
/// `AddingText`.
pub fn ADDING_TEXT() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingText", "Hold down left mouse button and drag to create text")
}
/// `AddingExistingMapExchange`.
pub fn ADDING_EXISTING_MAP_EXCHANGE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingMapExchange",
        "Click left mouse button to add existing map exchange to course",
    )
}
/// `AddingMapExchange`.
pub fn ADDING_MAP_EXCHANGE() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingMapExchange", "Click left mouse button to place new map exchange")
}
/// `AddingMapExchangeToControl`.
pub fn ADDING_MAP_EXCHANGE_TO_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingMapExchangeToControl",
        "Click left mouse button to add map exchange at control \"{0}\" ",
    )
}
/// `AddingRectangle`.
pub fn ADDING_RECTANGLE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingRectangle",
        "Hold down left mouse button and drag to create object",
    )
}
/// `DraggingTopologyObject`.
pub fn DRAGGING_TOPOLOGY_OBJECT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DraggingTopologyObject",
        "Drag control number to reorder it in the course (hold shift to duplicate)",
    )
}
/// `AddingExistingMapIssue`.
pub fn ADDING_EXISTING_MAP_ISSUE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "AddingExistingMapIssue",
        "Click left mouse button to add existing map issue point to course",
    )
}
/// `AddingMapIssue`.
pub fn ADDING_MAP_ISSUE() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "AddingMapIssue", "Click left mouse button to place new map issue point")
}
/// `StretchingObject`.
pub fn STRETCHING_OBJECT() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "StretchingObject",
        "Hold down left mouse button and drag to stretch the stretch the crossing point",
    )
}
/// `ControlForMoveAllControls`.
pub fn CONTROL_FOR_MOVE_ALL_CONTROLS() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "ControlForMoveAllControls",
        "Click the left mouse button on a control or registration mark to move to a new location",
    )
}
/// `NewLocationForMoveAllControls`.
pub fn NEW_LOCATION_FOR_MOVE_ALL_CONTROLS() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "NewLocationForMoveAllControls",
        "Click the left mouse button on the new location for the control or registration mark",
    )
}
/// The crop of the map is a rectangle being edited (not in the C#).
pub fn CROP_RECTANGLE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "CropRectangle",
        "Drag the handles to crop the map, or drag inside the crop to move it. Then press Apply in the Map panel.",
    )
}
/// The crop of the map is a polygon being edited (not in the C#).
pub fn CROP_POLYGON() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "CropPolygon",
        "Drag a corner to move it, a middle handle to add a corner, a corner onto its neighbour to remove it. Then press Apply in the Map panel.",
    )
}
/// The objects of the map are being edited (not in the C#).
pub fn EDIT_MAP_OBJECTS() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "EditMapObjects",
        "Map editing: click an object to select it, drag it to move it; on a selected line or area drag a node to move it, a middle square to add a node, right-click a node to delete it; Delete deletes the object; Ctrl+Z undoes.",
    )
}
/// A point symbol of the map is being placed (not in the C#).
pub fn DRAW_MAP_POINT() -> &'static str {
    crate::textos::com_recuo("StatusBarText", "DrawMapPoint", "Click to place the symbol. Right button: move the map.")
}
/// A line or an area of the map is being drawn (not in the C#).
pub fn DRAW_MAP_LINE() -> &'static str {
    crate::textos::com_recuo(
        "StatusBarText",
        "DrawMapLine",
        "Click to add points; click the last point again (or the first one, for an area) or press Finish in the Map panel to end the object. Right button: move the map.",
    )
}
