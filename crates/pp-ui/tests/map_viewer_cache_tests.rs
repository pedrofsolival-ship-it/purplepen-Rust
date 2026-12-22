//! Contract point 3 of batch 5.4: the cache of the renders (`CachedDrawing.cs`), with the test executor (the jobs
//! run when the test says, no threads) and the test clock. The expected values follow the rules of the C# code:
//! the three families, one running render per family with the newest request pending, the pruning to the latest
//! completed render, the exact match of rectangle and pixel size, the enclosing render (three times the rectangle,
//! renewed when it does not contain the rectangle inflated by half or is more than five times larger), the full
//! render (1 300 pixels, `float` sizes truncated), the render scale (`Math.Round`) and the progressive layers.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)]

use pp_ui::map_viewer::cache::{
    CachedDrawing, Family, Layer, ManualClock, ManualExecutor, RenderState, RenderedImage, ThreadsafeDrawing,
    bitmap_size,
};
use pp_ui::map_viewer::geom::RectD;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A drawing that records the renders asked for and returns a bitmap filled with its own tag.
struct FakeDrawing {
    bounds: RectD,
    tag: u8,
    calls: Mutex<Vec<(RectD, (i32, i32))>>,
}

impl FakeDrawing {
    fn new(bounds: RectD, tag: u8) -> Arc<FakeDrawing> {
        Arc::new(FakeDrawing { bounds, tag, calls: Mutex::new(Vec::new()) })
    }
}

impl ThreadsafeDrawing for FakeDrawing {
    fn bounds(&self) -> RectD {
        self.bounds
    }

    fn render(&self, rect: RectD, pixel_size: (i32, i32), _cancel: &AtomicBool) -> Result<RenderedImage, String> {
        self.calls.lock().unwrap().push((rect, pixel_size));
        Ok(RenderedImage { rgba: vec![self.tag; 4], width: pixel_size.0, height: pixel_size.1 })
    }
}

struct Setup {
    cache: CachedDrawing,
    executor: Arc<ManualExecutor>,
    clock: Arc<ManualClock>,
    notified: Arc<AtomicUsize>,
    drawing: Arc<FakeDrawing>,
}

const BOUNDS: RectD = RectD::new(0.0, 0.0, 300.0, 200.0);

fn setup() -> Setup {
    let drawing = FakeDrawing::new(BOUNDS, 1);
    let executor = Arc::new(ManualExecutor::default());
    let clock = Arc::new(ManualClock::default());
    let notified = Arc::new(AtomicUsize::new(0));
    let n = Arc::clone(&notified);
    let cache = CachedDrawing::new(
        drawing.clone(),
        executor.clone(),
        clock.clone(),
        Arc::new(move || {
            n.fetch_add(1, Ordering::SeqCst);
        }),
    );
    Setup { cache, executor, clock, notified, drawing }
}

/// The layers as short text: `paper`, or `<family>:<rect>`.
fn describe(layers: &[Layer]) -> Vec<String> {
    layers
        .iter()
        .map(|l| match l {
            Layer::Paper(r) => format!("paper {} {} {} {}", r.x, r.y, r.width, r.height),
            Layer::Image { family, rect, .. } => {
                format!("{family:?} {} {} {} {}", rect.x, rect.y, rect.width, rect.height)
            }
        })
        .collect()
}

fn states(cache: &CachedDrawing, family: Family) -> Vec<&'static str> {
    cache
        .renders(family)
        .iter()
        .map(|r| match r.state {
            RenderState::Pending => "pending",
            RenderState::Running => "running",
            RenderState::Completed(_) => "completed",
            RenderState::Cancelled => "cancelled",
            RenderState::Faulted(_) => "faulted",
            RenderState::Dropped => "dropped",
        })
        .collect()
}

const VIEW: RectD = RectD::new(100.0, 50.0, 40.0, 30.0);
const PIXELS: (i32, i32) = (400, 300);

#[test]
fn first_draw_shows_paper_and_starts_detailed_and_full() {
    let mut s = setup();
    let layers = s.cache.draw(VIEW, PIXELS);
    assert_eq!(vec!["paper 100 50 40 30"], describe(&layers));
    assert_eq!(vec!["running"], states(&s.cache, Family::Detailed));
    assert_eq!(vec!["running"], states(&s.cache, Family::Full));
    assert!(states(&s.cache, Family::Enclosing).is_empty());
    let full = &s.cache.renders(Family::Full)[0];
    assert_eq!(BOUNDS, full.rect);
    // 1300 * 200 / 300 = 866.67, truncated.
    assert_eq!((1300, 866), full.pixel_size);
    assert_eq!(2, s.executor.waiting());

    // Nothing new until the jobs report.
    assert!(!s.cache.poll());
    s.clock.advance(25.0);
    assert_eq!(2, s.executor.run_all());
    assert_eq!(2, s.notified.load(Ordering::SeqCst));
    assert!(s.cache.poll());
    assert_eq!(vec!["completed"], states(&s.cache, Family::Detailed));
    assert_eq!(vec![25.0], s.cache.take_detailed_times());
    let calls = s.drawing.calls.lock().unwrap().clone();
    assert_eq!(vec![(VIEW, PIXELS), (BOUNDS, (1300, 866))], calls);
}

