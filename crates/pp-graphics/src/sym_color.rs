//! `SymColor` and `SymLayer` of `MapModel/SymColor.cs`: a color of a map, with its layer, name, OCAD number and
//! overprint flag.
//!
//! Differences from the C# class, because `Map` and `IGraphicsTarget` are ported in later batches:
//!
//! - the containing map is an optional [`MapId`] (identity of the map), and [`SymColor::color_value`] takes the
//!   map transformation (`Map.TransformColor`) as a closure;
//! - `ColorValue` with the map transformation is [`SymColor::transformed_color_value`], which uses a
//!   [`ColorTransform`] that the map sets with [`SymColor::set_color_transform`] (batch 7); `GetBrushKey` is
//!   [`SymColor::get_brush_key`] (batch 3), and the identity of the color is its [`KeyCell`];
//! - a color of a special layer has no CMYK value: the C# `null` is `None`;
//! - the color is shared by the map, its definitions and its symbols, and the map changes it in place
//!   (`ChangeColorAtIndex`, `SetMap`), so its values, containing map and transformation are behind locks
//!   (batch 7). The names are interned so that [`SymColor::name`] can still return a `&str`.
//!
//! The `Debug.Assert` checks of the C# code are `debug_assert!`.

use crate::cmyk_color::{self, CmykColor};
use crate::errors::MapUsageException;
use crate::graphics_target::{GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget, KeyCell};
use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Which layer a color is in. Only the `Normal` layer has a color value. The `Layout` layer is above all
/// normal layers, and the `Image` layer is below (`SymLayer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymLayer {
    /// The layout layer, above all normal layers.
    Layout,
    /// A normal color layer.
    #[default]
    Normal,
    /// The image layer, below all normal layers.
    Image,
}

/// The identity of a map that contains a color (stands for the `Map` reference of the C# class).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapId(pub u64);

/// The color transformation of a map (`Map.TransformColor`), shared by the colors of the map.
#[derive(Clone)]
pub struct ColorTransform(Arc<dyn Fn(CmykColor) -> CmykColor + Send + Sync>);

impl ColorTransform {
    /// A transformation from a function.
    pub fn new(transform: impl Fn(CmykColor) -> CmykColor + Send + Sync + 'static) -> ColorTransform {
        ColorTransform(Arc::new(transform))
    }

    /// Applies the transformation.
    pub fn apply(&self, color: CmykColor) -> CmykColor {
        (self.0)(color)
    }
}

impl fmt::Debug for ColorTransform {
    /// Writes the type name; the function has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ColorTransform")
    }
}

/// The values of a color that `Map.ChangeColorAtIndex` changes in place.
#[derive(Debug, Clone, Default)]
struct ColorValues {
    /// The CMYK value, `None` for a special layer or while unset.
    cmyk_color: Option<CmykColor>,
    /// Whether the color overprints.
    overprint: bool,
    /// The name of the color, interned (see [`intern_name`]).
    name: Option<&'static str>,
    /// The number of the color in OCAD.
    ocad_id: i16,
}

/// The names that colors have had, each kept once for the life of the program. A color can change its name in
/// place while [`SymColor::name`] returns a `&str`; interning the names makes that possible without `unsafe`.
/// A program has few distinct color names, so what is kept is small.
fn intern_name(name: Option<String>) -> Option<&'static str> {
    static NAMES: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let name = name?;
    let mut guard = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let names = guard.get_or_insert_with(HashSet::new);
    if let Some(existing) = names.get(name.as_str()) {
        return Some(*existing);
    }
    let leaked: &'static str = Box::leak(name.into_boxed_str());
    names.insert(leaked);
    Some(leaked)
}

/// Reads a lock, ignoring poisoning (every critical section is a single assignment).
fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

/// Writes a lock, ignoring poisoning.
fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

