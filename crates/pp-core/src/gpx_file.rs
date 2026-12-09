//! `GpxFile.cs` (phase 3, batch 16c): the GPX export of the controls and courses of an event
//! ([`GpxFile`], [`GpxCreationSettings`]) and the [`CoordinateMapper`] between paper coordinates, the real world
//! coordinates of an OCAD map and WGS84 latitude and longitude (also used by the KML export and the world files
//! of the bitmap export).
//!
//! Deviations from the C# code (each documented where it applies):
//! - errors are returned as [`ExportError`] where C# throws;
//! - the projections are those of `pp_map::projection` (decision D14: `proj4rs` with the DotSpatial
//!   compatibility layer) instead of DotSpatial; a point that DotSpatial would project to infinite or NaN
//!   coordinates without an exception gives NaN here;
//! - the XML text is written by [`XmlTextWriter`] (the same indented form as the `XmlWriter` of the C#, `\r\n`
//!   line ends, UTF-8 without a byte order mark).

use crate::course_view::{CourseView, CourseViewKind};
use crate::event_db::{ControlPoint, ControlPointKind, Course, EventDB, MapType};
use crate::export_driver::{ExportError, export_err};
use crate::geometry::PointF;
use crate::map_display::MapDisplay;
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event;
use crate::xml_output::{Formatting, XmlTextWriter};
use pp_dotnet::xml_convert;
use pp_map::map::{Map, MapProjectionType, RealWorldCoords};
use pp_map::projection::{Projection, project};
use std::collections::HashMap;
use std::path::Path;

/// The namespace of GPX 1.1 (`gpxNamespace`).
const GPX_NAMESPACE: &str = "http://www.topografix.com/GPX/1/1";
/// The namespace of XML schema instances (`xsiNamespace`).
const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";
/// The schema of GPX 1.1 (`gpxSchema`).
const GPX_SCHEMA: &str = "http://www.topografix.com/GPX/1/1/gpx.xsd";

/// The settings of a GPX export (`GpxCreationSettings`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpxCreationSettings {
    /// The courses to export; the none id means all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the export).
    pub all_courses: bool,
    /// Added in front of the control codes (`CodePrefix`); `None` adds nothing.
    pub code_prefix: Option<String>,
}

/// The kind of a waypoint (`WaypointKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaypointKind {
    Start,
    Finish,
    Exchange,
    Crossing,
    Control,
}

/// A waypoint of the GPX file (`Waypoint`).
#[derive(Debug, Clone)]
struct Waypoint {
    name: String,
    longitude: f64,
    latitude: f64,
    kind: WaypointKind,
}

/// The GPX export of an event (`GpxFile`).
pub struct GpxFile<'a> {
    /// The event.
    event_db: &'a EventDB,
    /// The settings.
    settings: GpxCreationSettings,
    /// Maps the paper coordinates to latitude and longitude.
    coordinate_mapper: &'a CoordinateMapper,
    /// The waypoint of each control written (`waypoints`).
    waypoints: HashMap<Id<ControlPoint>, Waypoint>,
    /// The waypoints in the order written (`waypointList`).
    waypoint_list: Vec<Waypoint>,
}

