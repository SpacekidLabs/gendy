//! Allocation-free, deterministic, pitch-normalized dynamic stochastic synthesis.
use std::f32::consts::{FRAC_PI_2, TAU};
mod dual;
pub use dual::{
    experimental_preset, Direction, DualSettings, Interaction, SecondOscillator,
    EXPERIMENTAL_PRESET_NAMES,
};
use dual::{DualVoice, OscSample, SharedDrive};
#[cfg(test)]
mod advanced_tests;
#[cfg(test)]
mod click_tests;
#[cfg(test)]
mod dual_tests;
mod synthesis;
pub use synthesis::SynthesisSettings;
pub const MAX_POINTS: usize = 24;
pub const VOICES: usize = 8;
pub fn equal_tempered(note: u8) -> f32 {
    440. * 2f32.powf((note as f32 - 69.) / 12.)
}
fn valid_frequency(hz: f32) -> bool {
    hz.is_finite() && (0.001..=1_000_000.).contains(&hz)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Distribution {
    #[default]
    Uniform,
    Gaussian,
    Cauchy,
}
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub dual: DualSettings,
    pub synthesis: SynthesisSettings,
    pub amplitude: f32,
    pub time: f32,
    pub rate: f32,
    pub points: usize,
    pub curve: f32,
    pub tone: f32,
    pub width: f32,
    pub attack: f32,
    pub release: f32,
    pub gain: f32,
    pub transpose: f32,
    pub freeze: bool,
    pub distribution: Distribution,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            dual: DualSettings::default(),
            synthesis: SynthesisSettings::default(),
            amplitude: 0.24,
            time: 0.18,
            rate: 0.35,
            points: 12,
            curve: 0.55,
            tone: 6500.,
            width: 0.7,
            attack: 0.025,
            release: 0.8,
            gain: 0.5,
            transpose: 0.,
            freeze: false,
            distribution: Distribution::Uniform,
        }
    }
}
#[derive(Clone, Copy)]
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        ((x >> 40) as f32 + 0.5) / 16_777_216.
    }
    fn step(&mut self, distribution: Distribution) -> f32 {
        match distribution {
            Distribution::Uniform => self.next() * 2. - 1.,
            Distribution::Gaussian => {
                (self.next() + self.next() + self.next() + self.next() - 2.) * 0.6
            }
            Distribution::Cauchy => ((self.next() - 0.5) * 2.9).tan() * 0.15,
        }
    }
}
/// Reflect a random walk at both barriers, including arbitrarily large overshoots.
pub fn reflect(value: f32, low: f32, high: f32) -> f32 {
    let span = high - low;
    let x = (value - low).rem_euclid(2. * span);
    low + if x > span { 2. * span - x } else { x }
}
#[derive(Clone)]
pub struct Oscillator {
    old: [f32; MAX_POINTS],
    pub amplitudes: [f32; MAX_POINTS],
    old_edges: [f32; MAX_POINTS + 1],
    pub edges: [f32; MAX_POINTS + 1],
    durations: [f32; MAX_POINTS],
    phase: f32,
    rng: Rng,
    evolution_rng: Rng,
    base_seed: u64,
    seed_setting: u32,
    amplitude_steps: [f32; MAX_POINTS],
    time_steps: [f32; MAX_POINTS],
    count: usize,
    evolution_index: u64,
    mean: f32,
    old_mean: f32,
}
impl Oscillator {
    pub fn new(seed: u64) -> Self {
        let mut result = Self {
            old: [0.; MAX_POINTS],
            amplitudes: [0.; MAX_POINTS],
            old_edges: [0.; MAX_POINTS + 1],
            edges: [0.; MAX_POINTS + 1],
            durations: [1.; MAX_POINTS],
            phase: 0.,
            rng: Rng(seed.max(1)),
            evolution_rng: Rng((seed ^ 0xA71391F281CA39).max(1)),
            base_seed: seed.max(1),
            seed_setting: 1,
            amplitude_steps: [0.; MAX_POINTS],
            time_steps: [0.; MAX_POINTS],
            count: 12,
            evolution_index: 0,
            mean: 0.,
            old_mean: 0.,
        };
        result.initialize(12);
        result
    }
    fn initialize(&mut self, count: usize) {
        self.count = count;
        for i in 0..count {
            self.amplitudes[i] = (i as f32 / count as f32 * TAU).sin() * 0.75;
            self.durations[i] = 1.;
        }
        self.normalize();
        self.old = self.amplitudes;
        self.old_edges = self.edges;
        self.old_mean = self.mean;
    }
    fn normalize(&mut self) {
        let total: f32 = self.durations[..self.count].iter().sum();
        self.edges[0] = 0.;
        for i in 0..self.count {
            self.edges[i + 1] = self.edges[i] + self.durations[i] / total;
        }
        self.edges[self.count] = 1.;
        self.mean = (0..self.count)
            .map(|i| {
                (self.amplitudes[i] + self.amplitudes[(i + 1) % self.count])
                    * 0.5
                    * (self.edges[i + 1] - self.edges[i])
            })
            .sum();
    }
    fn resize(&mut self, count: usize, curve: f32) {
        // Resample the existing shape so a point-count change preserves its boundary.
        let mut amplitudes = [0.; MAX_POINTS];
        for (i, amplitude) in amplitudes.iter_mut().enumerate().take(count) {
            *amplitude = Self::read(
                &self.amplitudes,
                &self.edges,
                self.count,
                i as f32 / count as f32,
                curve,
            );
        }
        self.amplitudes = amplitudes;
        self.count = count;
        self.durations.fill(1.);
        self.normalize();
    }
    fn restart(&mut self, seed: u32, note: u8, count: usize) {
        let seed = (seed as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (note as u64 + 1).wrapping_mul(0xA71391F281CA39);
        self.rng = Rng(seed.max(1));
        self.evolution_rng = Rng((seed ^ 0xA71391F281CA39).max(1));
        self.amplitude_steps.fill(0.);
        self.time_steps.fill(0.);
        self.phase = 0.;
        self.evolution_index = 0;
        self.initialize(count.clamp(3, MAX_POINTS));
    }
    fn step(
        &mut self,
        distribution: Distribution,
        point: usize,
        time: bool,
        drive: Option<&SharedDrive>,
    ) -> f32 {
        let independent = self.rng.step(distribution);
        drive.map_or(independent, |d| {
            d.combine(independent, self.evolution_index, point, time)
        })
    }
    fn evolve(&mut self, settings: &Settings, frequency: f32, drive: Option<&SharedDrive>) {
        self.old = self.amplitudes;
        self.old_edges = self.edges;
        self.old_mean = self.mean;
        if settings.freeze {
            return;
        }
        let mut amount = settings.rate * settings.rate * 0.65;
        // Random-walk variance is proportional to update count * step squared.
        // Compensate per-cycle steps to keep variance per second pitch-independent.
        if settings.synthesis.enabled && settings.synthesis.time_evolution {
            amount *= (261.6256 / frequency.max(1.)).sqrt();
        }
        if settings.synthesis.enabled {
            let advanced = &settings.synthesis;
            if self.seed_setting != advanced.seed {
                self.seed_setting = advanced.seed;
                self.evolution_index = 0;
                let seed = self.base_seed ^ (advanced.seed as u64).wrapping_mul(0x9e3779b97f4a7c15);
                self.rng = Rng(seed.max(1));
                self.evolution_rng = Rng((seed ^ 0xA71391F281CA39).max(1));
                self.amplitude_steps.fill(0.);
                self.time_steps.fill(0.);
            }
            if advanced.update_probability < 1.
                && self.evolution_rng.next() >= advanced.update_probability
            {
                return;
            }
            let (ad, td) = if advanced.separate_distributions {
                (advanced.amplitude_distribution, advanced.time_distribution)
            } else {
                (settings.distribution, settings.distribution)
            };
            let limit = advanced.amplitude_limit.clamp(0.1, 1.);
            let low = advanced.duration_min.clamp(0.05, 1.);
            let high = advanced.duration_max.clamp(1.01, 4.);
            for i in 0..self.count {
                let a = self.step(ad, i, false, drive);
                let t = self.step(td, i, true, drive);
                let t = t * (1. - advanced.coupling.abs()) + a * advanced.coupling;
                let ai = advanced.amplitude_inertia.clamp(0., 0.98);
                let ti = advanced.time_inertia.clamp(0., 0.98);
                self.amplitude_steps[i] = a * (1. - ai) + self.amplitude_steps[i] * ai;
                self.time_steps[i] = t * (1. - ti) + self.time_steps[i] * ti;
                if !advanced.freeze_amplitude {
                    let mut next = self.amplitudes[i]
                        + (self.amplitude_steps[i] + advanced.amplitude_bias)
                            * settings.amplitude
                            * amount
                            * advanced.amplitude_step;
                    if advanced.sine_pull > 0. {
                        let anchor = (i as f32 / self.count as f32 * TAU).sin() * 0.75 * limit;
                        next += (anchor - self.amplitudes[i]) * advanced.sine_pull * amount;
                    }
                    self.amplitudes[i] = reflect(next, -limit, limit);
                }
                if !advanced.freeze_time {
                    self.durations[i] = reflect(
                        self.durations[i]
                            + (self.time_steps[i] + advanced.time_bias)
                                * settings.time
                                * amount
                                * 2.
                                * advanced.time_step,
                        low,
                        high,
                    );
                }
            }
        } else {
            for i in 0..self.count {
                self.amplitudes[i] = reflect(
                    self.amplitudes[i]
                        + self.step(settings.distribution, i, false, drive)
                            * settings.amplitude
                            * amount,
                    -1.,
                    1.,
                );
                self.durations[i] = reflect(
                    self.durations[i]
                        + self.step(settings.distribution, i, true, drive)
                            * settings.time
                            * amount
                            * 2.,
                    0.25,
                    2.,
                );
            }
        }
        self.normalize();
        self.evolution_index = self.evolution_index.wrapping_add(1);
    }
    fn read(
        amp: &[f32; MAX_POINTS],
        edges: &[f32; MAX_POINTS + 1],
        n: usize,
        phase: f32,
        curve: f32,
    ) -> f32 {
        let mut i = 0;
        while i + 1 < n && phase >= edges[i + 1] {
            i += 1;
        }
        let t = ((phase - edges[i]) / (edges[i + 1] - edges[i])).clamp(0., 1.);
        let t = t + (t * t * (3. - 2. * t) - t) * curve;
        amp[i] + (amp[(i + 1) % n] - amp[i]) * t
    }
    pub fn sample(&mut self, frequency: f32, sample_rate: f32, settings: &Settings) -> f32 {
        // Point-count automation is applied only at a cycle boundary.
        let a = Self::read(
            &self.old,
            &self.old_edges,
            self.count,
            self.phase,
            settings.curve,
        );
        let b = Self::read(
            &self.amplitudes,
            &self.edges,
            self.count,
            self.phase,
            settings.curve,
        );
        // Morph through each cycle: the boundary is continuous even while point zero moves.
        let output = a + (b - a) * self.phase;
        self.phase += (frequency / sample_rate).clamp(0., 0.45);
        if self.phase >= 1. {
            self.phase -= 1.;
            let count = settings.points.clamp(3, MAX_POINTS);
            if count != self.count {
                self.resize(count, settings.curve);
            }
            self.evolve(settings, frequency, None);
        }
        output
    }
    fn sample_dual(
        &mut self,
        frequency: f32,
        sr: f32,
        settings: &Settings,
        offset: f32,
        warp: f32,
        drive: &SharedDrive,
    ) -> OscSample {
        let read_phase = if offset == 0. && warp == 0. {
            self.phase
        } else {
            (self.phase + offset + warp * (TAU * self.phase).sin() / TAU).rem_euclid(1.)
        };
        let a = Self::read(
            &self.old,
            &self.old_edges,
            self.count,
            read_phase,
            settings.curve,
        );
        let b = Self::read(
            &self.amplitudes,
            &self.edges,
            self.count,
            read_phase,
            settings.curve,
        );
        // Generation morph follows the carrier clock, never the displaced read phase.
        let audio = a + (b - a) * self.phase;
        let mean = self.old_mean + (self.mean - self.old_mean) * self.phase;
        let centered = ((audio - mean) * 0.5).clamp(-1., 1.);
        self.phase += (frequency / sr).clamp(0., 0.45);
        if self.phase >= 1. {
            self.phase -= 1.;
            let count = settings.points.clamp(3, MAX_POINTS);
            if count != self.count {
                self.resize(count, settings.curve);
            }
            self.evolve(settings, frequency, Some(drive));
        }
        OscSample { audio, centered }
    }
    pub fn count(&self) -> usize {
        self.count
    }
}
/// Cutoff of the DC blocker in Hz, at every sample rate.
const DC_CUTOFF: f32 = 5.;
/// Seconds over which a stolen voice fades and a sounding voice changes level or place.
const DECLICK: f32 = 0.005;
#[derive(Clone)]
struct Voice {
    new_onset: bool,
    /// The current note started while the voice was still sounding.
    restart: bool,
    /// Moves to `velocity` over a few milliseconds, at `level_step` per sample.
    level: f32,
    level_step: f32,
    /// Moves to `pan`.
    place: f32,
    /// 1, or falling to 0 once another note has taken this voice's place.
    fade: f32,
    fading: bool,
    /// Last oscillator value, and what is left of a jump away from it.
    last: f32,
    jump: f32,
    oscillator: Oscillator,
    dual: DualVoice,
    was_dual: bool,
    note: u8,
    channel: u8,
    velocity: f32,
    envelope: f32,
    held: bool,
    sustained: bool,
    active: bool,
    age: u64,
    pan: f32,
    frequency: f32,
    target_frequency: f32,
    glide_ratio: f32,
    glide_remaining: u32,
}
impl Voice {
    fn new(seed: u64) -> Self {
        Self {
            new_onset: false,
            restart: false,
            level: 0.,
            level_step: 0.,
            place: 0.5,
            fade: 1.,
            fading: false,
            last: 0.,
            jump: 0.,
            oscillator: Oscillator::new(seed),
            dual: DualVoice::new(seed),
            was_dual: false,
            note: 60,
            channel: 0,
            velocity: 0.,
            envelope: 0.,
            held: false,
            sustained: false,
            active: false,
            age: 0,
            pan: 0.5,
            frequency: 261.6256,
            target_frequency: 261.6256,
            glide_ratio: 1.,
            glide_remaining: 0,
        }
    }
    fn start(&mut self, channel: u8, note: u8, velocity: f32, age: u64, legato: bool) {
        self.restart = self.active && !legato;
        self.new_onset = !legato;
        // The pan follows the note in poly; the caller centers it in mono.
        self.pan = 0.15 + (note as f32 * 0.618034).fract() * 0.7;
        if !self.active {
            self.envelope = 0.;
            self.level = velocity;
            self.place = self.pan;
            self.jump = 0.;
            self.fade = 1.;
            self.fading = false;
        }
        self.note = note;
        self.channel = channel;
        self.velocity = velocity;
        self.level_step = 0.;
        self.held = true;
        self.sustained = false;
        self.active = true;
        self.age = age;
        // Frequency is assigned separately, from the tuning provider.
    }
    /// Put the voice where it belongs at once, unless it is already sounding elsewhere.
    fn center(&mut self) {
        self.pan = 0.5;
        if self.envelope == 0. {
            self.place = 0.5;
        }
    }
    fn advance_level(&mut self, sr: f32, attack: f32) {
        if self.level == self.velocity {
            return;
        }
        if self.level_step == 0. {
            // A restrike keeps its attack as fast as from silence.
            let seconds = if self.new_onset {
                attack.clamp(0.002, DECLICK)
            } else {
                DECLICK
            };
            self.level_step = (self.velocity - self.level) / (seconds * sr);
        }
        self.level += self.level_step;
        if (self.level - self.velocity) * self.level_step >= 0. {
            self.level = self.velocity;
        }
    }
    fn tune(&mut self, hz: f32, seconds: f32, sr: f32) {
        if !valid_frequency(hz) {
            return;
        }
        if hz == self.target_frequency && (seconds > 0. || self.glide_remaining == 0) {
            return;
        }
        self.target_frequency = hz;
        let samples = (seconds.clamp(0., 2.) * sr).round() as u32;
        if samples == 0 {
            self.frequency = hz;
            self.glide_remaining = 0;
            self.glide_ratio = 1.;
        } else {
            self.glide_remaining = samples;
            self.glide_ratio = (hz / self.frequency).powf(1. / samples as f32);
        }
    }
    fn advance_pitch(&mut self) {
        if self.glide_remaining > 0 {
            self.frequency *= self.glide_ratio;
            self.glide_remaining -= 1;
            if self.glide_remaining == 0 {
                self.frequency = self.target_frequency;
            }
        }
    }
    fn sample(&mut self, sr: f32, s: &Settings, pitch: f32) -> f32 {
        if !self.active {
            return 0.;
        }
        if self.fading {
            self.fade -= 1. / (DECLICK * sr);
            if self.fade <= 0. {
                self.active = false;
                return 0.;
            }
        }
        self.advance_level(sr, s.attack);
        let mut jumps = false;
        if self.new_onset && s.synthesis.enabled && s.synthesis.retrigger {
            jumps = true;
            self.oscillator
                .restart(s.synthesis.seed, self.note, s.points);
            self.oscillator.seed_setting = s.synthesis.seed;
        }
        if s.dual.enabled {
            if !self.was_dual || self.new_onset {
                jumps = true;
                self.dual.clear_filters();
            }
            let second = &s.dual.second;
            if self.new_onset && second.synthesis.enabled && second.synthesis.retrigger {
                self.dual
                    .oscillator
                    .restart(second.synthesis.seed, self.note, second.points);
                self.dual.oscillator.seed_setting = second.synthesis.seed;
            }
        }
        self.was_dual = s.dual.enabled;
        jumps &= self.restart;
        self.restart = false;
        self.new_onset = false;
        if self.held || self.sustained {
            self.envelope = (self.envelope + 1. / (s.attack.max(0.002) * sr)).min(1.);
        } else {
            self.envelope *= (-6.907755 / (s.release.max(0.01) * sr)).exp();
            if self.envelope < 0.00001 {
                self.envelope = 0.;
                self.active = false;
                return 0.;
            }
        }
        self.advance_pitch();
        let hz = self.frequency * pitch;
        let signal = if s.dual.enabled {
            let mut first = *s;
            let mut second = *s;
            s.dual.second.apply(&mut second);
            first.freeze |= s.dual.freeze1;
            self.dual
                .sample(&mut self.oscillator, hz, sr, &first, &second)
        } else {
            let mut sum = 0.;
            for _ in 0..4 {
                sum += self.oscillator.sample(hz, sr * 4., s);
            }
            sum * 0.25
        };
        // A sounding voice whose oscillator starts over slides there from where it was.
        if jumps {
            self.jump = self.last - signal;
        }
        let signal = signal + self.jump;
        self.jump *= 1. - 1. / (0.4 * DECLICK * sr);
        if self.jump.abs() < 1e-6 {
            self.jump = 0.;
        }
        self.last = signal;
        signal * self.envelope * self.level * self.fade
    }
}
#[derive(Clone, Copy, Default)]
struct HeldNote {
    age: u64,
    velocity: f32,
    frequency: f32,
    down: bool,
    sustained: bool,
}
impl HeldNote {
    fn sounding(self) -> bool {
        self.down || self.sustained
    }
}
pub struct Engine {
    voices: [Voice; VOICES],
    /// Stolen voices, fading out while the new notes attack.
    ghosts: [Voice; VOICES],
    keys: [HeldNote; 16 * 128],
    mono: bool,
    glide: f32,
    drone: Voice,
    pub sample_rate: f32,
    age: u64,
    sustain: [bool; 16],
    bends: [f32; 16],
    lowpass: [f32; 2],
    lowpass2: [f32; 2],
    dc_x: [f32; 2],
    dc_y: [f32; 2],
    dc_coeff: f32,
    tone_coeff: f32,
    last_tone: f32,
    drone_on: bool,
    pub peak: f32,
}
impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: std::array::from_fn(|i| Voice::new(0x123456789abc + i as u64 * 7777)),
            ghosts: std::array::from_fn(|i| Voice::new(1 + i as u64)),
            keys: [HeldNote::default(); 16 * 128],
            mono: false,
            glide: 0.,
            drone: Voice::new(0xFEDCBA987654),
            sample_rate,
            age: 0,
            sustain: [false; 16],
            bends: [1.; 16],
            lowpass: [0.; 2],
            lowpass2: [0.; 2],
            dc_x: [0.; 2],
            dc_y: [0.; 2],
            dc_coeff: (-TAU * DC_CUTOFF / sample_rate).exp(),
            tone_coeff: 0.,
            last_tone: -1.,
            drone_on: false,
            peak: 0.,
        }
    }
    /// Clear transport state without allocating on the audio thread.
    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.active = false;
            v.envelope = 0.;
            v.held = false;
            v.sustained = false;
        }
        for v in &mut self.ghosts {
            v.active = false;
        }
        self.drone.active = false;
        self.drone.envelope = 0.;
        self.drone.held = false;
        self.drone_on = false;
        self.keys.fill(HeldNote::default());
        self.sustain.fill(false);
        self.bends.fill(1.);
        self.lowpass.fill(0.);
        self.lowpass2.fill(0.);
        self.dc_x.fill(0.);
        self.dc_y.fill(0.);
        self.peak = 0.;
    }
    /// Mode changes rebuild held keys, so changing modes cannot leave stuck notes.
    pub fn configure_voices(&mut self, mono: bool, glide_seconds: f32) {
        self.glide = glide_seconds.clamp(0., 2.);
        if self.mono == mono {
            return;
        }
        self.mono = mono;
        // Notes that stay keep sounding in their voice; the rest fade out.
        let mut before_age = u64::MAX;
        let mut kept = 0;
        for _ in 0..if mono { 1 } else { VOICES } {
            let Some((index, key)) = self
                .keys
                .iter()
                .enumerate()
                .filter(|(_, k)| k.sounding() && k.age < before_age)
                .max_by_key(|(_, k)| k.age)
                .map(|(index, k)| (index, *k))
            else {
                break;
            };
            before_age = key.age;
            let (channel, note) = ((index / 128) as u8, (index % 128) as u8);
            let playing = (kept..VOICES).find(|&j| {
                let v = &self.voices[j];
                v.active && v.age == key.age && v.note == note && v.channel == channel
            });
            match playing {
                Some(j) => {
                    self.voices.swap(kept, j);
                    let v = &mut self.voices[kept];
                    v.pan = 0.15 + (note as f32 * 0.618034).fract() * 0.7;
                }
                None => {
                    // Prefer a silent voice, so nothing has to fade for this note.
                    if let Some(j) = (kept..VOICES).find(|&j| !self.voices[j].active) {
                        self.voices.swap(kept, j);
                    }
                    self.fade_out(kept);
                    self.voices[kept].start(channel, note, key.velocity, key.age, false);
                }
            }
            let v = &mut self.voices[kept];
            v.held = key.down;
            v.sustained = key.sustained;
            if mono {
                v.center();
            }
            v.tune(key.frequency, 0., self.sample_rate);
            kept += 1;
        }
        for i in kept..VOICES {
            self.fade_out(i);
        }
    }
    /// Let the voice go: its sound fades out elsewhere and the voice is free at once.
    fn fade_out(&mut self, index: usize) {
        if !self.voices[index].active {
            return;
        }
        let loudness = |v: &Voice| {
            if v.active {
                v.envelope * v.level * v.fade
            } else {
                -1.
            }
        };
        let slot = (0..VOICES)
            .min_by(|&a, &b| loudness(&self.ghosts[a]).total_cmp(&loudness(&self.ghosts[b])))
            .unwrap_or(0);
        self.ghosts[slot].clone_from(&self.voices[index]);
        self.ghosts[slot].fading = true;
        let v = &mut self.voices[index];
        v.active = false;
        v.held = false;
        v.sustained = false;
        v.envelope = 0.;
    }
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: f32) {
        self.note_on_tuned(channel, note, velocity, Some(equal_tempered(note)));
    }
    pub fn note_on_tuned(&mut self, channel: u8, note: u8, velocity: f32, frequency: Option<f32>) {
        if channel >= 16 || note > 127 {
            return;
        }
        if velocity <= 0. {
            self.note_off(channel, note);
            return;
        }
        let Some(hz) = frequency.filter(|hz| valid_frequency(*hz)) else {
            return;
        };
        self.age += 1;
        self.keys[channel as usize * 128 + note as usize] = HeldNote {
            age: self.age,
            velocity: velocity.clamp(0., 1.),
            frequency: hz,
            down: true,
            sustained: false,
        };
        if self.mono {
            self.select_mono();
            return;
        }
        let index = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.held || v.sustained, v.age))
                    .unwrap()
                    .0
            });
        self.fade_out(index);
        self.voices[index].start(channel, note, velocity.clamp(0., 1.), self.age, false);
        self.voices[index].tune(hz, 0., self.sample_rate);
    }
    fn select_mono(&mut self) {
        let next = self
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| k.sounding())
            .max_by_key(|(_, k)| k.age)
            .map(|(index, k)| (index, *k));
        let v = &mut self.voices[0];
        if let Some((index, key)) = next {
            let was_active = v.active;
            let was_gated = v.held || v.sustained;
            let same = v.active
                && v.note as usize == index % 128
                && v.channel as usize == index / 128
                && v.age == key.age;
            if !same {
                v.start(
                    (index / 128) as u8,
                    (index % 128) as u8,
                    key.velocity,
                    key.age,
                    was_gated,
                );
            }
            v.center();
            v.held = key.down;
            v.sustained = key.sustained;
            v.tune(
                key.frequency,
                if was_active { self.glide } else { 0. },
                self.sample_rate,
            );
        } else {
            v.held = false;
            v.sustained = false;
        }
    }
    pub fn note_off(&mut self, channel: u8, note: u8) {
        if channel >= 16 || note > 127 {
            return;
        }
        let key = &mut self.keys[channel as usize * 128 + note as usize];
        if key.down {
            key.down = false;
            key.sustained = self.sustain[channel as usize];
        }
        if self.mono {
            self.select_mono();
            return;
        }
        for v in &mut self.voices {
            if v.note == note && v.channel == channel && v.held {
                v.held = false;
                v.sustained = self.sustain[channel as usize];
            }
        }
    }
    pub fn cc(&mut self, channel: u8, cc: u8, value: f32) {
        if channel >= 16 {
            return;
        }
        if cc == 64 {
            self.sustain[channel as usize] = value >= 0.5;
            if value < 0.5 {
                for k in &mut self.keys[channel as usize * 128..(channel as usize + 1) * 128] {
                    k.sustained = false;
                }
                for v in &mut self.voices {
                    if v.channel == channel {
                        v.sustained = false;
                    }
                }
            }
        } else if cc == 120 || cc == 123 {
            self.sustain[channel as usize] = false;
            self.keys[channel as usize * 128..(channel as usize + 1) * 128]
                .fill(HeldNote::default());
            for v in &mut self.voices {
                if v.channel == channel {
                    v.held = false;
                    v.sustained = false;
                    if cc == 120 {
                        v.active = false;
                        v.envelope = 0.;
                    }
                }
            }
        }
        if self.mono && matches!(cc, 64 | 120 | 123) {
            self.select_mono();
        }
    }
    /// Requery active and held notes once per host block. The provider may filter
    /// unmapped notes. Release tails are retuned too; no heap allocation occurs.
    pub fn refresh_tuning(&mut self, mut frequency: impl FnMut(u8, u8) -> Option<f32>) {
        for (index, k) in self.keys.iter_mut().enumerate() {
            if k.sounding() {
                if let Some(hz) = frequency((index % 128) as u8, (index / 128) as u8)
                    .filter(|h| valid_frequency(*h))
                {
                    k.frequency = hz;
                } else {
                    k.down = false;
                    k.sustained = false;
                }
            }
        }
        for v in &mut self.voices {
            if v.active {
                if let Some(hz) = frequency(v.note, v.channel).filter(|h| valid_frequency(*h)) {
                    v.tune(
                        hz,
                        if self.mono { self.glide } else { 0. },
                        self.sample_rate,
                    );
                } else {
                    v.held = false;
                    v.sustained = false;
                }
            }
        }
        if self.mono {
            self.select_mono();
        }
    }
    pub fn pitch_bend(&mut self, channel: u8, normalized: f32) {
        if channel < 16 {
            self.bends[channel as usize] = 2f32.powf((normalized.clamp(0., 1.) - 0.5) * 4. / 12.);
        }
    }
    pub fn drone(&mut self, on: bool, note: u8) {
        self.drone_tuned(on, note, Some(equal_tempered(note)));
    }
    pub fn drone_tuned(&mut self, on: bool, note: u8, frequency: Option<f32>) {
        let hz = frequency.filter(|hz| valid_frequency(*hz));
        let on = on && note <= 127 && hz.is_some();
        if on {
            let new_note = !self.drone_on || self.drone.note != note;
            let glide = if self.drone.active && self.mono {
                self.glide
            } else {
                0.
            };
            if new_note {
                self.drone
                    .start(0, note, 0.75, 0, self.drone_on && self.mono);
            }
            self.drone.tune(hz.unwrap(), glide, self.sample_rate);
        } else {
            self.drone.held = false;
        }
        self.drone_on = on;
    }
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count() + usize::from(self.drone.active)
    }
    pub fn display_oscillator(&self) -> &Oscillator {
        &self
            .voices
            .iter()
            .filter(|v| v.active)
            .max_by_key(|v| v.age)
            .unwrap_or(&self.drone)
            .oscillator
    }
    pub fn sample(&mut self, s: &Settings) -> [f32; 2] {
        if (self.last_tone - s.tone).abs() > 0.1 {
            self.last_tone = s.tone;
            self.tone_coeff =
                1. - (-TAU * s.tone.clamp(80., self.sample_rate * 0.45) / self.sample_rate).exp();
        }
        let pitch = 2f32.powf(s.transpose / 12.);
        let mut out = [0.; 2];
        let slide = 1. / (DECLICK * self.sample_rate);
        for v in self.voices.iter_mut().chain(&mut self.ghosts) {
            if !v.active {
                continue;
            }
            let x = v.sample(self.sample_rate, s, pitch * self.bends[v.channel as usize]) * 0.24;
            v.place += (v.pan - v.place) * slide;
            let pan = 0.5 + (v.place - 0.5) * s.width;
            out[0] += x * (pan * FRAC_PI_2).cos();
            out[1] += x * (pan * FRAC_PI_2).sin();
        }
        let drone = self.drone.sample(self.sample_rate, s, pitch) * 0.24;
        out[0] += drone * 0.707;
        out[1] += drone * 0.707;
        for (c, out) in out.iter_mut().enumerate() {
            let dc = *out - self.dc_x[c] + self.dc_coeff * self.dc_y[c];
            self.dc_x[c] = *out;
            self.dc_y[c] = dc;
            self.lowpass[c] += self.tone_coeff * (dc - self.lowpass[c]);
            self.lowpass2[c] += self.tone_coeff * (self.lowpass[c] - self.lowpass2[c]);
            *out = (self.lowpass2[c] * s.gain).tanh();
        }
        self.peak = (self.peak * 0.9995).max(out[0].abs().max(out[1].abs()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mono_legato_returns_to_last_held_microtonal_note() {
        let mut e = Engine::new(48000.);
        e.configure_voices(true, 0.1);
        e.note_on_tuned(2, 60, 0.8, Some(301.25));
        for _ in 0..2000 {
            e.sample(&Settings::default());
        }
        let envelope = e.voices[0].envelope;
        e.note_on_tuned(3, 64, 0.9, Some(477.75));
        assert_eq!(e.active_voices(), 1);
        assert_eq!(e.voices[0].envelope, envelope);
        assert_eq!(e.voices[0].frequency, 301.25);
        assert_eq!(e.voices[0].target_frequency, 477.75);
        e.note_off(2, 64); // A different channel must not release it.
        assert_eq!(e.voices[0].note, 64);
        e.note_off(3, 64);
        assert_eq!((e.voices[0].channel, e.voices[0].note), (2, 60));
        assert_eq!(e.voices[0].target_frequency, 301.25);
        e.note_off(2, 60);
        assert!(!e.voices[0].held && !e.voices[0].sustained);
    }
    #[test]
    fn glide_is_logarithmic_and_reaches_exact_target_in_requested_time() {
        let mut v = Voice::new(1);
        v.tune(300., 0., 48000.);
        v.tune(675., 0.1, 48000.);
        for _ in 0..2400 {
            v.advance_pitch();
        }
        assert!((v.frequency - 450.).abs() < 0.1);
        // Re-querying an unchanged tuning must not restart glide every block.
        v.tune(675., 0.1, 48000.);
        assert_eq!(v.glide_remaining, 2400);
        for _ in 0..2400 {
            v.advance_pitch();
        }
        assert_eq!(v.frequency, 675.);
        assert_eq!(v.glide_remaining, 0);
        v.tune(200., 1., 48000.);
        v.advance_pitch();
        v.tune(200., 0., 48000.);
        assert_eq!(v.frequency, 200.);
    }
    #[test]
    fn mono_sustain_and_mode_changes_do_not_lose_held_keys() {
        let mut e = Engine::new(48000.);
        e.note_on(0, 60, 1.);
        e.note_on(0, 64, 1.);
        e.configure_voices(true, 0.);
        assert_eq!(e.active_voices(), 1);
        assert_eq!(e.voices[0].note, 64);
        e.cc(0, 64, 1.);
        e.note_off(0, 64);
        assert!(e.voices[0].sustained);
        e.cc(0, 64, 0.);
        assert_eq!(e.voices[0].note, 60);
        assert!(e.voices[0].held);
        e.note_on(1, 67, 1.);
        e.configure_voices(false, 0.);
        assert_eq!(e.active_voices(), 2);
        e.configure_voices(true, 0.);
        e.cc(1, 120, 0.);
        assert_eq!(e.voices[0].note, 60);
        e.cc(0, 120, 0.);
        assert_eq!(e.active_voices(), 0);
    }
    #[test]
    fn tuning_refresh_updates_active_and_fallback_notes_and_filters_unmapped_keys() {
        let mut e = Engine::new(48000.);
        e.configure_voices(true, 0.);
        e.note_on_tuned(0, 60, 1., Some(300.));
        e.note_on_tuned(1, 61, 1., None);
        assert_eq!(e.voices[0].note, 60);
        e.note_on_tuned(1, 64, 1., Some(420.));
        e.refresh_tuning(|note, channel| Some(300. + note as f32 + channel as f32 * 100.));
        assert_eq!(e.voices[0].frequency, 464.);
        e.note_off(1, 64);
        assert_eq!(e.voices[0].frequency, 360.);
        e.refresh_tuning(|_, _| None);
        assert!(!e.voices[0].held);
        e.note_on_tuned(0, 70, 1., Some(f32::NAN));
        assert!(!e.voices[0].held);
        e.drone_tuned(true, 60, Some(371.25));
        assert_eq!(e.drone.frequency, 371.25);
        e.drone_tuned(true, 60, None);
        assert!(!e.drone.held);
    }
    #[test]
    fn reflection_keeps_every_overshoot_inside_barriers() {
        for i in -10000..10000 {
            assert!((-1. ..=1.).contains(&reflect(i as f32 * 0.073, -1., 1.)));
        }
        assert!((reflect(1.2, -1., 1.) - 0.8).abs() < 1e-6);
    }
    #[test]
    fn seed_is_reproducible_and_freeze_stops_walk() {
        let mut a = Oscillator::new(12);
        let mut b = Oscillator::new(12);
        let mut s = Settings::default();
        for _ in 0..5000 {
            assert_eq!(a.sample(440., 48000., &s), b.sample(440., 48000., &s));
        }
        s.freeze = true;
        let before = a.amplitudes;
        for _ in 0..5000 {
            a.sample(440., 48000., &s);
        }
        assert_eq!(before, a.amplitudes);
    }
    #[test]
    fn extreme_controls_are_finite_and_bounded_at_all_rates() {
        for sr in [22050., 44100., 48000., 96000.] {
            let mut e = Engine::new(sr);
            let mut s = Settings {
                amplitude: 1.,
                time: 1.,
                rate: 1.,
                points: 24,
                gain: 1.,
                ..Settings::default()
            };
            for note in 100..108 {
                e.note_on(0, note, 1.);
            }
            for dist in [
                Distribution::Uniform,
                Distribution::Gaussian,
                Distribution::Cauchy,
            ] {
                s.distribution = dist;
                for _ in 0..8000 {
                    for x in e.sample(&s) {
                        assert!(x.is_finite() && x.abs() <= 1.);
                    }
                }
            }
        }
    }
    #[test]
    fn bass_level_does_not_depend_on_the_sample_rate() {
        let level = |sr: f32| {
            let s = Settings {
                freeze: true,
                ..Settings::default()
            };
            let mut e = Engine::new(sr);
            e.note_on_tuned(0, 60, 0.5, Some(40.));
            for _ in 0..sr as usize {
                e.sample(&s);
            }
            let n = sr as usize;
            let energy: f64 = (0..n).map(|_| (e.sample(&s)[0] as f64).powi(2)).sum();
            10. * (energy / n as f64).log10()
        };
        let levels = [44100., 48000., 96000., 192000.].map(level);
        let low = levels.iter().copied().fold(f64::MAX, f64::min);
        let high = levels.iter().copied().fold(f64::MIN, f64::max);
        assert!(high - low < 0.5, "{levels:?}");
    }
    #[test]
    fn dc_is_still_removed() {
        for sr in [44100., 192000.] {
            let mut s = Settings {
                freeze: true,
                attack: 0.002,
                ..Settings::default()
            };
            s.tone = 18000.;
            let mut e = Engine::new(sr);
            e.note_on(0, 60, 1.);
            // A frozen shape that sits far above zero.
            for a in &mut e.voices[0].oscillator.amplitudes {
                *a = a.abs() * 0.5 + 0.5;
            }
            e.voices[0].oscillator.normalize();
            e.voices[0].oscillator.old = e.voices[0].oscillator.amplitudes;
            for _ in 0..sr as usize {
                e.sample(&s);
            }
            let n = sr as usize;
            let mean: f64 = (0..n).map(|_| e.sample(&s)[0] as f64).sum::<f64>() / n as f64;
            assert!(mean.abs() < 0.001, "{sr}: {mean}");
        }
    }
    #[test]
    fn release_sustain_channels_and_reset() {
        let mut e = Engine::new(48000.);
        let s = Settings {
            release: 0.01,
            ..Settings::default()
        };
        e.note_on(1, 60, 1.);
        e.cc(1, 64, 1.);
        for _ in 0..3000 {
            e.sample(&s);
        }
        e.note_off(0, 60);
        assert!(e.voices[0].held);
        e.note_off(1, 60);
        assert!(e.voices[0].sustained);
        e.cc(1, 64, 0.);
        for _ in 0..3000 {
            e.sample(&s);
        }
        assert_eq!(e.active_voices(), 0);
        e.drone(true, 48);
        e.sample(&s);
        e.reset();
        assert_eq!(e.sample(&s), [0., 0.]);
        assert_eq!(e.active_voices(), 0);
    }
    #[test]
    fn cycles_keep_normalized_positive_durations() {
        let mut o = Oscillator::new(42);
        let s = Settings {
            time: 1.,
            rate: 1.,
            ..Settings::default()
        };
        for _ in 0..100000 {
            o.sample(2000., 48000., &s);
        }
        assert_eq!(o.edges[o.count()], 1.);
        assert!(o.edges[..=o.count()].windows(2).all(|w| w[1] > w[0]));
    }
}
