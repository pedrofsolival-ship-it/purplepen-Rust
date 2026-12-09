//! `RecordingGraphicsTarget.cs` of `Graphics2D`: a graphics target that records the calls made to it and plays
//! them back, any number of times, on another graphics target (the intended use is print preview).
//!
//! Usage: make [`GraphicsTarget`] calls, call [`RecordingGraphicsTarget::end_recording`], then call
//! [`RecordingGraphicsTarget::playback`] as many times as needed. All data passed in is copied. After
//! `end_recording` no key of the caller is kept; on playback the recorder creates its own keys on the playback
//! target. Bitmaps are stored as PNG data and decoded on playback by the [`GraphicsBitmapLoader`] given to the
//! constructor.
//!
//! Differences from the C# class:
//!
//! - the recorder is `Send + Sync` and its state is behind a mutex, so playback can run on several threads
//!   (each playback works on a frozen, shared list of commands);
//! - the pattern brush target of the C# code (`RecordingBrushTarget`, a subclass) is a `RecordingGraphicsTarget`
//!   with an owner, returned by `create_pattern_brush` as a [`BrushTarget`];
//! - the keys of the caller are [`GraphicsKey`] values, which hold no reference to anything, so the "keys are not
//!   referenced after `EndRecording`" property of the C# test is true by construction (the maps are cleared
//!   anyway);
//! - `IDisposable.Dispose` is [`RecordingGraphicsTarget::dispose`] (and `Drop` of the commands);
//! - the `CancellationToken` is [`CancellationToken`].

use crate::cmyk_color::CmykColor;
use crate::fill_mode::AreaFillMode;
use crate::geometry::{PointF, RectangleF, SizeF};
use crate::graphics_target::{
    BitmapScaling, BlendMode, BrushTarget, GraphicsBitmap, GraphicsBitmapFormat, GraphicsBitmapLoader, GraphicsError,
    GraphicsKey, GraphicsPathPart, GraphicsResult, GraphicsTarget, TextEffects,
};
use crate::line_cap::LineCapMode;
use crate::line_join::LineJoinMode;
use crate::matrix::Matrix;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many commands are played back between two checks of the cancellation token.
const CANCELLATION_CHECK_INTERVAL: usize = 64;

/// A flag that asks a playback to stop (`System.Threading.CancellationToken`). Clones share the flag.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    /// The shared flag.
    canceled: Arc<AtomicBool>,
}

impl CancellationToken {
    /// A new token that is not canceled (a `CancellationTokenSource` and its token in one).
    pub fn new() -> CancellationToken {
        CancellationToken::default()
    }

    /// Requests cancellation (`CancellationTokenSource.Cancel`).
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation was requested (`IsCancellationRequested`).
    pub fn is_cancellation_requested(&self) -> bool {
        self.canceled.load(Ordering::SeqCst)
    }
}

/// State used during one playback.
struct PlaybackState<'a> {
    /// The target being played back to.
    target: &'a mut dyn GraphicsTarget,
    /// For each `push_blending`, whether the target supported it.
    blending_stack: Vec<bool>,
}

