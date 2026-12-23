//! The cache of the map renders (`AvUtil/CachedDrawing.cs`): the drawing is rendered in the background into
//! bitmaps of three families, and every frame shows the best renders available while the exact one is drawn.
//!
//! - **detailed**: the rectangle and pixel size asked for (`detailedRenders`);
//! - **enclosing**: three times the rectangle at the same pixel size, a third of the resolution, ready for a pan or
//!   a zoom out (`enclosingRenders`);
//! - **full**: the whole drawing with 1 300 pixels on its longer side (`fullRenders`).
//!
//! [`CachedDrawing::draw`] does not paint: it returns the layers to paint, in order, so that the choice can be
//! tested. The renders run through an [`Executor`] and report back through a channel that [`CachedDrawing::poll`]
//! reads on the thread of the interface (the `Dispatcher.UIThread.Post` of the C# code); the tests use an executor
//! that runs the jobs on demand, without threads. At most one render of each family runs at a time; a newer request
//! waits as the pending render and replaces an older pending one.
//!
//! A render that fails, or panics, is not tried again until the drawing or the request changes, and its error is
//! given once by [`CachedDrawing::take_error`].
//!
//! Differences from C#: a render is seen as finished when `poll` reads its report, not when its task ends; the
//! drawing is an immutable snapshot ([`ThreadsafeDrawing`]) given again on every change instead of one object
//! that changes under the renders.

use super::geom::RectD;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// The longer side of the full render, in pixels (`FullRenderSize`).
pub const FULL_RENDER_SIZE: i32 = 1300;

/// A rendered bitmap: premultiplied RGBA pixels, row after row.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedImage {
    /// The pixels, 4 bytes each.
    pub rgba: Vec<u8>,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
}

/// A drawing that can be rendered on any thread (`IThreadsafeSkiaDrawing`).
pub trait ThreadsafeDrawing: Send + Sync {
    /// The bounds in world coordinates (`Bounds`).
    fn bounds(&self) -> RectD;

    /// Renders the world rectangle `rect` into a bitmap of `pixel_size`, so that the bitmap row 0 shows the
    /// smallest world y (`ThreadsafeDraw` after `CreateRectangleTransform`). `cancel` is set when the render is no
    /// longer wanted; the drawing may stop early with an error.
    fn render(&self, rect: RectD, pixel_size: (i32, i32), cancel: &AtomicBool) -> Result<RenderedImage, String>;
}

/// Runs render jobs (the thread pool of `Task.Run`).
pub trait Executor: Send + Sync {
    /// Runs a job, at some time, on some thread.
    fn spawn(&self, job: Box<dyn FnOnce() + Send>);
}

/// Runs every job on a new thread.
#[derive(Debug, Default, Clone, Copy)]
pub struct ThreadExecutor;

impl Executor for ThreadExecutor {
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) {
        let spawned = std::thread::Builder::new().name("map-render".to_string()).spawn(job);
        if let Err(e) = spawned {
            eprintln!("map viewer: cannot start a render thread: {e}");
        }
    }
}

/// The time in milliseconds, for the statistics of the renders.
pub trait Clock: Send + Sync {
    /// Milliseconds since some fixed instant.
    fn now_ms(&self) -> f64;
}

/// The clock of the system.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock(pub Instant);

impl Default for SystemClock {
    fn default() -> SystemClock {
        SystemClock(Instant::now())
    }
}

impl Clock for SystemClock {
    fn now_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1000.0
    }
}

/// The three families of renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// `detailedRenders`.
    Detailed,
    /// `enclosingRenders`.
    Enclosing,
    /// `fullRenders`.
    Full,
}

impl Family {
    const ALL: [Family; 3] = [Family::Detailed, Family::Enclosing, Family::Full];

    fn index(self) -> usize {
        match self {
            Family::Detailed => 0,
            Family::Enclosing => 1,
            Family::Full => 2,
        }
    }
}

