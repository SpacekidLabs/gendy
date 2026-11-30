//! Band-limited corners (polyBLAMP) and the filter that brings the oversampled voices down.
use std::f64::consts::PI;

/// The voices run at this multiple of the sample rate.
pub(crate) const OVERSAMPLING: usize = 4;

/// What a ramp that starts at time 0 lacks after smoothing with a cubic B-spline,
/// `t` samples from the corner, for a slope change of one per sample.
pub(crate) fn blamp_residual(t: f32) -> f32 {
    let x = t.abs();
    if x < 1. {
        ((((3. * x - 10.) * x * x + 40.) * x - 60.) * x + 28.) / 120.
    } else if x < 2. {
        let y = 2. - x;
        y * y * y * y * y / 120.
    } else {
        0.
    }
}

/// Four samples in flight: a corner reaches two samples back and two ahead, so the
/// output is two oversampled steps late.
#[derive(Clone, Copy, Default)]
pub(crate) struct Corners([f32; 4]);
impl Corners {
    pub fn step(&mut self) {
        self.0 = [self.0[1], self.0[2], self.0[3], 0.];
    }
    /// A change in slope (per sample), `ago` samples before the current one (0..=1).
    pub fn add(&mut self, slope_change: f32, ago: f32) {
        self.0[0] += slope_change * blamp_residual(2. - ago);
        self.0[1] += slope_change * blamp_residual(1. - ago);
        self.0[2] += slope_change * blamp_residual(ago);
        self.0[3] += slope_change * blamp_residual(1. + ago);
    }
    pub fn output(&mut self, value: f32) -> f32 {
        self.0[2] += value;
        self.0[0]
    }
}

const TAPS: usize = 128;
/// Linear-phase low-pass: flat to 0.41 of the output rate, 80 dB down from 0.59 of it, so
/// what folds back lands above 0.41 (19.7 kHz at 48 kHz). Delay: 16 output samples.
pub(crate) struct Decimator {
    taps: [f32; TAPS],
    // Written twice, so a window is always contiguous.
    history: [[f32; 2 * TAPS]; 2],
    position: usize,
}
impl Decimator {
    pub fn new() -> Self {
        let bessel = |x: f64| {
            let (mut sum, mut term) = (1., 1.);
            for k in 1..40 {
                term *= (x / (2. * k as f64)).powi(2);
                sum += term;
            }
            sum
        };
        let beta = 8.3;
        let mut taps = [0f64; TAPS];
        for (i, tap) in taps.iter_mut().enumerate() {
            let x = i as f64 - (TAPS as f64 - 1.) / 2.;
            let w = x * PI / OVERSAMPLING as f64;
            let edge = 2. * i as f64 / (TAPS as f64 - 1.) - 1.;
            *tap = w.sin() / w * bessel(beta * (1. - edge * edge).max(0.).sqrt());
        }
        let total: f64 = taps.iter().sum();
        Self {
            taps: taps.map(|t| (t / total) as f32),
            history: [[0.; 2 * TAPS]; 2],
            position: 0,
        }
    }
    pub fn clear(&mut self) {
        self.history = [[0.; 2 * TAPS]; 2];
    }
    pub fn process(&mut self, input: &[[f32; OVERSAMPLING]; 2]) -> [f32; 2] {
        let mut out = [0.; 2];
        for ((history, input), out) in self.history.iter_mut().zip(input).zip(&mut out) {
            history[self.position..self.position + OVERSAMPLING].copy_from_slice(input);
            history[self.position + TAPS..self.position + TAPS + OVERSAMPLING]
                .copy_from_slice(input);
            let start = self.position + OVERSAMPLING;
            let mut lanes = [0f32; 8];
            for (x, t) in history[start..start + TAPS]
                .chunks_exact(8)
                .zip(self.taps.chunks_exact(8))
            {
                for i in 0..8 {
                    lanes[i] += x[i] * t[i];
                }
            }
            *out = lanes.iter().sum();
        }
        self.position = (self.position + OVERSAMPLING) % TAPS;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn residual_is_a_smoothed_ramp_minus_the_ramp() {
        // Smooth the ramp numerically with the cubic B-spline and compare.
        let spline = |x: f64| {
            let x = x.abs();
            if x < 1. {
                (4. - 6. * x * x + 3. * x * x * x) / 6.
            } else if x < 2. {
                (2. - x).powi(3) / 6.
            } else {
                0.
            }
        };
        for i in -25..=25 {
            let t = i as f64 * 0.1;
            let n = 4000;
            let smooth: f64 = (0..n)
                .map(|k| {
                    let u = -2. + (k as f64 + 0.5) * 4. / n as f64;
                    (t - u).max(0.) * spline(u) * 4. / n as f64
                })
                .sum();
            let expected = smooth - t.max(0.);
            assert!((blamp_residual(t as f32) as f64 - expected).abs() < 1e-5);
        }
    }
    #[test]
    fn decimator_passes_the_audible_band_and_removes_what_would_fold_into_it() {
        // `f` is relative to the output rate.
        let gain = |f: f64| {
            let mut d = Decimator::new();
            let (mut re, mut im) = (0f64, 0f64);
            for k in 0..4000 {
                let wave = |j: usize| {
                    (2. * PI * f * (k * OVERSAMPLING + j) as f64 / OVERSAMPLING as f64).cos() as f32
                };
                let x: [f32; OVERSAMPLING] = std::array::from_fn(wave);
                let y = d.process(&[x, x])[1] as f64;
                if k >= 1000 {
                    let (s, c) = (2. * PI * f * k as f64).sin_cos();
                    re += y * c;
                    im += y * s;
                }
            }
            20. * ((re * re + im * im).sqrt() / 1500.).log10()
        };
        for f in [0.01, 0.1, 0.3, 0.41] {
            assert!(gain(f).abs() < 0.1, "{f}: {}", gain(f));
        }
        for f in [0.59, 0.7, 0.9, 1.1, 1.3, 1.7, 1.95] {
            assert!(gain(f) < -78., "{f}: {}", gain(f));
        }
    }
}
