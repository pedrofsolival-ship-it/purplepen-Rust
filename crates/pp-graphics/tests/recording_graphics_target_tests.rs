//! Port of `PurplePen-LEVE/src/MapModel/Map_Skia.Tests/RecordingGraphicsTargetTests.cs` (NUnit, 15 `[Test]` methods)
//! against `pp_graphics`. The eight methods that do not need a bitmap back end are ported with their names (in
//! snake_case), their order and their assertions. The seven rendering methods need the Skia back end (batch 10)
//! and are ported in `pp-skia/tests/recording_rendering_tests.rs`; here each one is a one-line comment.
//!
//! Differences from the C# tests, all in the back end and not in the assertions:
//!
//! - the C# tests play back into a `Skia_GraphicsTarget` and compare bitmaps; here the playbacks go into a
//!   [`LoggingGraphicsTarget`] and the call logs are compared (the `Assert.AreEqual(expected.Bytes, actual.Bytes)`
//!   of `ChangingInputsDoesNotAffectPlayback` becomes a comparison of the logs of two playbacks);
//! - `new SkiaBitmapGraphicsLoader()` is [`LoggingBitmapLoader`] (no bitmap is drawn by these tests);
//! - `object x = new object()` is [`GraphicsKey::new`], and the C# weak references to keys are weak references to
//!   the [`KeyCell`] owners of the keys (see `keys_not_referenced_after_end_recording`);
//! - the C# `GC.Collect` calls are not needed: a dropped `Arc` is freed at once.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::color::Color;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{PointF, RectangleF, SizeF};
use pp_graphics::graphics_target::{
    BrushTarget, GraphicsError, GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsTarget, KeyCell,
    TextEffects,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::logging_graphics_target::{LoggingBitmapLoader, LoggingGraphicsTarget};
use pp_graphics::matrix::Matrix;
use pp_graphics::recording_graphics_target::{CancellationToken, RecordingGraphicsTarget};
use std::sync::{Arc, Weak};

// RecordingSimpleLines: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// RecordingPaths: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// RecordingClipping: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// RecordingText: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// RecordingBitmap: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// RecordingBitmapPart: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// C#: RecordingGraphicsTargetTests.RecordingPatternBrush
//
// The C# test checks the rendering against a baseline PNG, which has no call-level counterpart. Here the check is
// that a recording of the pattern brush, played back on a logging target, gives the same call log as drawing the
// same calls directly on a logging target.
#[test]
fn recording_pattern_brush() {
    let mut direct = LoggingGraphicsTarget::new();
    draw_pattern_brush_scene(&mut direct);

    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    draw_pattern_brush_scene(&mut recorder);
    recorder.end_recording().unwrap();
    let mut played = LoggingGraphicsTarget::new();
    recorder.playback(&mut played).unwrap();

    assert_eq!(direct.log(), played.log());
}

// RecordingMapRender: ported in pp-skia/tests/recording_rendering_tests.rs (needs the Skia back end).

// C#: RecordingGraphicsTargetTests.PlaybackBeforeEndRecordingThrows
#[test]
fn playback_before_end_recording_throws() {
    let recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    let mut target = LoggingGraphicsTarget::new();
    assert!(recorder.is_recording());
    assert!(matches!(recorder.playback(&mut target), Err(GraphicsError::InvalidOperation(_))));
}

// C#: RecordingGraphicsTargetTests.DrawingAfterEndRecordingThrows
#[test]
fn drawing_after_end_recording_throws() {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    let pen_key = GraphicsKey::new();
    recorder
        .create_pen(pen_key, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0), 1.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0)
        .unwrap();
    recorder.end_recording().unwrap();

    assert!(!recorder.is_recording());
    assert!(matches!(
        recorder.draw_line(pen_key, PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)),
        Err(GraphicsError::InvalidOperation(_))
    ));
    assert!(matches!(
        recorder.create_solid_brush(GraphicsKey::new(), CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)),
        Err(GraphicsError::InvalidOperation(_))
    ));
    assert!(matches!(recorder.end_recording(), Err(GraphicsError::InvalidOperation(_))));
}