/// A recorded call.
type Command = Box<dyn Fn(&mut PlaybackState<'_>) -> GraphicsResult<()> + Send + Sync>;

/// A frozen list of commands, shared by the playbacks.
type Commands = Arc<Vec<Command>>;

/// Plays commands on a target, checking the token every [`CANCELLATION_CHECK_INTERVAL`] commands.
fn run_commands(
    commands: &[Command],
    target: &mut dyn GraphicsTarget,
    cancellation_token: &CancellationToken,
) -> GraphicsResult<()> {
    let mut state = PlaybackState { target, blending_stack: Vec::new() };
    for (i, command) in commands.iter().enumerate() {
        if i % CANCELLATION_CHECK_INTERVAL == 0 && cancellation_token.is_cancellation_requested() {
            return Err(GraphicsError::Canceled);
        }
        command(&mut state)?;
    }
    Ok(())
}

/// A recorded path; `key` is the path key on the playback target.
struct RecordedPath {
    /// The key on the playback target.
    key: GraphicsKey,
    /// The private copy of the parts.
    parts: Vec<GraphicsPathPart>,
    /// The fill mode.
    winding_mode: AreaFillMode,
}

impl RecordedPath {
    /// Creates the path on the target, if not already there.
    fn create_on(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        if !target.has_path(self.key)? {
            target.create_path(self.key, &self.parts, self.winding_mode)?;
        }
        Ok(())
    }
}

/// A recorded brush; `key` is the brush key on the playback target.
enum RecordedBrush {
    /// A solid brush.
    Solid {
        /// The key on the playback target.
        key: GraphicsKey,
        /// The color.
        color: CmykColor,
    },
    /// A pattern brush with the recorded drawing of the pattern.
    Pattern {
        /// The key on the playback target.
        key: GraphicsKey,
        /// The size of the pattern in drawing coordinates.
        size: SizeF,
        /// The rotation angle of the pattern.
        angle: f32,
        /// The width of the pattern bitmap in pixels.
        bitmap_width: i32,
        /// The height of the pattern bitmap in pixels.
        bitmap_height: i32,
        /// The recorded drawing of the pattern.
        contents: Commands,
    },
}

impl RecordedBrush {
    /// The key on the playback target.
    fn key(&self) -> GraphicsKey {
        match self {
            RecordedBrush::Solid { key, .. } | RecordedBrush::Pattern { key, .. } => *key,
        }
    }

    /// Creates the brush on the target, if not already there; a pattern brush plays back its pattern.
    fn create_on(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        match self {
            RecordedBrush::Solid { key, color } => {
                if !target.has_brush(*key)? {
                    target.create_solid_brush(*key, *color)?;
                }
            }
            RecordedBrush::Pattern { key, size, angle, bitmap_width, bitmap_height, contents } => {
                if target.has_brush(*key)? {
                    return Ok(());
                }
                if !target.supports_pattern_brushes() {
                    return Err(GraphicsError::NotSupported(
                        "Playback target does not support pattern brushes".to_string(),
                    ));
                }
                let mut brush_target = target.create_pattern_brush(*size, *angle, *bitmap_width, *bitmap_height)?;
                run_commands(contents, &mut *brush_target, &CancellationToken::new())?;
                brush_target.finish_brush(*key)?;
            }
        }
        Ok(())
    }
}

/// A recorded pen; `key` is the pen key on the playback target.
struct RecordedPen {
    /// The key on the playback target.
    key: GraphicsKey,
    /// The color, `None` if the pen is based on a brush.
    color: Option<CmykColor>,
    /// The brush, `None` if the pen is based on a color.
    brush: Option<Arc<RecordedBrush>>,
    /// The width.
    width: f32,
    /// The line caps.
    caps: LineCapMode,
    /// The line join.
    join: LineJoinMode,
    /// The miter limit.
    miter_limit: f32,
}

impl RecordedPen {
    /// Creates the pen on the target, if not already there.
    fn create_on(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        if target.has_pen(self.key)? {
            return Ok(());
        }
        match (&self.brush, self.color) {
            (Some(brush), _) => {
                brush.create_on(target)?;
                target.create_pen_brush(self.key, brush.key(), self.width, self.caps, self.join, self.miter_limit)
            }
            (None, Some(color)) => {
                target.create_pen(self.key, color, self.width, self.caps, self.join, self.miter_limit)
            }
            (None, None) => Err(GraphicsError::InvalidOperation("A recorded pen has no color and no brush".into())),
        }
    }
}

/// A recorded font; `key` is the font key on the playback target.
struct RecordedFont {
    /// The key on the playback target.
    key: GraphicsKey,
    /// The family name.
    family_name: String,
    /// The em height.
    em_height: f32,
    /// The effects.
    effects: TextEffects,
}

impl RecordedFont {
    /// Creates the font on the target, if not already there.
    fn create_on(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        if !target.has_font(self.key)? {
            target.create_font(self.key, &self.family_name, self.em_height, self.effects)?;
        }
        Ok(())
    }
}

/// The data of a recorded bitmap, until it is disposed.
struct BitmapData {
    /// The PNG data, `None` after disposal.
    png: Option<Vec<u8>>,
    /// The decoded image, loaded the first time it is played back.
    decoded: Option<Arc<dyn GraphicsBitmap>>,
}

/// A recorded bitmap, stored as PNG data.
struct RecordedBitmap {
    /// The loader that decodes the PNG data on playback.
    bitmap_loader: Arc<dyn GraphicsBitmapLoader>,
    /// The horizontal resolution of the original.
    horizontal_resolution: f64,
    /// The vertical resolution of the original.
    vertical_resolution: f64,
    /// The data, under a lock (playback can run on several threads).
    data: Mutex<BitmapData>,
}

impl RecordedBitmap {
    /// Records a bitmap by saving it as PNG data; no reference to it is kept.
    fn create(
        bm: &dyn GraphicsBitmap,
        bitmap_loader: &Arc<dyn GraphicsBitmapLoader>,
    ) -> GraphicsResult<RecordedBitmap> {
        let mut png = Vec::new();
        bm.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100)?;
        Ok(RecordedBitmap {
            bitmap_loader: Arc::clone(bitmap_loader),
            horizontal_resolution: bm.horizontal_resolution(),
            vertical_resolution: bm.vertical_resolution(),
            data: Mutex::new(BitmapData { png: Some(png), decoded: None }),
        })
    }

    /// The decoded image, loading the PNG data if needed.
    fn get_image(&self) -> GraphicsResult<Arc<dyn GraphicsBitmap>> {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(png) = &data.png else {
            return Err(GraphicsError::ObjectDisposed("RecordedBitmap".to_string()));
        };
        if let Some(decoded) = &data.decoded {
            return Ok(Arc::clone(decoded));
        }
        let Some(mut bitmap) = self.bitmap_loader.read_bitmap_from_stream(png)? else {
            return Err(GraphicsError::InvalidOperation("Unable to decode recorded bitmap".to_string()));
        };
        bitmap.set_horizontal_resolution(self.horizontal_resolution);
        bitmap.set_vertical_resolution(self.vertical_resolution);
        let decoded: Arc<dyn GraphicsBitmap> = Arc::from(bitmap);
        data.decoded = Some(Arc::clone(&decoded));
        Ok(decoded)
    }

    /// Releases the PNG data and the decoded image.
    fn dispose(&self) {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        data.decoded = None;
        data.png = None;
    }
}