/// A color of a map. For OCAD and PDF purposes the CMYK value is saved instead of the RGB.
///
/// The color is shared (`Arc<SymColor>`) by the map, its definitions and its symbols, and the map changes it in
/// place (`Map.ChangeColorAtIndex`, `SetMap`), so the values, the containing map and the transformation are
/// behind locks. The `&mut self` setters of the C# properties keep their form; the `_shared` variants work
/// through a shared reference, for a color that is already in a map.
#[derive(Debug, Default)]
pub struct SymColor {
    /// The layer of the color.
    layer: SymLayer,
    /// The values that can change in place.
    values: RwLock<ColorValues>,
    /// The map the color belongs to.
    map: RwLock<Option<MapId>>,
    /// The transformation of the map that contains the color, set by the map.
    color_transform: RwLock<Option<ColorTransform>>,
    /// The identity of the color as a key of a graphics target (`this` in `GetBrushKey`).
    key: KeyCell,
}

impl Clone for SymColor {
    /// A copy with the same values, map and transformation, and another identity (a clone is another object).
    fn clone(&self) -> SymColor {
        SymColor {
            layer: self.layer,
            values: RwLock::new(self.values()),
            map: RwLock::new(self.containing_map()),
            color_transform: RwLock::new(read(&self.color_transform).clone()),
            key: KeyCell::default(),
        }
    }
}

impl SymColor {
    /// A color of a layer, with no value, no name and no map (`new SymColor(layer)`).
    pub fn new(layer: SymLayer) -> SymColor {
        SymColor { layer, ..SymColor::default() }
    }

    /// A copy of the values.
    fn values(&self) -> ColorValues {
        read(&self.values).clone()
    }

    /// The name (`Name` getter); `None` is the C# `null`.
    pub fn name(&self) -> Option<&str> {
        read(&self.values).name
    }

    /// Sets the name (`Name` setter).
    pub fn set_name(&mut self, name: Option<String>) {
        write(&self.values).name = intern_name(name);
    }

    /// The map that contains the color (`ContainingMap`).
    pub fn containing_map(&self) -> Option<MapId> {
        *read(&self.map)
    }

    /// The layer (`Layer`).
    pub fn layer(&self) -> SymLayer {
        self.layer
    }

    /// True for the layout layer or the image layer (`IsSpecialLayer`).
    pub fn is_special_layer(&self) -> bool {
        self.layer != SymLayer::Normal
    }

    /// The raw color value, untransformed by the containing map (`RawColorValue`).
    pub fn raw_color_value(&self) -> Option<CmykColor> {
        debug_assert!(!self.is_special_layer());
        read(&self.values).cmyk_color
    }

    /// The color value as possibly transformed by the containing map (`ColorValue`): the raw value when the
    /// color is in no map, otherwise the result of `transform` (`Map.TransformColor`) on the raw value.
    pub fn color_value(&self, transform: impl Fn(CmykColor) -> CmykColor) -> Option<CmykColor> {
        let raw = self.raw_color_value();
        match self.containing_map() {
            None => raw,
            Some(_) => raw.map(transform),
        }
    }

    /// The color value with the transformation of the map (`ColorValue` getter): the raw value when the color is
    /// in no map or the map has set no transformation.
    pub fn transformed_color_value(&self) -> Option<CmykColor> {
        let raw = self.raw_color_value();
        match (self.containing_map(), read(&self.color_transform).as_ref()) {
            (Some(_), Some(transform)) => raw.map(|c| transform.apply(c)),
            _ => raw,
        }
    }

    /// Sets the transformation of the map that contains the color (`Map.TransformColor`).
    pub fn set_color_transform(&mut self, transform: Option<ColorTransform>) {
        self.set_color_transform_shared(transform);
    }

    /// Sets the transformation of the map, through a shared reference (a color that is already in a map).
    pub fn set_color_transform_shared(&self, transform: Option<ColorTransform>) {
        *write(&self.color_transform) = transform;
    }

    /// The key of the color as an object of a graphics target (`this`).
    pub fn graphics_key(&self) -> GraphicsKey {
        self.key.key()
    }

    /// The key of a solid brush of the color, created on the target when it is not there (`GetBrushKey`).
    pub fn get_brush_key(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        let key = self.key.key();
        if !g.has_brush(key)? {
            let color = self.transformed_color_value().ok_or_else(|| {
                GraphicsError::InvalidOperation("A color of a special layer has no value for a brush".to_string())
            })?;
            g.create_solid_brush(key, color)?;
        }
        Ok(key)
    }