// C#: RecordingGraphicsTargetTests.PlaybackAfterDisposeThrows
#[test]
fn playback_after_dispose_throws() {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    recorder.end_recording().unwrap();
    recorder.dispose();

    let mut target = LoggingGraphicsTarget::new();
    assert!(matches!(recorder.playback(&mut target), Err(GraphicsError::ObjectDisposed(_))));
}

// C#: RecordingGraphicsTargetTests.PlaybackCanceled
#[test]
fn playback_canceled() {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    let brush_key = GraphicsKey::new();
    recorder.create_solid_brush(brush_key, CmykColor::from_color(Color::from_rgb(255, 0, 0))).unwrap();
    recorder.fill_rectangle(brush_key, RectangleF::new(0.0, 0.0, 5.0, 5.0)).unwrap();
    recorder.end_recording().unwrap();

    let token = CancellationToken::new();
    let mut target = LoggingGraphicsTarget::new();
    // Not canceled: plays back normally.
    recorder.playback_with_cancellation(&mut target, &token).unwrap();

    // Canceled: fails.
    token.cancel();
    assert!(matches!(recorder.playback_with_cancellation(&mut target, &token), Err(GraphicsError::Canceled)));
}

// C#: RecordingGraphicsTargetTests.HasObjects
#[test]
fn has_objects() {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    let path_key = GraphicsKey::new();
    let brush_key = GraphicsKey::new();
    let pen_key = GraphicsKey::new();
    let font_key = GraphicsKey::new();

    assert!(!recorder.has_path(path_key).unwrap());
    assert!(!recorder.has_brush(brush_key).unwrap());
    assert!(!recorder.has_pen(pen_key).unwrap());
    assert!(!recorder.has_font(font_key).unwrap());

    recorder
        .create_path(
            path_key,
            &[
                GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![PointF::new(0.0, 0.0)]),
                GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![PointF::new(1.0, 1.0)]),
            ],
            AreaFillMode::Winding,
        )
        .unwrap();
    recorder.create_solid_brush(brush_key, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
    recorder.create_pen_brush(pen_key, brush_key, 1.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0).unwrap();
    recorder.create_font(font_key, "Arial", 10.0, TextEffects::REGULAR).unwrap();

    assert!(recorder.has_path(path_key).unwrap());
    assert!(recorder.has_brush(brush_key).unwrap());
    assert!(recorder.has_pen(pen_key).unwrap());
    assert!(recorder.has_font(font_key).unwrap());

    assert!(matches!(
        recorder.create_solid_brush(brush_key, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)),
        Err(GraphicsError::InvalidOperation(_))
    ));

    // Setting intensity destroys pens and brushes, but not paths and fonts.
    recorder.set_intensity(0.5).unwrap();
    assert_eq!(recorder.intensity(), 0.5);
    assert!(recorder.has_path(path_key).unwrap());
    assert!(!recorder.has_brush(brush_key).unwrap());
    assert!(!recorder.has_pen(pen_key).unwrap());
    assert!(recorder.has_font(font_key).unwrap());
}

// C#: RecordingGraphicsTargetTests.ChangingInputsDoesNotAffectPlayback
//
// The C# test draws directly as the reference and compares the bitmaps. Here the reference is the log of a playback
// of a recording whose inputs were not changed, and the actual value is the log of a playback of a recording whose
// inputs were changed after each call. The two logs must be equal.
#[test]
fn changing_inputs_does_not_affect_playback() {
    // The reference: record without changing the inputs, then play back.
    let expected = {
        let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
        draw_mutable_inputs(&mut recorder, false);
        recorder.end_recording().unwrap();
        let mut target = LoggingGraphicsTarget::new();
        recorder.playback(&mut target).unwrap();
        target.log()
    };

    // Record, then change all the inputs before playing back.
    let actual = {
        let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
        draw_mutable_inputs(&mut recorder, true);
        recorder.end_recording().unwrap();
        let mut target = LoggingGraphicsTarget::new();
        recorder.playback(&mut target).unwrap();
        target.log()
    };

    assert_eq!(expected, actual);
}