/// The mutable state of a recorder.
struct State {
    /// Loads recorded bitmaps for playback.
    bitmap_loader: Arc<dyn GraphicsBitmapLoader>,
    /// The recorded commands, in the order called (until `end_recording`).
    commands: Vec<Command>,
    /// The commands after `end_recording`.
    frozen: Option<Commands>,
    /// Bitmaps that are disposed with the recorder.
    owned_bitmaps: Vec<Arc<RecordedBitmap>>,
    /// States of the brush targets made by `create_pattern_brush`, disposed with the recorder.
    brush_targets: Vec<Arc<Mutex<State>>>,
    /// From caller keys to recorded paths; cleared when recording ends.
    path_map: HashMap<GraphicsKey, Arc<RecordedPath>>,
    /// From caller keys to recorded brushes; cleared when recording ends.
    brush_map: HashMap<GraphicsKey, Arc<RecordedBrush>>,
    /// From caller keys to recorded pens; cleared when recording ends.
    pen_map: HashMap<GraphicsKey, Arc<RecordedPen>>,
    /// From caller keys to recorded fonts; cleared when recording ends.
    font_map: HashMap<GraphicsKey, Arc<RecordedFont>>,
    /// The intensity reported by `intensity`.
    intensity: f32,
    /// True until `end_recording` is called.
    is_recording: bool,
    /// True after `dispose`.
    disposed: bool,
}

impl State {
    /// A new state in recording mode.
    fn new(bitmap_loader: Arc<dyn GraphicsBitmapLoader>, intensity: f32) -> State {
        State {
            bitmap_loader,
            commands: Vec::new(),
            frozen: None,
            owned_bitmaps: Vec::new(),
            brush_targets: Vec::new(),
            path_map: HashMap::new(),
            brush_map: HashMap::new(),
            pen_map: HashMap::new(),
            font_map: HashMap::new(),
            intensity,
            is_recording: true,
            disposed: false,
        }
    }

    /// An error if a call cannot be recorded (`CheckRecording`).
    fn check_recording(&self) -> GraphicsResult<()> {
        if self.disposed {
            return Err(GraphicsError::ObjectDisposed("RecordingGraphicsTarget".to_string()));
        }
        if !self.is_recording {
            return Err(GraphicsError::InvalidOperation(
                "Cannot draw to a RecordingGraphicsTarget after EndRecording has been called".to_string(),
            ));
        }
        Ok(())
    }

