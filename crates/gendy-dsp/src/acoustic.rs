//! Optional acoustic layers. Separate RNG and state preserve the original oscillator.
use super::{Rng, TAU};

#[derive(Clone, Copy, Debug)]
pub struct AcousticSettings {
    pub enabled: bool,
    pub envelope: bool,
    pub decay: f32,
    pub sustain: f32,
    pub strike: f32,
    pub body: f32,
    pub size: f32,
    pub body_damping: f32,
    pub key_tone: f32,
    pub key_level: f32,
    pub key_decay: f32,
    pub velocity_tone: f32,
    pub velocity_strike: f32,
    pub velocity_mutation: f32,
    pub noise: f32,
    pub noise_color: f32,
    pub noise_timing: f32,
    pub noise_variation: f32,
    pub drift_pitch: f32,
    pub drift_tone: f32,
    pub drift_curve: f32,
    pub drift_rate: f32,
    pub key_timbre: f32,
    pub key_detune: f32,
    pub damping: f32,
    pub articulation: f32,
    pub color: f32,
    pub drive: f32,
    pub time_evolution: bool,
}
impl Default for AcousticSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            envelope: false,
            decay: 0.4,
            sustain: 1.,
            strike: 0.,
            body: 0.,
            size: 0.5,
            body_damping: 0.5,
            key_tone: 0.,
            key_level: 0.,
            key_decay: 0.,
            velocity_tone: 0.,
            velocity_strike: 0.,
            velocity_mutation: 0.,
            noise: 0.,
            noise_color: 0.5,
            noise_timing: 0.,
            noise_variation: 0.3,
            drift_pitch: 0.,
            drift_tone: 0.,
            drift_curve: 0.,
            drift_rate: 0.3,
            key_timbre: 0.,
            key_detune: 0.,
            damping: 0.,
            articulation: 0.,
            color: 0.,
            drive: 0.,
            time_evolution: false,
        }
    }
}
impl AcousticSettings {
    /// A restrained starting point for the one-click Acoustic switch.
    pub fn subtle() -> Self {
        Self {
            enabled: true,
            envelope: true,
            decay: 0.45,
            sustain: 0.88,
            strike: 0.08,
            body: 0.14,
            body_damping: 0.6,
            damping: 0.06,
            key_tone: 0.06,
            key_level: 0.04,
            key_decay: 0.06,
            velocity_tone: 0.1,
            velocity_strike: 0.08,
            velocity_mutation: 0.08,
            noise: 0.025,
            noise_color: 0.45,
            drift_pitch: 0.8,
            drift_tone: 0.04,
            drift_curve: 0.04,
            drift_rate: 0.25,
            key_timbre: 0.05,
            key_detune: 0.35,
            articulation: 0.04,
            color: 0.12,
            drive: 0.06,
            ..Self::default()
        }
    }

    pub fn active(&self) -> bool {
        self.enabled
            && (self.envelope
                || self.time_evolution
                || self.strike != 0.
                || self.body != 0.
                || self.key_tone != 0.
                || self.key_level != 0.
                || self.key_decay != 0.
                || self.velocity_tone != 0.
                || self.velocity_strike != 0.
                || self.velocity_mutation != 0.
                || self.noise != 0.
                || self.drift_pitch != 0.
                || self.drift_tone != 0.
                || self.drift_curve != 0.
                || self.key_timbre != 0.
                || self.key_detune != 0.
                || self.damping != 0.
                || self.articulation != 0.
                || self.color != 0.
                || self.drive != 0.)
    }
}

