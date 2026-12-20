//! Reading-order coordinates. Overlay insets never shrink the scroll budget.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Axis {
    pub width: f32,
    pub limit: f32,
    pub button: f32,
}

impl Axis {
    pub fn new(width: f32, extent: f32, button: f32) -> Self {
        Self {
            width,
            limit: (extent - width).max(0.),
            button: if width > 2. * button { button } else { 0. },
        }
    }

    pub fn clamp(self, x: f32) -> f32 {
        let epsilon = 0.001_f32.min(self.limit * 0.25).min(self.step() * 0.25);
        if x <= epsilon {
            0.
        } else if x >= self.limit - epsilon {
            self.limit
        } else {
            x
        }
    }

    pub fn insets(self, x: f32) -> (f32, f32) {
        (
            if x > 0. { self.button } else { 0. },
            if x < self.limit { self.button } else { 0. },
        )
    }

    pub fn step(self) -> f32 {
        (self.width - 2. * self.button).min(72.)
    }

    // A full reveal is possible either at an endpoint (one inset vanishes),
    // or in a closed interval of interior offsets. Its nearest point is the
    // current offset or one of the two alignments. For oversized items favor
    // the largest visible prefix, including the logical start.
    pub fn reveal(self, current: f32, start: f32, width: f32) -> f32 {
        if self.width == 0. {
            return self.clamp(start);
        }
        let end = start + width;
        let mut best = current;
        let mut score = (-1., f32::NEG_INFINITY);
        for x in [
            current,
            0.,
            self.limit,
            start - self.button,
            end - self.width + self.button,
        ] {
            let x = self.clamp(x);
            let (a, b) = self.insets(x);
            let left = x + a;
            let right = x + self.width - b;
            if left > start + 0.001 {
                continue;
            }
            let prefix = if right >= end - 0.001 {
                width
            } else {
                right - start
            };
            let candidate = (prefix, -(x - current).abs());
            if candidate > score {
                best = x;
                score = candidate;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays_and_reveal_use_the_bare_viewport() {
        let axis = Axis::new(200., 500., 22.);
        assert_eq!(axis.limit, 300.);
        for (x, expected) in [(0., (0., 178.)), (100., (122., 278.)), (300., (322., 500.))] {
            let (a, b) = axis.insets(x);
            assert_eq!((x + a, x + 200. - b), expected);
        }
        assert_eq!(axis.reveal(100., 122., 156.), 100.);
        assert_eq!(axis.reveal(100., 120., 40.), 98.);
        assert_eq!(axis.reveal(100., 245.25, 40.), 107.25);
        assert_eq!(axis.reveal(100., 10., 168.), 0.);
        assert_eq!(axis.reveal(100., 322., 178.), 300.);
        assert_eq!(axis.reveal(100., 60., 300.), 38.);
        assert_eq!(axis.reveal(100., 0., 300.), 0.);
        assert_eq!(axis.clamp(299.9999), 300.);
        assert_eq!(axis.clamp(0.0001), 0.);
        assert_eq!(Axis::new(200., 200., 22.).clamp(20.), 0.);
    }

    #[test]
    fn suppress_both_when_the_pair_consumes_the_viewport() {
        for b in [22., 44.] {
            for w in [0., 2. * b - 0.25, 2. * b] {
                let axis = Axis::new(w, 500., b);
                assert_eq!(axis.insets(20.), (0., 0.));
                assert_eq!(axis.reveal(0., 100., 125.), 100.);
            }
            let axis = Axis::new(2. * b + 0.25, 500., b);
            assert_eq!(axis.insets(20.), (b, b));
            assert_eq!(axis.step(), 0.25);
        }
    }
}
