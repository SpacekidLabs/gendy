//! Two independently evolving GENDY oscillators with a feed-forward modulation path.
use super::{Distribution, Oscillator, Settings, SynthesisSettings, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    #[default]
    Fm,
    Pm,
    PhaseDistortion,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    OneToTwo,
    #[default]
    TwoToOne,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DualSettings {
    pub enabled: bool,
    pub mode: Interaction,
    pub direction: Direction,
    pub depth: f32,
    pub correlation_amplitude: f32,
    pub correlation_time: f32,
    pub bandwidth: f32,
    pub ratio1: f32,
    pub ratio2: f32,
    pub fine1: f32,
    pub fine2: f32,
    pub level1: f32,
    pub level2: f32,
    pub mix: f32,
    pub freeze1: bool,
    pub second: SecondOscillator,
}
impl Default for DualSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: Interaction::Fm,
            direction: Direction::TwoToOne,
            depth: 0.,
            correlation_amplitude: 0.,
            correlation_time: 0.,
            bandwidth: 4000.,
            ratio1: 1.,
            ratio2: 1.,
            fine1: 0.,
            fine2: 0.,
            level1: 1.,
            level2: 1.,
            mix: 0.5,
            freeze1: false,
            second: SecondOscillator::default(),
        }
    }
}

/// Shared drive indexed by mutation number, breakpoint, and independent A/T lanes.
/// Oscillators consume the same sequence at their own cycle/update rates.
#[derive(Clone, Copy)]
pub(crate) struct SharedDrive {
    pub seed: u64,
    pub amplitude: f32,
    pub time: f32,
}
impl SharedDrive {
    pub fn value(&self, generation: u64, point: usize, time: bool) -> f32 {
        let mut x = self.seed
            ^ generation.wrapping_mul(0x9E3779B97F4A7C15)
            ^ (point as u64 + 1).wrapping_mul(0xD1B54A32D192ED03)
            ^ if time {
                0x94D049BB133111EB
            } else {
                0xBF58476D1CE4E5B9
            };
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
        x ^= x >> 31;
        ((x >> 40) as f32 + 0.5) / 8_388_608. - 1.
    }
    pub fn combine(&self, independent: f32, generation: u64, point: usize, time: bool) -> f32 {
        let c = if time { self.time } else { self.amplitude }.clamp(0., 1.);
        if c == 0. {
            return independent;
        }
        let shared = self.value(generation, point, time);
        if c == 1. {
            return shared;
        }
        independent * (1. - c).sqrt() + shared * c.sqrt()
    }
}

pub(crate) struct OscSample {
    pub audio: f32,
    pub centered: f32,
}