#[test]
fn exact_detailed_render_is_used_alone_and_starts_the_enclosing() {
    let mut s = setup();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    let layers = s.cache.draw(VIEW, PIXELS);
    assert_eq!(vec!["Detailed 100 50 40 30"], describe(&layers));
    let enclosing = &s.cache.renders(Family::Enclosing)[0];
    assert_eq!(RectD::new(60.0, 20.0, 120.0, 90.0), enclosing.rect);
    assert_eq!(PIXELS, enclosing.pixel_size);
    assert_eq!(vec!["running"], states(&s.cache, Family::Enclosing));
    // The same frame again: the enclosing render is already running, nothing new.
    s.cache.draw(VIEW, PIXELS);
    assert_eq!(1, s.executor.waiting());
    assert_eq!(1, s.cache.stats().reused[1]);
}

#[test]
fn pan_shows_full_enclosing_and_old_detailed_then_the_new_one() {
    let mut s = setup();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();

    // Pan by 10 mm: the enclosing render contains the new view, so the full render is not drawn, and there is no
    // paper (the full render contains the view).
    let panned = RectD::new(110.0, 50.0, 40.0, 30.0);
    let layers = s.cache.draw(panned, PIXELS);
    assert_eq!(vec!["Enclosing 60 20 120 90", "Detailed 100 50 40 30"], describe(&layers));
    assert_eq!(vec!["completed", "running"], states(&s.cache, Family::Detailed));

    // Pan far outside the enclosing render: full, then the old detailed if it touches (it does not).
    let far = RectD::new(250.0, 160.0, 40.0, 30.0);
    let layers = s.cache.draw(far, PIXELS);
    assert_eq!(vec!["Full 0 0 300 200"], describe(&layers));
    // The running render was cancelled; the new one waits.
    assert_eq!(vec!["completed", "running", "pending"], states(&s.cache, Family::Detailed));
    assert!(s.cache.renders(Family::Detailed)[1].cancel_requested());

    // A view partly outside the bounds: paper only inside them, under the full render that does not contain it.
    let outside = RectD::new(280.0, 190.0, 40.0, 30.0);
    let layers = s.cache.draw(outside, PIXELS);
    assert_eq!(vec!["paper 280 190 20 10", "Full 0 0 300 200"], describe(&layers));
    // The newer request replaced the pending one.
    assert_eq!(vec!["completed", "running", "pending"], states(&s.cache, Family::Detailed));
    assert_eq!(outside, s.cache.renders(Family::Detailed)[2].rect);

    // The cancelled job reports and the pending render starts (the cancelled one is pruned at the next draw).
    assert_eq!(1, s.executor.run_all());
    s.cache.poll();
    assert_eq!(vec!["completed", "cancelled", "running"], states(&s.cache, Family::Detailed));
    assert_eq!(1, s.cache.stats().cancelled[0]);
    s.executor.run_all();
    assert!(s.cache.poll());
    let layers = s.cache.draw(outside, PIXELS);
    assert_eq!(vec!["Detailed 280 190 40 30"], describe(&layers));
    assert_eq!(vec!["completed"], states(&s.cache, Family::Detailed));
}