    /// Adds a command to the recording.
    fn record(&mut self, command: impl Fn(&mut PlaybackState<'_>) -> GraphicsResult<()> + Send + Sync + 'static) {
        self.commands.push(Box::new(command));
    }

    /// Ends recording: freezes the commands and releases the keys of the caller.
    fn end_recording(&mut self) -> GraphicsResult<()> {
        self.check_recording()?;
        self.is_recording = false;
        self.frozen = Some(Arc::new(std::mem::take(&mut self.commands)));
        self.path_map.clear();
        self.brush_map.clear();
        self.pen_map.clear();
        self.font_map.clear();
        Ok(())
    }

    /// Releases all recorded data, including the nested pattern brush recordings.
    fn dispose(&mut self) {
        if self.disposed {
            return;
        }
        self.disposed = true;
        for bitmap in self.owned_bitmaps.drain(..) {
            bitmap.dispose();
        }
        for child in self.brush_targets.drain(..) {
            child.lock().unwrap_or_else(PoisonError::into_inner).dispose();
        }
        self.commands.clear();
        self.frozen = None;
        self.path_map.clear();
        self.brush_map.clear();
        self.pen_map.clear();
        self.font_map.clear();
    }

    /// The key on the playback target of a caller path key.
    fn get_path(&self, path_key: GraphicsKey) -> GraphicsResult<GraphicsKey> {
        self.path_map
            .get(&path_key)
            .map(|p| p.key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a path created for it".to_string()))
    }

    /// The recorded brush of a caller brush key.
    fn get_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<Arc<RecordedBrush>> {
        self.brush_map
            .get(&brush_key)
            .cloned()
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a brush created for it".to_string()))
    }

    /// The key on the playback target of a caller pen key.
    fn get_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<GraphicsKey> {
        self.pen_map
            .get(&pen_key)
            .map(|p| p.key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a pen created for it".to_string()))
    }

    /// The key on the playback target of a caller font key.
    fn get_font(&self, font_key: GraphicsKey) -> GraphicsResult<GraphicsKey> {
        self.font_map
            .get(&font_key)
            .map(|f| f.key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a font created for it".to_string()))
    }
}

/// The owner of a pattern brush target, and the parameters of the brush.
struct BrushOwner {
    /// The state of the recorder that `create_pattern_brush` was called on.
    owner: Arc<Mutex<State>>,
    /// The size of the pattern.
    size: SizeF,
    /// The rotation angle of the pattern.
    angle: f32,
    /// The width of the pattern bitmap in pixels.
    bitmap_width: i32,
    /// The height of the pattern bitmap in pixels.
    bitmap_height: i32,
}

/// A graphics target that records its calls and plays them back on another target.
pub struct RecordingGraphicsTarget {
    /// The state, shared with the pattern brush targets that this recorder makes.
    state: Arc<Mutex<State>>,
    /// Set for the target returned by `create_pattern_brush`.
    brush_owner: Option<BrushOwner>,
}

impl RecordingGraphicsTarget {
    /// A recorder in recording mode, with intensity 1 (`new RecordingGraphicsTarget(loader)`). The loader
    /// decodes the recorded bitmaps on playback and must create bitmaps that the playback target can draw.
    pub fn new(bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> RecordingGraphicsTarget {
        RecordingGraphicsTarget::with_intensity(bitmap_loader, 1.0)
    }

    /// A recorder with an initial intensity, which is not recorded or played back.
    pub fn with_intensity(bitmap_loader: Arc<dyn GraphicsBitmapLoader>, intensity: f32) -> RecordingGraphicsTarget {
        RecordingGraphicsTarget { state: Arc::new(Mutex::new(State::new(bitmap_loader, intensity))), brush_owner: None }
    }

    /// Locks the state.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// True while recording, that is until `end_recording` is called (`IsRecording`).
    pub fn is_recording(&self) -> bool {
        self.lock().is_recording
    }

    /// Ends recording; after this no more calls can be made and `playback` can be called. All keys of the
    /// caller are released (`EndRecording`).
    pub fn end_recording(&mut self) -> GraphicsResult<()> {
        self.lock().end_recording()
    }

    /// Plays all the recorded calls on another target (`Playback`). Can be called many times, also at the same
    /// time from several threads on different targets. `end_recording` must have been called.
    pub fn playback(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        self.playback_with_cancellation(target, &CancellationToken::new())
    }

    /// Plays all the recorded calls on another target; fails with `GraphicsError::Canceled` when the token is
    /// canceled, checked every 64 commands (`Playback(target, cancellationToken)`).
    pub fn playback_with_cancellation(
        &self,
        target: &mut dyn GraphicsTarget,
        cancellation_token: &CancellationToken,
    ) -> GraphicsResult<()> {
        let commands = {
            let st = self.lock();
            if st.disposed {
                return Err(GraphicsError::ObjectDisposed("RecordingGraphicsTarget".to_string()));
            }
            if st.is_recording {
                return Err(GraphicsError::InvalidOperation("EndRecording must be called before Playback".to_string()));
            }
            st.frozen.clone()
        };
        match commands {
            Some(commands) => run_commands(&commands, target, cancellation_token),
            None => Err(GraphicsError::ObjectDisposed("RecordingGraphicsTarget".to_string())),
        }
    }

    /// Releases all recorded data, including the nested pattern brush recordings (`Dispose`). Does nothing for
    /// a pattern brush target, whose data its owner releases.
    pub fn dispose(&mut self) {
        if self.brush_owner.is_none() {
            self.lock().dispose();
        }
    }

    /// Records a bitmap draw.
    fn record_bitmap_draw(
        st: &mut State,
        bitmap: Arc<RecordedBitmap>,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) {
        st.owned_bitmaps.push(Arc::clone(&bitmap));
        st.record(move |s| {
            let image = bitmap.get_image()?;
            s.target.draw_bitmap(&*image, rectangle, scaling_mode)
        });
    }
}

impl GraphicsTarget for RecordingGraphicsTarget {
    /// The intensity (`Intensity`).
    fn intensity(&self) -> f32 {
        self.lock().intensity
    }

    /// Records setting the intensity, which destroys all pens and brushes like on other targets.
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.pen_map.clear();
        st.brush_map.clear();
        st.intensity = value;
        st.record(move |s| s.target.set_intensity(value));
        Ok(())
    }

    /// Records pushing a transform; the matrix is copied.
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let copy = *matrix;
        st.record(move |s| s.target.push_transform(&copy));
        Ok(())
    }

    /// Records popping a transform.
    fn pop_transform(&mut self) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(|s| s.target.pop_transform());
        Ok(())
    }

    /// Records clipping to a path created with `create_path`.
    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let path = st.get_path(path_key)?;
        st.record(move |s| s.target.push_clip_path(path));
        Ok(())
    }

    /// Records clipping to a rectangle.
    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(move |s| s.target.push_clip_rect(rectangle));
        Ok(())
    }

