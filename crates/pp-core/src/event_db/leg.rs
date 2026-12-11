//! `Leg` and `LegRoute`: the leg between two controls, with flagging, bends, gaps and alternative routes.

use super::control_point::ControlPoint;
use super::validate::ValidateInfo;
use crate::errors::ApplicationException;
use crate::geometry::PointF;
use crate::leg_gap::LegGap;
use crate::object_store::{Id, StorableObject};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;

/// The kinds of flagging of a leg (`FlaggingKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FlaggingKind {
    /// No flagging.
    #[default]
    None,
    /// All flagged.
    All,
    /// The beginning part of the leg is flagged.
    Begin,
    /// The end of the leg is flagged.
    End,
    /// The map issue point is drawn at the flag start/stop position.
    IssuePointMiddle,
}

/// An alternative route option for a leg (a route choice line), drawn by the course setter to compare the possible
/// route choices of the leg (`LegRoute`). The route always runs from the center of the start control of the leg to the
/// center of its end control; only the intermediate vertices are stored, so the ends follow the controls when they
/// move.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LegRoute {
    /// Intermediate vertices of the route; may be empty (`points`).
    pub points: Vec<PointF>,
    /// True if the course setter marked this route as the best route of the leg; at most one route of a leg is
    /// marked. Without a mark, the best route is the shortest one.
    pub preferred: bool,
}

impl LegRoute {
    /// Creates a route with the given intermediate vertices, not marked as the best route.
    pub fn new(points: Vec<PointF>) -> LegRoute {
        LegRoute { points, preferred: false }
    }

    /// Creates a route with the given intermediate vertices and best-route mark.
    pub fn with_preferred(points: Vec<PointF>, preferred: bool) -> LegRoute {
        LegRoute { points, preferred }
    }
}

/// A leg describes the leg between two controls. Not all legs have a leg object; it is used only if the leg is
/// all or partly flagged, has bends, has gaps or has alternative routes (`Leg`).
#[derive(Debug, Clone, Default)]
pub struct Leg {
    /// Start of the leg (`controlId1`).
    pub control_id1: Id<ControlPoint>,
    /// End of the leg (`controlId2`).
    pub control_id2: Id<ControlPoint>,
    /// What kind of flagging (`flagging`).
    pub flagging: FlaggingKind,
    /// Start or stop of the flagging, if the kind is begin or end; this point is always in the bends too. For
    /// `FlaggingKind::IssuePointMiddle`, the point of the map issue point (`flagStartStop`).
    pub flag_start_stop: PointF,
    /// Bends in the leg (`bends`).
    pub bends: Option<Vec<PointF>>,
    /// Gaps in the leg; `None` if no gaps (`gaps`).
    pub gaps: Option<Vec<LegGap>>,
    /// Alternative route options drawn by the course setter; `None` if none (`routes`).
    pub routes: Option<Vec<LegRoute>>,
}

impl Leg {
    /// Creates a leg between two controls (`new Leg(controlId1, controlId2)`).
    pub fn new(control_id1: Id<ControlPoint>, control_id2: Id<ControlPoint>) -> Leg {
        Leg { control_id1, control_id2, ..Leg::default() }
    }

    /// Is the leg vacuous, the same as no leg object (`IsVacuous`)?
    pub fn is_vacuous(&self) -> bool {
        self.flagging == FlaggingKind::None
            && self.bends.is_none()
            && self.gaps.is_none()
            && self.routes.as_ref().is_none_or(Vec::is_empty)
    }

    /// Does this specific flagging kind require a flag start/stop position (`NeedsFlaggingStartStopPosition`)?
    pub fn needs_flagging_start_stop_position(flagging_kind: FlaggingKind) -> bool {
        matches!(flagging_kind, FlaggingKind::Begin | FlaggingKind::End | FlaggingKind::IssuePointMiddle)
    }