#[derive(Clone, Copy, Default)]
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}
impl Filter {
    fn bandpass(&mut self, hz: f32, decay: f32, sr: f32) {
        let w = TAU * hz.clamp(30., sr * 0.42) / sr;
        let q = (std::f32::consts::PI * hz * decay / 6.907755).clamp(0.5, 200.);
        let alpha = w.sin() / (2. * q);
        let a0 = 1. + alpha;
        self.b = [alpha / a0, 0., -alpha / a0];
        self.a = [-2. * w.cos() / a0, (1. - alpha) / a0];
    }
    fn peak(&mut self, hz: f32, db: f32, sr: f32) {
        let w = TAU * hz.min(sr * 0.42) / sr;
        let gain = 10f32.powf(db / 40.);
        let alpha = w.sin() / 1.6;
        let a0 = 1. + alpha / gain;
        self.b = [
            (1. + alpha * gain) / a0,
            -2. * w.cos() / a0,
            (1. - alpha * gain) / a0,
        ];
        self.a = [-2. * w.cos() / a0, (1. - alpha / gain) / a0];
    }
    fn sample(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub(crate) struct AcousticVoice {
    rng: Rng,
    age: f32,
    pub attack_done: bool,
    drift: [f32; 3],
    from: [f32; 3],
    to: [f32; 3],
    drift_phase: f32,
    pub key: f32,
    variation: f32,
    transition: f32,
    noise_low: f32,
    low: [f32; 2],
    cutoff: f32,
    noise_coeff: f32,
    clock: u32,
    body: [Filter; 6],
    eq: [Filter; 4],
}
impl AcousticVoice {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng(seed.max(1)),
            age: 0.,
            attack_done: false,
            drift: [0.; 3],
            from: [0.; 3],
            to: [0.; 3],
            drift_phase: 1.,
            key: 0.,
            variation: 0.,
            transition: 1.,
            noise_low: 0.,
            low: [0.; 2],
            cutoff: 1.,
            noise_coeff: 1.,
            clock: 0,
            body: [Filter::default(); 6],
            eq: [Filter::default(); 4],
        }
    }
    pub fn trigger(&mut self, note: u8, legato: bool) {
        // Note identity must not depend on voice allocation or performance history.
        let mut key_rng = Rng(0x9e3779b97f4a7c15u64.wrapping_mul(note as u64 + 1));
        self.key = key_rng.next() * 2. - 1.;
        self.variation = self.rng.next() * 2. - 1.;
        if legato {
            self.transition = 0.;
        } else {
            self.age = 0.;
            self.attack_done = false;
            self.transition = 1.;
            self.noise_low = 0.;
            self.low = [0.; 2];
            for f in self.body.iter_mut().chain(self.eq.iter_mut()) {
                f.z = [0.; 2];
            }
        }
        self.clock = 0;
    }
    pub fn clear_filters(&mut self) {
        self.low = [0.; 2];
        self.noise_low = 0.;
        self.clock = 0;
        for f in self.body.iter_mut().chain(self.eq.iter_mut()) {
            f.z = [0.; 2];
        }
    }
    pub fn tail_active(&self, a: &AcousticSettings) -> bool {
        a.body > 0. && self.body.iter().any(|f| f.z.iter().any(|x| x.abs() > 1e-7))
    }
    pub fn advance(&mut self, sr: f32, a: &AcousticSettings, enabled: bool) {
        self.age += 1. / sr;
        self.transition += 1. / sr;
        if !enabled {
            return;
        }
        self.drift_phase += a.drift_rate.max(0.02) / sr;
        if self.drift_phase >= 1. {
            self.drift_phase = 0.;
            self.from = self.drift;
            for target in &mut self.to {
                *target = self.rng.next() * 2. - 1.;
            }
        }
        let t = self.drift_phase * self.drift_phase * (3. - 2. * self.drift_phase);
        for i in 0..3 {
            self.drift[i] = self.from[i] + (self.to[i] - self.from[i]) * t;
        }
    }
    pub fn pitch(&self, a: &AcousticSettings) -> f32 {
        2f32.powf((self.drift[0] * a.drift_pitch + self.key * a.key_detune) / 1200.)
    }
    pub fn curve(&self, curve: f32, a: &AcousticSettings) -> f32 {
        (curve + self.drift[2] * a.drift_curve * 0.35 + self.key * a.key_timbre * 0.2).clamp(0., 1.)
    }
    pub fn decay_scale(hz: f32, a: &AcousticSettings) -> f32 {
        (hz / 261.6256)
            .clamp(0.0625, 16.)
            .powf(-2. * a.key_decay)
            .clamp(0.05, 20.)
    }
    pub fn onset_pending(&self, a: &AcousticSettings) -> bool {
        a.noise > 0. && self.age < (-a.noise_timing).max(0.)
    }
    pub fn process(
        &mut self,
        raw: f32,
        envelope: f32,
        velocity: f32,
        hz: f32,
        sr: f32,
        settings: &super::Settings,
    ) -> f32 {
        let a = &settings.acoustic;
        let tone = settings.tone;
        let tonal_age = self.age
            - if a.noise > 0. {
                (-a.noise_timing).max(0.)
            } else {
                0.
            };
        let level = (hz / 261.6256).clamp(0.0625, 16.).powf(-a.key_level * 0.5);
        let pulse = |t: f32, decay: f32| {
            if t < 0. {
                0.
            } else {
                (t / 0.0007).min(1.) * (-t / decay).exp()
            }
        };
        let strike = pulse(tonal_age, 0.012) * (a.strike + a.velocity_strike * velocity * velocity);
        // Drive is confined to the attack; the existing final saturator is untouched.
        let transient = pulse(tonal_age, 0.009);
        let driven = (raw * (1. + a.drive * 12.)).tanh();
        let source = raw + (driven - raw) * transient * a.drive;
        let mut x = if tonal_age < 0. {
            0.
        } else {
            source * (envelope + strike * 2.) * velocity
        };
        let jitter = self.variation * a.noise_variation;
        let t = self.age - a.noise_timing.max(0.) - (jitter + 1.) * a.noise_variation * 0.002;
        let burst = pulse(t, 0.008 * (1. + jitter * 0.4))
            + 0.4 * pulse(t - 0.006 * (1. + jitter * 0.3), 0.005)
            + 0.2 * pulse(t - 0.014 * (1. - jitter * 0.3), 0.006);
        let articulation = pulse(self.transition, 0.014) * a.articulation;
        let noise = self.rng.next() * 2. - 1.;
        self.noise_low += self.noise_coeff * (noise - self.noise_low);
        x += self.noise_low
            * (a.noise * burst * (1. + jitter * 0.4) + articulation * envelope)
            * velocity
            * 0.65;
        x *= level;

        // Update coefficients at a bounded control rate, never allocate in the callback.
        if self.clock.is_multiple_of(32) {
            let octaves = (hz / 261.6256).max(0.00001).log2();
            let brightness = a.key_tone * octaves - a.velocity_tone * (1. - velocity) * 4.
                + self.drift[1] * a.drift_tone
                + self.key * a.key_timbre * 0.6
                - a.damping * (tonal_age.max(0.) * 4.).min(7.)
                + articulation;
            let cutoff = (tone * 2f32.powf(brightness)).clamp(40., sr * 0.42);
            self.cutoff = 1. - (-TAU * cutoff / sr).exp();
            let noise_hz = 400. * 30f32.powf(a.noise_color);
            self.noise_coeff = 1. - (-TAU * noise_hz.min(sr * 0.42) / sr).exp();
            if a.body > 0. {
                let size = 2f32.powf((0.5 - a.size) * 3.);
                for (filter, base) in self
                    .body
                    .iter_mut()
                    .zip([180., 421., 873., 1570., 2783., 4319.])
                {
                    let freq = base * size;
                    let decay = (0.02 + (1. - a.body_damping) * 0.65)
                        * (freq / 500.).powf(-2. * a.damping).clamp(0.03, 4.);
                    filter.bandpass(freq, decay, sr);
                }
            }
            if a.color > 0. {
                for ((filter, hz), db) in self
                    .eq
                    .iter_mut()
                    .zip([270., 730., 1930., 4310.])
                    .zip([2., -1.7, 1.4, -2.])
                {
                    filter.peak(hz * (1. + self.key * 0.04), db * a.color, sr);
                }
            }
        }
        self.clock = self.clock.wrapping_add(1);
        if a.key_tone != 0.
            || a.velocity_tone > 0.
            || a.drift_tone > 0.
            || a.key_timbre > 0.
            || a.damping > 0.
        {
            self.low[0] += self.cutoff * (x - self.low[0]);
            self.low[1] += self.cutoff * (self.low[0] - self.low[1]);
            let amount = a
                .key_tone
                .abs()
                .max(a.velocity_tone)
                .max(a.drift_tone)
                .max(a.key_timbre)
                .max(a.damping);
            x += (self.low[1] - x) * amount;
        }
        if a.color > 0. {
            for filter in &mut self.eq {
                x = filter.sample(x);
            }
        } else {
            for filter in &mut self.eq {
                filter.z = [0.; 2];
            }
        }
        if a.body > 0. {
            let mut resonated = 0.;
            for filter in &mut self.body {
                resonated += filter.sample(x);
            }
            x = x * (1. - a.body * 0.5) + resonated * a.body * 0.65;
        } else {
            for filter in &mut self.body {
                filter.z = [0.; 2];
            }
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_identity_is_independent_of_voice_seed_and_detuning_is_opt_in() {
        let a = AcousticSettings::default();
        let mut first = AcousticVoice::new(11);
        let mut second = AcousticVoice::new(9947);
        first.trigger(64, false);
        second.trigger(72, false);
        for _ in 0..1000 {
            second.advance(48000., &a, true);
        }
        second.trigger(64, false);
        assert_eq!(first.key, second.key);
        assert_eq!(first.pitch(&a), 1.);
        assert_eq!(second.pitch(&a), 1.);
        let detuned = AcousticSettings {
            key_detune: 5.,
            ..a
        };
        assert_eq!(first.pitch(&detuned), second.pitch(&detuned));
        assert_ne!(first.pitch(&detuned), 1.);
    }

    #[test]
    fn register_decay_uses_frequency_and_body_tails_drain() {
        let a = AcousticSettings {
            enabled: true,
            body: 1.,
            key_decay: 1.,
            ..Default::default()
        };
        let low = AcousticVoice::decay_scale(301.25, &a);
        let high = AcousticVoice::decay_scale(602.5, &a);
        assert!((high / low - 0.25).abs() < 1e-6);
        let mut voice = AcousticVoice::new(17);
        voice.trigger(60, false);
        let settings = super::super::Settings {
            acoustic: a,
            ..Default::default()
        };
        voice.process(1., 1., 1., 301.25, 48000., &settings);
        assert!(voice.tail_active(&a));
        for _ in 0..144000 {
            voice.advance(48000., &a, true);
            voice.process(0., 0., 1., 301.25, 48000., &settings);
        }
        assert!(!voice.tail_active(&a));
    }
}