#[derive(Clone, Copy, Default)]
struct Lowpass {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}
impl Lowpass {
    fn configure(&mut self, hz: f32, sr: f32, q: f32) {
        let w = TAU * hz.min(sr * 0.45) / sr;
        let cos = w.cos();
        let alpha = w.sin() / (2. * q);
        let a0 = 1. + alpha;
        self.b = [
            (1. - cos) * 0.5 / a0,
            (1. - cos) / a0,
            (1. - cos) * 0.5 / a0,
        ];
        self.a = [-2. * cos / a0, (1. - alpha) / a0];
    }
    fn sample(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub(crate) struct DualVoice {
    pub oscillator: Oscillator,
    shared_seed: u64,
    mod_low: [f64; 2],
    mod_coefficient: f64,
    last_bandwidth: f32,
    last_sr: f32,
    antialias: [Lowpass; 2],
    mode: Interaction,
    direction: Direction,
    routing_fade: f32,
}
impl DualVoice {
    pub fn new(seed: u64) -> Self {
        Self {
            oscillator: Oscillator::new(seed ^ 0x71D629A38BEF405D),
            shared_seed: seed ^ 0x8A59E135FEDC7123,
            mod_low: [0.; 2],
            mod_coefficient: 0.,
            last_bandwidth: -1.,
            last_sr: 0.,
            antialias: [Lowpass::default(); 2],
            mode: Interaction::Fm,
            direction: Direction::TwoToOne,
            routing_fade: 0.,
        }
    }
    pub fn clear_filters(&mut self) {
        self.mod_low = [0.; 2];
        for filter in &mut self.antialias {
            filter.z = [0.; 2];
        }
        self.routing_fade = 0.;
    }
    fn modulation(&mut self, x: f32) -> f32 {
        self.mod_low[0] += self.mod_coefficient * (x as f64 - self.mod_low[0]);
        self.mod_low[1] += self.mod_coefficient * (self.mod_low[0] - self.mod_low[1]);
        self.mod_low[1].clamp(-1., 1.) as f32
    }
    fn carrier(
        osc: &mut Oscillator,
        hz: f32,
        sr: f32,
        s: &Settings,
        m: f32,
        drive: &SharedDrive,
    ) -> f32 {
        let (frequency, offset, warp) = match s.dual.mode {
            Interaction::Fm => ((hz * (1. + 2. * m)).clamp(0.001, sr * 0.45), 0., 0.),
            Interaction::Pm => (hz, m * 0.5, 0.),
            Interaction::PhaseDistortion => (hz, 0., m * 0.98),
        };
        osc.sample_dual(frequency, sr, s, offset, warp, drive).audio
    }
    pub fn sample(
        &mut self,
        first: &mut Oscillator,
        hz: f32,
        sr: f32,
        s1: &Settings,
        s2: &Settings,
    ) -> f32 {
        let d = &s1.dual;
        let osr = sr * 8.;
        if self.last_sr != sr {
            self.last_sr = sr;
            self.antialias[0].configure(sr * 0.45, osr, 0.5411961);
            self.antialias[1].configure(sr * 0.45, osr, 1.306563);
            self.last_bandwidth = -1.;
        }
        if self.last_bandwidth != d.bandwidth {
            self.last_bandwidth = d.bandwidth;
            self.mod_coefficient = 1.
                - (-std::f64::consts::TAU * d.bandwidth.clamp(0.1, 18000.) as f64 / osr as f64)
                    .exp();
        }
        if self.mode != d.mode || self.direction != d.direction {
            self.mode = d.mode;
            self.direction = d.direction;
            self.mod_low = [0.; 2];
            self.routing_fade = 0.;
        }
        let f1 = (hz * d.ratio1 * 2f32.powf(d.fine1 / 1200.)).clamp(0.001, osr * 0.45);
        let f2 = (hz * d.ratio2 * 2f32.powf(d.fine2 / 1200.)).clamp(0.001, osr * 0.45);
        let drive = SharedDrive {
            seed: self.shared_seed,
            amplitude: d.correlation_amplitude,
            time: d.correlation_time,
        };
        let mut result = 0.;
        for _ in 0..8 {
            self.routing_fade = (self.routing_fade + 1. / (osr * 0.005)).min(1.);
            let depth = d.depth.clamp(0., 1.) * self.routing_fade;
            let (a, b) = match d.direction {
                Direction::OneToTwo => {
                    let a = first.sample_dual(f1, osr, s1, 0., 0., &drive);
                    let m = self.modulation(a.centered) * depth;
                    let b = Self::carrier(&mut self.oscillator, f2, osr, s2, m, &drive);
                    (a.audio, b)
                }
                Direction::TwoToOne => {
                    let b = self.oscillator.sample_dual(f2, osr, s2, 0., 0., &drive);
                    let m = self.modulation(b.centered) * depth;
                    let a = Self::carrier(first, f1, osr, s1, m, &drive);
                    (a, b.audio)
                }
            };
            // Levels affect the audible mixer only: a muted oscillator can still modulate.
            let mut x = a * d.level1 * (1. - d.mix) + b * d.level2 * d.mix;
            for filter in &mut self.antialias {
                x = filter.sample(x);
            }
            result = x;
        }
        result
    }
}

pub const EXPERIMENTAL_PRESET_NAMES: [&str; 6] = [
    "Coupled Reeds",
    "Stochastic Brass",
    "Chaotic Metallic",
    "Organic Drift",
    "Broken Digital",
    "Living Oscillators",
];
/// Demonstrations built from the same controls exposed by the plugin.
pub fn experimental_preset(index: usize) -> Settings {
    let mut s = Settings::default();
    s.dual.enabled = true;
    s.space = 0.18;
    match index {
        0 => {
            s.amplitude = 0.18;
            s.time = 0.12;
            s.rate = 0.18;
            s.points = 14;
            s.curve = 0.8;
            s.attack = 0.05;
            s.release = 0.5;
            s.dual.mode = Interaction::Pm;
            s.dual.depth = 0.08;
            s.dual.correlation_amplitude = 0.55;
            s.dual.correlation_time = 0.65;
            s.dual.bandwidth = 80.;
            s.dual.fine2 = 4.;
            s.dual.mix = 0.12;
            s.dual.second = SecondOscillator {
                amplitude: 0.16,
                time: 0.09,
                rate: 0.15,
                points: 10,
                curve: 0.8,
                ..Default::default()
            };
        }
        1 => {
            s.amplitude = 0.35;
            s.time = 0.22;
            s.rate = 0.25;
            s.points = 7;
            s.curve = 0.25;
            s.attack = 0.04;
            s.release = 0.5;
            s.dual.depth = 0.18;
            s.dual.correlation_amplitude = 0.6;
            s.dual.correlation_time = 0.5;
            s.dual.bandwidth = 1400.;
            s.dual.fine2 = -3.;
            s.dual.mix = 0.18;
            s.dual.second = SecondOscillator {
                amplitude: 0.3,
                time: 0.2,
                rate: 0.3,
                points: 9,
                curve: 0.4,
                ..Default::default()
            };
        }
        2 => {
            s.amplitude = 0.6;
            s.time = 0.5;
            s.rate = 0.65;
            s.points = 7;
            s.curve = 0.15;
            s.attack = 0.003;
            s.release = 0.8;
            s.tone = 11000.;
            s.dual.depth = 0.78;
            s.dual.correlation_amplitude = 0.05;
            s.dual.correlation_time = 0.08;
            s.dual.bandwidth = 14000.;
            s.dual.ratio2 = 3.71;
            s.dual.mix = 0.25;
            s.dual.second = SecondOscillator {
                amplitude: 0.55,
                time: 0.65,
                rate: 0.75,
                points: 9,
                curve: 0.12,
                ..Default::default()
            };
        }
        3 => {
            s.amplitude = 0.2;
            s.time = 0.25;
            s.rate = 0.1;
            s.points = 18;
            s.curve = 0.92;
            s.attack = 0.5;
            s.release = 3.;
            s.tone = 4000.;
            s.space = 0.4;
            s.dual.depth = 0.035;
            s.dual.correlation_amplitude = 0.85;
            s.dual.correlation_time = 0.9;
            s.dual.bandwidth = 0.6;
            s.dual.ratio2 = 0.5;
            s.dual.mix = 0.25;
            s.dual.second = SecondOscillator {
                amplitude: 0.17,
                time: 0.26,
                rate: 0.13,
                points: 17,
                curve: 0.9,
                ..Default::default()
            };
        }
        4 => {
            s.amplitude = 0.85;
            s.time = 0.8;
            s.rate = 0.9;
            s.points = 5;
            s.curve = 0.;
            s.attack = 0.002;
            s.release = 0.25;
            s.tone = 8000.;
            s.dual.mode = Interaction::PhaseDistortion;
            s.dual.depth = 1.;
            s.dual.bandwidth = 14000.;
            s.dual.ratio2 = 2.37;
            s.dual.mix = 0.1;
            s.dual.second = SecondOscillator {
                amplitude: 0.9,
                time: 0.85,
                rate: 0.8,
                points: 4,
                curve: 0.,
                ..Default::default()
            };
        }
        _ => {
            s.amplitude = 0.28;
            s.time = 0.22;
            s.rate = 0.25;
            s.points = 12;
            s.curve = 0.6;
            s.attack = 0.1;
            s.release = 1.2;
            s.space = 0.3;
            s.dual.mode = Interaction::Pm;
            s.dual.depth = 0.025;
            s.dual.correlation_amplitude = 0.7;
            s.dual.correlation_time = 0.75;
            s.dual.bandwidth = 300.;
            s.dual.fine2 = 7.;
            s.dual.mix = 0.5;
            s.dual.second = SecondOscillator {
                amplitude: 0.3,
                time: 0.23,
                rate: 0.24,
                points: 13,
                curve: 0.65,
                ..Default::default()
            };
        }
    }
    s
}