    /// Checks the leg (`Validate`): the first rule that is broken is returned as an `ApplicationException`.
    pub fn validate(&self, id: Id<Leg>, validate_info: &ValidateInfo) -> Result<(), ApplicationException> {
        if self.control_id1.is_none() || self.control_id2.is_none() {
            return Err(ApplicationException::new(format!("Leg {id} must have valid start/end controls")));
        }

        let db = validate_info.db()?;
        db.check_control_id(self.control_id1)?;
        db.check_control_id(self.control_id2)?;

        if Leg::needs_flagging_start_stop_position(self.flagging) {
            let found = self.bends.as_ref().is_some_and(|bends| bends.contains(&self.flag_start_stop));
            if !found {
                return Err(ApplicationException::new(format!(
                    "Leg {id} has a flagStartStop that isn't in the bends array"
                )));
            }
        }
        Ok(())
    }

    /// Reads a list of `location` elements as points (the content of `bends`, and of a `route`).
    fn read_locations(xmlinput: &mut XmlInput) -> Result<Vec<PointF>, XmlInputError> {
        let mut list = Vec::new();
        let mut first = true;
        while xmlinput.find_sub_element(first, &["location"])? {
            let x = xmlinput.get_attribute_float("x")?;
            let y = xmlinput.get_attribute_float("y")?;
            list.push(PointF::new(x, y));
            xmlinput.skip()?;
            first = false;
        }
        Ok(list)
    }

    /// Writes a `location` element for a point.
    fn write_location(xmloutput: &mut XmlTextWriter, location: PointF) -> Result<(), XmlWriterError> {
        xmloutput.write_start_element("location")?;
        xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(location.x))?;
        xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(location.y))?;
        xmloutput.write_end_element()
    }
}

impl PartialEq for Leg {
    /// Field by field (`Equals`); the flag position only counts for the kinds that need one, and no routes
    /// equals an empty list of routes.
    fn eq(&self, other: &Self) -> bool {
        other.control_id1 == self.control_id1
            && other.control_id2 == self.control_id2
            && other.flagging == self.flagging
            && !(Leg::needs_flagging_start_stop_position(self.flagging)
                && other.flag_start_stop != self.flag_start_stop)
            && other.bends == self.bends
            && other.gaps == self.gaps
            && self.routes.as_deref().unwrap_or(&[]) == other.routes.as_deref().unwrap_or(&[])
    }
}

impl StorableObject for Leg {
    /// The element name, `leg`.
    fn element_name(&self) -> &str {
        "leg"
    }

    /// Reads the attributes and the sub-elements of a `leg` element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.control_id1 = Id::new(xmlinput.get_attribute_int("start-control")?);
        self.control_id2 = Id::new(xmlinput.get_attribute_int("end-control")?);

