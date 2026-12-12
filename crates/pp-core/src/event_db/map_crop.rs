//! The crop of the map (not in the C# Purple Pen): the part of the map shown, printed and exported for the event
//! (the default), for one course or for one part of a course. It hides the map outside a rectangle or a polygon
//! without changing the map file; the course objects are never cropped. The C# Purple Pen skips the unknown
//! `map-crop` elements when it reads an event, and drops them when it saves it.

use crate::geometry::{PointF, RectangleF};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;

/// The shape of a crop: it decides how the crop is edited (a rectangle keeps its right angles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapCropShape {
    /// A rectangle along the axes of the map.
    #[default]
    Rectangle,
    /// A polygon with three or more corners.
    Polygon,
}

/// A crop of the map, in map coordinates (millimetres on the map).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapCrop {
    /// The crop is applied; a crop that is not applied is kept, so that it can be applied again.
    pub enabled: bool,
    /// The shape, for editing.
    pub shape: MapCropShape,
    /// The corners of the polygon, without repeating the first one; four corners for a rectangle.
    pub points: Vec<PointF>,
}

impl MapCrop {
    /// An applied rectangular crop.
    pub fn rectangle(rect: RectangleF) -> MapCrop {
        MapCrop { enabled: true, shape: MapCropShape::Rectangle, points: rectangle_points(rect) }
    }

    /// An applied polygonal crop.
    pub fn polygon(points: Vec<PointF>) -> MapCrop {
        MapCrop { enabled: true, shape: MapCropShape::Polygon, points }
    }

    /// The crop has enough corners to enclose an area.
    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3 && self.points.iter().all(|p| p.x.is_finite() && p.y.is_finite())
    }

    /// The polygon to clip the map with, if the crop is applied and valid.
    pub fn clip_polygon(&self) -> Option<&[PointF]> {
        (self.enabled && self.is_valid()).then_some(self.points.as_slice())
    }

    /// The bounding rectangle of the corners.
    pub fn bounds(&self) -> RectangleF {
        bounds_of(&self.points)
    }

    /// Writes a `map-crop` element, with a `part` attribute when `part` is not -1.
    pub fn write_xml(&self, xmloutput: &mut XmlTextWriter, part: i32) -> Result<(), XmlWriterError> {
        xmloutput.write_start_element("map-crop")?;
        if part != -1 {
            xmloutput.write_attribute_string("part", &xml_convert::to_string_i32(part))?;
        }
        xmloutput.write_attribute_string("enabled", &xml_convert::to_string_bool(self.enabled))?;
        let shape = match self.shape {
            MapCropShape::Rectangle => "rectangle",
            MapCropShape::Polygon => "polygon",
        };
        xmloutput.write_attribute_string("shape", shape)?;
        for point in &self.points {
            xmloutput.write_start_element("point")?;
            xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(point.x))?;
            xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(point.y))?;
            xmloutput.write_end_element()?;
        }
        xmloutput.write_end_element()
    }

    /// Reads a `map-crop` element (the `part` attribute is read by the caller) and moves past it. Gives `None`
    /// for a crop with fewer than three corners, which is ignored.
    pub fn read_xml(xmlinput: &mut XmlInput) -> Result<Option<MapCrop>, XmlInputError> {
        let enabled = xmlinput.get_attribute_bool_or("enabled", true)?;
        let shape = match xmlinput.get_attribute_string_or("shape", "polygon").as_str() {
            "rectangle" => MapCropShape::Rectangle,
            _ => MapCropShape::Polygon,
        };
        let mut points = Vec::new();
        let mut first = true;
        while xmlinput.find_sub_element(first, &["point"])? {
            let x = xmlinput.get_attribute_float("x")?;
            let y = xmlinput.get_attribute_float("y")?;
            points.push(PointF::new(x, y));
            xmlinput.skip()?;
            first = false;
        }
        let crop = MapCrop { enabled, shape, points };
        Ok(crop.is_valid().then_some(crop))
    }
}

/// The four corners of a rectangle, counter-clockwise from (left, top).
pub fn rectangle_points(rect: RectangleF) -> Vec<PointF> {
    vec![
        PointF::new(rect.left(), rect.top()),
        PointF::new(rect.right(), rect.top()),
        PointF::new(rect.right(), rect.bottom()),
        PointF::new(rect.left(), rect.bottom()),
    ]
}

/// The bounding rectangle of points; empty without points.
pub fn bounds_of(points: &[PointF]) -> RectangleF {
    let Some(first) = points.first() else { return RectangleF::default() };
    let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    for p in &points[1..] {
        left = left.min(p.x);
        top = top.min(p.y);
        right = right.max(p.x);
        bottom = bottom.max(p.y);
    }
    RectangleF::from_ltrb(left, top, right, bottom)
}

/// The point is inside the polygon (even-odd rule, the rule of the clip).
pub fn polygon_contains(points: &[PointF], point: PointF) -> bool {
    let mut inside = false;
    let n = points.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (pi, pj) = (points[i], points[j]);
        if (pi.y > point.y) != (pj.y > point.y) {
            let x = pj.x + (point.y - pj.y) * (pi.x - pj.x) / (pi.y - pj.y);
            if point.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concave_polygon_contains() {
        // An L shape: the notch at the top right is outside.
        let l = vec![
            PointF::new(0.0, 0.0),
            PointF::new(10.0, 0.0),
            PointF::new(10.0, 5.0),
            PointF::new(5.0, 5.0),
            PointF::new(5.0, 10.0),
            PointF::new(0.0, 10.0),
        ];
        assert!(polygon_contains(&l, PointF::new(2.0, 2.0)));
        assert!(polygon_contains(&l, PointF::new(8.0, 2.0)));
        assert!(polygon_contains(&l, PointF::new(2.0, 8.0)));
        assert!(!polygon_contains(&l, PointF::new(8.0, 8.0)));
        assert!(!polygon_contains(&l, PointF::new(-1.0, 2.0)));
    }

    #[test]
    fn rectangle_crop() {
        let crop = MapCrop::rectangle(RectangleF::from_ltrb(-10.0, -5.0, 20.0, 15.0));
        assert_eq!(crop.points.len(), 4);
        assert_eq!(crop.bounds(), RectangleF::from_ltrb(-10.0, -5.0, 20.0, 15.0));
        assert!(crop.clip_polygon().is_some());
        let off = MapCrop { enabled: false, ..crop.clone() };
        assert!(off.clip_polygon().is_none());
        let degenerate = MapCrop::polygon(vec![PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)]);
        assert!(degenerate.clip_polygon().is_none());
    }
}
