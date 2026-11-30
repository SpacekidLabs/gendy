//! A second, independently evolving oscillator that modulates the first one.
//! One amount sets everything; all of it starts at nothing, so 0 is the single oscillator.
use super::{Displacement, Distribution, Oscillator, Settings, SynthesisSettings, OVERSAMPLING};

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
    pub synthesis: SynthesisSettings,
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
            synthesis: SynthesisSettings::default(),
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
        s.synthesis = self.synthesis;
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
        let slide = 1. / (0.01 * sr);
        for (weight, target) in self.mode.iter_mut().zip(link.mode) {
            *weight += (target - *weight).clamp(-slide, slide);
        }
        let osr = sr * OVERSAMPLING as f32;
        let hz2 = (hz * link.ratio).clamp(0.001, osr * 0.45);
        let [fm, pm, pd] = self.mode;
        let mut out = [0.; OVERSAMPLING];
        for out in &mut out {
            let b = self.oscillator.tick(hz2, osr, s2, Displacement::default());
            self.low[0] += link.coefficient * (b.centered as f64 - self.low[0]);
            self.low[1] += link.coefficient * (self.low[0] - self.low[1]);
            let m = self.low[1].clamp(-1., 1.) as f32 * link.depth;
            let frequency = (hz * (1. + 2. * m * fm)).clamp(0.001, osr * 0.45);
            let shift = Displacement {
                offset: m * 0.5 * pm,
                // Below 1, so the phase never runs backwards.
                warp: 0.98 * (2. * m * pd).tanh(),
            };
            let a = first.tick(frequency, osr, s1, shift);
            *out = a.audio + (b.audio - a.audio) * link.mix;
        }
        out
    }
}