    /// The OCAD number (`OcadId` getter).
    pub fn ocad_id(&self) -> i16 {
        read(&self.values).ocad_id
    }

    /// Sets the OCAD number (`OcadId` setter); not allowed once the color is in a map.
    pub fn set_ocad_id(&mut self, ocad_id: i16) {
        debug_assert!(self.containing_map().is_none(), "Cannot change color after being attached to a map");
        write(&self.values).ocad_id = ocad_id;
    }

    /// Copies everything but the containing map from another color (`CopyFrom`).
    pub fn copy_from(&mut self, other: &SymColor) -> &mut SymColor {
        self.layer = other.layer;
        *write(&self.values) = other.values();
        self
    }

    /// Updates the internal values (`Update`, `internal` in C#, for `Map.ChangeColorAtIndex`). Works through a
    /// shared reference: the color is changed in place, so the definitions and symbols that hold it see the
    /// change.
    #[allow(clippy::too_many_arguments)]
    pub fn update_shared(
        &self,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) {
        *write(&self.values) = ColorValues {
            cmyk_color: Some(CmykColor::from_cmyk(cyan, magenta, yellow, black)),
            overprint,
            name: intern_name(name),
            ocad_id,
        };
    }

    /// Updates the internal values (`Update`), like [`SymColor::update_shared`].
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) {
        self.update_shared(name, ocad_id, cyan, magenta, yellow, black, overprint);
    }

    /// Does nothing (`FreeGdiObjects`).
    pub fn free_gdi_objects(&self) {}

    /// Attaches the color to a map, or detaches it with `None` (`SetMap`, `internal` in C#). An error when the
    /// color is already part of another map.
    pub fn set_map(&mut self, new_map: Option<MapId>) -> Result<(), MapUsageException> {
        self.set_map_shared(new_map)
    }

    /// Attaches the color to a map or detaches it, through a shared reference (`SetMap`). An error when the
    /// color is already part of another map.
    pub fn set_map_shared(&self, new_map: Option<MapId>) -> Result<(), MapUsageException> {
        let mut map = write(&self.map);
        if let (Some(old), Some(new)) = (*map, new_map)
            && old != new
        {
            return Err(MapUsageException::new("Color can't be added to a map; it is already part of another map."));
        }
        *map = new_map;
        Ok(())
    }

    /// Sets the CMYK value (`SetCMYK`); not allowed once the color is in a map or for a special layer.
    pub fn set_cmyk(&mut self, cyan: f32, magenta: f32, yellow: f32, black: f32) {
        debug_assert!(self.containing_map().is_none(), "Cannot change color after being attached to a map");
        debug_assert!(!self.is_special_layer());
        write(&self.values).cmyk_color = Some(CmykColor::from_cmyk(cyan, magenta, yellow, black));
    }

    /// The CMYK value as cyan, magenta, yellow and black (`GetCMYK`); `None` when the color has no value (a
    /// null reference in C#).
    pub fn get_cmyk(&self) -> Option<(f32, f32, f32, f32)> {
        read(&self.values).cmyk_color.map(|c| (c.cyan, c.magenta, c.yellow, c.black))
    }

    /// Sets the color from RGB components between 0 and 1 (`SetRGB`).
    pub fn set_rgb(&mut self, red: f32, green: f32, blue: f32) {
        debug_assert!(self.containing_map().is_none(), "Cannot change color after being attached to a map");
        debug_assert!(!self.is_special_layer());
        let (cyan, magenta, yellow, black) = cmyk_color::rgb_to_cmyk(red, green, blue);
        self.set_cmyk(cyan, magenta, yellow, black);

        #[cfg(debug_assertions)]
        {
            if let Some(raw) = self.raw_color_value() {
                let color = cmyk_color::to_color(&raw);
                debug_assert_eq!(i32::from(color.r), (f64::from(red) * 255.0).round_ties_even() as i32);
                debug_assert_eq!(i32::from(color.g), (f64::from(green) * 255.0).round_ties_even() as i32);
                debug_assert_eq!(i32::from(color.b), (f64::from(blue) * 255.0).round_ties_even() as i32);
            }
        }
    }

    /// The CMYK color (`CmykColor` property); `None` when it has no value.
    pub fn cmyk_color(&self) -> Option<CmykColor> {
        debug_assert!(!self.is_special_layer());
        read(&self.values).cmyk_color
    }

    /// Whether the color overprints (`OverPrint` getter).
    pub fn overprint(&self) -> bool {
        read(&self.values).overprint
    }

    /// Sets the overprint flag (`OverPrint` setter); not allowed once the color is in a map.
    pub fn set_overprint(&mut self, value: bool) {
        debug_assert!(self.containing_map().is_none(), "Cannot change overprint after being attached to a map");
        write(&self.values).overprint = value;
    }
}

