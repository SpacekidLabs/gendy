//! Chaotic maps that drive a walk instead of random steps. Every breakpoint has its own
//! trajectory, so a map's structure in time is heard from cycle to cycle.
use super::{Distribution, Rng, MAX_POINTS};

/// Just above the point where the two bands of the logistic map merge: values mostly
/// alternate between high and low, so the wave leans to two shapes in turn.
const R: f32 = 3.7;
const HENON_A: f32 = 1.4;
const HENON_B: f32 = 0.3;

#[derive(Clone, Copy, Default)]
struct Point {
    x: f32,
    y: f32,
    /// Follows the map's mean, so the steps never push in one direction for long.
    mean: f32,
}
/// The trajectories of one walk (amplitude or time).
#[derive(Clone)]
pub(crate) struct Chaos {
    map: Option<Distribution>,
    points: [Point; MAX_POINTS],
}
impl Chaos {
    pub fn new() -> Self {
        Self {
            map: None,
            points: [Point::default(); MAX_POINTS],
        }
    }
    /// Start new trajectories at the next step.
    pub fn restart(&mut self) {
        self.map = None;
    }
    /// The next step of one point: about as large as a uniform random one, and bounded.
    pub fn step(&mut self, map: Distribution, point: usize, rng: &mut Rng) -> f32 {
        if self.map != Some(map) {
            self.map = Some(map);
            for p in &mut self.points {
                *p = Self::seed(map, rng);
            }
        }
        let p = &mut self.points[point];
        // Rounding would otherwise end in a short repeating cycle or at a fixed point.
        let nudge = (rng.next() - 0.5) * 2e-5;
        let value = if map == Distribution::Logistic {
            p.x = R * p.x * (1. - p.x) + nudge;
            if !(0.2..0.95).contains(&p.x) {
                *p = Self::seed(map, rng);
            }
            p.x
        } else {
            let x = 1. - HENON_A * p.x * p.x + p.y + nudge;
            p.y = HENON_B * p.x;
            p.x = x;
            if !(-1.4..1.4).contains(&p.x) {
                *p = Self::seed(map, rng);
            }
            p.x
        };
        p.mean += (value - p.mean) / 256.;
        (value - p.mean) * Self::scale(map)
    }
    /// The step before the last one of a Hénon point: the map's second coordinate.
    pub fn previous(&self, point: usize) -> f32 {
        let p = &self.points[point];
        (p.y / HENON_B - p.mean) * Self::scale(Distribution::Henon)
    }
    fn scale(map: Distribution) -> f32 {
        // Root mean square 0.577, like a uniform step.
        if map == Distribution::Logistic {
            0.577 / 0.2034
        } else {
            0.577 / 0.7211
        }
    }
    fn seed(map: Distribution, rng: &mut Rng) -> Point {
        let r = rng.next();
        if map == Distribution::Logistic {
            Point {
                x: 0.3 + 0.6 * r,
                y: 0.,
                mean: 0.6678,
            }
        } else {
            // Inside the basin of attraction.
            Point {
                x: r - 0.5,
                y: 0.,
                mean: 0.2567,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAPS: [Distribution; 2] = [Distribution::Logistic, Distribution::Henon];

    fn run(map: Distribution, n: usize) -> Vec<f32> {
        let mut rng = Rng(77);
        let mut c = Chaos::new();
        (0..n).map(|_| c.step(map, 3, &mut rng)).collect()
    }
    fn lag(x: &[f32], k: usize) -> f32 {
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        let power: f32 = x.iter().map(|v| (v - mean).powi(2)).sum();
        (0..x.len() - k)
            .map(|i| (x[i] - mean) * (x[i + k] - mean))
            .sum::<f32>()
            / power
    }
    #[test]
    fn steps_are_bounded_centered_and_as_large_as_random_ones() {
        for map in MAPS {
            let x = run(map, 500_000);
            assert!(x.iter().all(|v| v.abs() < 2.5), "{map:?}");
            for part in x.chunks(50_000) {
                let mean = part.iter().sum::<f32>() / part.len() as f32;
                let rms = (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt();
                assert!(mean.abs() < 0.01, "{map:?} {mean}");
                assert!((0.5..0.65).contains(&rms), "{map:?} {rms}");
            }
        }
    }
    #[test]
    fn a_map_never_settles_or_repeats() {
        for map in MAPS {
            let x = run(map, 500_000);
            // No fixed point, and no cycle of up to 64 steps, anywhere.
            for start in (1000..x.len() - 200).step_by(997) {
                for period in 1..=64 {
                    assert!(
                        (0..64).any(|i| (x[start + i] - x[start + i + period]).abs() > 0.02),
                        "{map:?} repeats with {period} at {start}"
                    );
                }
            }
        }
    }
    #[test]
    fn a_fixed_point_or_a_runaway_start_recovers() {
        for map in MAPS {
            for bad in [0., 1., 1. - 1. / R, 0.631_354_5, 5., -40., f32::NAN] {
                let mut rng = Rng(5);
                let mut c = Chaos::new();
                c.step(map, 0, &mut rng);
                c.points[0].x = bad;
                c.points[0].y = HENON_B * bad;
                let x: Vec<f32> = (0..400).map(|_| c.step(map, 0, &mut rng)).collect();
                let late = &x[200..];
                assert!(x.iter().all(|v| v.is_finite()), "{map:?} {bad}");
                let low = late.iter().copied().fold(f32::MAX, f32::min);
                let high = late.iter().copied().fold(f32::MIN, f32::max);
                assert!(high - low > 0.5, "{map:?} {bad}: {low} {high}");
            }
        }
    }
    #[test]
    fn the_maps_have_structure_that_random_steps_lack() {
        let mut rng = Rng(77);
        let random: Vec<f32> = (0..100_000)
            .map(|_| rng.step(Distribution::Uniform))
            .collect();
        let logistic = run(Distribution::Logistic, 100_000);
        let henon = run(Distribution::Henon, 100_000);
        assert!(lag(&random, 1).abs() < 0.02);
        assert!(lag(&logistic, 1) < -0.6 && lag(&logistic, 2) > 0.4);
        assert!(lag(&henon, 1) < -0.2 && lag(&henon, 3) < -0.25);
        assert!((lag(&henon, 1) - lag(&logistic, 1)).abs() > 0.2);
    }
}
