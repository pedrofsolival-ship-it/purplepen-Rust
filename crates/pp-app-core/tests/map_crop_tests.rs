//! The crop of the map: saved in the event file for the event, a course and a part, the crop that applies to each
//! (part, else course, else event), undo, the map left white outside the crop (faded while it is edited), and the
//! save of an edited map into its own file with a dated backup.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::Path;
use std::sync::Arc;

use pp_core::change_event;
use pp_core::core_map_util::NoMapProbe;
use pp_core::event_db::{CourseDesignator, EventDB, MapCrop, MapType};
use pp_core::geometry::{PointF, RectangleF, create_inverted_rectangle_transform};
use pp_core::map_display::MapDisplay;
use pp_core::map_editor::save::save_map_with_backup;
use pp_core::object_store::Id;
use pp_core::query_event;
use pp_core::undo::UndoMgr;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::graphics_target::GraphicsBitmap;

fn demo_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen")
}

fn load(path: &Path) -> EventDB {
    let mut event_db = EventDB::new(UndoMgr::new(10));
    event_db.load(&path.to_string_lossy(), "en-US", &NoMapProbe).expect("the event must load");
    event_db
}

fn set_crop(db: &mut EventDB, designator: &CourseDesignator, crop: Option<MapCrop>) {
    db.undo_mgr_mut().begin_command(1, "Crop").unwrap();
    change_event::change_map_crop(db, designator, crop).unwrap();
    db.undo_mgr_mut().end_command(1).unwrap();
}

#[test]
fn crops_are_saved_inherited_and_undone() {
    let mut db = load(&demo_path());
    let event_crop = MapCrop::rectangle(RectangleF::from_ltrb(-50.0, -40.0, 60.0, 70.0));
    let course_crop = MapCrop::polygon(vec![
        PointF::new(0.0, 0.0),
        PointF::new(30.0, 0.0),
        PointF::new(30.0, 20.0),
        PointF::new(10.0, 35.5),
    ]);
    let part_crop = MapCrop { enabled: false, ..MapCrop::rectangle(RectangleF::from_ltrb(1.0, 2.0, 3.0, 4.0)) };
    let (c1, c2) = (Id::new(1), Id::new(2));

    set_crop(&mut db, &CourseDesignator::all_controls(), Some(event_crop.clone()));
    set_crop(&mut db, &CourseDesignator::new(c1), Some(course_crop.clone()));
    set_crop(&mut db, &CourseDesignator::with_part(c1, 0), Some(part_crop.clone()));

    // Saved and read back.
    let folder = common::new_temp_folder("map_crop");
    let saved = folder.join("crop.ppen");
    db.save(&saved.to_string_lossy()).unwrap();
    let text = std::fs::read_to_string(&saved).unwrap();
    assert_eq!(text.matches("<map-crop").count(), 3, "{text}");
    let mut db = load(&saved);
    assert_eq!(db.get_event().map_crop.as_ref(), Some(&event_crop));
    assert_eq!(db.get_course(c1).unwrap().map_crop.as_ref(), Some(&course_crop));
    assert_eq!(db.get_course(c1).unwrap().part_map_crops.get(&0), Some(&part_crop));

    // The crop that applies: the part, else the course, else the event.
    let crop = |db: &EventDB, d: CourseDesignator| query_event::get_map_crop(db, &d).unwrap();
    assert_eq!(crop(&db, CourseDesignator::with_part(c1, 0)), Some(part_crop.clone()));
    assert_eq!(crop(&db, CourseDesignator::with_part(c1, 1)), Some(course_crop.clone()));
    assert_eq!(crop(&db, CourseDesignator::new(c1)), Some(course_crop.clone()));
    assert_eq!(crop(&db, CourseDesignator::new(c2)), Some(event_crop.clone()));
    assert_eq!(crop(&db, CourseDesignator::all_controls()), Some(event_crop.clone()));
    // A crop switched off clips nothing.
    assert!(part_crop.clip_polygon().is_none());

    // Removing the crop of the course is one command, undone at once.
    set_crop(&mut db, &CourseDesignator::new(c1), None);
    assert_eq!(crop(&db, CourseDesignator::new(c1)), Some(event_crop.clone()));
    db.undo().unwrap();
    assert_eq!(crop(&db, CourseDesignator::new(c1)), Some(course_crop));
    let _ = std::fs::remove_dir_all(&folder);
}