/// The state of one render.
#[derive(Debug, Clone)]
pub enum RenderState {
    /// Not started yet (`IsPending`).
    Pending,
    /// Started and not finished (`InProgress`).
    Running,
    /// Finished with its bitmap (`IsCompleted`).
    Completed(Arc<RenderedImage>),
    /// Finished after a cancellation (`IsCancelled`).
    Cancelled,
    /// Finished with an error.
    Faulted(String),
    /// Dropped before it was started; it can never start (`dropped`).
    Dropped,
}

/// One render (`InProgressRender`).
#[derive(Debug)]
pub struct Render {
    /// Unique number of the render (also its texture key in the viewer).
    pub id: u64,
    /// Its family (`type`).
    pub family: Family,
    /// The version of the drawing rendered (`drawingVersion`).
    pub drawing_version: u64,
    /// Increases with every render requested (`renderVersion`).
    pub render_version: u64,
    /// The world rectangle (`rect`).
    pub rect: RectD,
    /// The pixel size asked for (`pixelSize`).
    pub pixel_size: (i32, i32),
    /// The fraction of the pixel size really rendered (`renderScale`).
    pub render_scale: f64,
    /// The state.
    pub state: RenderState,
    /// Set to cancel the render (`cancelSource`).
    cancel: Arc<AtomicBool>,
    /// The time the render started, for the statistics.
    started_ms: f64,
}

impl Render {
    /// `IsCompleted`.
    pub fn is_completed(&self) -> bool {
        matches!(self.state, RenderState::Completed(_))
    }

    /// `InProgress`.
    pub fn in_progress(&self) -> bool {
        matches!(self.state, RenderState::Running)
    }

    /// `IsPending` (a dropped render is not pending: it was disposed and removed in C#).
    pub fn is_pending(&self) -> bool {
        matches!(self.state, RenderState::Pending)
    }

    /// `IsFinished`.
    pub fn is_finished(&self) -> bool {
        matches!(self.state, RenderState::Completed(_) | RenderState::Cancelled | RenderState::Faulted(_))
    }

    /// `CancelRequested`.
    pub fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// The size of the bitmap actually rendered: the pixel size times the render scale, rounded half to even
    /// (`Math.Round`), at least 1.
    pub fn bitmap_size(&self) -> (i32, i32) {
        bitmap_size(self.pixel_size, self.render_scale)
    }

    /// The bitmap, when completed.
    pub fn image(&self) -> Option<&Arc<RenderedImage>> {
        match &self.state {
            RenderState::Completed(image) => Some(image),
            _ => None,
        }
    }
}

/// The bitmap size of a pixel size at a render scale (`InProgressRender.Start`).
pub fn bitmap_size(pixel_size: (i32, i32), render_scale: f64) -> (i32, i32) {
    (
        ((f64::from(pixel_size.0) * render_scale).round_ties_even() as i32).max(1),
        ((f64::from(pixel_size.1) * render_scale).round_ties_even() as i32).max(1),
    )
}

/// One layer to paint, clipped to the rectangle drawn.
#[derive(Debug, Clone)]
pub enum Layer {
    /// White paper over a world rectangle (the part of the request inside the drawing bounds).
    Paper(RectD),
    /// A completed render, stretched over its world rectangle (`InProgressRender.Draw`).
    Image {
        /// The render id.
        id: u64,
        /// Its family.
        family: Family,
        /// The world rectangle of the bitmap.
        rect: RectD,
        /// The bitmap.
        image: Arc<RenderedImage>,
    },
}

/// The report of a finished render job.
struct Finished {
    id: u64,
    family: Family,
    result: Result<RenderedImage, String>,
    cancelled: bool,
}

/// Called by a render job after it reported (the C# `Post` to the interface thread): asks for a repaint.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// Statistics of the renders, for the measurements.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderStats {
    /// Renders started, by family.
    pub started: [u64; 3],
    /// Renders completed, by family.
    pub completed: [u64; 3],
    /// Renders cancelled, by family.
    pub cancelled: [u64; 3],
    /// Renders failed, by family.
    pub faulted: [u64; 3],
    /// Requests that found a matching render (`notRestarted`).
    pub reused: [u64; 3],
    /// Milliseconds from start to report of the completed detailed renders.
    pub detailed_ms: Vec<f64>,
}

/// What a render was asked for: drawing version, rectangle and pixel size.
type Request = (u64, RectD, (i32, i32));