impl<'a> GpxFile<'a> {
    /// An export of an event with a coordinate mapper (`new GpxFile(eventDB, coordinateMapper, settings)`). The
    /// C# constructor throws `GpxMustBeOcadMap` when there is no mapper; here the mapper is required by the type.
    pub fn new(
        event_db: &'a EventDB,
        coordinate_mapper: &'a CoordinateMapper,
        settings: GpxCreationSettings,
    ) -> GpxFile<'a> {
        GpxFile { event_db, settings, coordinate_mapper, waypoints: HashMap::new(), waypoint_list: Vec::new() }
    }

    /// Writes the GPX file (`WriteGpx`). Nothing is written when a control cannot be reprojected.
    pub fn write_gpx(&mut self, file_name: &str) -> Result<(), ExportError> {
        let text = self.gpx_text(file_name)?;
        std::fs::write(file_name, text.as_bytes()).map_err(|e| ExportError::new(format!("{file_name}: {e}")))
    }

    /// The text of the GPX file that [`GpxFile::write_gpx`] writes to `file_name` (the name is in the metadata).
    pub fn gpx_text(&mut self, file_name: &str) -> Result<String, ExportError> {
        self.collect_waypoints()?;
        self.write_gpx_xml(file_name)
    }

    /// Collects the waypoints of every kind of control, in the order of the file (`CollectWaypoints`).
    fn collect_waypoints(&mut self) -> Result<(), ExportError> {
        self.waypoint_list.clear();
        self.waypoints.clear();
        self.collect_waypoints_of_kind(ControlPointKind::Start, "STA", WaypointKind::Start)?;
        self.collect_waypoints_of_kind(ControlPointKind::MapExchange, "XCHG", WaypointKind::Exchange)?;
        self.collect_waypoints_of_kind(ControlPointKind::Normal, "CTL", WaypointKind::Control)?;
        self.collect_waypoints_of_kind(ControlPointKind::CrossingPoint, "CROS", WaypointKind::Crossing)?;
        self.collect_waypoints_of_kind(ControlPointKind::Finish, "FIN", WaypointKind::Finish)?;
        Ok(())
    }

    /// Collects the waypoints of the controls of a kind; a control without a code is named with the prefix and a
    /// number (`CollectWaypointsOfKind`).
    fn collect_waypoints_of_kind(
        &mut self,
        control_kind: ControlPointKind,
        no_code_name: &str,
        kind: WaypointKind,
    ) -> Result<(), ExportError> {
        let mut no_code_suffix = 1;

        for control_id in self.event_db.all_control_point_ids() {
            let control = self.event_db.get_control(control_id).map_err(export_err)?;
            if self.include_control(control_id)? && control.kind == control_kind {
                // Get the name.
                let mut name = control.code.clone().unwrap_or_default();
                if name.is_empty() {
                    name = format!("{no_code_name}{no_code_suffix}");
                    no_code_suffix += 1;
                }
                let name = format!("{}{name}", self.settings.code_prefix.as_deref().unwrap_or(""));

                // Get the latitude and longitude.
                let (latitude, longitude) = self.lat_long(control.location)?;
                let wp = Waypoint { name, kind, latitude, longitude };
                self.waypoint_list.push(wp.clone());
                self.waypoints.insert(control_id, wp);
            }
        }
        Ok(())
    }

    /// The latitude and longitude of a paper point, or the `GpxReprojectFailure` error.
    fn lat_long(&self, location: PointF) -> Result<(f64, f64), ExportError> {
        match self.coordinate_mapper.get_lat_long(location) {
            Some((latitude, longitude)) if !latitude.is_nan() && !longitude.is_nan() => Ok((latitude, longitude)),
            _ => Err(ExportError::new(misc_text::GPX_REPROJECT_FAILURE().to_string())),
        }
    }

    /// Whether a control is written: all controls was selected, or the control is in a selected course
    /// (`IncludeControl`).
    fn include_control(&self, control_id: Id<ControlPoint>) -> Result<bool, ExportError> {
        if self.settings.course_ids.contains(&Id::none()) {
            return Ok(true);
        }
        for &course_id in &self.settings.course_ids {
            if course_id.is_not_none()
                && query_event::course_uses_control(
                    self.event_db,
                    &crate::event_db::CourseDesignator::new(course_id),
                    control_id,
                )
                .map_err(export_err)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The XML text of the file (`WriteGpxXml`).
    fn write_gpx_xml(&self, file_name: &str) -> Result<String, ExportError> {
        let mut w = XmlTextWriter::new("utf-8");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).map_err(export_err)?;
        w.write_start_element("gpx").map_err(export_err)?;
        w.write_attribute_string("creator", &format!("Purple Pen {}", pretty_version_string(CURRENT_VERSION)))
            .map_err(export_err)?;
        w.write_attribute_string("version", "1.1").map_err(export_err)?;
        // The XmlWriter of the C# declares the namespaces after the attributes that use them.
        w.write_attribute_string("xsi:schemaLocation", &format!("{GPX_NAMESPACE} {GPX_SCHEMA}")).map_err(export_err)?;
        w.write_attribute_string("xmlns:xsi", XSI_NAMESPACE).map_err(export_err)?;
        w.write_attribute_string("xmlns", GPX_NAMESPACE).map_err(export_err)?;

        let name = Path::new(file_name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.write_metadata(&mut w, &name)?;
        self.write_waypoints(&mut w)?;
        self.write_course_tracks(&mut w)?;

        w.write_end_element().map_err(export_err)?;
        w.close().map_err(export_err)?;
        Ok(w.into_string())
    }

    /// The metadata: name, description, link, time and bounds (`WriteMetadata`).
    fn write_metadata(&self, w: &mut XmlTextWriter, name: &str) -> Result<(), ExportError> {
        w.write_start_element("metadata").map_err(export_err)?;
        w.write_element_string("name", name).map_err(export_err)?;
        w.write_element_string("desc", &self.event_db.get_event().title).map_err(export_err)?;

        w.write_start_element("link").map_err(export_err)?;
        w.write_attribute_string("href", "http://purple-pen.org").map_err(export_err)?;
        w.write_element_string("text", "Purple Pen").map_err(export_err)?;
        w.write_end_element().map_err(export_err)?;

        w.write_element_string("time", &format!("{}Z", utc_now_sortable())).map_err(export_err)?;

        // Write bounds.
        if !self.waypoint_list.is_empty() {
            let (min_lat, min_lon, max_lat, max_lon) = self.get_waypoint_bounds();
            w.write_start_element("bounds").map_err(export_err)?;
            w.write_attribute_string("minlat", &xml_convert::to_string_f64(min_lat)).map_err(export_err)?;
            w.write_attribute_string("minlon", &xml_convert::to_string_f64(min_lon)).map_err(export_err)?;
            w.write_attribute_string("maxlat", &xml_convert::to_string_f64(max_lat)).map_err(export_err)?;
            w.write_attribute_string("maxlon", &xml_convert::to_string_f64(max_lon)).map_err(export_err)?;
            w.write_end_element().map_err(export_err)?;
        }

        w.write_end_element().map_err(export_err)
    }

    /// The bounds of the waypoints: minimum latitude, minimum longitude, maximum latitude and maximum longitude
    /// (`GetWaypointBounds`).
    fn get_waypoint_bounds(&self) -> (f64, f64, f64, f64) {
        let (mut min_lat, mut min_lon) = (f64::MAX, f64::MAX);
        let (mut max_lat, mut max_lon) = (f64::MIN, f64::MIN);
        for wpt in &self.waypoint_list {
            if wpt.latitude < min_lat {
                min_lat = wpt.latitude;
            }
            if wpt.latitude > max_lat {
                max_lat = wpt.latitude;
            }
            if wpt.longitude < min_lon {
                min_lon = wpt.longitude;
            }
            if wpt.longitude > max_lon {
                max_lon = wpt.longitude;
            }
        }
        (min_lat, min_lon, max_lat, max_lon)
    }

    /// The waypoints of all the controls written (`WriteWaypoints`).
    fn write_waypoints(&self, w: &mut XmlTextWriter) -> Result<(), ExportError> {
        for wp in &self.waypoint_list {
            Self::write_waypoint(w, wp)?;
        }
        Ok(())
    }

    /// One waypoint, with the symbol of its kind (`WriteWaypoint`).
    fn write_waypoint(w: &mut XmlTextWriter, waypoint: &Waypoint) -> Result<(), ExportError> {
        let sym_text = match waypoint.kind {
            WaypointKind::Start => "Navaid, Green",
            WaypointKind::Finish => "Navaid, Red",
            WaypointKind::Exchange => "Navaid, Blue",
            WaypointKind::Crossing => "Navaid, Orange",
            WaypointKind::Control => "Navaid, Violet", // normal controls
        };
        w.write_start_element("wpt").map_err(export_err)?;
        w.write_attribute_string("lat", &xml_convert::to_string_f64(waypoint.latitude)).map_err(export_err)?;
        w.write_attribute_string("lon", &xml_convert::to_string_f64(waypoint.longitude)).map_err(export_err)?;
        w.write_element_string("name", &waypoint.name).map_err(export_err)?;
        w.write_element_string("sym", sym_text).map_err(export_err)?;
        w.write_end_element().map_err(export_err)
    }

    /// The tracks of the selected courses (`WriteCourseTracks`).
    fn write_course_tracks(&self, w: &mut XmlTextWriter) -> Result<(), ExportError> {
        for &course_id in &self.settings.course_ids {
            if course_id.is_not_none() {
                self.write_course_track(w, course_id)?;
            }
        }
        Ok(())
    }

    /// The track of a normal course: its controls and the bends of its legs; score courses and courses with
    /// variations have none (`WriteCourseTrack`).
    fn write_course_track(&self, w: &mut XmlTextWriter, course_id: Id<Course>) -> Result<(), ExportError> {
        let course_view =
            CourseView::create_viewing_course_view(self.event_db, &crate::event_db::CourseDesignator::new(course_id))
                .map_err(export_err)?;
        if course_view.kind().map_err(export_err)? != CourseViewKind::Normal {
            return Ok(()); // don't show score courses or variation courses.
        }

        w.write_start_element("trk").map_err(export_err)?;
        w.write_element_string("name", course_view.course_name()).map_err(export_err)?;
        w.write_start_element("trkseg").map_err(export_err)?;

        for control_view in course_view.control_views() {
            if control_view.control_id.is_none() {
                continue;
            }
            let Some(wp) = self.waypoints.get(&control_view.control_id) else { continue };

            // Write the trackpoint.
            Self::write_track_point(w, wp)?;

            // If there are any bends in the next leg, write those.
            if let Some(leg_id) = control_view.leg_id.as_ref().and_then(|ids| ids.first()).filter(|id| id.is_not_none())
            {
                let leg = self.event_db.get_leg(*leg_id).map_err(export_err)?;
                if let Some(bends) = leg.bends.as_ref() {
                    for &bend_point in bends {
                        let (latitude, longitude) = self.lat_long(bend_point)?;
                        Self::write_track_bend_point(w, latitude, longitude)?;
                    }
                }
            }
        }

        w.write_end_element().map_err(export_err)?; // end trkseg
        w.write_end_element().map_err(export_err) // end trk
    }

    /// A track point of a control (`WriteTrackPoint`).
    fn write_track_point(w: &mut XmlTextWriter, waypoint: &Waypoint) -> Result<(), ExportError> {
        w.write_start_element("trkpt").map_err(export_err)?;
        w.write_attribute_string("lat", &xml_convert::to_string_f64(waypoint.latitude)).map_err(export_err)?;
        w.write_attribute_string("lon", &xml_convert::to_string_f64(waypoint.longitude)).map_err(export_err)?;
        w.write_element_string("name", &waypoint.name).map_err(export_err)?;
        w.write_end_element().map_err(export_err)
    }

    /// A track point of a bend of a leg (`WriteTrackBendPoint`).
    fn write_track_bend_point(w: &mut XmlTextWriter, latitude: f64, longitude: f64) -> Result<(), ExportError> {
        w.write_start_element("trkpt").map_err(export_err)?;
        w.write_attribute_string("lat", &xml_convert::to_string_f64(latitude)).map_err(export_err)?;
        w.write_attribute_string("lon", &xml_convert::to_string_f64(longitude)).map_err(export_err)?;
        w.write_end_element().map_err(export_err)
    }
}

/// The current version of the program (`VersionNumber.Current`).
const CURRENT_VERSION: &str = pp_graphics::version_number::CURRENT;

/// `Util.PrereleaseModifier(verString)`: "Alpha n", "Beta n", "RC n", nothing for a stable version, or " (n)"
/// below the alpha stage; nothing when the version cannot be read.
fn prerelease_modifier(ver_string: &str) -> String {
    use pp_graphics::version_number::{ALPHA, BETA, RC, STABLE};
    let Some([_, _, _, revision]) = parse_version(ver_string) else { return String::new() };
    let (format_string, number) = if revision >= STABLE {
        ("", 0)
    } else if revision >= RC {
        (misc_text::VERSION_RC(), (revision - RC) / 10)
    } else if revision >= BETA {
        (misc_text::VERSION_BETA(), (revision - BETA) / 10)
    } else if revision >= ALPHA {
        (misc_text::VERSION_ALPHA(), (revision - ALPHA) / 10)
    } else {
        (" ({0})", revision)
    };
    format_string.replace("{0}", &number.to_string())
}

/// `Util.PrettyVersionString(verString)`: "major.minor.build", the prerelease modifier and the patch number.
/// Only versions with four components are read (C# `Version.TryParse` also reads two and three; the program
/// version always has four).
pub fn pretty_version_string(ver_string: &str) -> String {
    let Some([major, minor, build, revision]) = parse_version(ver_string) else { return ver_string.to_string() };
    let mut modifier = prerelease_modifier(ver_string);
    if !modifier.is_empty() {
        modifier = format!(" {modifier}");
    }
    let mut pretty = format!("{major}.{minor}.{build}{modifier}");
    let patch = revision % 10;
    if patch > 0 {
        pretty.push_str(&format!(" ({} {patch})", misc_text::VERSION_PATCH()));
    }
    pretty
}

/// The four components of a version string, if it has exactly four non-negative numbers.
fn parse_version(ver_string: &str) -> Option<[i32; 4]> {
    let parts: Vec<i32> = ver_string.split('.').map(|p| p.trim().parse::<i32>().ok()).collect::<Option<_>>()?;
    let parts: [i32; 4] = parts.try_into().ok()?;
    parts.iter().all(|&p| p >= 0).then_some(parts)
}

/// `DateTime.UtcNow.ToString("s")`: the current UTC time as `yyyy-MM-ddTHH:mm:ss`.
fn utc_now_sortable() -> String {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date of a day number (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Maps between paper coordinates, the real world coordinates of a map and WGS84 latitude and longitude
/// (`CoordinateMapper`).
#[derive(Debug, Clone)]
pub struct CoordinateMapper {
    /// The scale of the map (`mapScale`).
    map_scale: f64,
    /// The grid scale factor (`gridScaleFactor`).
    grid_scale_factor: f64,
    /// The real world coordinates of the map (`realWorldCoords`).
    real_world_coords: RealWorldCoords,
    /// The projection of the map and WGS84 (`mapProjection`, `wgs1984Projection`), for a known projection.
    projections: Option<(Projection, Projection)>,
    /// The kind of projection of the map (`mapProjectionType`).
    map_projection_type: MapProjectionType,
    /// Whether the map has real world coordinates (`hasRealWorldCoords`).
    has_real_world_coords: bool,
}

impl CoordinateMapper {
    /// A mapper for a map (`new CoordinateMapper(map)`); `GpxMustBeOcadMap` without a map. A Proj4 string that
    /// cannot be read is an error, as the exception of DotSpatial.
    pub fn new(map: Option<&Map>) -> Result<CoordinateMapper, ExportError> {
        let map = map.ok_or_else(|| ExportError::new(misc_text::GPX_MUST_BE_OCAD_MAP().to_string()))?;
        let map_scale = f64::from(map.map_scale());
        let real_world_coords = map.real_world_coords();

        let mut mapper = CoordinateMapper {
            map_scale,
            grid_scale_factor: 0.0,
            real_world_coords: real_world_coords.clone(),
            projections: None,
            map_projection_type: MapProjectionType::None,
            has_real_world_coords: false,
        };
        if !real_world_coords.real_world_on
            && real_world_coords.real_world_angle == 0.0
            && real_world_coords.real_world_offset_x == 0.0
            && real_world_coords.real_world_offset_y == 0.0
        {
            mapper.has_real_world_coords = false;
            mapper.map_projection_type = MapProjectionType::None;
        } else {
            mapper.has_real_world_coords = true;
            mapper.grid_scale_factor = real_world_coords.grid_scale_factor;
            mapper.map_projection_type = real_world_coords.projection_type();
            if mapper.map_projection_type == MapProjectionType::Known {
                mapper.setup_projection(real_world_coords.proj4_string().unwrap_or(""))?;
            }
        }
        Ok(mapper)
    }

    /// The coordinate mapper of a map display: one for an OCAD map, `None` otherwise (`MapDisplay.CoordinateMapper`).
    pub fn of_map_display(map_display: &MapDisplay) -> Result<Option<CoordinateMapper>, ExportError> {
        match (map_display.map_type(), map_display.map()) {
            (MapType::OCAD, Some(map)) => CoordinateMapper::new(Some(map)).map(Some),
            _ => Ok(None),
        }
    }

    /// Whether the map has real world coordinates (`HasRealWorldCoords`).
    pub fn has_real_world_coords(&self) -> bool {
        self.has_real_world_coords
    }

    /// The kind of projection of the map (`MapProjectionType`).
    pub fn map_projection_type(&self) -> MapProjectionType {
        self.map_projection_type
    }

    /// Reads the projection of the map and WGS84 (`SetupProjection`).
    fn setup_projection(&mut self, proj4_string: &str) -> Result<(), ExportError> {
        let map_projection = Projection::from_proj4(proj4_string).map_err(export_err)?;
        let wgs1984 = Projection::from_proj4("+proj=longlat +ellps=WGS84 +datum=WGS84 +no_defs").map_err(export_err)?;
        self.projections = Some((map_projection, wgs1984));
        Ok(())
    }

    /// The real world coordinate of a paper coordinate, `None` without real world coordinates (`GetRealWorld`).
    pub fn get_real_world(&self, paper_coord: PointF) -> Option<(f64, f64)> {
        if !self.has_real_world_coords {
            return None;
        }
        let rwc = &self.real_world_coords;
        let factor = self.grid_scale_factor * self.map_scale / 1000.0;
        let (x, y) = (f64::from(paper_coord.x) * factor, f64::from(paper_coord.y) * factor);
        let ang = (-rwc.real_world_angle * std::f64::consts::PI) / 180.0;
        let mut real_x = x * ang.cos() - y * ang.sin();
        let mut real_y = x * ang.sin() + y * ang.cos();
        real_x += rwc.real_world_offset_x;
        real_y += rwc.real_world_offset_y;

        real_x -= rwc.real_world_local_offset_x;
        real_y -= rwc.real_world_local_offset_y;
        Some((real_x, real_y))
    }

    /// The latitude and longitude of a paper coordinate, `None` when it cannot be computed (`GetLatLong`).
    ///
    /// Deviation: where DotSpatial projects to infinite or NaN coordinates without an exception, the result is
    /// NaN (the callers treat NaN as a failure, as the C# GPX export does).
    pub fn get_lat_long(&self, paper_coord: PointF) -> Option<(f64, f64)> {
        let (real_x, real_y) = self.get_real_world(paper_coord)?;
        let (map_projection, wgs1984) = self.projections.as_ref()?;
        match project(map_projection, real_x, real_y, wgs1984) {
            Ok((longitude, latitude)) => Some((latitude, longitude)),
            Err(e) if e.is_coordinate() => Some((f64::NAN, f64::NAN)),
            Err(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version string of the program and the prerelease stages.
    #[test]
    fn pretty_version() {
        assert_eq!(pretty_version_string("4.0.0.220"), "4.0.0 Beta 2");
        assert_eq!(pretty_version_string("3.5.4.500"), "3.5.4");
        assert_eq!(pretty_version_string("3.2.0.110"), "3.2.0 Alpha 1");
        assert_eq!(pretty_version_string("3.2.0.503"), "3.2.0 (Patch 3)");
        assert_eq!(pretty_version_string("3.2.0.310"), "3.2.0 RC 1");
        assert_eq!(pretty_version_string("foo"), "foo");
    }

    /// The sortable UTC time has the form of `ToString("s")`.
    #[test]
    fn sortable_time() {
        let t = utc_now_sortable();
        assert_eq!(t.len(), 19);
        assert_eq!(&t[4..5], "-");
        assert_eq!(&t[10..11], "T");
    }
}
