//! The shapes an oscillator can start from, for 3 to 24 breakpoints.
use super::{Rng, MAX_POINTS};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Sine,
    Triangle,
    Saw,
    Pulse,
    /// Any heights and durations, different at every reset.
    Random,
    /// Heights that leap from side to side, as jagged as the points allow.
    Noise,
}
impl Shape {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::Saw,
        Self::Pulse,
        Self::Random,
        Self::Noise,
    ];
    /// Heights and (unnormalized) durations. Durations stay within the walk's normal
    /// barriers, 0.25 to 2, and the mean of one cycle is zero.
    pub(crate) fn points(
        self,
        n: usize,
        seed: u64,
        amplitudes: &mut [f32; MAX_POINTS],
        durations: &mut [f32; MAX_POINTS],
    ) {
        let mut rng = Rng(seed.max(1));
        // The generator needs a few steps to spread a small seed.
        for _ in 0..8 {
            rng.next();
        }
        let (a, d) = (&mut amplitudes[..n], &mut durations[..n]);
        d.fill(1.);
        match self {
            // Four even points would be a triangle; these leave out its third harmonic.
            Self::Sine if n == 4 => {
                a.copy_from_slice(&[0.7, 0.7, -0.7, -0.7]);
                d.copy_from_slice(&[2. / 3., 4. / 3., 2. / 3., 4. / 3.]);
            }
            Self::Sine => {
                for (i, a) in a.iter_mut().enumerate() {
                    *a = (i as f32 / n as f32 * TAU).sin() * 0.75;
                }
            }
            Self::Triangle => {
                // Up from the first point to the one at `rise`, then down; both take half.
                let rise = n / 2;
                for i in 0..n {
                    let (position, count) = if i < rise {
                        (i, rise)
                    } else {
                        (i - rise, n - rise)
                    };
                    let height = position as f32 / count as f32 * 2. - 1.;
                    a[i] = if i < rise { height } else { -height } * 0.95;
                    d[i] = 0.5 * n as f32 / count as f32;
                }
            }
            Self::Saw => {
                for (i, a) in a.iter_mut().enumerate() {
                    *a = (i as f32 / (n - 1) as f32 * 2. - 1.) * 0.85;
                }
                d[n - 1] = 0.25;
            }
            Self::Pulse => {
                // A third of the points are high; the two edges are as steep as allowed.
                let high = (n / 3).max(2);
                for (i, a) in a.iter_mut().enumerate() {
                    *a = if i < high { 0.6 } else { -0.6 };
                }
                d[high - 1] = 0.25;
                d[n - 1] = 0.25;
            }
            Self::Random => {
                for (a, d) in a.iter_mut().zip(d.iter_mut()) {
                    *a = (rng.next() * 2. - 1.) * 0.9;
                    *d = 0.4 + 1.2 * rng.next();
                }
            }
            Self::Noise => {
                for (i, (a, d)) in a.iter_mut().zip(d.iter_mut()).enumerate() {
                    let side = if i % 2 == 0 { 1. } else { -1. };
                    *a = side * (0.5 + 0.45 * rng.next());
                    *d = 0.25 + 1.75 * rng.next() * rng.next();
                }
            }
        }
        // No step in the mean when a shape replaces another one.
        let total: f32 = d.iter().sum();
        let mean: f32 = (0..n)
            .map(|i| (a[i] + a[(i + 1) % n]) * 0.5 * d[i] / total)
            .sum();
        // Nothing may be cut off, and random heights can land close together, so those
        // are stretched to one size.
        let largest = a.iter().fold(0.01f32, |m, a| m.max((a - mean).abs()));
        let stretch = if self == Self::Random {
            0.9 / largest
        } else {
            (1. / largest).min(1.)
        };
        for a in a {
            *a = ((*a - mean) * stretch).clamp(-1., 1.);
        }
    }
}