/// The cache (`CachedDrawing`).
pub struct CachedDrawing {
    /// The current drawing snapshot (`underlyingDrawing`).
    drawing: Arc<dyn ThreadsafeDrawing>,
    /// The renders of each family, in request order.
    renders: [Vec<Render>; 3],
    /// `drawingVersion`, from 1.
    drawing_version: u64,
    /// `renderVersion`, from 1.
    render_version: u64,
    /// `renderScale`.
    render_scale: f64,
    /// `disposed`.
    disposed: bool,
    /// The next render id.
    next_id: u64,
    /// Runs the jobs.
    executor: Arc<dyn Executor>,
    /// The clock of the statistics.
    clock: Arc<dyn Clock>,
    /// The jobs report here.
    sender: Sender<Finished>,
    /// Read by `poll`.
    receiver: Receiver<Finished>,
    /// Asked for a repaint when a job reports.
    notify: Notify,
    /// A new drawing is available since the last `poll` (`DrawingChanged`).
    drawing_changed: bool,
    /// The statistics.
    stats: RenderStats,
    /// The last request that failed, by family.
    failed: [Option<Request>; 3],
    /// The error of the last failed render, until it is taken.
    error: Option<String>,
}

impl std::fmt::Debug for CachedDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedDrawing")
            .field("drawing_version", &self.drawing_version)
            .field("render_version", &self.render_version)
            .field("render_scale", &self.render_scale)
            .field("renders", &self.renders)
            .finish_non_exhaustive()
    }
}

impl CachedDrawing {
    /// A cache of a drawing (`new CachedDrawing(drawing)`).
    pub fn new(
        drawing: Arc<dyn ThreadsafeDrawing>,
        executor: Arc<dyn Executor>,
        clock: Arc<dyn Clock>,
        notify: Notify,
    ) -> CachedDrawing {
        let (sender, receiver) = channel();
        CachedDrawing {
            drawing,
            renders: [Vec::new(), Vec::new(), Vec::new()],
            drawing_version: 1,
            render_version: 1,
            render_scale: 1.0,
            disposed: false,
            next_id: 1,
            executor,
            clock,
            sender,
            receiver,
            notify,
            drawing_changed: false,
            stats: RenderStats::default(),
            failed: [None; 3],
            error: None,
        }
    }

    /// The bounds of the drawing (`Bounds`).
    pub fn bounds(&self) -> RectD {
        self.drawing.bounds()
    }

    /// The current drawing.
    pub fn drawing(&self) -> &Arc<dyn ThreadsafeDrawing> {
        &self.drawing
    }

    /// `RenderScale`.
    pub fn render_scale(&self) -> f64 {
        self.render_scale
    }

    /// Sets `RenderScale`, more than 0.05 and at most 4; a new value renders everything again. Returns false (and
    /// changes nothing) for a value out of range (the C# setter throws).
    pub fn set_render_scale(&mut self, value: f64) -> bool {
        if !(value > 0.05 && value <= 4.0) {
            return false;
        }
        if self.render_scale != value {
            self.render_scale = value;
            self.on_underlying_drawing_changed();
        }
        true
    }

    /// The renders of a family, for the tests and the statistics.
    pub fn renders(&self, family: Family) -> &[Render] {
        &self.renders[family.index()]
    }

    /// Takes the error of a failed render, once.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    /// The drawing version.
    pub fn drawing_version(&self) -> u64 {
        self.drawing_version
    }

    /// The statistics.
    pub fn stats(&self) -> &RenderStats {
        &self.stats
    }

