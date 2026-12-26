//! Band-limited corners (polyBLAMP) and the filter that brings the oversampled voices down.
use super::four::Four;
use std::f64::consts::PI;

/// The voices run at this multiple of the sample rate.
pub(crate) const OVERSAMPLING: usize = 4;

/// What a ramp that starts at time 0 lacks after smoothing with a cubic B-spline,
/// `t` samples from the corner, for a slope change of one per sample.
#[cfg(test)]
pub(crate) fn blamp_residual(t: f32) -> f32 {
    let x = t.abs();
    if x < 1. {
        ((((3. * x - 10.) * x * x + 40.) * x - 60.) * x + 28.) * (1. / 120.)
    } else if x < 2. {
        let y = 2. - x;
        let y2 = y * y;
        y2 * y2 * y * (1. / 120.)
    } else {
        0.
    }
}

/// The same for a jump of one at time 0: the derivative of `blamp_residual`.
#[inline(always)]
pub(crate) fn blep_residual(t: f32) -> f32 {
    let x = t.abs();
    let y = if x < 1. {
        (((15. * x - 40.) * x * x + 80.) * x - 60.) * (1. / 120.)
    } else if x < 2. {
        let y = (2. - x) * (2. - x);
        -5. * y * y * (1. / 120.)
    } else {
        0.
    };
    if t < 0. {
        -y
    } else {
        y
    }
}

/// Four samples in flight: a corner reaches two samples back and two ahead, so the
/// output is two oversampled steps late.
#[derive(Clone, Copy, Default)]
pub(crate) struct Corners(pub(crate) [f32; 4]);
impl Corners {
    #[inline(always)]
    pub fn step(&mut self) {
        self.0 = [self.0[1], self.0[2], self.0[3], 0.];
    }
    /// A change in slope (per sample), `ago` samples before the current one (0..=1).
    /// These are four `blamp_residual`s, each on the side it is known to be on.
    #[inline(always)]
    pub fn add(&mut self, slope_change: f32, ago: f32) {
        let far = |x: f32| {
            let y = 2. - x;
            let y2 = y * y;
            y2 * y2 * y * (1. / 120.)
        };
        let near = |x: f32| ((((3. * x - 10.) * x * x + 40.) * x - 60.) * x + 28.) * (1. / 120.);
        let residuals = [far(2. - ago), near(1. - ago), near(ago), far(1. + ago)];
        for (corner, residual) in self.0.iter_mut().zip(residuals) {
            *corner += slope_change * residual;
        }
    }
    /// A jump of the value, `ago` samples before the current one (0..=1).
    pub fn add_jump(&mut self, jump: f32, ago: f32) {
        self.0[0] += jump * blep_residual(ago - 2.);
        self.0[1] += jump * blep_residual(ago - 1.);
        self.0[2] += jump * blep_residual(ago.max(1e-9));
        self.0[3] += jump * blep_residual(1. + ago);
    }
    #[inline(always)]
    pub fn output(&mut self, value: f32) -> f32 {
        self.0[2] += value;
        self.0[0]
    }
}

/// Maximum base-rate frames rendered in one voice-major block.
pub(crate) const BLOCK: usize = 32;

const TAPS: usize = 128;
/// Linear-phase low-pass: flat to 0.41 of the output rate, 80 dB down from 0.59 of it, so
/// what folds back lands above 0.41 (19.7 kHz at 48 kHz). Delay: 16 output samples.
pub(crate) struct Decimator {
    taps: [f32; TAPS / 2],
    // Written twice, so a window is always contiguous.
    history: [[f32; 2 * TAPS]; 2],
    position: usize,
    /// How many samples in a row `process_silence` has put in.
    silent: usize,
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
        let half = std::array::from_fn(|i| (taps[i] / total) as f32);
        Self {
            taps: half,
            history: [[0.; 2 * TAPS]; 2],
            position: 0,
            silent: 0,
        }
    }
    pub fn clear(&mut self) {
        self.history = [[0.; 2 * TAPS]; 2];
    }
    #[inline(always)]
    fn dot_symmetric(h: &[f32; TAPS], taps: &[f32; TAPS / 2]) -> f32 {
        let mut sums = Four::all(0.);
        for (k, taps) in taps.chunks_exact(4).enumerate() {
            let rise = Four::of(&h[4 * k..]);
            let fall = Four::of(&h[TAPS - 4 - 4 * k..]).backwards();
            sums = sums + (rise + fall) * Four::of(taps);
        }
        let [l0, l1, l2, l3] = sums.array();
        (l0 + l1) + (l2 + l3)
    }
    #[inline]
    pub fn process(&mut self, input: &[[f32; OVERSAMPLING]; 2]) -> [f32; 2] {
        self.silent = 0;
        let mut out = [0.; 2];
        let pos = self.position;
        let start = pos + OVERSAMPLING;
        for ((history, input), out) in self.history.iter_mut().zip(input).zip(&mut out) {
            history[pos..pos + OVERSAMPLING].copy_from_slice(input);
            history[pos + TAPS..pos + TAPS + OVERSAMPLING].copy_from_slice(input);
            let h: &[f32; TAPS] = history[start..start + TAPS].try_into().unwrap();
            *out = Self::dot_symmetric(h, &self.taps);
        }
        self.position = (pos + OVERSAMPLING) & (TAPS - 1);
        out
    }
    /// `process_block` with nothing in it, where nobody hears what comes out. It only has to
    /// forget what was there before.
    pub fn process_silence(&mut self, len: usize) {
        if self.silent < TAPS {
            let silent = self.silent;
            self.process_block(&[[0.; BLOCK * OVERSAMPLING]; 2], len, &mut [[0.; 2]; BLOCK]);
            self.silent = silent + len * OVERSAMPLING;
        }
    }
    /// Decimate `len <= BLOCK` frames (each `OVERSAMPLING` input samples) channel-major so
    /// the FIR taps stay hot in registers across the whole block.
    #[inline]
    pub fn process_block(
        &mut self,
        input: &[[f32; BLOCK * OVERSAMPLING]; 2],
        len: usize,
        out: &mut [[f32; 2]],
    ) {
        self.silent = 0;
        let mut pos = self.position;
        for c in 0..2 {
            let history = &mut self.history[c];
            let inp = &input[c];
            let mut p = pos;
            for f in 0..len {
                let src = &inp[f * OVERSAMPLING..f * OVERSAMPLING + OVERSAMPLING];
                history[p..p + OVERSAMPLING].copy_from_slice(src);
                history[p + TAPS..p + TAPS + OVERSAMPLING].copy_from_slice(src);
                let start = p + OVERSAMPLING;
                let h: &[f32; TAPS] = history[start..start + TAPS].try_into().unwrap();
                out[f][c] = Self::dot_symmetric(h, &self.taps);
                p = (p + OVERSAMPLING) & (TAPS - 1);
            }
            if c == 1 {
                pos = p;
            }
        }
        self.position = pos;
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
    fn a_corner_is_made_of_four_residuals() {
        for i in 0..=100 {
            let ago = i as f32 / 100.;
            let mut c = Corners::default();
            c.add(1., ago);
            for (c, t) in c.0.iter().zip([2. - ago, 1. - ago, ago, 1. + ago]) {
                assert!((c - blamp_residual(t)).abs() < 1e-7);
            }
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