        let mut first = true;
        while xmlinput.find_sub_element(first, &["flagging", "bends", "gaps", "routes"])? {
            let element = xmlinput.name().to_string();
            match element.as_str() {
                "flagging" => {
                    let flag_kind = xmlinput.get_attribute_string("kind")?;
                    self.flagging = match flag_kind.as_str() {
                        "none" => FlaggingKind::None,
                        "beginning-part" => FlaggingKind::Begin,
                        "end-part" => FlaggingKind::End,
                        "map-issue-middle" => FlaggingKind::IssuePointMiddle,
                        "all" => FlaggingKind::All,
                        _ => return Err(xmlinput.bad_xml(&format!("Invalid flagging kind '{flag_kind}'"))),
                    };

                    if Leg::needs_flagging_start_stop_position(self.flagging) {
                        let x = xmlinput.get_attribute_float("x")?;
                        let y = xmlinput.get_attribute_float("y")?;
                        self.flag_start_stop = PointF::new(x, y);
                    }

                    xmlinput.skip()?;
                }

                "bends" => {
                    self.bends = Some(Leg::read_locations(xmlinput)?);
                }

                "gaps" => {
                    let mut gaps_list = Vec::new();
                    let mut first_gap = true;
                    while xmlinput.find_sub_element(first_gap, &["gap"])? {
                        let start = xmlinput.get_attribute_float("start")?;
                        let length = xmlinput.get_attribute_float("length")?;
                        gaps_list.push(LegGap::new(start, length));
                        xmlinput.skip()?;
                        first_gap = false;
                    }
                    self.gaps = Some(gaps_list);
                }

                "routes" => {
                    let mut route_list = Vec::new();
                    let mut first_route = true;
                    while xmlinput.find_sub_element(first_route, &["route"])? {
                        // Older files may have "climb" and "climb-manual" attributes: they are ignored.
                        let preferred = xmlinput.get_attribute_bool_or("preferred", false)?;
                        let points = Leg::read_locations(xmlinput)?;
                        route_list.push(LegRoute::with_preferred(points, preferred));
                        first_route = false;
                    }
                    self.routes = if route_list.is_empty() { None } else { Some(route_list) };
                }

                _ => {}
            }

            first = false;
        }
        Ok(())
    }

    /// Writes the attributes and the sub-elements of a `leg` element (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        xmloutput.write_attribute_string("start-control", &xml_convert::to_string_i32(self.control_id1.id))?;
        xmloutput.write_attribute_string("end-control", &xml_convert::to_string_i32(self.control_id2.id))?;

        if self.flagging != FlaggingKind::None {
            // Flagging element: what kind of flagging and the start/stop point.
            let flag_kind = match self.flagging {
                FlaggingKind::Begin => "beginning-part",
                FlaggingKind::End => "end-part",
                FlaggingKind::IssuePointMiddle => "map-issue-middle",
                FlaggingKind::All | FlaggingKind::None => "all",
            };

            xmloutput.write_start_element("flagging")?;
            xmloutput.write_attribute_string("kind", flag_kind)?;
            if self.flagging != FlaggingKind::All {
                xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(self.flag_start_stop.x))?;
                xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(self.flag_start_stop.y))?;
            }
            xmloutput.write_end_element()?;
        }

        if let Some(bends) = self.bends.as_ref().filter(|b| !b.is_empty()) {
            xmloutput.write_start_element("bends")?;
            for &location in bends {
                Leg::write_location(xmloutput, location)?;
            }
            xmloutput.write_end_element()?;
        }

        if let Some(gaps) = self.gaps.as_ref().filter(|g| !g.is_empty()) {
            xmloutput.write_start_element("gaps")?;
            for gap in gaps {
                xmloutput.write_start_element("gap")?;
                xmloutput.write_attribute_string("start", &xml_convert::to_string_f32(gap.distance_from_start))?;
                xmloutput.write_attribute_string("length", &xml_convert::to_string_f32(gap.length))?;
                xmloutput.write_end_element()?;
            }
            xmloutput.write_end_element()?;
        }

        if let Some(routes) = self.routes.as_ref().filter(|r| !r.is_empty()) {
            // Alternative route options.
            xmloutput.write_start_element("routes")?;
            for route in routes {
                xmloutput.write_start_element("route")?;
                if route.preferred {
                    xmloutput.write_attribute_string("preferred", &xml_convert::to_string_bool(true))?;
                }
                for &location in &route.points {
                    Leg::write_location(xmloutput, location)?;
                }
                xmloutput.write_end_element()?;
            }
            xmloutput.write_end_element()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_output::Formatting;

    /// Writes a leg as a `leg` element and reads it back (`RoundTripLeg`, one object).
    fn round_trip(leg: &Leg) -> (String, Leg) {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("legs").unwrap();
        w.write_start_element(leg.element_name()).unwrap();
        w.write_attribute_string("id", "1").unwrap();
        leg.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();

        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        input.read().unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "leg");
        let mut read = Leg::default();
        read.read_attributes_and_content(&mut input).unwrap();
        (text, read)
    }

    /// Legs with every kind of flagging, bends, gaps and routes survive write and read.
    #[test]
    fn round_trip_legs() {
        let ids = (Id::<ControlPoint>::new(1), Id::<ControlPoint>::new(2));
        let mut legs = vec![Leg::new(ids.0, ids.1)];

        let mut leg = Leg::new(ids.0, ids.1);
        leg.flagging = FlaggingKind::All;
        legs.push(leg);

        let mut leg = Leg::new(ids.0, ids.1);
        leg.flagging = FlaggingKind::Begin;
        leg.flag_start_stop = PointF::new(5.0, -7.5);
        leg.bends = Some(vec![leg.flag_start_stop, PointF::new(17.0, 6.0)]);
        legs.push(leg);

        let mut leg = Leg::new(ids.0, ids.1);
        leg.flagging = FlaggingKind::IssuePointMiddle;
        leg.flag_start_stop = PointF::new(1.5, 2.5);
        leg.bends = Some(vec![PointF::new(1.5, 2.5)]);
        leg.gaps = Some(vec![LegGap::new(1.5, 2.0), LegGap::new(7.0, 0.5)]);
        legs.push(leg);

        let mut leg = Leg::new(ids.0, ids.1);
        leg.flagging = FlaggingKind::End;
        leg.flag_start_stop = PointF::new(-1.0, 3.0);
        leg.bends = Some(vec![PointF::new(-1.0, 3.0), PointF::new(0.5, 0.25)]);
        leg.routes = Some(vec![
            LegRoute::new(vec![PointF::new(3.0, 4.0), PointF::new(5.5, 6.5)]),
            LegRoute::new(Vec::new()),
            LegRoute::with_preferred(vec![PointF::new(1.0, 1.0)], true),
        ]);
        legs.push(leg);

        for leg in legs {
            let (xml, read) = round_trip(&leg);
            assert_eq!(read, leg, "{xml}");
            assert_eq!(round_trip(&read).0, xml);
        }
    }

    /// The climb attributes of older files are ignored, and only a marked route writes `preferred`.
    #[test]
    fn old_climb_attributes_are_ignored() {
        let text = "<?xml version=\"1.0\"?><leg start-control=\"1\" end-control=\"2\"><routes>\
                    <route climb=\"12\" climb-manual=\"true\"><location x=\"1\" y=\"2\" /></route>\
                    <route climb=\"0\" preferred=\"true\" /></routes></leg>";
        let mut input = XmlInput::from_text(text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "leg");
        let mut read = Leg::default();
        read.read_attributes_and_content(&mut input).unwrap();
        let routes = read.routes.clone().unwrap();
        assert_eq!(
            routes,
            vec![LegRoute::new(vec![PointF::new(1.0, 2.0)]), LegRoute::with_preferred(Vec::new(), true)]
        );
        let (xml, _) = round_trip(&read);
        assert!(!xml.contains("climb"), "{xml}");
        assert_eq!(xml.matches("preferred").count(), 1, "{xml}");
    }

    /// Vacuous legs and the flag position rule of `Equals`.
    #[test]
    fn vacuous_and_equality() {
        let mut leg = Leg::new(Id::new(1), Id::new(2));
        assert!(leg.is_vacuous());
        leg.routes = Some(Vec::new());
        assert!(leg.is_vacuous());
        leg.routes = Some(vec![LegRoute::new(Vec::new())]);
        assert!(!leg.is_vacuous());
        assert!(!leg.routes.as_ref().unwrap()[0].preferred);

        let mut a = Leg::new(Id::new(1), Id::new(2));
        a.flag_start_stop = PointF::new(1.0, 1.0);
        let mut b = a.clone();
        b.flag_start_stop = PointF::new(2.0, 2.0);
        assert_eq!(a, b);
        a.flagging = FlaggingKind::End;
        b.flagging = FlaggingKind::End;
        assert_ne!(a, b);
    }
}
