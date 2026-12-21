//! A row owns its current glide. Frame callbacks own no interpolation state,
//! so replacing a glide also retires its completion.
use super::{Scroll, State};
use crate::Ribbon;
use gpui::{App, Bounds, Context, Pixels, WeakEntity, Window};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

const DURATION: Duration = Duration::from_millis(160);

/// Reading-order offsets in logical pixels and the stationary row in window coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPosition {
    pub bounds: Bounds<Pixels>,
    pub offset: f32,
    /// Pending destination, or the displayed offset at rest.
    pub target: f32,
}

/// A snapshot of both viewports. Reading it never advances the clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollState {
    pub strip: ScrollPosition,
    pub body: ScrollPosition,
}

#[derive(Default)]
pub(crate) struct Motion {
    pub(super) time: Option<Instant>,
    #[cfg(feature = "visual-tests")]
    capture_time: Option<Instant>,
    pending: Cell<bool>,
    pub(crate) requests: Cell<u64>,
}

impl Motion {
    pub(crate) fn request(&self, owner: &WeakEntity<Ribbon>, window: &Window, count: bool) {
        #[cfg(feature = "visual-tests")]
        if self.capture_time.is_some() {
            return;
        }
        if self.pending.replace(true) {
            return;
        }
        if count {
            self.requests.set(self.requests.get() + 1);
        }
        let owner = owner.clone();
        window.on_next_frame(move |_, cx| {
            let _ = owner.update(cx, |r, cx| {
                r.motion.pending.set(false);
                if !r.suspended && r.gliding() {
                    cx.notify();
                }
            });
        });
    }
}

impl Ribbon {
    /// Inspect scrolling without scheduling a redraw. Bounds are empty before
    /// first layout and for a hidden body. Its horizontal offset is retained.
    pub fn scroll_state(&self) -> ScrollState {
        let mut body = self.body.position();
        if !self.body_visible() {
            body.bounds = Bounds::default();
        }
        ScrollState {
            strip: self.strip.position(),
            body,
        }
    }

    /// Finish all pending moves immediately when opting out, without changing
    /// GPUI's global preference.
    pub fn set_reduce_motion(&mut self, value: bool, cx: &mut Context<Self>) {
        self.options.reduce_motion = value;
        if value && self.gliding() {
            self.transitions = Default::default();
            self.strip.0.borrow_mut().sample(None);
            self.body.0.borrow_mut().sample(None);
            if let Some(f) = &self.groups.open {
                f.scroll.0.borrow_mut().sample(None);
            }
            cx.notify();
        }
    }

    /// Whether a glide, transition, scheduled motion frame or button repeat
    /// is outstanding. Reading this does not advance the clock.
    pub fn has_pending_motion(&self) -> bool {
        self.motion.pending.get() || self.gliding() || self.repeating()
    }

    fn gliding(&self) -> bool {
        self.transitions.active()
            || self.strip.0.borrow().glide.is_some()
            || self.body.0.borrow().glide.is_some()
            || self
                .groups
                .open
                .as_ref()
                .is_some_and(|f| f.scroll.0.borrow().glide.is_some())
    }

    pub(crate) fn motion_start(&self, cx: &App) -> Option<Instant> {
        if self.options.reduce_motion || cx.reduce_motion() {
            return None;
        }
        #[cfg(feature = "visual-tests")]
        if let Some(time) = self.motion.capture_time {
            return Some(time);
        }
        Some(cx.background_executor().now())
    }

    /// Drive the hidden capture window explicitly, without scheduling live frames.
    #[cfg(feature = "visual-tests")]
    #[doc(hidden)]
    pub fn set_capture_time(&mut self, time: Option<Instant>, cx: &mut Context<Self>) {
        self.motion.capture_time = time;
        cx.notify();
    }

    pub(crate) fn prepare_motion(&mut self, window: &Window, cx: &Context<Self>) {
        // The two viewports validate their geometry before using this same instant.
        if self.gliding() {
            self.motion.time = self.motion_start(cx);
            self.transitions.sample(self.motion.time);
            if self.transitions.active() {
                self.motion
                    .request(&cx.weak_entity(), window, self.options.diagnostics);
            }
        }
    }
}