#[test]
fn zoom_out_renews_an_enclosing_render_that_no_longer_encloses() {
    let mut s = setup();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    // Zoom out twice: the view is 80 x 60; the enclosing 120 x 90 does not contain it inflated by half.
    let zoomed = RectD::new(80.0, 35.0, 80.0, 60.0);
    s.cache.draw(zoomed, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    let layers = s.cache.draw(zoomed, PIXELS);
    assert_eq!(vec!["Detailed 80 35 80 60"], describe(&layers));
    let enclosing: Vec<RectD> = s.cache.renders(Family::Enclosing).iter().map(|r| r.rect).collect();
    assert_eq!(vec![RectD::new(60.0, 20.0, 120.0, 90.0), RectD::new(0.0, -25.0, 240.0, 180.0)], enclosing);

    // Zoom in far (the enclosing is more than 5 times the view): a new enclosing render.
    let tiny = RectD::new(118.0, 60.0, 4.0, 3.0);
    s.executor.run_all();
    s.cache.poll();
    s.cache.draw(tiny, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    s.cache.draw(tiny, PIXELS);
    let last = s.cache.renders(Family::Enclosing).last().unwrap();
    assert_eq!(RectD::new(114.0, 57.0, 12.0, 9.0), last.rect);
}

#[test]
fn a_new_drawing_restarts_the_renders_and_keeps_showing_the_old_ones() {
    let mut s = setup();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    assert_eq!(1, s.cache.drawing_version());

    let new_drawing = FakeDrawing::new(BOUNDS, 2);
    s.cache.set_drawing(new_drawing.clone());
    assert_eq!(2, s.cache.drawing_version());
    // Detailed, enclosing and full are started again at once (one job each).
    assert_eq!(3, s.executor.waiting());
    assert!(s.cache.poll(), "the change is a new drawing");
    // Until they report, the old detailed render (which contains the view) is drawn.
    let layers = s.cache.draw(VIEW, PIXELS);
    assert_eq!(vec!["Detailed 100 50 40 30"], describe(&layers));
    s.executor.run_all();
    s.cache.poll();
    let layers = s.cache.draw(VIEW, PIXELS);
    let Layer::Image { image, .. } = &layers[0] else { panic!() };
    assert_eq!(2, image.rgba[0], "the new drawing is shown");
    assert_eq!(3, new_drawing.calls.lock().unwrap().len());
}

#[test]
fn the_render_scale_rounds_half_to_even_and_renders_again() {
    assert_eq!((200, 202), bitmap_size((401, 403), 0.5));
    assert_eq!((1, 1), bitmap_size((1, 1), 0.1));
    assert_eq!((800, 600), bitmap_size((400, 300), 2.0));
    let mut s = setup();
    s.cache.draw(VIEW, PIXELS);
    s.executor.run_all();
    s.cache.poll();
    assert!(!s.cache.set_render_scale(0.05));
    assert!(!s.cache.set_render_scale(4.5));
    assert!(s.cache.set_render_scale(0.5));
    s.executor.run_all();
    s.cache.poll();
    let calls = s.drawing.calls.lock().unwrap().clone();
    assert_eq!((VIEW, (200, 150)), calls[2], "the detailed render again at half the pixels");
    // The new detailed render is for the same rectangle and pixel size, so it matches exactly.
    let layers = s.cache.draw(VIEW, PIXELS);
    assert_eq!(vec!["Detailed 100 50 40 30"], describe(&layers));
}

#[test]
fn tall_drawing_full_size_and_empty_requests() {
    let drawing = FakeDrawing::new(RectD::new(0.0, 0.0, 10.0, 3000.0), 1);
    let executor = Arc::new(ManualExecutor::default());
    let mut cache = CachedDrawing::new(drawing, executor.clone(), Arc::new(ManualClock::default()), Arc::new(|| {}));
    assert!(cache.draw(RectD::new(0.0, 0.0, 0.0, 10.0), PIXELS).is_empty());
    assert!(cache.draw(VIEW, (0, 300)).is_empty());
    assert_eq!(0, executor.waiting());
    cache.draw(VIEW, PIXELS);
    // 1300 * 10 / 3000 = 4.33 -> 4.
    assert_eq!((4, 1300), cache.renders(Family::Full)[0].pixel_size);
    cache.dispose();
    assert!(cache.draw(VIEW, PIXELS).is_empty());
    assert!(cache.renders(Family::Detailed).is_empty());
}

/// A drawing that panics or fails.
struct BrokenDrawing(bool);

impl ThreadsafeDrawing for BrokenDrawing {
    fn bounds(&self) -> RectD {
        BOUNDS
    }

    fn render(&self, _rect: RectD, _size: (i32, i32), _cancel: &AtomicBool) -> Result<RenderedImage, String> {
        assert!(!self.0, "broken by the test");
        Err("failed".to_string())
    }
}

/// A render that panics is reported as one that failed, is not repeated at every frame, and a new drawing is drawn.
#[test]
fn a_render_that_panics_does_not_stop_the_next_ones() {
    for (panics, expected) in [(true, "broken by the test"), (false, "failed")] {
        let mut s = setup();
        s.cache.set_drawing(Arc::new(BrokenDrawing(panics)));
        s.cache.draw(BOUNDS, (300, 200));
        while s.executor.run_one() {}
        assert!(s.notified.load(Ordering::SeqCst) > 0, "the viewer is told");
        s.cache.poll();
        assert_eq!(s.cache.take_error().as_deref(), Some(expected));
        assert_eq!(s.cache.take_error(), None);
        s.cache.draw(BOUNDS, (300, 200));
        assert_eq!(s.executor.waiting(), 0, "not tried again");

        s.cache.set_drawing(FakeDrawing::new(BOUNDS, 7));
        s.cache.draw(BOUNDS, (300, 200));
        while s.executor.run_one() {}
        s.cache.poll();
        assert!(s.cache.draw(BOUNDS, (300, 200)).iter().any(|l| matches!(l, Layer::Image { .. })));
    }
}