    /// Takes the drawing times of the completed detailed renders since the last call.
    pub fn take_detailed_times(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.stats.detailed_ms)
    }

    /// The underlying drawing changed: a new snapshot (`OnUnderlyingDrawingChanged`).
    pub fn set_drawing(&mut self, drawing: Arc<dyn ThreadsafeDrawing>) {
        self.drawing = drawing;
        self.on_underlying_drawing_changed();
    }

    /// Reads the reports of the finished jobs (the posts of `OnTaskFinished` and `OnRenderFinished`), starts the
    /// pending renders and returns true when a new drawing is available (`DrawingChanged`).
    pub fn poll(&mut self) -> bool {
        while let Ok(finished) = self.receiver.try_recv() {
            self.finish(finished);
        }
        std::mem::take(&mut self.drawing_changed)
    }

    /// Records a finished job, then starts the pending render of its family (`StartPendingRender`).
    fn finish(&mut self, finished: Finished) {
        let now = self.clock.now_ms();
        let family = finished.family;
        let f = family.index();
        if let Some(render) = self.renders[f].iter_mut().find(|r| r.id == finished.id) {
            match (finished.cancelled, finished.result) {
                (true, _) => {
                    render.state = RenderState::Cancelled;
                    self.stats.cancelled[f] += 1;
                }
                (false, Ok(image)) => {
                    render.state = RenderState::Completed(Arc::new(image));
                    self.stats.completed[f] += 1;
                    if family == Family::Detailed {
                        self.stats.detailed_ms.push(now - render.started_ms);
                    }
                    self.drawing_changed = !self.disposed;
                }
                (false, Err(e)) => {
                    self.failed[f] = Some((render.drawing_version, render.rect, render.pixel_size));
                    self.error = Some(e.clone());
                    render.state = RenderState::Faulted(e);
                    self.stats.faulted[f] += 1;
                }
            }
        }
        self.start_pending_render(family);
    }

    /// `StartPendingRender`.
    fn start_pending_render(&mut self, family: Family) {
        if self.disposed {
            return;
        }
        let f = family.index();
        if self.renders[f].iter().any(Render::in_progress) {
            return;
        }
        if let Some(i) = self.renders[f].iter().position(Render::is_pending) {
            self.start(family, i);
        }
    }

    /// `InProgressRender.Start`: runs the render through the executor.
    fn start(&mut self, family: Family, index: usize) {
        let f = family.index();
        let render = &mut self.renders[f][index];
        if !render.is_pending() {
            return;
        }
        render.state = RenderState::Running;
        render.started_ms = self.clock.now_ms();
        self.stats.started[f] += 1;
        let id = render.id;
        let rect = render.rect;
        let size = render.bitmap_size();
        let cancel = Arc::clone(&render.cancel);
        let drawing = Arc::clone(&self.drawing);
        let sender = self.sender.clone();
        let notify = Arc::clone(&self.notify);
        self.executor.spawn(Box::new(move || {
            let result = if cancel.load(Ordering::SeqCst) {
                Err("cancelled".to_string())
            } else {
                // A panic must not lose the report: without it the family would wait for this render for ever.
                std::panic::catch_unwind(AssertUnwindSafe(|| drawing.render(rect, size, &cancel)))
                    .unwrap_or_else(|panic| Err(panic_message(&*panic)))
            };
            let cancelled = cancel.load(Ordering::SeqCst);
            let _ = sender.send(Finished { id, family, result, cancelled });
            notify();
        }));
    }

    /// `Draw`: the layers to paint for a world rectangle at a pixel size, best last; starts the renders that are
    /// missing.
    pub fn draw(&mut self, rect_to_draw: RectD, pixel_size: (i32, i32)) -> Vec<Layer> {
        let mut layers = Vec::new();
        if self.disposed || is_empty_request(rect_to_draw, pixel_size) {
            return layers;
        }
        for family in Family::ALL {
            self.prune_completed_renders(family);
        }
        let detailed = self.find_completed(Family::Detailed);
        let enclosing = self.find_completed(Family::Enclosing);
        let full = self.find_completed(Family::Full);

        if let Some(d) = &detailed
            && d.drawing_version == self.drawing_version
            && d.pixel_size == pixel_size
            && d.rect == rect_to_draw
        {
            push_image(&mut layers, d, rect_to_draw);
            let needs_enclosing = match &enclosing {
                None => true,
                Some(e) => {
                    e.drawing_version != self.drawing_version
                        || !e.rect.contains(&rect_to_draw.inflate(rect_to_draw.width / 2.0, rect_to_draw.height / 2.0))
                        || e.rect.width > 5.0 * rect_to_draw.width
                        || e.rect.height > 5.0 * rect_to_draw.height
                }
            };
            if needs_enclosing {
                let enclosing_rect = rect_to_draw.inflate(rect_to_draw.width, rect_to_draw.height);
                self.begin_render(enclosing_rect, pixel_size, Family::Enclosing);
            }
            return layers;
        }

        if let Some(d) = detailed.as_ref().filter(|d| d.rect.contains(&rect_to_draw)) {
            push_image(&mut layers, d, rect_to_draw);
        } else {
            if full.as_ref().is_none_or(|fr| !fr.rect.contains(&rect_to_draw)) {
                let paper = rect_to_draw.intersect(&self.bounds());
                if paper.width > 0.0 && paper.height > 0.0 {
                    layers.push(Layer::Paper(paper));
                }
            }
            if enclosing.as_ref().is_none_or(|e| !e.rect.contains(&rect_to_draw))
                && let Some(fr) = &full
            {
                push_image(&mut layers, fr, rect_to_draw);
            }
            if let Some(e) = &enclosing {
                push_image(&mut layers, e, rect_to_draw);
            }
            if let Some(d) = &detailed {
                push_image(&mut layers, d, rect_to_draw);
            }
        }

        self.begin_render(rect_to_draw, pixel_size, Family::Detailed);
        if full.as_ref().is_none_or(|fr| fr.drawing_version != self.drawing_version) {
            self.begin_full_render();
        }
        layers
    }

    /// A copy of the first completed render of a family (`FindCompletedRender`).
    fn find_completed(&self, family: Family) -> Option<CompletedRender> {
        self.renders[family.index()].iter().find_map(|r| {
            r.image().map(|image| CompletedRender {
                id: r.id,
                family,
                drawing_version: r.drawing_version,
                rect: r.rect,
                pixel_size: r.pixel_size,
                image: Arc::clone(image),
            })
        })
    }

    /// `BeginFullRender`: the whole drawing with its longer side [`FULL_RENDER_SIZE`] pixels.
    fn begin_full_render(&mut self) {
        let bounds = self.drawing.bounds();
        // The bounds are single precision in C# (`SKRect`); the sizes are computed in `float` and truncated.
        let (w, h) = (bounds.width as f32, bounds.height as f32);
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let full = FULL_RENDER_SIZE as f32;
        let pixel_size = if w > h {
            (FULL_RENDER_SIZE, ((full * h / w) as i32).max(1))
        } else {
            (((full * w / h) as i32).max(1), FULL_RENDER_SIZE)
        };
        self.begin_render(bounds, pixel_size, Family::Full);
    }

    /// `BeginRender`.
    fn begin_render(&mut self, rect: RectD, pixel_size: (i32, i32), family: Family) {
        let f = family.index();
        self.prune_completed_renders(family);
        let version = self.drawing_version;
        let matching = self.renders[f].iter().any(|r| {
            r.drawing_version == version
                && r.rect == rect
                && r.pixel_size == pixel_size
                && (r.is_completed() || ((r.in_progress() || r.is_pending()) && !r.cancel_requested()))
        });
        if matching {
            self.stats.reused[f] += 1;
            return;
        }
        if self.failed[f] == Some((version, rect, pixel_size)) {
            return;
        }
        self.cancel_in_progress_renders(family);
        if !is_empty_request(rect, pixel_size) {
            let id = self.next_id;
            self.next_id += 1;
            self.renders[f].push(Render {
                id,
                family,
                drawing_version: version,
                render_version: self.render_version,
                rect,
                pixel_size,
                render_scale: self.render_scale,
                state: RenderState::Pending,
                cancel: Arc::new(AtomicBool::new(false)),
                started_ms: 0.0,
            });
            if !self.renders[f].iter().any(Render::in_progress) {
                let last = self.renders[f].len() - 1;
                self.start(family, last);
            }
        }
        self.render_version += 1;
    }

    /// `PruneCompletedRenders`: keeps only the latest completed render among the finished ones.
    fn prune_completed_renders(&mut self, family: Family) {
        let list = &mut self.renders[family.index()];
        let latest = list.iter().filter(|r| r.is_completed()).map(|r| r.render_version).max().unwrap_or(0);
        list.retain(|r| !(r.is_finished() && r.render_version != latest));
    }

    /// `CancelInProgressRenders`: cancels the running render and drops the pending ones.
    fn cancel_in_progress_renders(&mut self, family: Family) {
        let list = &mut self.renders[family.index()];
        for r in list.iter_mut() {
            if r.is_pending() {
                r.state = RenderState::Dropped;
            } else if r.in_progress() {
                r.cancel.store(true, Ordering::SeqCst);
            }
        }
        list.retain(|r| !matches!(r.state, RenderState::Dropped));
    }

    /// `OnUnderlyingDrawingChanged`: a new version; the latest detailed and enclosing requests and (if there was
    /// one) the full render are started again.
    fn on_underlying_drawing_changed(&mut self) {
        self.drawing_version += 1;
        self.drawing_changed = !self.disposed;
        for family in Family::ALL {
            self.prune_completed_renders(family);
        }
        for family in [Family::Detailed, Family::Enclosing] {
            let latest =
                self.renders[family.index()].iter().max_by_key(|r| r.render_version).map(|r| (r.rect, r.pixel_size));
            if let Some((rect, pixel_size)) = latest {
                self.begin_render(rect, pixel_size, family);
            }
        }
        if !self.renders[Family::Full.index()].is_empty() {
            self.begin_full_render();
        }
    }

    /// `Dispose`: cancels every render and forgets them.
    pub fn dispose(&mut self) {
        if self.disposed {
            return;
        }
        self.disposed = true;
        for list in &mut self.renders {
            for r in list.iter() {
                r.cancel.store(true, Ordering::SeqCst);
            }
            list.clear();
        }
    }
}

