//! The two macros of one oscillator's walk.
use super::{Barrier, MAX_POINTS};

/// The limits of heights and durations at full range.
pub(crate) const HEIGHTS: [f32; 2] = [-1., 1.];
pub(crate) const DURATIONS: [f32; 2] = [0.25, 2.];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    /// How much of its previous step a point keeps: 0 is a new step every cycle.
    pub smoothness: f32,
    /// How far a point may go from where its starting shape put it: 1 is the full limits.
    pub range: f32,
}
impl Default for Walk {
    fn default() -> Self {
        Self {
            smoothness: 0.,
            range: 1.,
        }
    }
}
impl Walk {
    fn inertia(self) -> f32 {
        self.smoothness.clamp(0., 1.) * 0.98
    }
    /// How far a height may go from where it started.
    pub fn reach(self) -> f32 {
        self.range.clamp(0.02, 1.) * (HEIGHTS[1] - HEIGHTS[0])
    }
    /// The limits of a point that started at `home`. Never empty.
    fn limits(self, home: f32, [low, high]: [f32; 2]) -> [f32; 2] {
        let reach = self.range.clamp(0.02, 1.) * (high - low);
        [(home - reach).max(low), (home + reach).min(high)]
    }
}
/// One coordinate (height or duration) of all points.
#[derive(Clone)]
pub(crate) struct Track {
    home: [f32; MAX_POINTS],
    steps: [f32; MAX_POINTS],
}
impl Track {
    pub fn new() -> Self {
        Self {
            home: [0.; MAX_POINTS],
            steps: [0.; MAX_POINTS],
        }
    }
    /// Start over from here.
    pub fn start(&mut self, home: &[f32; MAX_POINTS]) {
        self.home = *home;
        self.forget();
    }
    pub fn forget(&mut self) {
        self.steps.fill(0.);
    }
    /// Go on as `other` does.
    pub fn follow(&mut self, other: &Self) {
        *self = other.clone();
    }
    /// Spread the starting shape over another number of points.
    pub fn resize(&mut self, from: usize, to: usize) {
        let old = self.home;
        for (i, home) in self.home.iter_mut().enumerate().take(to) {
            let position = i as f32 * from as f32 / to as f32;
            let at = (position as usize).min(from - 1);
            *home = old[at] + (old[(at + 1) % from] - old[at]) * (position - at as f32);
        }
        self.forget();
    }
    /// Move point `i` by a step of `size`, within its limits.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        i: usize,
        value: f32,
        step: f32,
        size: f32,
        walk: Walk,
        full: [f32; 2],
        barrier: Barrier,
    ) -> f32 {
        let inertia = walk.inertia();
        let step = if inertia == 0. {
            step
        } else {
            step * (1. - inertia) + self.steps[i] * inertia
        };
        let home = self.home[i].clamp(full[0], full[1]);
        let [low, high] = walk.limits(home, full);
        // The range may just have become smaller.
        let next = value.clamp(low, high) + step * size;
        if next >= low && next <= high {
            self.steps[i] = step;
            return next;
        }
        self.steps[i] = if barrier == Barrier::Reflect {
            -step
        } else {
            step
        };
        barrier.bound(next, low, high)
    }
}
/// How one point at height 0 would walk from this seed with large steps, for a picture.
pub fn preview(seed: u32, walk: Walk, barrier: Barrier) -> impl Iterator<Item = f32> {
    let mut track = Track::new();
    let mut rng = super::Rng(u64::from(seed.max(1)).wrapping_mul(0x9e37_79b9));
    let mut value = 0.;
    std::iter::repeat_with(move || {
        let step = rng.next() * 2. - 1.;
        value = track.advance(0, value, step, 0.4, walk, HEIGHTS, barrier);
        value
    })
}