impl fmt::Display for SymColor {
    /// `ToString()`: the name, empty when the name is null.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name().unwrap_or(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new color has the layer, no value and no map; special layers are recognised.
    #[test]
    fn new_color() {
        let c = SymColor::new(SymLayer::Normal);
        assert_eq!(c.layer(), SymLayer::Normal);
        assert!(!c.is_special_layer());
        assert_eq!(c.get_cmyk(), None);
        assert_eq!(c.containing_map(), None);
        assert!(SymColor::new(SymLayer::Layout).is_special_layer());
        assert!(SymColor::new(SymLayer::Image).is_special_layer());
    }

    /// Setting CMYK and RGB, the name, the OCAD id and overprint, and the text form.
    #[test]
    fn set_values() {
        let mut c = SymColor::new(SymLayer::Normal);
        c.set_cmyk(0.1, 0.2, 0.3, 0.4);
        assert_eq!(c.get_cmyk(), Some((0.1, 0.2, 0.3, 0.4)));
        assert_eq!(c.cmyk_color(), Some(CmykColor::from_cmyk(0.1, 0.2, 0.3, 0.4)));
        c.set_rgb(1.0, 0.0, 0.0);
        assert_eq!(c.raw_color_value(), Some(CmykColor::from_cmyk(0.0, 1.0, 1.0, 0.0)));
        assert_eq!(c.to_string(), "");
        c.set_name(Some("Black".to_string()));
        c.set_ocad_id(7);
        c.set_overprint(true);
        assert_eq!(
            (c.name(), c.ocad_id(), c.overprint(), c.to_string()),
            (Some("Black"), 7, true, "Black".to_string())
        );
    }

    /// The color value is transformed only when the color is in a map; a second map is refused.
    #[test]
    fn map_and_transform() {
        let mut c = SymColor::new(SymLayer::Normal);
        c.set_cmyk(0.0, 0.0, 0.0, 1.0);
        let invert = |k: CmykColor| CmykColor::from_cmyk(k.cyan, k.magenta, k.yellow, 0.0);
        assert_eq!(c.color_value(invert), Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)));
        assert!(c.set_map(Some(MapId(1))).is_ok());
        assert!(c.set_map(Some(MapId(1))).is_ok());
        assert_eq!(c.containing_map(), Some(MapId(1)));
        assert_eq!(c.color_value(invert), Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)));
        assert_eq!(c.raw_color_value(), Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)));
        let err = c.set_map(Some(MapId(2))).unwrap_err();
        assert_eq!(err.message, "Color can't be added to a map; it is already part of another map.");
        assert!(c.set_map(None).is_ok());
        assert_eq!(c.containing_map(), None);
    }

    /// `copy_from` copies everything but the map; `update` replaces the values.
    #[test]
    fn copy_and_update() {
        let mut a = SymColor::new(SymLayer::Normal);
        a.update(Some("Brown".to_string()), 3, 0.0, 0.5, 1.0, 0.1, true);
        assert_eq!(a.get_cmyk(), Some((0.0, 0.5, 1.0, 0.1)));
        let mut b = SymColor::new(SymLayer::Layout);
        b.set_map(Some(MapId(9))).unwrap();
        b.copy_from(&a);
        assert_eq!((b.layer(), b.name(), b.ocad_id(), b.overprint()), (SymLayer::Normal, Some("Brown"), 3, true));
        assert_eq!(b.get_cmyk(), a.get_cmyk());
        assert_eq!(b.containing_map(), Some(MapId(9)));
        b.free_gdi_objects();
    }
}
