//! Timing and geometry independent of GPUI. All dimensions are logical pixels.
use std::time::{Duration, Instant};

pub const DURATION: Duration = Duration::from_millis(900);

#[derive(Default)]
pub struct Motion {
    start: Option<Instant>,
    from: f32,
    target: f32,
    pub frames: Samples,
}

impl Motion {
    pub fn play(&mut self, now: Instant) {
        self.from = self.sample(now);
        self.target = 1. - self.target;
        self.start = Some(now);
        self.frames = Samples::default();
    }

    pub fn sample(&mut self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.target;
        };
        let elapsed = now.duration_since(start);
        self.frames.record(now);
        if elapsed >= DURATION {
            self.start = None;
            return self.target;
        }
        let t = elapsed.as_secs_f32() / DURATION.as_secs_f32();
        self.from + (self.target - self.from) * smooth(t)
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

pub fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

pub fn ping_pong(elapsed: Duration) -> f32 {
    let t = elapsed.as_secs_f32() / DURATION.as_secs_f32();
    smooth(1. - (t % 2. - 1.).abs())
}

pub fn card_geometry(width: f32, progress: f32) -> (f32, f32) {
    let card = (204. + progress * 76.).min((width - 48.).max(0.));
    let left = (width - card) * (0.19 + progress * 0.62);
    (left, card)
}

#[derive(Default)]
pub struct Samples {
    previous: Option<Instant>,
    intervals: Vec<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntervalSummary {
    pub count: usize,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl Samples {
    pub fn pause(&mut self) {
        self.previous = None;
    }

    pub fn record(&mut self, now: Instant) {
        if let Some(previous) = self.previous.replace(now) {
            self.intervals.push(now.duration_since(previous));
        }
    }

    pub fn duration(&mut self, duration: Duration) {
        self.intervals.push(duration);
    }

    pub fn long_intervals(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.intervals
            .iter()
            .enumerate()
            .filter(|(_, d)| **d > Duration::from_millis(50))
            .map(|(i, d)| (i + 1, d.as_secs_f64() * 1000.))
    }

    pub fn summary(&self) -> Option<IntervalSummary> {
        if self.intervals.is_empty() {
            return None;
        }
        let mut sorted = self.intervals.clone();
        sorted.sort_unstable();
        let ms = |percent: usize| {
            sorted[(sorted.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1000.
        };
        Some(IntervalSummary {
            count: sorted.len(),
            median_ms: ms(50),
            p95_ms: ms(95),
            p99_ms: ms(99),
            max_ms: ms(100),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_and_both_endpoints_stop_requesting_frames() {
        let mut motion = Motion::default();
        let now = Instant::now();
        assert_eq!(motion.sample(now), 0.);
        assert!(!motion.running());
        motion.play(now);
        assert_eq!(motion.sample(now + DURATION / 2), 0.5);
        assert_eq!(motion.sample(now + DURATION), 1.);
        assert!(!motion.running());
        motion.play(now + DURATION);
        assert_eq!(motion.sample(now + DURATION * 3), 0.);
        assert!(!motion.running());
    }

    #[test]
    fn repeated_activation_reverses_without_a_position_jump() {
        let mut motion = Motion::default();
        let now = Instant::now();
        motion.play(now);
        let mid = now + DURATION / 3;
        let before = motion.sample(mid);
        motion.play(mid);
        assert_eq!(motion.sample(mid), before);
        assert!(motion.sample(mid + DURATION / 3) < before);
    }

    #[test]
    fn card_stays_inside_small_and_large_stages() {
        for width in [24., 275., 380., 720., 1400.] {
            for step in 0..=100 {
                let (x, w) = card_geometry(width, step as f32 / 100.);
                assert!(x >= 0. && w >= 0. && x + w <= width);
            }
        }
    }

    #[test]
    fn frame_intervals_use_nearest_rank_and_exclude_initial_timestamp() {
        let now = Instant::now();
        let mut samples = Samples::default();
        samples.record(now);
        assert_eq!(samples.summary(), None);
        for t in [10, 15, 45, 55] {
            samples.record(now + Duration::from_millis(t));
        }
        let summary = samples.summary().unwrap();
        assert_eq!(summary.count, 4);
        assert_eq!(summary.median_ms, 10.);
        assert_eq!(summary.p95_ms, 30.);
    }

    #[test]
    fn a_single_long_interval_is_visible_beyond_the_percentiles() {
        let mut now = Instant::now();
        let mut samples = Samples::default();
        samples.record(now);
        for ms in [80, 24, 24, 24, 24].into_iter().chain([16; 95]) {
            now += Duration::from_millis(ms);
            samples.record(now);
        }
        let summary = samples.summary().unwrap();
        assert_eq!(summary.count, 100);
        assert_eq!(summary.p95_ms, 16.);
        assert_eq!(summary.p99_ms, 24.);
        assert_eq!(summary.max_ms, 80.);
    }

    #[test]
    fn probe_oscillation_visits_both_bounds() {
        assert_eq!(ping_pong(Duration::ZERO), 0.);
        assert_eq!(ping_pong(DURATION), 1.);
        assert_eq!(ping_pong(DURATION * 2), 0.);
    }
}

#[test]
fn long_intervals_keep_the_original_order_and_exclude_exactly_fifty_ms() {
    let mut samples = Samples::default();
    for ms in [50, 75, 16, 51] {
        samples.duration(Duration::from_millis(ms));
    }
    assert_eq!(
        samples.long_intervals().collect::<Vec<_>>(),
        [(2, 75.), (4, 51.)]
    );
}
