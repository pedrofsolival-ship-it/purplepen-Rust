//! The tooltip of the viewer (`AvUtil/FadingPopup.cs` as `MapViewer` sets it up): one tooltip at a time; after
//! `show`, it waits 50 ms, fades in over 100 ms, stays 8 s, then fades out over 300 ms. Showing it again while it
//! is up only changes the content and restarts the 8 s; `hide` fades it out at once. The state is a function of the
//! time, so the viewer draws it with the opacity of the frame.

use super::geom::PointD;

/// `ShowDelay`.
pub const SHOW_DELAY_MS: f64 = 50.0;
/// `FadeInDuration`.
pub const FADE_IN_MS: f64 = 100.0;
/// `HideDelay` (8 s in `MapViewer`).
pub const HIDE_DELAY_MS: f64 = 8000.0;
/// `FadeOutDuration`.
pub const FADE_OUT_MS: f64 = 300.0;
/// `YOffset`: 20 pixels below the pointer.
pub const Y_OFFSET: f32 = 20.0;
/// `MaxWidth` of the content.
pub const MAX_WIDTH: f32 = 400.0;

/// The tooltip state.
#[derive(Debug, Clone, Default)]
pub struct FadingPopup {
    /// Where (logical pixel of the pointer) and what (header, body).
    content: Option<(PointD, String, String)>,
    /// When it starts fading in (after the show delay).
    fade_in_start: f64,
    /// When it starts fading out.
    fade_out_start: f64,
    /// The opacity when the fade out started (a hide during the fade in).
    fade_out_from: f32,
}

impl FadingPopup {
    /// A hidden tooltip.
    pub fn new() -> FadingPopup {
        FadingPopup::default()
    }

    /// `Show`.
    pub fn show(&mut self, now: f64, at: PointD, header: String, body: String) {
        let visible = self.opacity(now) > 0.0 && now < self.fade_out_start;
        if !visible {
            self.fade_in_start = now + SHOW_DELAY_MS;
        }
        self.fade_out_start = now.max(self.fade_in_start) + if visible { 0.0 } else { FADE_IN_MS } + HIDE_DELAY_MS;
        self.fade_out_from = 1.0;
        self.content = Some((at, header, body));
    }

    /// `Hide`: fades out now.
    pub fn hide(&mut self, now: f64) {
        if self.content.is_none() || now >= self.fade_out_start {
            return;
        }
        self.fade_out_from = self.opacity(now);
        self.fade_out_start = now;
    }

    /// The opacity at a time.
    pub fn opacity(&self, now: f64) -> f32 {
        if self.content.is_none() || now < self.fade_in_start {
            return 0.0;
        }
        if now >= self.fade_out_start {
            let t = ((now - self.fade_out_start) / FADE_OUT_MS).min(1.0) as f32;
            return self.fade_out_from * (1.0 - t);
        }
        ((now - self.fade_in_start) / FADE_IN_MS).min(1.0) as f32
    }

    /// What to draw now: where, the opacity, the header and the body; `None` when invisible.
    pub fn current(&mut self, now: f64) -> Option<(PointD, f32, String, String)> {
        let opacity = self.opacity(now);
        if opacity <= 0.0 {
            if now >= self.fade_out_start + FADE_OUT_MS {
                self.content = None;
            }
            return None;
        }
        let (at, header, body) = self.content.clone()?;
        Some((at, opacity, header, body))
    }

    /// Milliseconds until the opacity changes again, while it is up.
    pub fn next_change(&self, now: f64) -> Option<f64> {
        self.content.as_ref()?;
        if now < self.fade_in_start + FADE_IN_MS || now >= self.fade_out_start {
            Some(16.0)
        } else {
            Some(self.fade_out_start - now)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_fade_in_stay_fade_out() {
        let mut p = FadingPopup::new();
        p.show(0.0, PointD::new(1.0, 2.0), "h".into(), "b".into());
        assert_eq!(0.0, p.opacity(49.0));
        assert_eq!(0.5, p.opacity(100.0));
        assert_eq!(1.0, p.opacity(150.0));
        assert_eq!(1.0, p.opacity(8149.0));
        assert_eq!(0.5, p.opacity(8150.0 + 150.0));
        assert_eq!(0.0, p.opacity(8150.0 + 300.0));
        // Shown again while up: stays, the hide delay restarts.
        p.show(1000.0, PointD::new(3.0, 4.0), "h2".into(), "b2".into());
        assert_eq!(1.0, p.opacity(8500.0));
        assert_eq!(1.0, p.opacity(8999.0));
        assert!(p.opacity(9100.0) < 1.0);
        // Hide: fades out from now.
        p.hide(2000.0);
        assert_eq!(0.5, p.opacity(2150.0));
        assert!(p.current(2400.0).is_none());
    }
}