    /// Records clipping to a set of rectangles; they are copied.
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let rects = rectangles.to_vec();
        st.record(move |s| s.target.push_clip_rects(&rects));
        Ok(())
    }

    /// Records clipping to a path given as parts; the parts are deep copied.
    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let parts = parts.to_vec();
        st.record(move |s| s.target.push_clip_parts(&parts, winding_mode));
        Ok(())
    }

    /// Records popping a clip.
    fn pop_clip(&mut self) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(|s| s.target.pop_clip());
        Ok(())
    }

    /// Records pushing an anti-aliasing mode.
    fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(move |s| s.target.push_anti_aliasing(anti_alias));
        Ok(())
    }

    /// Records popping an anti-aliasing mode.
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(|s| s.target.pop_anti_aliasing());
        Ok(())
    }

    /// Records pushing a blending mode; always true while recording. On playback the matching `pop_blending`
    /// is played only if the target supported the blending mode.
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(move |s| {
            let pushed = s.target.push_blending(blend_mode)?;
            s.blending_stack.push(pushed);
            Ok(())
        });
        Ok(true)
    }

    /// Records popping a blending mode.
    fn pop_blending(&mut self) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        st.record(|s| {
            if s.blending_stack.pop().unwrap_or(false) {
                s.target.pop_blending()?;
            }
            Ok(())
        });
        Ok(())
    }

    /// Records creating a path; the parts are deep copied.
    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        if st.path_map.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a path created for it".to_string()));
        }
        let path = Arc::new(RecordedPath { key: GraphicsKey::new(), parts: parts.to_vec(), winding_mode });
        st.path_map.insert(key, Arc::clone(&path));
        st.record(move |s| path.create_on(s.target));
        Ok(())
    }

    /// Records creating a solid brush.
    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        if st.brush_map.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a brush created for it".to_string()));
        }
        let brush = Arc::new(RecordedBrush::Solid { key: GraphicsKey::new(), color });
        st.brush_map.insert(key, Arc::clone(&brush));
        st.record(move |s| brush.create_on(s.target));
        Ok(())
    }

    /// Pattern brushes are supported.
    fn supports_pattern_brushes(&self) -> bool {
        true
    }

    /// Creates a pattern brush. The calls on the returned target are recorded; `finish_brush` registers the
    /// brush on this recorder.
    fn create_pattern_brush(
        &mut self,
        size: SizeF,
        angle: f32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>> {
        let mut st = self.lock();
        st.check_recording()?;
        let child_state = Arc::new(Mutex::new(State::new(Arc::clone(&st.bitmap_loader), st.intensity)));
        st.brush_targets.push(Arc::clone(&child_state));
        Ok(Box::new(RecordingGraphicsTarget {
            state: child_state,
            brush_owner: Some(BrushOwner { owner: Arc::clone(&self.state), size, angle, bitmap_width, bitmap_height }),
        }))
    }

    /// Records creating a pen from a brush.
    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        if st.pen_map.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a pen created for it".to_string()));
        }
        let brush = st.get_brush(brush_key)?;
        let pen = Arc::new(RecordedPen {
            key: GraphicsKey::new(),
            color: None,
            brush: Some(brush),
            width,
            caps,
            join,
            miter_limit,
        });
        st.pen_map.insert(key, Arc::clone(&pen));
        st.record(move |s| pen.create_on(s.target));
        Ok(())
    }

    /// Records creating a pen with a solid color.
    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        if st.pen_map.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a pen created for it".to_string()));
        }
        let pen = Arc::new(RecordedPen {
            key: GraphicsKey::new(),
            color: Some(color),
            brush: None,
            width,
            caps,
            join,
            miter_limit,
        });
        st.pen_map.insert(key, Arc::clone(&pen));
        st.record(move |s| pen.create_on(s.target));
        Ok(())
    }

    /// Records creating a font.
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        if st.font_map.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a font created for it".to_string()));
        }
        let font = Arc::new(RecordedFont {
            key: GraphicsKey::new(),
            family_name: family_name.to_string(),
            em_height,
            effects,
        });
        st.font_map.insert(key, Arc::clone(&font));
        st.record(move |s| font.create_on(s.target));
        Ok(())
    }

    /// Whether a path was created with the key.
    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
        let st = self.lock();
        st.check_recording()?;
        Ok(st.path_map.contains_key(&path_key))
    }

    /// Whether a brush was created with the key.
    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
        let st = self.lock();
        st.check_recording()?;
        Ok(st.brush_map.contains_key(&brush_key))
    }

    /// Whether a pen was created with the key.
    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
        let st = self.lock();
        st.check_recording()?;
        Ok(st.pen_map.contains_key(&pen_key))
    }

    /// Whether a font was created with the key.
    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
        let st = self.lock();
        st.check_recording()?;
        Ok(st.font_map.contains_key(&font_key))
    }

    /// Records drawing a line.
    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        st.record(move |s| s.target.draw_line(pen, start, finish));
        Ok(())
    }

    /// Records drawing an arc.
    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        st.record(move |s| s.target.draw_arc(pen, center, radius, start_angle, sweep_angle));
        Ok(())
    }

    /// Records drawing an ellipse.
    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        st.record(move |s| s.target.draw_ellipse(pen, center, radius_x, radius_y));
        Ok(())
    }

    /// Records filling an ellipse.
    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let brush = st.get_brush(brush_key)?.key();
        st.record(move |s| s.target.fill_ellipse(brush, center, radius_x, radius_y));
        Ok(())
    }

    /// Records drawing a rectangle.
    fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        st.record(move |s| s.target.draw_rectangle(pen, rect));
        Ok(())
    }

    /// Records filling a rectangle.
    fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let brush = st.get_brush(brush_key)?.key();
        st.record(move |s| s.target.fill_rectangle(brush, rect));
        Ok(())
    }

    /// Records drawing a polygon; the points are copied.
    fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        let pts = pts.to_vec();
        st.record(move |s| s.target.draw_polygon(pen, &pts));
        Ok(())
    }

    /// Records drawing a polyline; the points are copied.
    fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        let pts = pts.to_vec();
        st.record(move |s| s.target.draw_polyline(pen, &pts));
        Ok(())
    }

    /// Records filling a polygon; the points are copied.
    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        pts: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let brush = st.get_brush(brush_key)?.key();
        let pts = pts.to_vec();
        st.record(move |s| s.target.fill_polygon(brush, &pts, winding_mode));
        Ok(())
    }

    /// Records drawing a path created with `create_path`.
    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        let path = st.get_path(path_key)?;
        st.record(move |s| s.target.draw_path(pen, path));
        Ok(())
    }

    /// Records drawing a path given as parts; the parts are deep copied.
    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let pen = st.get_pen(pen_key)?;
        let parts = parts.to_vec();
        st.record(move |s| s.target.draw_path_parts(pen, &parts));
        Ok(())
    }

    /// Records filling a path created with `create_path`.
    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let brush = st.get_brush(brush_key)?.key();
        let path = st.get_path(path_key)?;
        st.record(move |s| s.target.fill_path(brush, path));
        Ok(())
    }

    /// Records filling a path given as parts; the parts are deep copied.
    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let brush = st.get_brush(brush_key)?.key();
        let parts = parts.to_vec();
        st.record(move |s| s.target.fill_path_parts(brush, &parts, winding_mode));
        Ok(())
    }

    /// Records drawing text.
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let font = st.get_font(font_key)?;
        let brush = st.get_brush(brush_key)?.key();
        let text = text.to_string();
        st.record(move |s| s.target.draw_text(&text, font, brush, upper_left));
        Ok(())
    }

    /// Records drawing a text outline.
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let font = st.get_font(font_key)?;
        let pen = st.get_pen(pen_key)?;
        let text = text.to_string();
        st.record(move |s| s.target.draw_text_outline(&text, font, pen, upper_left));
        Ok(())
    }

    /// Records drawing a bitmap; the bitmap is saved as PNG data and no reference to it is kept.
    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let bitmap = Arc::new(RecordedBitmap::create(bm, &st.bitmap_loader)?);
        RecordingGraphicsTarget::record_bitmap_draw(&mut st, bitmap, rectangle, scaling_mode);
        Ok(())
    }

    /// Records drawing part of a bitmap; the bitmap is cropped to the part and saved as PNG data.
    fn draw_bitmap_part(
        &mut self,
        bm: &dyn GraphicsBitmap,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        let mut st = self.lock();
        st.check_recording()?;
        let part = bm.crop(x, y, width, height)?;
        let bitmap = Arc::new(RecordedBitmap::create(&*part, &st.bitmap_loader)?);
        RecordingGraphicsTarget::record_bitmap_draw(&mut st, bitmap, rectangle, scaling_mode);
        Ok(())
    }
}

