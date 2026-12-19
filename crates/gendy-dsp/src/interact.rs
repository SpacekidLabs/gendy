//! A second, independently evolving oscillator that modulates the first one.
//! One amount sets everything; all of it starts at nothing, so 0 is the single oscillator.
use super::{
    fast_tanh, Displacement, Distribution, Oscillator, Settings, Walk, BLOCK, OVERSAMPLING,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    #[default]
    Fm,
    Pm,
    PhaseDistortion,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondOscillator {
    pub amplitude: f32,
    pub time: f32,
    pub rate: f32,
    pub points: usize,
    pub curve: f32,
    pub freeze: bool,
    pub distribution: Distribution,
    pub walk: Walk,
}
impl Default for SecondOscillator {
    fn default() -> Self {
        Self {
            amplitude: 0.24,
            time: 0.18,
            rate: 0.35,
            points: 12,
            curve: 0.55,
            freeze: false,
            distribution: Distribution::Uniform,
            walk: Walk::default(),
        }
    }
}
impl SecondOscillator {
    pub(crate) fn apply(&self, s: &mut Settings) {
        s.amplitude = self.amplitude;
        s.time = self.time;
        s.rate = self.rate;
        s.points = self.points;
        s.curve = self.curve;
        s.freeze |= self.freeze;
        s.distribution = self.distribution;
        s.walk = self.walk;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InteractSettings {
    /// 0 is the first oscillator alone.
    pub amount: f32,
    pub mode: Interaction,
    pub second: SecondOscillator,
}

/// What follows from the amount and the mode, for one sample of all voices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    /// Modulation depth.
    pub depth: f32,
    /// Share of the second oscillator in what is heard.
    pub mix: f32,
    /// Its frequency relative to the note.
    pub ratio: f32,
    /// How fast the modulation may move, as the coefficient of a one-pole low-pass.
    pub coefficient: f64,
    /// Target weights of FM, PM and phase distortion.
    pub mode: [f32; 3],
}
impl Link {
    /// None at an amount of 0: the second oscillator then doesn't run at all.
    pub fn new(s: &InteractSettings, sr: f32) -> Option<Self> {
        let x = s.amount.clamp(0., 1.);
        if x == 0. {
            return None;
        }
        // Slow, soft modulation at first; towards the end as fast as the waves themselves.
        let bandwidth = 60. * (16000f32 / 60.).powf(x);
        let osr = (sr * OVERSAMPLING as f32) as f64;
        // A slightly detuned unison, which FM and phase distortion leave past the middle.
        let far = ((x - 0.5) * 2.).clamp(0., 1.);
        let far = far * far * (3. - 2. * far);
        let (cents, reach, mode) = match s.mode {
            Interaction::Fm => (-3., 3.71f32, [1., 0., 0.]),
            Interaction::Pm => (5., 1., [0., 1., 0.]),
            Interaction::PhaseDistortion => (4., 2.37, [0., 0., 1.]),
        };
        Some(Self {
            depth: x * x,
            mix: 0.2 * (x * 5.).min(1.),
            ratio: 2f32.powf(cents / 1200. + far * reach.log2()),
            coefficient: 1. - (-std::f64::consts::TAU * bandwidth as f64 / osr).exp(),
            mode,
        })
    }
}

#[derive(Clone)]
pub(crate) struct SecondVoice {
    pub oscillator: Oscillator,
    low: [f64; 2],
    /// Weights of FM, PM and phase distortion, on their way to the chosen mode.
    mode: [f32; 3],
    running: bool,
}
impl SecondVoice {
    pub fn new(seed: u64) -> Self {
        Self {
            oscillator: Oscillator::new(seed ^ 0x71D629A38BEF405D),
            low: [0.; 2],
            mode: [0.; 3],
            running: false,
        }
    }
    pub fn clear(&mut self) {
        self.running = false;
    }
    #[inline]
    pub fn sample(
        &mut self,
        first: &mut Oscillator,
        hz: f32,
        sr: f32,
        s1: &Settings,
        s2: &Settings,
        link: &Link,
    ) -> [f32; OVERSAMPLING] {
        if !self.running {
            self.running = true;
            self.low = [0.; 2];
            self.mode = link.mode;
        }
        // Modes cross over in 10 ms.
        if self.mode != link.mode {
            let slide = 1. / (0.01 * sr);
            for (weight, target) in self.mode.iter_mut().zip(link.mode) {
                *weight += (target - *weight).clamp(-slide, slide);
            }
        }
        let osr = sr * OVERSAMPLING as f32;
        let inv_osr = 1. / osr;
        let hz2 = (hz * link.ratio).clamp(0.001, osr * 0.45);
        let [fm, pm, pd] = self.mode;
        let has_pd = pd != 0.;
        let has_pm = pm != 0.;
        let mut out = [0.; OVERSAMPLING];
        if !has_pm && !has_pd {
            for out in &mut out {
                let b = self.oscillator.tick_plain(hz2, inv_osr, osr, s2);
                self.low[0] += link.coefficient * (b.centered as f64 - self.low[0]);
                self.low[1] += link.coefficient * (self.low[0] - self.low[1]);
                let m = self.low[1].clamp(-1., 1.) as f32 * link.depth;
                let frequency = (hz * (1. + 2. * m * fm)).clamp(0.001, osr * 0.45);
                let a = first.tick_plain(frequency, inv_osr, osr, s1);
                *out = a.audio + (b.audio - a.audio) * link.mix;
            }
        } else {
            for out in &mut out {
                let b = self.oscillator.tick_plain(hz2, inv_osr, osr, s2);
                self.low[0] += link.coefficient * (b.centered as f64 - self.low[0]);
                self.low[1] += link.coefficient * (self.low[0] - self.low[1]);
                let m = self.low[1].clamp(-1., 1.) as f32 * link.depth;
                let frequency = (hz * (1. + 2. * m * fm)).clamp(0.001, osr * 0.45);
                let shift = Displacement {
                    offset: m * 0.5 * pm,
                    // Below 1, so the phase never runs backwards.
                    warp: if has_pd {
                        0.98 * fast_tanh(2. * m * pd)
                    } else {
                        0.
                    },
                };
                let a = first.tick(frequency, osr, s1, shift);
                *out = a.audio + (b.audio - a.audio) * link.mix;
            }
        }
        out
    }

    /// Block-render `len <= BLOCK` steady base-rate frames into `bus`, splitting osc2 (constant
    /// frequency, 4-wide NEON register loop) from osc1 (register-cached variable frequency) in FM
    /// mode.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn render_block_steady(
        &mut self,
        first: &mut Oscillator,
        hz: f32,
        sr: f32,
        len: usize,
        s1: &Settings,
        s2: &Settings,
        link: &Link,
        g0: f32,
        g1: f32,
        bus: &mut [[f32; BLOCK * OVERSAMPLING]; 2],
    ) {
        if !self.running {
            self.running = true;
            self.low = [0.; 2];
            self.mode = link.mode;
        }
        let [fm, pm, pd] = self.mode;
        if self.mode == link.mode && pm == 0. && pd == 0. {
            let total = len * OVERSAMPLING;
            let osr = sr * OVERSAMPLING as f32;
            let inv_osr = 1. / osr;
            let hz2 = (hz * link.ratio).clamp(0.001, osr * 0.45);
            let max_hz = osr * 0.45;
            let mut b_audio = [0f32; BLOCK * OVERSAMPLING];
            let mut b_centered = [0f32; BLOCK * OVERSAMPLING];
            self.oscillator.render_const_freq(
                hz2,
                inv_osr,
                osr,
                s2,
                &mut b_audio[..total],
                Some(&mut b_centered[..total]),
            );
            let mut freqs = [0f32; BLOCK * OVERSAMPLING];
            let mut l0 = self.low[0];
            let mut l1 = self.low[1];
            let coeff = link.coefficient;
            let depth = link.depth;
            let fm2 = 2. * fm;
            for k in 0..total {
                l0 += coeff * (b_centered[k] as f64 - l0);
                l1 += coeff * (l0 - l1);
                let m = l1.clamp(-1., 1.) as f32 * depth;
                freqs[k] = (hz * (1. + fm2 * m)).clamp(0.001, max_hz);
            }
            self.low = [l0, l1];
            let mut a_audio = [0f32; BLOCK * OVERSAMPLING];
            first.render_var_freq(&freqs[..total], inv_osr, osr, s1, &mut a_audio[..total]);
            let mix = link.mix;
            for k in 0..total {
                let y = a_audio[k] + (b_audio[k] - a_audio[k]) * mix;
                bus[0][k] += y * g0;
                bus[1][k] += y * g1;
            }
            return;
        }
        for f in 0..len {
            let x = self.sample(first, hz, sr, s1, s2, link);
            let base = f * OVERSAMPLING;
            for k in 0..OVERSAMPLING {
                bus[0][base + k] += x[k] * g0;
                bus[1][base + k] += x[k] * g1;
            }
        }
    }
}