impl Drop for CachedDrawing {
    fn drop(&mut self) {
        self.dispose();
    }
}

/// The data of a completed render used by `draw`.
struct CompletedRender {
    id: u64,
    family: Family,
    drawing_version: u64,
    rect: RectD,
    pixel_size: (i32, i32),
    image: Arc<RenderedImage>,
}

/// `InProgressRender.Draw`: the render, if it touches the rectangle drawn.
fn push_image(layers: &mut Vec<Layer>, r: &CompletedRender, clip: RectD) {
    if clip.intersects(&r.rect) {
        layers.push(Layer::Image { id: r.id, family: r.family, rect: r.rect, image: Arc::clone(&r.image) });
    }
}

/// The text of a panic.
fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| panic.downcast_ref().cloned());
    text.unwrap_or_else(|| "the map could not be drawn".to_string())
}

/// `IsEmptyRequest`.
fn is_empty_request(rect: RectD, pixel_size: (i32, i32)) -> bool {
    rect.is_empty_or_not_finite() || pixel_size.0 <= 0 || pixel_size.1 <= 0
}

/// An executor for the tests: it keeps the jobs until the test runs them (no threads).
#[derive(Default)]
pub struct ManualExecutor {
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for ManualExecutor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManualExecutor").field("waiting", &self.waiting()).finish()
    }
}

impl ManualExecutor {
    /// The number of jobs waiting.
    pub fn waiting(&self) -> usize {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Runs the oldest waiting job; false when there is none.
    pub fn run_one(&self) -> bool {
        let job = {
            let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            if jobs.is_empty() { None } else { Some(jobs.remove(0)) }
        };
        match job {
            Some(job) => {
                job();
                true
            }
            None => false,
        }
    }

    /// Runs every waiting job (not the ones they cause); returns how many ran.
    pub fn run_all(&self) -> usize {
        let jobs = std::mem::take(&mut *self.jobs.lock().unwrap_or_else(PoisonError::into_inner));
        let n = jobs.len();
        for job in jobs {
            job();
        }
        n
    }
}

impl Executor for ManualExecutor {
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner).push(job);
    }
}

/// A clock for the tests, moved by hand.
#[derive(Debug, Default)]
pub struct ManualClock {
    ms: Mutex<f64>,
}

impl ManualClock {
    /// Moves the clock forward.
    pub fn advance(&self, ms: f64) {
        *self.ms.lock().unwrap_or_else(PoisonError::into_inner) += ms;
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> f64 {
        *self.ms.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
