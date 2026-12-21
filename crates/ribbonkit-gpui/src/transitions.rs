//! Per-mount motion in logical coordinates. Each track owns its endpoints.
//! Replacing a track drops the old destination with no queued completion.
use ribbonkit_themes::Rect;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const MARKER: Duration = Duration::from_millis(180);
const INCOMING: Duration = Duration::from_millis(130);
const TEMPORARY: Duration = Duration::from_millis(180);
const RAISED: f32 = 12.;

struct Track<T> {
    start: Instant,
    from: T,
    to: T,
    displayed: T,
}

impl<T: Copy> Track<T> {
    fn new(start: Instant, from: T, to: T) -> Self {
        Self {
            start,
            from,
            to,
            displayed: from,
        }
    }

    fn sample(
        &mut self,
        now: Instant,
        duration: Duration,
        lerp: impl FnOnce(T, T, f32) -> T,
    ) -> bool {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= duration {
            return false;
        }
        let t = elapsed.as_secs_f32() / duration.as_secs_f32();
        self.displayed = lerp(self.from, self.to, 1. - (1. - t).powi(3));
        true
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Default)]
pub(super) struct Transitions {
    marker: Option<Track<Rect>>,
    incoming: Option<Track<f32>>,
    popup: Option<Track<f32>>,
}

impl Transitions {
    pub fn active(&self) -> bool {
        self.marker.is_some() || self.incoming.is_some() || self.popup.is_some()
    }

    pub fn marker(&self) -> Option<Rect> {
        self.marker.as_ref().map(|m| m.displayed)
    }

    pub fn incoming_y(&self) -> f32 {
        self.incoming.as_ref().map_or(0., |s| s.displayed)
    }

    pub fn popup_y(&self) -> f32 {
        self.popup.as_ref().map_or(0., |s| s.displayed)
    }

    pub fn closing(&self) -> bool {
        self.popup.as_ref().is_some_and(|s| s.to == -RAISED)
    }

    pub fn select(&mut self, from: Rect, to: Rect, incoming: bool, start: Instant) {
        self.marker =
            (from != to && from.width > 0. && to.width > 0.).then(|| Track::new(start, from, to));
        self.incoming = incoming.then(|| Track::new(start, -10., 0.));
    }

    pub fn reflow(&mut self) {
        self.marker = None;
        self.incoming = None;
    }

    pub fn popup(&mut self, opening: bool, start: Option<Instant>) {
        let (from, to) = if opening {
            (-RAISED, 0.)
        } else {
            (0., -RAISED)
        };
        let from = self.popup.as_ref().map_or(from, |p| p.displayed);
        self.popup = start
            .filter(|_| from != to)
            .map(|t| Track::new(t, from, to));
    }

    pub fn sample(&mut self, now: Option<Instant>) {
        let Some(now) = now else {
            *self = Self::default();
            return;
        };
        if let Some(m) = &mut self.marker
            && !m.sample(now, MARKER, |a, b, t| {
                Rect::new(
                    mix(a.start, b.start, t),
                    b.top,
                    mix(a.width, b.width, t),
                    b.height,
                )
            })
        {
            self.marker = None;
        }
        if let Some(s) = &mut self.incoming
            && !s.sample(now, INCOMING, mix)
        {
            self.incoming = None;
        }
        if let Some(s) = &mut self.popup
            && !s.sample(now, TEMPORARY, mix)
        {
            self.popup = None;
        }
    }
}