/// Draws the sample map on a 200 × 200 white bitmap and gives it.
fn render(display: &MapDisplay, bounds: RectangleF) -> Box<dyn GraphicsBitmap> {
    let provider = Arc::clone(&display.services().bitmap_graphics_target_provider);
    let mut target = provider
        .create_bitmap_graphics_target(200, 200, CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0), display.color_converter())
        .unwrap();
    let transform = create_inverted_rectangle_transform(bounds, RectangleF::new(0.0, 0.0, 200.0, 200.0));
    target.push_transform(&transform).unwrap();
    display.draw(target.as_mut(), bounds, bounds.width / 200.0, None).unwrap();
    target.pop_transform().unwrap();
    target.finish_bitmap().unwrap()
}

/// The pixels of the left quarter of the bitmap that are not white, and those of the middle.
fn not_white(bitmap: &dyn GraphicsBitmap) -> (usize, usize) {
    let (mut outside, mut inside) = (0, 0);
    for y in (0..200).step_by(2) {
        for x in (0..200).step_by(2) {
            let c = bitmap.get_pixel(x, y).unwrap();
            if c.r < 250 || c.g < 250 || c.b < 250 {
                if x < 50 {
                    outside += 1;
                } else if (70..130).contains(&x) && (70..130).contains(&y) {
                    inside += 1;
                }
            }
        }
    }
    (outside, inside)
}

#[test]
fn the_map_is_white_outside_the_crop() {
    let Some(map_file) = common::find_sample_map() else { return };
    let mut display = MapDisplay::new(common::map_services());
    display.set_map_file(MapType::OCAD, &map_file.to_string_lossy()).unwrap();
    let bounds = display.map_bounds();
    let side = bounds.width.min(bounds.height);
    let view =
        RectangleF::new(bounds.x + (bounds.width - side) / 2.0, bounds.y + (bounds.height - side) / 2.0, side, side);
    // The crop: the middle half of the view.
    let crop = RectangleF::new(view.x + side / 4.0, view.y + side / 4.0, side / 2.0, side / 2.0);

    let (full_outside, full_inside) = not_white(render(&display, view).as_ref());
    assert!(full_outside > 100 && full_inside > 100, "{full_outside} {full_inside}");

    display.set_map_crop(MapCrop::rectangle(crop).clip_polygon().map(<[_]>::to_vec));
    let (outside, inside) = not_white(render(&display, view).as_ref());
    assert_eq!(outside, 0, "the map outside the crop is white");
    assert_eq!(inside, full_inside, "the map inside the crop is unchanged");

    // While the crop is edited the map outside is faded, not hidden; printing always hides it.
    display.set_map_crop_veiled(true);
    let (veiled_outside, _) = not_white(render(&display, view).as_ref());
    assert!(veiled_outside > 0);
    display.set_printing(true);
    assert_eq!(not_white(render(&display, view).as_ref()).0, 0);
}

#[test]
fn an_edited_map_is_saved_with_a_backup() {
    let Some(map_file) = common::find_sample_map() else { return };
    let folder = common::new_temp_folder("map_save");
    let copy = folder.join("Mapa.ocd");
    std::fs::copy(&map_file, &copy).unwrap();
    let original = std::fs::read(&copy).unwrap();

    let services = common::map_services();
    let mut map = pp_map::map::Map::new(Arc::clone(&services.text_metrics));
    let format = pp_map::ocad::io::read_file(&copy.to_string_lossy(), &mut map).unwrap();
    let symbols = map.all_symbols().len();

    let mut backup_done = false;
    let backup = save_map_with_backup(&map, &copy, format, &mut backup_done, "2026-12-12").unwrap();
    assert_eq!(backup, Some(folder.join("Mapa.2026-12-12.ocd.bak")));
    assert!(backup_done);
    assert_eq!(std::fs::read(folder.join("Mapa.2026-12-12.ocd.bak")).unwrap(), original);
    // A second save of the session makes no new backup.
    assert_eq!(save_map_with_backup(&map, &copy, format, &mut backup_done, "2026-12-12").unwrap(), None);

    let mut reread = pp_map::map::Map::new(Arc::clone(&services.text_metrics));
    pp_map::ocad::io::read_file(&copy.to_string_lossy(), &mut reread).unwrap();
    assert_eq!(reread.all_symbols().len(), symbols);
    assert_eq!(common::file_names(&folder), vec!["Mapa.2026-12-12.ocd.bak".to_string(), "Mapa.ocd".to_string()]);
    let _ = std::fs::remove_dir_all(&folder);
}