impl BrushTarget for RecordingGraphicsTarget {
    /// Ends the recording of the pattern and registers the pattern brush on the owning recorder.
    fn finish_brush(&mut self, brush_key: GraphicsKey) -> GraphicsResult<()> {
        let Some(owner) = &self.brush_owner else {
            return Err(GraphicsError::InvalidOperation("This target is not a pattern brush target".to_string()));
        };
        let (owner_arc, size, angle, bitmap_width, bitmap_height) =
            (Arc::clone(&owner.owner), owner.size, owner.angle, owner.bitmap_width, owner.bitmap_height);
        self.end_recording()?;
        let contents = self.lock().frozen.clone().unwrap_or_default();

        let mut owner_state = owner_arc.lock().unwrap_or_else(PoisonError::into_inner);
        owner_state.check_recording()?;
        if owner_state.brush_map.contains_key(&brush_key) {
            return Err(GraphicsError::InvalidOperation("Key already has a brush created for it".to_string()));
        }
        let brush = Arc::new(RecordedBrush::Pattern {
            key: GraphicsKey::new(),
            size,
            angle,
            bitmap_width,
            bitmap_height,
            contents,
        });
        owner_state.brush_map.insert(brush_key, Arc::clone(&brush));
        owner_state.record(move |s| brush.create_on(s.target));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics_target::GraphicsPathPartKind;
    use crate::logging_graphics_target::{LoggingBitmap, LoggingBitmapLoader, LoggingGraphicsTarget};

    /// A recorder with the logging loader.
    fn recorder() -> RecordingGraphicsTarget {
        RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader))
    }

    /// The recorder and its keys are shareable between threads.
    #[test]
    fn recorder_is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<RecordingGraphicsTarget>();
    }

    /// `PlaybackBeforeEndRecordingThrows`.
    #[test]
    fn playback_before_end_recording_throws() {
        let r = recorder();
        let mut target = LoggingGraphicsTarget::new();
        assert!(r.is_recording());
        assert!(matches!(r.playback(&mut target), Err(GraphicsError::InvalidOperation(_))));
    }

    /// `DrawingAfterEndRecordingThrows`.
    #[test]
    fn drawing_after_end_recording_throws() {
        let mut r = recorder();
        let pen = GraphicsKey::new();
        r.create_pen(pen, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0), 1.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0)
            .unwrap();
        r.end_recording().unwrap();
        assert!(!r.is_recording());
        assert!(matches!(
            r.draw_line(pen, PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)),
            Err(GraphicsError::InvalidOperation(_))
        ));
        assert!(matches!(
            r.create_solid_brush(GraphicsKey::new(), CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)),
            Err(GraphicsError::InvalidOperation(_))
        ));
        assert!(matches!(r.end_recording(), Err(GraphicsError::InvalidOperation(_))));
    }

    /// `PlaybackAfterDisposeThrows`.
    #[test]
    fn playback_after_dispose_throws() {
        let mut r = recorder();
        r.end_recording().unwrap();
        r.dispose();
        let mut target = LoggingGraphicsTarget::new();
        assert!(matches!(r.playback(&mut target), Err(GraphicsError::ObjectDisposed(_))));
    }

    /// `PlaybackCanceled`: a canceled token stops the playback.
    #[test]
    fn playback_canceled() {
        let mut r = recorder();
        let brush = GraphicsKey::new();
        r.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
        r.fill_rectangle(brush, RectangleF::new(0.0, 0.0, 5.0, 5.0)).unwrap();
        r.end_recording().unwrap();

        let token = CancellationToken::new();
        let mut target = LoggingGraphicsTarget::new();
        r.playback_with_cancellation(&mut target, &token).unwrap();
        token.cancel();
        assert_eq!(r.playback_with_cancellation(&mut target, &token), Err(GraphicsError::Canceled));
    }

    /// `HasObjects`: keys, duplicate keys and the effect of the intensity.
    #[test]
    fn has_objects() {
        let mut r = recorder();
        let (path, brush, pen, font) = (GraphicsKey::new(), GraphicsKey::new(), GraphicsKey::new(), GraphicsKey::new());
        assert!(!r.has_path(path).unwrap() && !r.has_brush(brush).unwrap());
        assert!(!r.has_pen(pen).unwrap() && !r.has_font(font).unwrap());
        let parts = vec![
            GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![PointF::new(0.0, 0.0)]),
            GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![PointF::new(1.0, 1.0)]),
        ];
        r.create_path(path, &parts, AreaFillMode::Winding).unwrap();
        r.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
        r.create_pen_brush(pen, brush, 1.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0).unwrap();
        r.create_font(font, "Arial", 10.0, TextEffects::REGULAR).unwrap();
        assert!(r.has_path(path).unwrap() && r.has_brush(brush).unwrap());
        assert!(r.has_pen(pen).unwrap() && r.has_font(font).unwrap());
        assert!(matches!(
            r.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)),
            Err(GraphicsError::InvalidOperation(_))
        ));
        r.set_intensity(0.5).unwrap();
        assert_eq!(r.intensity(), 0.5);
        assert!(r.has_path(path).unwrap());
        assert!(!r.has_brush(brush).unwrap());
        assert!(!r.has_pen(pen).unwrap());
        assert!(r.has_font(font).unwrap());
    }

    /// A key without an object is an `ArgumentException`.
    #[test]
    fn unknown_key_is_an_argument_error() {
        let mut r = recorder();
        assert!(matches!(
            r.draw_line(GraphicsKey::new(), PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)),
            Err(GraphicsError::Argument(_))
        ));
    }

    /// `ChangingInputsDoesNotAffectPlayback`: the recorded data are copies; playback equals direct drawing.
    #[test]
    fn changing_inputs_does_not_affect_playback() {
        let draw = |g: &mut dyn GraphicsTarget, mutate: bool| {
            let (pen, brush) = (GraphicsKey::new(), GraphicsKey::new());
            g.create_solid_brush(brush, CmykColor::from_cmyk(0.0, 1.0, 1.0, 0.0)).unwrap();
            g.create_pen(
                pen,
                CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0),
                3.0,
                LineCapMode::Flat,
                LineJoinMode::Miter,
                1.0,
            )
            .unwrap();
            let mut matrix = Matrix::new();
            matrix.translate(5.0, 5.0);
            g.push_transform(&matrix).unwrap();
            let mut pts = vec![PointF::new(10.0, 10.0), PointF::new(80.0, 20.0), PointF::new(40.0, 80.0)];
            g.draw_polyline(pen, &pts).unwrap();
            let mut parts = vec![
                GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![PointF::new(50.0, 50.0)]),
                GraphicsPathPart::new(
                    GraphicsPathPartKind::Lines,
                    vec![PointF::new(90.0, 50.0), PointF::new(90.0, 90.0)],
                ),
                GraphicsPathPart::new(GraphicsPathPartKind::Close, vec![]),
            ];
            g.fill_path_parts(brush, &parts, AreaFillMode::Winding).unwrap();
            let mut clip = vec![RectangleF::new(0.0, 0.0, 40.0, 100.0)];
            g.push_clip_rects(&clip).unwrap();
            g.fill_rectangle(brush, RectangleF::new(0.0, 0.0, 100.0, 100.0)).unwrap();
            g.pop_clip().unwrap();
            g.pop_transform().unwrap();
            if mutate {
                matrix.translate(30.0, 30.0);
                pts[1] = PointF::new(0.0, 99.0);
                parts[1].points[0] = PointF::new(0.0, 0.0);
                parts.clear();
                clip[0] = RectangleF::new(0.0, 0.0, 100.0, 100.0);
            }
        };

        let mut direct = LoggingGraphicsTarget::new();
        draw(&mut direct, false);

        let mut r = recorder();
        draw(&mut r, true);
        r.end_recording().unwrap();
        let mut played = LoggingGraphicsTarget::new();
        r.playback(&mut played).unwrap();
        assert_eq!(direct.log(), played.log());
        // Playback can be repeated and gives the same calls.
        let mut again = LoggingGraphicsTarget::new();
        r.playback(&mut again).unwrap();
        assert_eq!(again.log(), played.log());
    }

    /// Pattern brushes: recorded on the brush target, registered on `finish_brush`, played back as a pattern.
    #[test]
    fn pattern_brush_is_recorded_and_played_back() {
        let mut r = recorder();
        let mut bt = r.create_pattern_brush(SizeF::new(10.0, 10.0), 0.0, 10, 10).unwrap();
        let inner = GraphicsKey::new();
        bt.create_solid_brush(inner, CmykColor::from_cmyk(0.0, 1.0, 0.0, 0.0)).unwrap();
        bt.fill_rectangle(inner, RectangleF::new(-2.0, -2.0, 4.0, 4.0)).unwrap();
        let pattern = GraphicsKey::new();
        bt.finish_brush(pattern).unwrap();
        assert!(r.has_brush(pattern).unwrap());
        assert!(matches!(bt.finish_brush(pattern), Err(GraphicsError::InvalidOperation(_))));

        let pen = GraphicsKey::new();
        r.create_pen_brush(pen, pattern, 2.0, LineCapMode::Flat, LineJoinMode::Miter, 1.0).unwrap();
        r.fill_polygon(
            pattern,
            &[PointF::new(0.0, 0.0), PointF::new(5.0, 0.0), PointF::new(5.0, 5.0)],
            AreaFillMode::Winding,
        )
        .unwrap();
        r.end_recording().unwrap();

        let mut played = LoggingGraphicsTarget::new();
        r.playback(&mut played).unwrap();
        let log = played.log().join("\n");
        assert!(log.contains("CreatePatternBrush"), "{log}");
        assert!(log.contains("FinishBrush"), "{log}");
        assert!(log.contains("FillPolygon brush"), "{log}");

        // A target without pattern brushes cannot play it back.
        let mut plain = LoggingGraphicsTarget::without_pattern_brushes();
        assert!(matches!(r.playback(&mut plain), Err(GraphicsError::NotSupported(_))));
    }

    /// Blending: the pop is played only when the playback target supported the push.
    #[test]
    fn blending_pop_follows_target_support() {
        let mut r = recorder();
        assert!(r.push_blending(BlendMode::Darken).unwrap());
        r.pop_blending().unwrap();
        r.end_recording().unwrap();
        let mut supported = LoggingGraphicsTarget::new();
        r.playback(&mut supported).unwrap();
        assert_eq!(supported.log(), &["PushBlending Darken", "PopBlending"]);
        let mut unsupported = LoggingGraphicsTarget::without_blending();
        r.playback(&mut unsupported).unwrap();
        assert_eq!(unsupported.log(), &["PushBlending Darken"]);
    }

    /// Bitmaps are stored as PNG data and decoded with the loader on playback, whole and in part.
    #[test]
    fn bitmaps_are_recorded_as_png() {
        let mut r = recorder();
        let bitmap = LoggingBitmap::new(40, 20);
        r.draw_bitmap(&bitmap, RectangleF::new(1.0, 2.0, 3.0, 4.0), BitmapScaling::MediumQuality).unwrap();
        r.draw_bitmap_part(&bitmap, 10, 5, 8, 6, RectangleF::new(0.0, 0.0, 8.0, 6.0), BitmapScaling::NearestNeighbor)
            .unwrap();
        r.end_recording().unwrap();
        let mut played = LoggingGraphicsTarget::new();
        r.playback(&mut played).unwrap();
        assert_eq!(
            played.log(),
            &["DrawBitmap 40x20 (1,2,3,4) MediumQuality", "DrawBitmap 8x6 (0,0,8,6) NearestNeighbor"]
        );
        r.dispose();
    }

    /// The intensity set on the recorder is recorded and played back.
    #[test]
    fn intensity_is_recorded() {
        let mut r = RecordingGraphicsTarget::with_intensity(Arc::new(LoggingBitmapLoader), 0.25);
        assert_eq!(r.intensity(), 0.25);
        r.set_intensity(0.75).unwrap();
        r.end_recording().unwrap();
        let mut played = LoggingGraphicsTarget::new();
        r.playback(&mut played).unwrap();
        assert_eq!(played.log(), &["SetIntensity 0.75"]);
    }
}