impl Scroll {
    pub(crate) fn interrupt(&self) {
        let mut state = self.0.borrow_mut();
        state.hold = None;
        state.glide = None;
    }

    fn position(&self) -> ScrollPosition {
        let s = self.0.borrow();
        ScrollPosition {
            bounds: s.bounds,
            offset: s.offset,
            target: s.target(),
        }
    }
}

pub(super) struct Glide {
    from: f32,
    to: f32,
    start: Instant,
}

impl State {
    pub(super) fn target(&self) -> f32 {
        self.glide.as_ref().map_or(self.offset, |g| g.to)
    }

    pub(super) fn step_by(&mut self, delta: f32, now: Option<Instant>) -> bool {
        if self.axis.width <= 0. || !delta.is_finite() || delta == 0. {
            return false;
        }
        let to = self.axis.clamp(self.target() + delta);
        if to == self.target() {
            return false;
        }
        // Interruption starts at the last painted position. Never extrapolate
        // a second (invisible) position at the time of the input event.
        if let Some(start) = now
            && (to - self.offset).abs() >= 0.5
        {
            self.glide = Some(Glide {
                from: self.offset,
                to,
                start,
            });
        } else {
            self.offset = to;
            self.glide = None;
        }
        true
    }

    pub(super) fn sample(&mut self, now: Option<Instant>) {
        let Some(g) = &self.glide else { return };
        if let Some(now) = now
            && now.saturating_duration_since(g.start) < DURATION
        {
            let t = now.saturating_duration_since(g.start).as_secs_f32() / DURATION.as_secs_f32();
            self.offset = g.to + (g.from - g.to) * (1. - t).powi(3);
        } else {
            self.offset = g.to;
            self.glide = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_steps_keep_the_painted_origin_and_accumulated_target() {
        let mut row = State::default();
        row.arrange(200., 410., 22., None);
        let start = Instant::now();
        let at = |ms| Some(start + Duration::from_millis(ms));
        assert!(row.step_by(72., at(0)));
        row.sample(at(80));
        assert_eq!(row.offset, 63.);
        assert!(row.step_by(72., at(90)));
        assert_eq!((row.offset, row.target()), (63., 144.));
        row.sample(at(170)); // past the superseded deadline
        assert_eq!(row.offset, 133.875);
        assert!(row.step_by(-72., at(180)));
        row.sample(at(260));
        assert_eq!((row.offset, row.target()), (79.734375, 72.));
        row.sample(at(340));
        assert_eq!(row.offset, 72.);
        assert!(row.glide.is_none());
        assert!(row.step_by(300., at(350)));
        assert!(!row.step_by(20., at(400)));
        row.sample(at(510));
        assert_eq!(row.offset, 210.);
        assert!(row.glide.is_none());
        assert!(row.step_by(-0.25, at(520)));
        assert_eq!(row.offset, 209.75);
        assert!(row.glide.is_none());
    }

    #[test]
    fn pan_edge_extent_and_motion_preference_retire_the_old_destination() {
        let mut row = State::default();
        row.arrange(120., 400., 22., None);
        let start = Instant::now();
        for invalid in [f32::NAN, f32::INFINITY, 0.] {
            assert!(!row.step_by(invalid, Some(start)));
        }
        assert!(row.step_by(100., Some(start)));
        assert!(!row.scroll(-5.));
        assert!(row.glide.is_none());
        assert!(row.step_by(100., Some(start)));
        row.sample(Some(start + DURATION / 2));
        assert!(row.scroll(5.5));
        row.sample(Some(start + DURATION));
        assert_eq!(row.offset, 93.);
        assert!(row.step_by(100., Some(start)));
        row.arrange(120., 175., 22., None);
        row.sample(Some(start + DURATION));
        assert_eq!(row.offset, 55.);
        assert!(row.step_by(-50., Some(start)));
        row.sample(None);
        assert_eq!(row.offset, 5.);
        assert!(row.glide.is_none());
    }
}
