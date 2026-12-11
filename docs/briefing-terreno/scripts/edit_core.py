import re,sys
def sub(path, old, new, count=1):
    s=open(path).read()
    n=s.count(old)
    if n!=count: sys.exit(f"{path}: expected {count} got {n} for {old[:70]!r}")
    open(path,'w').write(s.replace(old,new))
def cut(path, start, end_incl):
    s=open(path).read()
    i=s.index(start); j=s.index(end_incl,i)+len(end_incl)
    open(path,'w').write(s[:i]+s[j:])

# controller/mod.rs
p='crates/pp-core/src/controller/mod.rs'
sub(p,'use crate::terrain_manager::{TerrainManager, TerrainServices};\n','')
sub(p,'''    /// The change number of the state kept in the controller; the terrain manager increments it from its thread
    /// when a model is ready (`changeNum`).
    change_num: Arc<AtomicI64>,
    /// The terrain model of the map, used to compute climb (`terrainManager`).
    terrain_manager: TerrainManager,
''','''    /// The change number of the state kept in the controller (`changeNum`).
    change_num: Arc<AtomicI64>,
''')
sub(p,'        let terrain_manager = Controller::new_terrain_manager(&services, &change_num);\n','')
sub(p,'            change_num,\n            terrain_manager,\n','            change_num,\n')
cut(p,'    /// A terrain manager whose finished models increment the change number.\n','        )\n    }\n\n')
sub(p,'''        // The terrain model is built on another thread; when it is ready, the change number tells the UI to update.
        self.terrain_manager = Controller::new_terrain_manager(&self.services, &self.change_num);
''','')

# controller/commands.rs
p='crates/pp-core/src/controller/commands.rs'
sub(p,'use crate::climb_source::TerrainModelState;\n','')
sub(p,'use pp_terrain::map_source::{MapInventory, MapTerrainModel};\n','')
sub(p,'use crate::distance_climb_report::{DistanceClimbReport, ViewerCourse};','use crate::distance_climb_report::DistanceClimbReport;')
sub(p,'so that the terrain model computes it again\n    /// (`ResetLegRouteClimbToAuto`).','so that it is no longer counted as entered by\n    /// hand (`ResetLegRouteClimbToAuto`).')
sub(p,'''    // Terrain
    // -----------------------------------------------------------------------------------------------------------

    /// Measures the active course along the best route options, the climbs not entered by hand computed from the
    /// terrain model when it is ready (`GetDistanceClimbReport`).
    pub fn get_distance_climb_report(&mut self) -> ControllerResult<DistanceClimbReport> {
        self.terrain_manager.update(self.doc.event_db());
        let designator = self.active_designator()?;
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        Ok(DistanceClimbReport::create_with_climb_source(self.doc.event_db(), &view, Some(&self.terrain_manager))?)
    }
''','''    // Distance and climb
    // -----------------------------------------------------------------------------------------------------------

    /// Measures the active course along the best route options, with the climbs entered by hand
    /// (`GetDistanceClimbReport`).
    pub fn get_distance_climb_report(&mut self) -> ControllerResult<DistanceClimbReport> {
        let designator = self.active_designator()?;
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        Ok(DistanceClimbReport::create(self.doc.event_db(), &view)?)
    }
''')
cut(p,'    /// The state of the terrain model, brought up to date with the event first (`TerrainModelState`).\n','''            file_loader_provider: self.services.map.file_loader_provider.clone(),
        }
    }

''')
cut(p,'    /// Builds a terrain model of the OCAD map with some settings, on another thread,','''        Err(ControllerError::invalid_operation("The export of the terrain model (TerrainExporter) is not ported yet."))
    }

''')

# climb_source.rs
p='crates/pp-core/src/climb_source.rs'
cut(p,'/// The state of the terrain model (`TerrainModelState`).\n','    Failed,\n}\n\n')
sub(p,'''//! `IClimbSource` and `TerrainModelState` (lines 22 to 55 of `TerrainManager.cs`).
//!
//! The rest of `TerrainManager` (loading the terrain model from the map) is
//! [`crate::terrain_manager::TerrainManager`] (phase 3, batch 13), which implements [`IClimbSource`]; the tests
//! of the distance and climb report use a mock.''','''//! `IClimbSource` (from `TerrainManager.cs`).
//!
//! The terrain model that implemented it in the C# program is not part of this program (it lives in the
//! TerrainModel-fork-rust repository); the distance and climb report still takes an optional climb source, and its
//! tests use a mock.''')

# lib.rs
p='crates/pp-core/src/lib.rs'
sub(p,'pub mod terrain_manager;\n','')
sub(p,'    assert_send_sync::<terrain_manager::TerrainManager>();\n','')

# distance_climb_report.rs
p='crates/pp-core/src/distance_climb_report.rs'
sub(p,'''//! - `CreateViewerCourses` returns the `PurplePen.Terrain.Export` types of the terrain library. `pp-core` does
//!   not depend on `pp-terrain`, so the three small data types ([`ViewerClimbKind`], [`ViewerLeg`],
//!   [`ViewerCourse`]) are defined here with the same fields; the application maps them to the terrain export.
''','''//! - `CreateViewerCourses` (the courses of the 3D terrain viewer) is not ported: the terrain model is not part
//!   of this program.
''')
cut(p,'/// Where the climb of a leg shown in the viewer comes from (`ViewerClimbKind` of the terrain export).\n','    pub total_climb_uncertainty: f64,\n}\n\n')
cut(p,'    /// Measures every course of the event that has legs (score courses have none), as in the Distance and\n','''        Ok(courses)
    }

''')
sub(p,'''        let courses = DistanceClimbReport::create_viewer_courses(&db, Some(&MockClimbSource)).unwrap();
        assert!(!courses.is_empty());
        assert!(courses.iter().all(|c| !c.legs.is_empty()));
''','')