// C#: RecordingGraphicsTargetTests.KeysNotReferencedAfterEndRecording
//
// The C# test checks with weak references and the garbage collector that the recorder keeps no key of the caller.
// A `GraphicsKey` is a plain value that refers to nothing, so the weak references here point to the `KeyCell`
// owners of the keys: if the recorder kept a reference to an owner, the owner would stay alive.
#[test]
fn keys_not_referenced_after_end_recording() {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
    let keys = record_with_keys(&mut recorder);
    recorder.end_recording().unwrap();

    for key in &keys {
        assert!(key.upgrade().is_none());
    }

    // Playback still works without the keys.
    let mut target = LoggingGraphicsTarget::new();
    recorder.playback(&mut target).unwrap();
}

/// `RecordWithKeys`: creates objects with keys that are only referenced by the recorder, and returns weak references
/// to the owners of the keys. The owners are dropped when this function returns.
fn record_with_keys(recorder: &mut RecordingGraphicsTarget) -> Vec<Weak<KeyCell>> {
    let path_owner = Arc::new(KeyCell::default());
    let brush_owner = Arc::new(KeyCell::default());
    let pen_owner = Arc::new(KeyCell::default());
    let font_owner = Arc::new(KeyCell::default());
    let pattern_owner = Arc::new(KeyCell::default());
    let inner_brush_owner = Arc::new(KeyCell::default());
    let path_key = path_owner.key();
    let brush_key = brush_owner.key();
    let pen_key = pen_owner.key();
    let font_key = font_owner.key();
    let pattern_key = pattern_owner.key();
    let inner_brush_key = inner_brush_owner.key();

    recorder
        .create_path(
            path_key,
            &[
                GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![PointF::new(10.0, 10.0)]),
                GraphicsPathPart::new(
                    GraphicsPathPartKind::Lines,
                    vec![PointF::new(50.0, 50.0), PointF::new(10.0, 50.0)],
                ),
                GraphicsPathPart::new(GraphicsPathPartKind::Close, vec![]),
            ],
            AreaFillMode::Winding,
        )
        .unwrap();
    recorder.create_solid_brush(brush_key, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
    recorder.create_pen_brush(pen_key, brush_key, 2.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0).unwrap();
    recorder.create_font(font_key, "Arial", 10.0, TextEffects::REGULAR).unwrap();

    let mut brush_target: Box<dyn BrushTarget> =
        recorder.create_pattern_brush(SizeF::new(10.0, 10.0), 0.0, 10, 10).unwrap();
    brush_target.create_solid_brush(inner_brush_key, CmykColor::from_cmyk(0.0, 1.0, 0.0, 0.0)).unwrap();
    brush_target.fill_rectangle(inner_brush_key, RectangleF::new(-2.0, -2.0, 4.0, 4.0)).unwrap();
    brush_target.finish_brush(pattern_key).unwrap();

    recorder.fill_path(pattern_key, path_key).unwrap();
    recorder.draw_path(pen_key, path_key).unwrap();
    recorder.draw_text("A", font_key, brush_key, PointF::new(60.0, 60.0)).unwrap();

    vec![
        Arc::downgrade(&path_owner),
        Arc::downgrade(&brush_owner),
        Arc::downgrade(&pen_owner),
        Arc::downgrade(&font_owner),
        Arc::downgrade(&pattern_owner),
        Arc::downgrade(&inner_brush_owner),
    ]
}

