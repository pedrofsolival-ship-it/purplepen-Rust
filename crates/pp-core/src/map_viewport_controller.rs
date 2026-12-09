// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! `MapViewportController.cs` (phase 5, batch 5.2a): a channel that lets the application state ask an associated
//! map viewer to change which area of the map it displays, without holding a reference to the viewer.
//!
//! The C# raises an event that the bound viewer subscribes to. With an immediate-mode interface (decision D5,
//! egui), the viewer reads the requests each frame instead: [`MapViewportController::show_area`] queues a request
//! and [`MapViewportController::take_requests`] hands the queued requests over. A handler can also be set
//! ([`MapViewportController::set_handler`], the C# subscription); then requests go to it at once and are not
//! queued. The requests are one-shot commands, not view state: after one is handled, the user is free to pan and
//! zoom, and the same rectangle can be requested again.

use crate::geometry::RectangleF;
use std::sync::{Mutex, PoisonError};

/// How a map viewer adjusts its view to display a requested rectangle (`MapAreaShowMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapAreaShowMode {
    /// Zoom and pan so that the rectangle fills the view as fully as possible while remaining entirely visible.
    /// An empty rectangle just recenters the view without changing the zoom.
    FitRectangle,
    /// Pan the minimum amount needed to bring the rectangle into view, without changing the zoom. If the view is
    /// already showing the rectangle, nothing happens.
    ScrollIntoView,
}

/// The handler of the requests (the subscriber of `ShowAreaRequested`).
pub type ShowAreaHandler = Box<dyn FnMut(MapAreaShowMode, RectangleF) + Send>;

/// The state guarded by the mutex.
#[derive(Default)]
struct State {
    /// The handler, if one is bound.
    handler: Option<ShowAreaHandler>,
    /// The requests not yet taken, when no handler is bound.
    pending: Vec<(MapAreaShowMode, RectangleF)>,
}

/// Lets the application state ask an associated map viewer to show an area (`MapViewportController`). The
/// rectangles are in world (map) coordinates.
#[derive(Default)]
pub struct MapViewportController {
    /// The handler and the queued requests.
    state: Mutex<State>,
}

impl std::fmt::Debug for MapViewportController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapViewportController").finish_non_exhaustive()
    }
}

impl MapViewportController {
    /// A controller with no viewer bound.
    pub fn new() -> MapViewportController {
        MapViewportController::default()
    }

    /// Binds a handler, which receives the requests from now on (subscribing to `ShowAreaRequested`); `None`
    /// unbinds it.
    pub fn set_handler(&self, handler: Option<ShowAreaHandler>) {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).handler = handler;
    }

    /// Asks the associated map viewer to show a world-coordinate rectangle in a mode (`ShowArea`).
    pub fn show_area(&self, mode: MapAreaShowMode, area: RectangleF) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match state.handler.as_mut() {
            Some(handler) => handler(mode, area),
            None => state.pending.push((mode, area)),
        }
    }

    /// The requests made since the last call, in order, for a viewer that polls each frame.
    pub fn take_requests(&self) -> Vec<(MapAreaShowMode, RectangleF)> {
        std::mem::take(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner).pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Requests are queued without a handler and delivered to a handler when one is bound.
    #[test]
    fn requests() {
        let c = MapViewportController::new();
        let r = RectangleF::new(1.0, 2.0, 3.0, 4.0);
        c.show_area(MapAreaShowMode::FitRectangle, r);
        assert_eq!(c.take_requests(), vec![(MapAreaShowMode::FitRectangle, r)]);
        assert!(c.take_requests().is_empty());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        c.set_handler(Some(Box::new(move |m, a| s2.lock().unwrap().push((m, a)))));
        c.show_area(MapAreaShowMode::ScrollIntoView, r);
        assert_eq!(*seen.lock().unwrap(), vec![(MapAreaShowMode::ScrollIntoView, r)]);
        assert!(c.take_requests().is_empty());
    }
}