/// `DrawMutableInputs`: draws with inputs that can be changed after the drawing calls. If `mutate` is true, all the
/// inputs are changed after use.
fn draw_mutable_inputs(gr_target: &mut dyn GraphicsTarget, mutate: bool) {
    let pen_key = GraphicsKey::new();
    let brush_key = GraphicsKey::new();
    gr_target.create_solid_brush(brush_key, CmykColor::from_cmyk(0.0, 1.0, 1.0, 0.0)).unwrap();
    gr_target
        .create_pen(pen_key, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0), 3.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0)
        .unwrap();

    let mut matrix = Matrix::new();
    matrix.translate(5.0, 5.0);
    gr_target.push_transform(&matrix).unwrap();

    let mut pts = [PointF::new(10.0, 10.0), PointF::new(80.0, 20.0), PointF::new(40.0, 80.0)];
    gr_target.draw_polyline(pen_key, &pts).unwrap();

    let mut parts = vec![
        GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![PointF::new(50.0, 50.0)]),
        GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![PointF::new(90.0, 50.0), PointF::new(90.0, 90.0)]),
        GraphicsPathPart::new(GraphicsPathPartKind::Close, vec![]),
    ];
    gr_target.fill_path_parts(brush_key, &parts, AreaFillMode::Winding).unwrap();

    let mut clip_rects = [RectangleF::new(0.0, 0.0, 40.0, 100.0)];
    gr_target.push_clip_rects(&clip_rects).unwrap();
    gr_target.fill_rectangle(brush_key, RectangleF::new(0.0, 0.0, 100.0, 100.0)).unwrap();
    gr_target.pop_clip().unwrap();

    gr_target.pop_transform().unwrap();

    if mutate {
        matrix.translate(30.0, 30.0);
        // The elements are written through references, because a plain assignment to a value that is never read
        // again would be reported by the compiler as an unused assignment.
        let second_point = &mut pts[1];
        *second_point = PointF::new(0.0, 99.0);
        parts[1].points[0] = PointF::new(0.0, 0.0);
        parts.clear();
        let first_rect = &mut clip_rects[0];
        *first_rect = RectangleF::new(0.0, 0.0, 100.0, 100.0);
    }
}

/// The drawing of the pattern brush test, on any target: a pattern brush with three pens and an ellipse, filled
/// polygon, and two lines drawn with a pen.
fn draw_pattern_brush_scene(gr_target: &mut dyn GraphicsTarget) {
    let mut brush_target = gr_target.create_pattern_brush(SizeF::new(30.0, 20.0), 0.0, 60, 60).unwrap();

    let pen = GraphicsKey::new();
    brush_target
        .create_pen(pen, CmykColor::from_rgb(1.0, 0.0, 0.0), 1.5, LineCapMode::Round, LineJoinMode::Round, 5.0)
        .unwrap();
    brush_target.draw_line(pen, PointF::new(-15.0, -10.0), PointF::new(3.0, 10.0)).unwrap();
    let pen = GraphicsKey::new();
    brush_target
        .create_pen(pen, CmykColor::from_rgb(0.0, 1.0, 0.0), 3.0, LineCapMode::Round, LineJoinMode::Round, 5.0)
        .unwrap();
    brush_target.draw_line(pen, PointF::new(3.0, 10.0), PointF::new(15.0, -10.0)).unwrap();

    let pen = GraphicsKey::new();
    brush_target
        .create_pen(pen, CmykColor::from_rgb(0.0, 0.0, 1.0), 3.0, LineCapMode::Round, LineJoinMode::Round, 5.0)
        .unwrap();
    brush_target.draw_ellipse(pen, PointF::new(1.0, -2.0), 5.0, 4.0).unwrap();

    let brush = GraphicsKey::new();
    brush_target.finish_brush(brush).unwrap();

    gr_target
        .fill_polygon(
            brush,
            &[
                PointF::new(-50.0, -60.0),
                PointF::new(0.0, 30.0),
                PointF::new(50.0, -60.0),
                PointF::new(-50.0, 20.0),
                PointF::new(50.0, 20.0),
            ],
            AreaFillMode::Winding,
        )
        .unwrap();

    let pen2 = GraphicsKey::new();
    gr_target
        .create_pen(pen2, CmykColor::from_rgb(0.0, 0.0, 0.0), 0.5, LineCapMode::Flat, LineJoinMode::Round, 5.0)
        .unwrap();
    gr_target.draw_line(pen2, PointF::new(-30.0, -30.0), PointF::new(30.0, 30.0)).unwrap();
    gr_target.draw_line(pen2, PointF::new(30.0, -30.0), PointF::new(-30.0, 30.0)).unwrap();
}
