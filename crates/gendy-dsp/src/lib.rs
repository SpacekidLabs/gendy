//! Allocation-free, deterministic, pitch-normalized dynamic stochastic synthesis.
use std::f32::consts::{FRAC_PI_2, TAU};
#[doc(hidden)]
pub mod analysis;
mod bandlimit;
mod chaos;
mod four;
mod interact;
mod modulation;
mod presets;
mod random;
mod render;
use bandlimit::{Corners, Decimator, BLOCK, OVERSAMPLING};
use chaos::Chaos;
use four::Four;
pub use interact::{InteractSettings, Interaction, SecondOscillator};
use interact::{Link, SecondVoice};
pub use modulation::{
    lfo_wave, Clock, Envelope, Lfo, Modulation, Pace, SlowWalk, Source, SourcePicture, Target,
    SOURCES, TARGETS,
};
use modulation::{Mods, Moved};
pub use presets::{factory_preset, FACTORY_NAMES};
pub use random::{random_sound, Dice};
#[cfg(test)]
mod alias_tests;
#[cfg(test)]
mod barrier_tests;
#[cfg(test)]
mod chaos_tests;
#[cfg(test)]
mod click_tests;
#[cfg(test)]
mod controller_tests;
#[cfg(test)]
mod interact_tests;
#[cfg(test)]
mod modulation_tests;
mod shape;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod squeeze_tests;
mod walk;
#[cfg(test)]
mod walk_tests;
pub use shape::Shape;
use walk::Track;
pub use walk::{preview, Walk};
pub const MAX_POINTS: usize = 24;
pub const VOICES: usize = 16;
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
    /// Chaotic maps instead of random steps.
    Logistic,
    Henon,
}
impl Distribution {
    pub fn chaotic(self) -> bool {
        matches!(self, Self::Logistic | Self::Henon)
    }
}
/// What happens to a walk that steps beyond its limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Barrier {
    /// Bounce back by the overshoot.
    #[default]
    Reflect,
    /// Come back in at the other end.
    Wrap,
    /// A soft (sine) fold: small overshoots cling to the barrier, large ones swing back
    /// through the whole range.
    Fold,
}
impl Barrier {
    /// Bring `value` back into `low..=high`, however far it went.
    pub fn bound(self, value: f32, low: f32, high: f32) -> f32 {
        if (low..=high).contains(&value) {
            return value;
        }
        let bounded = match self {
            Self::Reflect => reflect(value, low, high),
            Self::Wrap => low + (value - low).rem_euclid(high - low),
            Self::Fold => {
                let half = (high - low) * 0.5;
                low + half + half * (FRAC_PI_2 * (value - low - half) / half).sin()
            }
        };
        if bounded.is_finite() {
            bounded.clamp(low, high)
        } else {
            low
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub interact: InteractSettings,
    pub walk: Walk,
    pub amplitude: f32,
    pub time: f32,
    pub rate: f32,
    pub points: usize,
    pub curve: f32,
    pub tone: f32,
    pub width: f32,
    pub attack: f32,
    /// Seconds in which a held note falls by 60 dB, down to `sustain` (0..=1). At a sustain of 1
    /// it doesn't fall, and Decay does nothing. The drone keeps its level.
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub gain: f32,
    pub transpose: f32,
    pub freeze: bool,
    pub distribution: Distribution,
    pub barrier: Barrier,
    /// Where a retriggered note starts; `Engine::restart_shapes` restarts the others.
    pub shape: Shape,
    /// How far the mod wheel moves the mutation (0..=1).
    pub wheel_mutation: f32,
    /// How much harder notes walk further than soft ones (0..=1).
    pub velocity_mutation: f32,
    /// How much softer notes are squeezed into a narrow band of heights (0..=1).
    pub velocity_squeeze: f32,
    /// Pitch bend range in semitones.
    pub bend_range: f32,
    /// What the walks of all voices start from.
    pub seed: u32,
    /// Every note starts over from the shape, and repeats the same walk.
    pub retrigger: bool,
    /// The walk moves as fast on low notes as on high ones.
    pub even: bool,
}
impl Settings {
    /// The oscillators do the same with both: only Tone, Width or Output differ.
    fn plays_like(&self, other: &Self) -> bool {
        let moving = |s: &Self| {
            let wave = [s.amplitude, s.time, s.rate, s.curve];
            let hand = [s.wheel_mutation, s.velocity_mutation, s.velocity_squeeze];
            (s.interact, s.walk, wave, hand)
        };
        moving(self) == moving(other)
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            interact: InteractSettings::default(),
            walk: Walk::default(),
            amplitude: 0.24,
            time: 0.18,
            rate: 0.35,
            points: 12,
            curve: 0.55,
            tone: 6500.,
            width: 0.7,
            attack: 0.025,
            decay: 0.6,
            sustain: 1.,
            release: 0.8,
            gain: 0.5,
            transpose: 0.,
            freeze: false,
            distribution: Distribution::Uniform,
            barrier: Barrier::Reflect,
            shape: Shape::Sine,
            wheel_mutation: 1.,
            velocity_mutation: 0.,
            velocity_squeeze: 0.,
            bend_range: 2.,
            seed: 1,
            retrigger: false,
            even: false,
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
            // A chaotic oscillator doesn't come here: see `Oscillator::step`.
            Distribution::Uniform | Distribution::Logistic | Distribution::Henon => {
                self.next() * 2. - 1.
            }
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
/// Exact Padé [7/6] tanh: max error < 2e-7 on the entire real line.
#[inline(always)]
pub(crate) fn fast_tanh(x: f32) -> f32 {
    let x2 = x * x;
    if x2 > 24.7 {
        return x.signum();
    }
    let a = x * (135135. + x2 * (17325. + x2 * (378. + x2)));
    let b = 135135. + x2 * (62370. + x2 * (3150. + x2 * 28.));
    a / b
}

/// Full-f32-precision sin(TAU * phase) for phase in [0, 1] (error < 1e-7).
#[inline(always)]
fn fast_sin_tau(phase: f32) -> f32 {
    let x = if phase <= 0.25 {
        phase
    } else if phase <= 0.75 {
        0.5 - phase
    } else {
        phase - 1.0
    };
    let r = x * TAU;
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.666_666_7e-1
            + r2 * (8.333_333e-3
                + r2 * (-1.984_127e-4 + r2 * (2.755_732e-6 - 2.505_210_8e-8 * r2)))))
}

/// Fast `rem_euclid(1.)` for values usually already in `[-1, 2)`.
#[inline(always)]
fn wrap01(x: f32) -> f32 {
    if (0. ..1.).contains(&x) {
        x
    } else if (1. ..2.).contains(&x) {
        x - 1.
    } else if (-1. ..0.).contains(&x) {
        x + 1.
    } else {
        x.rem_euclid(1.)
    }
}

#[derive(Clone)]
pub struct Oscillator {
    pub amplitudes: [f32; MAX_POINTS],
    old_amp_ext: [f32; MAX_POINTS + 1],
    amp_ext: [f32; MAX_POINTS + 1],
    old_amp_diff: [f32; MAX_POINTS],
    amp_diff: [f32; MAX_POINTS],
    old_edges: [f32; MAX_POINTS + 1],
    pub edges: [f32; MAX_POINTS + 1],
    old_inv_widths: [f32; MAX_POINTS],
    inv_widths: [f32; MAX_POINTS],
    old_slopes: [f32; MAX_POINTS],
    slopes: [f32; MAX_POINTS],
    durations: [f32; MAX_POINTS],
    phase: f32,
    rng: Rng,
    base_seed: u64,
    seed_setting: u32,
    heights: Track,
    /// The heights without a squeeze, and the ones squeezed below `ceiling`. The wave is
    /// the squeezed one, brought to the level of the free one.
    free: [f32; MAX_POINTS],
    squeezed: [f32; MAX_POINTS],
    tight: Track,
    squeezed_dirty: bool,
    /// How high the points of this note may go: 1 is no squeeze.
    pub(crate) ceiling: f32,
    lengths: Track,
    /// Amplitude and time.
    chaos: [Chaos; 2],
    count: usize,
    /// The number of points keeps moving, so a change of it may not wear the wave down.
    pub(crate) keep_level: bool,
    mean: f32,
    old_mean: f32,
    /// Read position minus carrier phase (0 unless another oscillator modulates it).
    displacement: f32,
    /// Segment under the read position, in the old and the new shape.
    segments: [usize; 2],
    corners: Corners,
    last: f32,
    jump: f32,
    glue: bool,
    /// A shape to start over from at the next cycle, and the seed of a random one.
    pending: Option<(Shape, u64)>,
    /// Shared points: what another oscillator adds to each height, and each duration's factor.
    push: Option<[[f32; MAX_POINTS]; 2]>,
    /// The shape still has a push in it that has ended.
    pushed: bool,
}
/// One oversampled step. `audio` has band-limited corners; `centered` is the modulator.
pub(crate) struct OscSample {
    pub audio: f32,
    pub centered: f32,
    pub mean: f32,
}
/// How far another oscillator moves the read position away from the carrier phase.
#[derive(Clone, Copy, Default)]
pub(crate) struct Displacement {
    pub offset: f32,
    pub warp: f32,
}
impl Oscillator {
    pub fn new(seed: u64) -> Self {
        let mut result = Self {
            amplitudes: [0.; MAX_POINTS],
            old_amp_ext: [0.; MAX_POINTS + 1],
            amp_ext: [0.; MAX_POINTS + 1],
            old_amp_diff: [0.; MAX_POINTS],
            amp_diff: [0.; MAX_POINTS],
            old_edges: [0.; MAX_POINTS + 1],
            edges: [0.; MAX_POINTS + 1],
            old_inv_widths: [1.; MAX_POINTS],
            inv_widths: [1.; MAX_POINTS],
            old_slopes: [0.; MAX_POINTS],
            slopes: [0.; MAX_POINTS],
            durations: [1.; MAX_POINTS],
            phase: 0.,
            rng: Rng(seed.max(1)),
            base_seed: seed.max(1),
            seed_setting: 1,
            heights: Track::new(),
            free: [0.; MAX_POINTS],
            squeezed: [0.; MAX_POINTS],
            tight: Track::new(),
            squeezed_dirty: false,
            ceiling: 1.,
            lengths: Track::new(),
            chaos: [Chaos::new(), Chaos::new()],
            count: 12,
            keep_level: false,
            mean: 0.,
            old_mean: 0.,
            displacement: 0.,
            segments: [0; 2],
            corners: Corners::default(),
            last: 0.,
            jump: 0.,
            glue: false,
            pending: None,
            push: None,
            pushed: false,
        };
        result.initialize(12, Shape::Sine, 1);
        result
    }
    fn initialize(&mut self, count: usize, shape: Shape, seed: u64) {
        self.count = count.clamp(3, MAX_POINTS);
        self.pending = None;
        self.place(shape, seed);
        self.old_amp_ext = self.amp_ext;
        self.old_amp_diff = self.amp_diff;
        self.old_edges = self.edges;
        self.old_inv_widths = self.inv_widths;
        self.old_slopes = self.slopes;
        self.old_mean = self.mean;
    }
    /// Put every point where the shape has it; the walk goes on from there.
    fn place(&mut self, shape: Shape, seed: u64) {
        shape.points(self.count, seed, &mut self.amplitudes, &mut self.durations);
        self.heights.start(&self.amplitudes);
        self.tight.follow(&self.heights);
        self.free = self.amplitudes;
        self.squeezed = self.amplitudes;
        self.squeezed_dirty = false;
        self.lengths.start(&self.durations);
        self.normalize();
    }
    /// Read from `phase` at once, and from nowhere else.
    fn go_to(&mut self, phase: f32) {
        self.phase = phase;
        self.displacement = 0.;
        self.segments =
            [&self.old_edges, &self.edges].map(|edges| Self::locate(edges, self.count, phase, 0));
    }
    /// The next cycle is without another oscillator's push again.
    fn let_go(&mut self) {
        self.pushed |= self.push.take().is_some();
    }
    /// The height of every point as it is heard, with another oscillator's push.
    pub fn heights(&self) -> &[f32; MAX_POINTS] {
        self.amp_ext.first_chunk().unwrap()
    }
    fn normalize(&mut self) {
        let n = self.count;
        let mut durations = self.durations;
        if let Some([_, times]) = &self.push {
            for (duration, times) in durations[..n].iter_mut().zip(times) {
                *duration *= times;
            }
        }
        let total: f32 = durations[..n].iter().sum();
        let inv_total = 1. / total;
        self.edges[0] = 0.;
        #[allow(clippy::needless_range_loop)]
        for i in 0..n {
            self.edges[i + 1] = self.edges[i] + durations[i] * inv_total;
        }
        self.edges[n] = 1.;
        self.amp_ext[..n].copy_from_slice(&self.amplitudes[..n]);
        if let Some([heights, _]) = &self.push {
            for (height, push) in self.amp_ext[..n].iter_mut().zip(heights) {
                *height = reflect(*height + push, -1., 1.);
            }
        }
        self.amp_ext[n] = self.amp_ext[0];
        let mut mean = 0f32;
        for i in 0..n {
            let w = self.edges[i + 1] - self.edges[i];
            let iw = 1. / w;
            self.inv_widths[i] = iw;
            let a0 = self.amp_ext[i];
            let a1 = self.amp_ext[i + 1];
            let diff = a1 - a0;
            self.amp_diff[i] = diff;
            self.slopes[i] = diff * iw;
            mean += (a0 + a1) * 0.5 * w;
        }
        self.mean = mean;
    }
    fn resize(&mut self, count: usize, curve: f32) {
        if self.squeezed_dirty {
            self.squeezed = self.free;
            self.tight.follow(&self.heights);
            self.squeezed_dirty = false;
        }
        let mut even = [0f32; MAX_POINTS + 1];
        if self.keep_level {
            for (i, edge) in even.iter_mut().enumerate().take(count + 1) {
                *edge = i as f32 / count as f32;
            }
        }
        // Resample the existing shape so a point-count change preserves its boundary.
        for heights in [&mut self.amplitudes, &mut self.free, &mut self.squeezed] {
            let before = self.keep_level.then(|| {
                let mean = Self::mean_of(heights, &self.edges, self.count);
                (mean, Self::level_of(heights, &self.edges, self.count, mean))
            });
            let mut resampled = [0.; MAX_POINTS];
            for (i, height) in resampled.iter_mut().enumerate().take(count) {
                let phase = i as f32 / count as f32;
                let segment = Self::locate(&self.edges, self.count, phase, 0);
                *height = Self::read(heights, &self.edges, self.count, segment, phase, curve);
            }
            *heights = resampled;
            if let Some((mean, level)) = before {
                let now = Self::mean_of(heights, &even, count);
                let gain = level / Self::level_of(heights, &even, count, now).max(1e-4);
                for height in &mut heights[..count] {
                    *height = ((*height - now) * gain.clamp(0.5, 2.) + mean).clamp(-1., 1.);
                }
            }
        }
        self.heights.resize(self.count, count);
        self.tight.resize(self.count, count);
        self.lengths.resize(self.count, count);
        self.count = count;
        self.durations.fill(1.);
        self.normalize();
    }
    /// Start over. With `smooth`, the output slides there from where it was.
    fn restart(&mut self, seed: u32, note: u8, count: usize, shape: Shape, smooth: bool) {
        self.glue = smooth;
        let seed = (seed as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (note as u64 + 1).wrapping_mul(0xA71391F281CA39);
        self.rng = Rng(seed.max(1));
        self.chaos.iter_mut().for_each(Chaos::restart);
        self.phase = 0.;
        self.push = None;
        self.pushed = false;
        self.initialize(count, shape, seed);
        self.segments = [0; 2];
    }
    fn step(&mut self, distribution: Distribution, point: usize, time: bool, linked: bool) -> f32 {
        if !distribution.chaotic() {
            self.rng.step(distribution)
        } else if time && linked {
            // A Hénon point has two coordinates: one moves its height, the other its time.
            self.chaos[0].previous(point)
        } else {
            self.chaos[usize::from(time)].step(distribution, point, &mut self.rng)
        }
    }
    fn evolve(&mut self, settings: &Settings, frequency: f32) {
        let n = self.count;
        self.old_amp_ext[..=n].copy_from_slice(&self.amp_ext[..=n]);
        self.old_amp_diff[..n].copy_from_slice(&self.amp_diff[..n]);
        self.old_edges[..=n].copy_from_slice(&self.edges[..=n]);
        self.old_inv_widths[..n].copy_from_slice(&self.inv_widths[..n]);
        self.old_slopes[..n].copy_from_slice(&self.slopes[..n]);
        self.old_mean = self.mean;
        if let Some((shape, seed)) = self.pending.take() {
            // The morph of this cycle leads there, also while frozen.
            self.place(shape, seed);
            return;
        }
        if settings.freeze {
            if self.push.is_some() || self.pushed {
                self.normalize();
                self.pushed = false;
            }
            return;
        }
        if self.seed_setting != settings.seed {
            self.seed_setting = settings.seed;
            let seed = self.base_seed ^ (settings.seed as u64).wrapping_mul(0x9e3779b97f4a7c15);
            self.rng = Rng(seed.max(1));
            self.heights.forget();
            self.tight.forget();
            self.lengths.forget();
            self.chaos.iter_mut().for_each(Chaos::restart);
        }
        let mut amount = settings.rate * settings.rate * 0.65;
        // Random-walk variance is proportional to update count * step squared.
        // Compensate per-cycle steps to keep variance per second pitch-independent.
        if settings.even {
            amount *= (261.6256 / frequency.max(1.)).sqrt();
        }
        let distribution = settings.distribution;
        let linked = distribution == Distribution::Henon;
        let squeeze = self.ceiling < 1.;
        if squeeze && self.squeezed_dirty {
            self.squeezed[..n].copy_from_slice(&self.free[..n]);
            self.tight.follow(&self.heights);
            self.squeezed_dirty = false;
        }
        let amp_size = settings.amplitude * amount;
        let time_size = settings.time * amount * 2.;
        for i in 0..n {
            let step = self.step(distribution, i, false, false);
            self.free[i] = self.heights.advance(
                i,
                self.free[i],
                step,
                amp_size,
                settings.walk,
                walk::HEIGHTS,
                settings.barrier,
            );
            if squeeze {
                self.squeezed[i] = self.tight.advance(
                    i,
                    self.squeezed[i],
                    step,
                    amp_size,
                    settings.walk,
                    [-self.ceiling, self.ceiling],
                    settings.barrier,
                );
            }
            let step = self.step(distribution, i, true, linked);
            self.durations[i] = self.lengths.advance(
                i,
                self.durations[i],
                step,
                time_size,
                settings.walk,
                walk::DURATIONS,
                settings.barrier,
            );
        }
        self.amplitudes[..n].copy_from_slice(&self.free[..n]);
        self.normalize();
        if squeeze {
            let level = self.level();
            self.amplitudes[..n].copy_from_slice(&self.squeezed[..n]);
            self.normalize();
            // As loud as without the squeeze, but never beyond the limits.
            let gain = (level / self.level().max(1e-4)).min(1. / self.ceiling);
            for height in &mut self.amplitudes[..n] {
                *height *= gain;
            }
            self.normalize();
        } else {
            self.squeezed_dirty = true;
        }
    }
    fn mean_of(heights: &[f32; MAX_POINTS], edges: &[f32; MAX_POINTS + 1], n: usize) -> f32 {
        (0..n)
            .map(|i| (heights[i] + heights[(i + 1) % n]) * 0.5 * (edges[i + 1] - edges[i]))
            .sum()
    }
    /// RMS of the wave without its mean, as straight segments.
    fn level(&self) -> f32 {
        Self::level_of(&self.amplitudes, &self.edges, self.count, self.mean)
    }
    fn level_of(
        heights: &[f32; MAX_POINTS],
        edges: &[f32; MAX_POINTS + 1],
        n: usize,
        mean: f32,
    ) -> f32 {
        let power: f32 = (0..n)
            .map(|i| {
                let a = heights[i] - mean;
                let b = heights[(i + 1) % n] - mean;
                (a * a + a * b + b * b) / 3. * (edges[i + 1] - edges[i])
            })
            .sum();
        power.max(0.).sqrt()
    }
    /// The segment that holds `phase` (0..1), usually the one it was in before.
    #[inline(always)]
    fn locate(edges: &[f32; MAX_POINTS + 1], n: usize, phase: f32, hint: usize) -> usize {
        let mut i = if hint < n { hint } else { n - 1 };
        while i > 0 && phase < edges[i] {
            i -= 1;
        }
        while i + 1 < n && phase >= edges[i + 1] {
            i += 1;
        }
        i
    }
    #[inline(always)]
    fn read(
        amp: &[f32; MAX_POINTS],
        edges: &[f32; MAX_POINTS + 1],
        n: usize,
        i: usize,
        phase: f32,
        curve: f32,
    ) -> f32 {
        let t = ((phase - edges[i]) / (edges[i + 1] - edges[i])).clamp(0., 1.);
        let t = t + (t * t * (3. - 2. * t) - t) * curve;
        amp[i] + (amp[(i + 1) % n] - amp[i]) * t
    }
    #[inline(always)]
    fn read_fast(
        amp_ext: &[f32; MAX_POINTS + 1],
        amp_diff: &[f32; MAX_POINTS],
        edges: &[f32; MAX_POINTS + 1],
        inv_widths: &[f32; MAX_POINTS],
        i: usize,
        phase: f32,
        curve: f32,
    ) -> f32 {
        let t = ((phase - edges[i]) * inv_widths[i]).clamp(0., 1.);
        let t = t + (t * t * (3. - 2. * t) - t) * curve;
        amp_ext[i] + amp_diff[i] * t
    }
    /// The old and the new shape at `phase`.
    #[inline(always)]
    fn shapes(&mut self, phase: f32, curve: f32) -> (f32, f32) {
        let n = self.count;
        let i = Self::locate(&self.old_edges, n, phase, self.segments[0]);
        let j = Self::locate(&self.edges, n, phase, self.segments[1]);
        self.segments = [i, j];
        (
            Self::read_fast(
                &self.old_amp_ext,
                &self.old_amp_diff,
                &self.old_edges,
                &self.old_inv_widths,
                i,
                phase,
                curve,
            ),
            Self::read_fast(
                &self.amp_ext,
                &self.amp_diff,
                &self.edges,
                &self.inv_widths,
                j,
                phase,
                curve,
            ),
        )
    }
    /// Band-limit every breakpoint between two read positions. The positions aren't
    /// wrapped; they are reached at `time` (0..=1 within this step), when the old shape
    /// has the weight `1 - morph` and the new one `morph`.
    #[inline(always)]
    fn cross(&mut self, from: f32, to: f32, time: [f32; 2], morph: [f32; 2], curve: f32) {
        let duration = time[1] - time[0];
        if to == from || duration <= 0. || curve >= 0.999 {
            return;
        }
        // Fast path (~99% of oversampled steps, both forward and backward in PM/PD):
        // stays strictly inside both current segments.
        let s0 = self.segments[0];
        let s1 = self.segments[1];
        let (lo, hi) = if from < to { (from, to) } else { (to, from) };
        if lo >= 0. && hi < 1. {
            if lo >= self.old_edges[s0]
                && hi < self.old_edges[s0 + 1]
                && lo >= self.edges[s1]
                && hi < self.edges[s1 + 1]
            {
                return;
            }
        } else if hi - lo < 1. {
            let turn = lo.floor();
            let lo_w = lo - turn;
            let hi_w = hi - turn;
            if hi_w < 1.
                && lo_w >= self.old_edges[s0]
                && hi_w < self.old_edges[s0 + 1]
                && lo_w >= self.edges[s1]
                && hi_w < self.edges[s1 + 1]
            {
                return;
            }
        }
        self.cross_slow(from, to, time, morph, curve, duration);
    }
    #[inline(never)]
    fn cross_slow(
        &mut self,
        from: f32,
        to: f32,
        time: [f32; 2],
        morph: [f32; 2],
        curve: f32,
        duration: f32,
    ) {
        let n = self.count;
        let span = to - from;
        let inv_span = 1. / span;
        let speed = span / duration;
        // Slopes of the (partly smoothed) segments at their ends.
        let scale = (1. - curve) * speed.abs();
        let up = span > 0.;
        for table in 0..2 {
            let (slopes, edges) = if table == 0 {
                (&self.old_slopes, &self.old_edges)
            } else {
                (&self.slopes, &self.edges)
            };
            let mut turn = from.floor();
            let mut i = Self::locate(edges, n, from - turn, self.segments[table]);
            // Bounded: a step never goes around more than a few times.
            for _ in 0..4 * MAX_POINTS {
                let edge = turn + if up { edges[i + 1] } else { edges[i] };
                if if up { edge > to } else { edge <= to } {
                    break;
                }
                let next = if up {
                    if i + 1 == n {
                        turn += 1.;
                        0
                    } else {
                        i + 1
                    }
                } else if i == 0 {
                    turn -= 1.;
                    n - 1
                } else {
                    i - 1
                };
                let at = (edge - from) * inv_span;
                let weight = morph[0] + (morph[1] - morph[0]) * at;
                let weight = if table == 0 { 1. - weight } else { weight };
                let change = if up {
                    slopes[next] - slopes[i]
                } else {
                    slopes[i] - slopes[next]
                };
                let moment = time[0] + duration * at;
                self.corners
                    .add(change * scale * weight, (1. - moment).clamp(0., 1.));
                i = next;
            }
            self.segments[table] = i;
        }
    }
    /// Fast path for undisplaced ticks (single oscillator, second oscillator, and FM mode).
    #[inline(always)]
    pub(crate) fn tick_plain(
        &mut self,
        frequency: f32,
        inv_sr: f32,
        sr: f32,
        settings: &Settings,
    ) -> OscSample {
        if self.displacement != 0. {
            return self.tick(frequency, sr, settings, Displacement::default());
        }
        let curve = settings.curve;
        let dt = (frequency * inv_sr).clamp(0., 0.45);
        self.corners.step();
        let before = self.phase;
        let ahead = before + dt;
        let mut s0 = self.segments[0];
        let mut s1 = self.segments[1];
        if ahead < 1. {
            if ahead >= self.old_edges[s0 + 1] || ahead >= self.edges[s1 + 1] {
                let n = self.count;
                let emit = dt > 0. && curve < 0.999;
                let inv_dt = if emit { 1. / dt } else { 0. };
                let scale = (1. - curve) * dt;
                while s0 + 1 < n && ahead >= self.old_edges[s0 + 1] {
                    if emit {
                        let edge = self.old_edges[s0 + 1];
                        let at = (edge - before) * inv_dt;
                        let change = self.old_slopes[s0 + 1] - self.old_slopes[s0];
                        self.corners
                            .add(change * scale * (1. - edge), (1. - at).clamp(0., 1.));
                    }
                    s0 += 1;
                }
                while s1 + 1 < n && ahead >= self.edges[s1 + 1] {
                    if emit {
                        let edge = self.edges[s1 + 1];
                        let at = (edge - before) * inv_dt;
                        let change = self.slopes[s1 + 1] - self.slopes[s1];
                        self.corners
                            .add(change * scale * edge, (1. - at).clamp(0., 1.));
                    }
                    s1 += 1;
                }
                self.segments = [s0, s1];
            }
            self.phase = ahead;
            let a = Self::read_fast(
                &self.old_amp_ext,
                &self.old_amp_diff,
                &self.old_edges,
                &self.old_inv_widths,
                s0,
                ahead,
                curve,
            );
            let b = Self::read_fast(
                &self.amp_ext,
                &self.amp_diff,
                &self.edges,
                &self.inv_widths,
                s1,
                ahead,
                curve,
            );
            let mut value = a + (b - a) * ahead;
            let mean = self.old_mean + (self.mean - self.old_mean) * ahead;
            let centered = ((value - mean) * 0.5).clamp(-1., 1.);
            if self.glue {
                self.glue = false;
                self.jump = self.last - value;
            }
            if self.jump != 0. {
                value += self.jump;
                self.jump *= 1. - 1. / (0.4 * DECLICK * sr);
                if self.jump.abs() < 1e-6 {
                    self.jump = 0.;
                }
            }
            self.last = value;
            return OscSample {
                audio: self.corners.output(value),
                centered,
                mean,
            };
        }
        self.tick_wrap_plain(frequency, sr, settings, before, dt, ahead, curve)
    }
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn tick_wrap_plain(
        &mut self,
        frequency: f32,
        sr: f32,
        settings: &Settings,
        before: f32,
        dt: f32,
        ahead: f32,
        curve: f32,
    ) -> OscSample {
        let phase = ahead - 1.;
        let moment = (1. - before) / dt;
        self.cross(before, 1., [0., moment], [before, 1.], curve);
        // At phase == 0, edges[0] == 0 so t == 0 and shapes(0, curve) is (old_amp_ext[0], amp_ext[0]).
        let (a, b) = (self.old_amp_ext[0], self.amp_ext[0]);
        let count = settings.points.clamp(3, MAX_POINTS);
        if count != self.count {
            self.resize(count, curve);
        }
        self.evolve(settings, frequency);
        let (c, d) = (self.old_amp_ext[0], self.amp_ext[0]);
        self.segments = [0, 0];
        self.corners
            .add(((d - c) - (b - a)) * dt, (1. - moment).clamp(0., 1.));
        self.cross(0., phase, [moment, 1.], [0., phase], curve);
        self.phase = phase;
        let (a, b) = self.shapes(phase, curve);
        let mut value = a + (b - a) * phase;
        let mean = self.old_mean + (self.mean - self.old_mean) * phase;
        let centered = ((value - mean) * 0.5).clamp(-1., 1.);
        if self.glue {
            self.glue = false;
            self.jump = self.last - value;
        }
        if self.jump != 0. {
            value += self.jump;
            self.jump *= 1. - 1. / (0.4 * DECLICK * sr);
            if self.jump.abs() < 1e-6 {
                self.jump = 0.;
            }
        }
        self.last = value;
        OscSample {
            audio: self.corners.output(value),
            centered,
            mean,
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Render `out.len()` oversampled ticks at constant `frequency` (undisplaced), keeping
    /// current segment parameters and `corners` in registers and vectorizing 4-tick runs.
    #[inline]
    pub(crate) fn render_const_freq(
        &mut self,
        frequency: f32,
        inv_sr: f32,
        sr: f32,
        settings: &Settings,
        out_audio: &mut [f32],
        mut out_centered: Option<&mut [f32]>,
        mut out_mean: Option<&mut [f32]>,
        groups: Groups,
    ) {
        let len = out_audio.len();
        if self.displacement != 0. || self.glue || self.jump != 0. {
            for k in 0..len {
                let s = self.tick_plain(frequency, inv_sr, sr, settings);
                out_audio[k] = s.audio;
                if let Some(ref mut c) = out_centered {
                    c[k] = s.centered;
                }
                if let Some(ref mut means) = out_mean {
                    means[k] = s.mean;
                }
            }
            return;
        }
        let dt = (frequency * inv_sr).clamp(0., 0.45);
        let curve = settings.curve;
        let c1m = 1. - curve;
        let c3 = 3. * curve;
        let c2 = -2. * curve;
        let mut phase = self.phase;
        let mut s0 = self.segments[0];
        let mut s1 = self.segments[1];
        let mut c0 = self.corners.0[0];
        let mut c1 = self.corners.0[1];
        let mut c2_reg = self.corners.0[2];
        let mut c3_reg = self.corners.0[3];
        let mut last = self.last;

        let mut oe0 = self.old_edges[s0];
        let mut oe_next = self.old_edges[s0 + 1];
        let mut oiw0 = self.old_inv_widths[s0];
        let mut oa0 = self.old_amp_ext[s0];
        let mut od0 = self.old_amp_diff[s0];

        let mut e1 = self.edges[s1];
        let mut e_next = self.edges[s1 + 1];
        let mut iw1 = self.inv_widths[s1];
        let mut a1 = self.amp_ext[s1];
        let mut d1 = self.amp_diff[s1];

        let mut old_mean = self.old_mean;
        let mut mean_diff = self.mean - old_mean;
        let mut limit = oe_next.min(e_next);
        let dt4 = 4. * dt;

        let mut k = 0;
        while k < len {
            if phase + dt4 < limit && k + 4 <= len && groups.start(k) {
                let p0 = phase + dt;
                let p1 = p0 + dt;
                let p2 = p1 + dt;
                let p3 = p2 + dt;
                let ps = [p0, p1, p2, p3];
                let p = Four::new(ps);
                let bend = |t: Four| {
                    let t2 = Four::all(c3) + Four::all(c2) * t;
                    t * (Four::all(c1m) + t * t2)
                };
                let t0 = bend((p - Four::all(oe0)) * Four::all(oiw0));
                let a = Four::all(oa0) + Four::all(od0) * t0;
                let t1 = bend((p - Four::all(e1)) * Four::all(iw1));
                let b = Four::all(a1) + Four::all(d1) * t1;
                let vals = (a + (b - a) * p).array();
                if let Some(ref mut cbuf) = out_centered {
                    for j in 0..4 {
                        let m = old_mean + mean_diff * ps[j];
                        cbuf[k + j] = ((vals[j] - m) * 0.5).clamp(-1., 1.);
                    }
                }
                if let Some(ref mut means) = out_mean {
                    for j in 0..4 {
                        means[k + j] = old_mean + mean_diff * ps[j];
                    }
                }
                out_audio[k] = c1;
                out_audio[k + 1] = c2_reg;
                out_audio[k + 2] = c3_reg + vals[0];
                out_audio[k + 3] = vals[1];
                c0 = vals[1];
                c1 = vals[2];
                c2_reg = vals[3];
                c3_reg = 0.;
                last = vals[3];
                phase = p3;
                k += 4;
                continue;
            }
            let ahead = phase + dt;
            if ahead < limit {
                let t0 = (ahead - oe0) * oiw0;
                let t0 = t0 * (c1m + t0 * (c3 + c2 * t0));
                let a = oa0 + od0 * t0;
                let t1 = (ahead - e1) * iw1;
                let t1 = t1 * (c1m + t1 * (c3 + c2 * t1));
                let b = a1 + d1 * t1;
                let val = a + (b - a) * ahead;
                if let Some(ref mut cbuf) = out_centered {
                    let m = old_mean + mean_diff * ahead;
                    cbuf[k] = ((val - m) * 0.5).clamp(-1., 1.);
                }
                if let Some(ref mut means) = out_mean {
                    means[k] = old_mean + mean_diff * ahead;
                }
                out_audio[k] = c1;
                c0 = c1;
                c1 = c2_reg;
                c2_reg = c3_reg + val;
                c3_reg = 0.;
                last = val;
                phase = ahead;
                k += 1;
                continue;
            }
            // Segment crossing or cycle wrap: sync registers, handle 1 tick, reload segment.
            self.phase = phase;
            self.segments = [s0, s1];
            self.corners.0 = [c0, c1, c2_reg, c3_reg];
            self.last = last;
            let samp = self.tick_plain(frequency, inv_sr, sr, settings);
            out_audio[k] = samp.audio;
            if let Some(ref mut cbuf) = out_centered {
                cbuf[k] = samp.centered;
            }
            if let Some(ref mut means) = out_mean {
                means[k] = samp.mean;
            }
            phase = self.phase;
            s0 = self.segments[0];
            s1 = self.segments[1];
            c0 = self.corners.0[0];
            c1 = self.corners.0[1];
            c2_reg = self.corners.0[2];
            c3_reg = self.corners.0[3];
            last = self.last;

            oe0 = self.old_edges[s0];
            oe_next = self.old_edges[s0 + 1];
            oiw0 = self.old_inv_widths[s0];
            oa0 = self.old_amp_ext[s0];
            od0 = self.old_amp_diff[s0];

            e1 = self.edges[s1];
            e_next = self.edges[s1 + 1];
            iw1 = self.inv_widths[s1];
            a1 = self.amp_ext[s1];
            d1 = self.amp_diff[s1];

            old_mean = self.old_mean;
            mean_diff = self.mean - old_mean;
            limit = oe_next.min(e_next);
            k += 1;
        }
        self.phase = phase;
        self.segments = [s0, s1];
        self.corners.0 = [c0, c1, c2_reg, c3_reg];
        self.last = last;
    }

    /// Render `out_audio.len()` oversampled ticks with per-tick `frequencies` (undisplaced,
    /// e.g. FM carrier), keeping segment scalars and `corners` in registers across runs.
    #[inline]
    pub(crate) fn render_var_freq(
        &mut self,
        frequencies: &[f32],
        inv_sr: f32,
        sr: f32,
        settings: &Settings,
        out_audio: &mut [f32],
    ) {
        let len = out_audio.len();
        if self.displacement != 0. || self.glue || self.jump != 0. {
            for k in 0..len {
                out_audio[k] = self.tick_plain(frequencies[k], inv_sr, sr, settings).audio;
            }
            return;
        }
        let curve = settings.curve;
        let c1m = 1. - curve;
        let c3 = 3. * curve;
        let c2 = -2. * curve;
        let mut phase = self.phase;
        let mut s0 = self.segments[0];
        let mut s1 = self.segments[1];
        let mut c0 = self.corners.0[0];
        let mut c1 = self.corners.0[1];
        let mut c2_reg = self.corners.0[2];
        let mut c3_reg = self.corners.0[3];
        let mut last = self.last;

        let mut oe0 = self.old_edges[s0];
        let mut oe_next = self.old_edges[s0 + 1];
        let mut oiw0 = self.old_inv_widths[s0];
        let mut oa0 = self.old_amp_ext[s0];
        let mut od0 = self.old_amp_diff[s0];

        let mut e1 = self.edges[s1];
        let mut e_next = self.edges[s1 + 1];
        let mut iw1 = self.inv_widths[s1];
        let mut a1 = self.amp_ext[s1];
        let mut d1 = self.amp_diff[s1];
        let mut limit = oe_next.min(e_next);

        for k in 0..len {
            let freq = frequencies[k];
            let dt = (freq * inv_sr).clamp(0., 0.45);
            let ahead = phase + dt;
            if ahead < limit {
                let t0 = (ahead - oe0) * oiw0;
                let t0 = t0 * (c1m + t0 * (c3 + c2 * t0));
                let a = oa0 + od0 * t0;
                let t1 = (ahead - e1) * iw1;
                let t1 = t1 * (c1m + t1 * (c3 + c2 * t1));
                let b = a1 + d1 * t1;
                let val = a + (b - a) * ahead;
                out_audio[k] = c1;
                c0 = c1;
                c1 = c2_reg;
                c2_reg = c3_reg + val;
                c3_reg = 0.;
                last = val;
                phase = ahead;
            } else {
                self.phase = phase;
                self.segments = [s0, s1];
                self.corners.0 = [c0, c1, c2_reg, c3_reg];
                self.last = last;
                let samp = self.tick_plain(freq, inv_sr, sr, settings);
                out_audio[k] = samp.audio;
                phase = self.phase;
                s0 = self.segments[0];
                s1 = self.segments[1];
                c0 = self.corners.0[0];
                c1 = self.corners.0[1];
                c2_reg = self.corners.0[2];
                c3_reg = self.corners.0[3];
                last = self.last;

                oe0 = self.old_edges[s0];
                oe_next = self.old_edges[s0 + 1];
                oiw0 = self.old_inv_widths[s0];
                oa0 = self.old_amp_ext[s0];
                od0 = self.old_amp_diff[s0];

                e1 = self.edges[s1];
                e_next = self.edges[s1 + 1];
                iw1 = self.inv_widths[s1];
                a1 = self.amp_ext[s1];
                d1 = self.amp_diff[s1];
                limit = oe_next.min(e_next);
            }
        }
        self.phase = phase;
        self.segments = [s0, s1];
        self.corners.0 = [c0, c1, c2_reg, c3_reg];
        self.last = last;
    }
    /// Advance by one step of `sr` and return the sample there.
    #[inline]
    pub(crate) fn tick(
        &mut self,
        frequency: f32,
        sr: f32,
        settings: &Settings,
        shift: Displacement,
    ) -> OscSample {
        let curve = settings.curve;
        let dt = (frequency / sr).clamp(0., 0.45);
        self.corners.step();
        let before = self.phase;
        let ahead = before + dt;
        let wraps = ahead >= 1.;
        let phase = if wraps { ahead - 1. } else { ahead };
        let from = self.displacement;
        let displacement = if shift.warp == 0. {
            shift.offset
        } else {
            shift.offset + shift.warp * fast_sin_tau(phase) * (1. / TAU)
        };
        if wraps {
            let moment = (1. - before) / dt;
            let there = from + (displacement - from) * moment;
            self.cross(before + from, 1. + there, [0., moment], [before, 1.], curve);
            let position = wrap01(there);
            let (a, b) = self.shapes(position, curve);
            // Point-count automation is applied only at a cycle boundary.
            let count = settings.points.clamp(3, MAX_POINTS);
            if count != self.count {
                self.resize(count, curve);
            }
            self.evolve(settings, frequency);
            let (c, d) = self.shapes(position, curve);
            // The morph changes direction here, also where no breakpoint is crossed.
            self.corners
                .add(((d - c) - (b - a)) * dt, (1. - moment).clamp(0., 1.));
            self.cross(
                there,
                phase + displacement,
                [moment, 1.],
                [0., phase],
                curve,
            );
        } else {
            self.cross(
                before + from,
                phase + displacement,
                [0., 1.],
                [before, phase],
                curve,
            );
        }
        self.phase = phase;
        self.displacement = displacement;
        let position = if displacement == 0. {
            phase
        } else {
            wrap01(phase + displacement)
        };
        let (a, b) = self.shapes(position, curve);
        // Morph through each cycle: the boundary is continuous even while point zero moves.
        // The morph follows the carrier clock, never the displaced read position.
        let mut value = a + (b - a) * phase;
        let mean = self.old_mean + (self.mean - self.old_mean) * phase;
        let centered = ((value - mean) * 0.5).clamp(-1., 1.);
        if self.glue {
            self.glue = false;
            self.jump = self.last - value;
        }
        if self.jump != 0. {
            value += self.jump;
            self.jump *= 1. - 1. / (0.4 * DECLICK * sr);
            if self.jump.abs() < 1e-6 {
                self.jump = 0.;
            }
        }
        self.last = value;
        OscSample {
            audio: self.corners.output(value),
            centered,
            mean,
        }
    }
    /// The wave at any phase, without its mean, as it is right now.
    fn peek(&self, phase: f32, curve: f32) -> f32 {
        let n = self.count;
        let i = Self::locate(&self.edges, n, phase, 0);
        Self::read_fast(
            &self.amp_ext,
            &self.amp_diff,
            &self.edges,
            &self.inv_widths,
            i,
            phase,
            curve,
        ) - self.mean
    }
    /// Hard sync: the cycle starts over `ago` steps (0..=1) before now. The jump is band-limited.
    fn sync(&mut self, ago: f32, dt: f32, curve: f32) {
        let now = self.phase;
        let then = (now - ago * dt).max(0.);
        let eps = 0.02 * dt.max(1e-6);
        let mut at = |phase: f32| {
            let (a, b) = self.shapes(phase, curve);
            a + (b - a) * phase
        };
        let shown = at(now);
        let left = at(then);
        let slope_left = (left - at((then - eps).max(0.))) / 0.02;
        let begun = at(0.);
        let slope_begun = (at(eps) - begun) / 0.02;
        let phase = ago * dt;
        let value = at(phase);
        self.corners.0[2] += value - shown;
        self.corners.add_jump(begun - left, ago);
        self.corners.add(slope_begun - slope_left, ago);
        self.phase = phase;
        self.last = value;
    }
    pub fn sample(&mut self, frequency: f32, sample_rate: f32, settings: &Settings) -> f32 {
        self.tick_plain(frequency, 1. / sample_rate, sample_rate, settings)
            .audio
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
    oscillator: Oscillator,
    second: SecondVoice,
    note: u8,
    channel: u8,
    velocity: f32,
    envelope: f32,
    /// The attack got to the top: from there a held note falls to Sustain.
    decaying: bool,
    /// Sustain, and how far the envelope still is above it. NaN: not known yet.
    above: (f32, f32),
    held: bool,
    sustained: bool,
    active: bool,
    age: u64,
    pan: f32,
    frequency: f32,
    target_frequency: f32,
    glide_ratio: f32,
    glide_remaining: u32,
    pan_place: f32,
    pan_width: f32,
    pan_gains: [f32; 2],
    vel_mut_key: f32,
    vel_mut_push: f32,
    /// This note's own LFO, envelope and walk, and what `render_modulated` keeps.
    mods: Mods,
    pressure: f32,
    link: (f32, Interaction, Option<Link>),
    /// Tone's two filters for this note. NaN: not running.
    low: [f32; 2],
    gains: [f32; 2],
}
/// Where `render_const_freq` may take four steps at once. Right before a breakpoint this can
/// decide whether the breakpoint falls into one step or the next.
#[derive(Clone, Copy)]
pub(crate) enum Groups {
    Any,
    /// Only the four of one output sample, as if they were rendered one sample at a time. The
    /// block starts this many steps into the voice's own.
    Whole(usize),
}
impl Groups {
    #[inline(always)]
    fn start(self, k: usize) -> bool {
        match self {
            Self::Any => true,
            Self::Whole(from) => (from + k).is_multiple_of(OVERSAMPLING),
        }
    }
    fn from(self, k: usize) -> Self {
        match self {
            Self::Any => Self::Any,
            Self::Whole(from) => Self::Whole(from + k),
        }
    }
}
/// The softest notes keep about a third of the heights.
#[inline(always)]
fn ceiling(velocity: f32, s: &Settings) -> f32 {
    1. - 0.7 * s.velocity_squeeze * (1. - velocity.min(1.))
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
            oscillator: Oscillator::new(seed),
            second: SecondVoice::new(seed),
            note: 60,
            channel: 0,
            velocity: 0.,
            envelope: 0.,
            decaying: false,
            above: (f32::NAN, 0.),
            held: false,
            sustained: false,
            active: false,
            age: 0,
            pan: 0.5,
            frequency: 261.6256,
            target_frequency: 261.6256,
            glide_ratio: 1.,
            glide_remaining: 0,
            pan_place: -1.,
            pan_width: -1.,
            pan_gains: [0.24 * std::f32::consts::FRAC_1_SQRT_2; 2],
            vel_mut_key: f32::NAN,
            vel_mut_push: 1.,
            mods: Mods::new(seed),
            pressure: 0.,
            link: (0., Interaction::Fm, None),
            low: [f32::NAN; 2],
            gains: [0.; 2],
        }
    }
    fn start(&mut self, channel: u8, note: u8, velocity: f32, age: u64, legato: bool) {
        self.restart = self.active && !legato;
        self.new_onset = !legato;
        if !legato {
            self.decaying = false;
            self.mods.start(!self.active);
            self.pressure = 0.;
        }
        // The pan follows the note in poly; the caller centers it in mono.
        self.pan = 0.15 + (note as f32 * 0.618034).fract() * 0.7;
        if !self.active {
            self.envelope = 0.;
            self.level = velocity;
            self.place = self.pan;
            self.fade = 1.;
            self.fading = false;
            self.low = [f32::NAN; 2];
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
    /// Start over from a shape: within a cycle if the voice sounds, else at once.
    fn restart_shape(&mut self, shape: Shape, points: usize, seed: u64) {
        let seeds = [seed, seed ^ 0x71D629A38BEF405D];
        for (oscillator, seed) in [&mut self.oscillator, &mut self.second.oscillator]
            .into_iter()
            .zip(seeds)
        {
            if self.active {
                oscillator.pending = Some((shape, seed));
            } else {
                oscillator.initialize(points, shape, seed);
            }
        }
    }
    /// Put the voice where it belongs at once, unless it is already sounding elsewhere.
    fn center(&mut self) {
        self.pan = 0.5;
        if self.envelope == 0. {
            self.place = 0.5;
        }
    }
    /// Scale the walks of `s` by how hard the note was played, then let the mod wheel take
    /// them towards their maximum.
    #[inline]
    fn mutate(&mut self, s: &mut Settings, wheel: f32) {
        let arg = s.velocity_mutation * (2. * self.velocity - 1.);
        if arg != self.vel_mut_key {
            self.vel_mut_key = arg;
            self.vel_mut_push = 4f32.powf(arg);
        }
        let push = self.vel_mut_push;
        let lift = s.wheel_mutation * wheel;
        for amount in [&mut s.amplitude, &mut s.time] {
            let scaled = *amount * push;
            *amount = scaled + (1. - scaled).max(0.) * lift;
        }
    }
    #[inline]
    fn pan_gains_for(&mut self, width: f32) -> [f32; 2] {
        if self.place != self.pan_place || width != self.pan_width {
            self.pan_place = self.place;
            self.pan_width = width;
            let pan = (0.5 + (self.place - 0.5) * width) * FRAC_PI_2;
            let (s, c) = pan.sin_cos();
            self.pan_gains = [c * 0.24, s * 0.24];
        }
        self.pan_gains
    }
    /// One sample of a held note's envelope. Below Sustain it climbs as fast as in the attack:
    /// when a pedal catches a note, or when you turn Sustain up.
    #[inline]
    fn hold(&mut self, attack_step: f32, sustain: f32, decay_mul: f32) {
        if !self.decaying {
            self.envelope = (self.envelope + attack_step).min(1.);
            self.decaying = self.envelope == 1.;
            self.above.0 = f32::NAN;
        } else if self.envelope < sustain {
            self.envelope = (self.envelope + attack_step).min(sustain);
        } else if self.envelope > sustain {
            // What is left to fall is kept apart: near the end its steps are too small to
            // take from the envelope itself, which would hang above Sustain.
            if self.above.0 != sustain {
                self.above = (sustain, self.envelope - sustain);
            }
            self.above.1 *= decay_mul;
            self.envelope = if self.above.1 < 0.00001 {
                sustain
            } else {
                sustain + self.above.1
            };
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
    /// One output sample, as oversampled steps.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn sample(
        &mut self,
        sr: f32,
        s: &Settings,
        second_base: Option<&Settings>,
        pitch: f32,
        wheel: f32,
        falls: Falls,
        link: Option<&Link>,
    ) -> [f32; OVERSAMPLING] {
        if !self.step(sr, s, falls, link.is_some()) {
            return [0.; OVERSAMPLING];
        }
        let hz = self.frequency * pitch;
        self.oscillator.ceiling = ceiling(self.velocity, s);
        let mutates = wheel > 0. || s.velocity_mutation > 0.;
        let mut first_buf;
        let first: &Settings = if mutates {
            first_buf = *s;
            self.mutate(&mut first_buf, wheel);
            &first_buf
        } else {
            s
        };
        let out = if let Some(link) = link {
            let mut second_buf;
            let second: &Settings = if mutates {
                second_buf = *second_base.unwrap();
                self.mutate(&mut second_buf, wheel);
                &second_buf
            } else {
                second_base.unwrap()
            };
            self.second
                .sample(&mut self.oscillator, hz, sr, first, second, link)
        } else {
            self.second.clear(&mut self.oscillator);
            let osr = sr * OVERSAMPLING as f32;
            let mut out = [0.; OVERSAMPLING];
            let ceiling = self.oscillator.ceiling;
            self.oscillator
                .render_plain(hz, osr, |_| (first, ceiling), &mut out);
            out
        };
        let gain = self.envelope * self.level * self.fade;
        out.map(|x| x * gain)
    }
    /// The start of one output sample: restart, level, envelope and glide. False once the voice
    /// has ended.
    #[inline]
    fn step(&mut self, sr: f32, s: &Settings, falls: Falls, linked: bool) -> bool {
        if !self.active {
            return false;
        }
        if self.fading {
            self.fade -= 1. / (DECLICK * sr);
            if self.fade <= 0. {
                self.active = false;
                return false;
            }
        }
        self.advance_level(sr, s.attack);
        if self.new_onset && s.retrigger {
            self.oscillator
                .restart(s.seed, self.note, s.points, s.shape, self.restart);
            self.oscillator.seed_setting = s.seed;
        }
        if linked {
            if self.new_onset && !self.restart {
                self.second.clear(&mut self.oscillator);
            }
            let second = &s.interact.second;
            if self.new_onset && s.retrigger {
                self.second.oscillator.restart(
                    // Not the walk of the first oscillator again.
                    s.seed ^ 0x5bd1_e995,
                    self.note,
                    second.points,
                    s.shape,
                    self.restart,
                );
                self.second.oscillator.seed_setting = s.seed;
            }
        }
        self.restart = false;
        self.new_onset = false;
        if self.held || self.sustained {
            self.hold(1. / (s.attack.max(0.002) * sr), s.sustain, falls.decay);
        } else {
            self.envelope *= falls.release;
            self.above.0 = f32::NAN;
            if self.envelope < 0.00001 {
                self.envelope = 0.;
                self.active = false;
                return false;
            }
        }
        self.advance_pitch();
        true
    }
    /// Both oscillators for a whole block. In most modes they are left for `play_waiting`.
    #[allow(clippy::too_many_arguments)]
    fn play_two(
        &mut self,
        sr: f32,
        hz: f32,
        first: &Settings,
        second: &Settings,
        link: &Link,
        groups: Groups,
        take: &mut Take,
    ) {
        let oscillator = &mut self.oscillator;
        if self.second.can_wait(oscillator, link) {
            take.waiting = Some(([*first, *second], hz, *link));
            return;
        }
        let audio = &mut take.audio[..take.frames * OVERSAMPLING];
        self.second
            .render(oscillator, hz, sr, first, second, link, audio, groups);
    }
    /// The oscillators of `render_moving` where the pitch stands still, and with two of them
    /// everything that they play by.
    #[allow(clippy::too_many_arguments)]
    fn play_moving(
        &mut self,
        sr: f32,
        settings: &[Settings],
        seconds: &[Settings],
        link: &Option<Link>,
        hz: f32,
        wheel: f32,
        take: &mut Take,
    ) {
        let audio = &mut take.audio[..take.frames * OVERSAMPLING];
        if let Some(link) = link {
            let [mut first, mut second] = [settings[0], seconds[0]];
            self.oscillator.ceiling = ceiling(self.velocity, &first);
            if wheel > 0. || first.velocity_mutation > 0. {
                self.mutate(&mut first, wheel);
                self.mutate(&mut second, wheel);
            }
            self.play_two(sr, hz, &first, &second, link, Groups::Whole(0), take);
            return;
        }
        self.second.clear(&mut self.oscillator);
        let osr = sr * OVERSAMPLING as f32;
        let velocity = self.velocity;
        if wheel > 0. || settings.iter().any(|s| s.velocity_mutation > 0.) {
            let mut mutated = [Settings::default(); BLOCK];
            for (mutated, s) in mutated.iter_mut().zip(settings) {
                *mutated = *s;
                if wheel > 0. || s.velocity_mutation > 0. {
                    self.mutate(mutated, wheel);
                }
            }
            let at = |f: usize| (&mutated[f], ceiling(velocity, &settings[f]));
            self.oscillator.render_plain(hz, osr, at, audio);
        } else {
            let at = |f: usize| (&settings[f], ceiling(velocity, &settings[f]));
            self.oscillator.render_plain(hz, osr, at, audio);
        }
    }
    /// `sample` for a block in which knobs move: frame by frame of its own `settings`. Returns in
    /// how many frames the voice was there.
    #[allow(clippy::too_many_arguments)]
    fn render_moving(
        &mut self,
        sr: f32,
        settings: &[Settings],
        seconds: &[Settings],
        links: &[Option<Link>],
        as_one: bool,
        pitch: f32,
        wheel: f32,
        falls: Falls,
        slide: f32,
        is_drone: bool,
        take: &mut Take,
    ) -> usize {
        take.waiting = None;
        let place = |v: &mut Self, width: f32| {
            if is_drone {
                return [0.707; 2];
            }
            if v.place != v.pan {
                v.place += (v.pan - v.place) * slide;
                if (v.pan - v.place).abs() < 1e-6 {
                    v.place = v.pan;
                }
            }
            v.pan_gains_for(width)
        };
        let len = settings.len();
        let plain = seconds.is_empty();
        if self.glide_remaining == 0 && (plain || as_one) {
            // First how loud every frame is, then the oscillators in one go.
            take.frames = 0;
            // A held note that has come to rest: `step` would do nothing.
            let steady = !self.fading
                && !self.new_onset
                && self.level == self.velocity
                && (self.held || self.sustained)
                && self.decaying
                && self.envelope == settings[0].sustain;
            self.restart &= !steady;
            for (f, s) in settings.iter().enumerate() {
                if !steady && !self.step(sr, s, falls, !plain) {
                    break;
                }
                take.loud[f] = self.envelope * self.level * self.fade;
                take.gains[f] = place(self, s.width);
                take.frames += 1;
            }
            let hz = self.frequency * pitch;
            self.play_moving(sr, settings, seconds, &links[0], hz, wheel, take);
            return len.min(take.frames + 1);
        }
        take.frames = len;
        for (f, s) in settings.iter().enumerate() {
            if !self.active {
                take.frames = f;
                break;
            }
            let link = links[f].as_ref();
            let x = self.sample(sr, s, seconds.get(f), pitch, wheel, falls, link);
            take.audio[f * OVERSAMPLING..][..OVERSAMPLING].copy_from_slice(&x);
            take.loud[f] = 1.;
            take.gains[f] = place(self, s.width);
        }
        take.frames
    }

    /// Render `len <= BLOCK` base-rate frames of this voice in one go, keeping it hot in L1 cache
    /// and eliminating per-sample `Settings` copies.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn render_block(
        &mut self,
        sr: f32,
        len: usize,
        s: &Settings,
        second_base: Option<&Settings>,
        pitch: f32,
        wheel: f32,
        falls: Falls,
        slide: f32,
        link: Option<&Link>,
        fixed_pan: Option<[f32; 2]>,
        take: &mut Take,
    ) {
        take.waiting = None;
        if !self.active {
            take.frames = 0;
            return;
        }
        self.oscillator.ceiling = 1. - 0.7 * s.velocity_squeeze * (1. - self.velocity.min(1.));
        let mutates = wheel > 0. || s.velocity_mutation > 0.;
        let mut first_buf;
        let first: &Settings = if mutates {
            first_buf = *s;
            self.mutate(&mut first_buf, wheel);
            &first_buf
        } else {
            s
        };
        let mut second_buf;
        let second: Option<&Settings> = if link.is_some() {
            if mutates {
                second_buf = *second_base.unwrap();
                self.mutate(&mut second_buf, wheel);
                Some(&second_buf)
            } else {
                second_base
            }
        } else {
            self.second.clear(&mut self.oscillator);
            None
        };
        let osr = sr * OVERSAMPLING as f32;
        let inv_osr = 1. / osr;
        // First how loud every frame is, then the oscillators in one go.
        let gains = &mut take.gains;
        let steady = !self.fading
            && !self.new_onset
            && self.level == self.velocity
            && self.glide_remaining == 0
            && (fixed_pan.is_some() || self.place == self.pan)
            && (self.held || self.sustained)
            && self.decaying
            && self.envelope == s.sustain;
        let mut frames = len;
        let gliding = self.glide_remaining > 0;
        let mut pitches = [0f32; BLOCK];
        if steady {
            let gain = self.envelope * self.level;
            let place = fixed_pan.unwrap_or_else(|| self.pan_gains_for(s.width));
            gains[..len].fill(place.map(|place| gain * place));
        } else {
            let fade_step = 1. / (DECLICK * sr);
            let attack_step = 1. / (s.attack.max(0.002) * sr);
            for f in 0..len {
                if self.fading {
                    self.fade -= fade_step;
                    if self.fade <= 0. {
                        self.active = false;
                        frames = f;
                        break;
                    }
                }
                self.advance_level(sr, s.attack);
                if self.new_onset && s.retrigger {
                    self.oscillator
                        .restart(s.seed, self.note, s.points, s.shape, self.restart);
                    self.oscillator.seed_setting = s.seed;
                }
                if link.is_some() {
                    if self.new_onset && !self.restart {
                        self.second.clear(&mut self.oscillator);
                    }
                    if self.new_onset && s.retrigger {
                        self.second.oscillator.restart(
                            s.seed ^ 0x5bd1_e995,
                            self.note,
                            s.interact.second.points,
                            s.shape,
                            self.restart,
                        );
                        self.second.oscillator.seed_setting = s.seed;
                    }
                }
                self.restart = false;
                self.new_onset = false;
                if self.held || self.sustained {
                    self.hold(attack_step, s.sustain, falls.decay);
                } else {
                    self.envelope *= falls.release;
                    self.above.0 = f32::NAN;
                    if self.envelope < 0.00001 {
                        self.envelope = 0.;
                        self.active = false;
                        frames = f;
                        break;
                    }
                }
                self.advance_pitch();
                pitches[f] = self.frequency * pitch;
                let gain = self.envelope * self.level * self.fade;
                let place = fixed_pan.unwrap_or_else(|| {
                    if self.place != self.pan {
                        self.place += (self.pan - self.place) * slide;
                        if (self.pan - self.place).abs() < 1e-6 {
                            self.place = self.pan;
                        }
                    }
                    self.pan_gains_for(s.width)
                });
                gains[f] = place.map(|place| gain * place);
            }
        }
        take.frames = frames;
        let audio = &mut take.audio[..frames * OVERSAMPLING];
        if gliding {
            for (out, &hz) in audio.chunks_exact_mut(OVERSAMPLING).zip(&pitches) {
                if let Some(link) = link {
                    let second = second.unwrap();
                    out.copy_from_slice(&self.second.sample(
                        &mut self.oscillator,
                        hz,
                        sr,
                        first,
                        second,
                        link,
                    ));
                } else {
                    for x in out {
                        *x = self.oscillator.tick_plain(hz, inv_osr, osr, first).audio;
                    }
                }
            }
        } else {
            let hz = self.frequency * pitch;
            if let Some(link) = link {
                let second = second.unwrap();
                self.play_two(sr, hz, first, second, link, Groups::Any, take);
            } else {
                self.oscillator.render_const_freq(
                    hz,
                    inv_osr,
                    osr,
                    first,
                    audio,
                    None,
                    None,
                    Groups::Any,
                );
            }
        }
    }
}
/// What a voice renders in one block, on its way to the bus.
struct Take {
    audio: [f32; BLOCK * OVERSAMPLING],
    frames: usize,
    /// Left and right, by frame.
    gains: [[f32; 2]; BLOCK],
    /// Only while knobs move: the level, which `sample` multiplies in first.
    loud: [f32; BLOCK],
    /// Two oscillators that haven't played yet: with which settings, frequency and link.
    waiting: Option<([Settings; 2], f32, Link)>,
}
impl Take {
    const NEW: Self = Self {
        audio: [0.; BLOCK * OVERSAMPLING],
        frames: 0,
        gains: [[0.; 2]; BLOCK],
        loud: [0.; BLOCK],
        waiting: None,
    };
    /// After `Voice::render_block`.
    fn add(&self, bus: &mut [[f32; BLOCK * OVERSAMPLING]; 2]) {
        let [left, right] = bus;
        for (((audio, left), right), [g0, g1]) in self.audio[..self.frames * OVERSAMPLING]
            .chunks_exact(OVERSAMPLING)
            .zip(left.chunks_exact_mut(OVERSAMPLING))
            .zip(right.chunks_exact_mut(OVERSAMPLING))
            .zip(&self.gains)
        {
            for k in 0..OVERSAMPLING {
                left[k] += audio[k] * g0;
                right[k] += audio[k] * g1;
            }
        }
    }
    /// After `Voice::render_moving`: multiplied in the order of `Engine::sample`.
    fn add_moving(&self, is_drone: bool, bus: &mut [[f32; BLOCK * OVERSAMPLING]; 2]) {
        let audio = self.audio[..self.frames * OVERSAMPLING].chunks_exact(OVERSAMPLING);
        for (f, ((audio, loud), gains)) in audio.zip(&self.loud).zip(&self.gains).enumerate() {
            let x = Four::of(audio) * Four::all(*loud);
            let x = if is_drone { x * Four::all(0.24) } else { x };
            for (bus, gain) in bus.iter_mut().zip(gains) {
                let bus = &mut bus[f * OVERSAMPLING..][..OVERSAMPLING];
                bus.copy_from_slice(&(Four::of(bus) + x * Four::all(*gain)).array());
            }
        }
    }
}
/// The notes that wait, several at once: in one note every step waits for the last.
fn play_waiting<'a>(
    sr: f32,
    groups: Groups,
    group: impl Iterator<Item = (&'a mut Voice, &'a mut Take)>,
) {
    let pairs = group.filter_map(|(v, take)| {
        let ([first, second], hz, link) = take.waiting.as_ref()?;
        let out = &mut take.audio[..take.frames * OVERSAMPLING];
        Some(
            v.second
                .pair(&mut v.oscillator, *hz, [first, second], link, out),
        )
    });
    interact::play_together(sr, groups, pairs);
}
/// One note on its way from `Voice::render_modulated` to the buses.
struct Note {
    take: Take,
    /// In the left half.
    sound: [[f32; BLOCK * OVERSAMPLING]; 2],
    /// The gains left and right at the start and at the end.
    from: [f32; 2],
    to: [f32; 2],
    /// Of its own Tone.
    coefficient: f32,
}
impl Note {
    const NEW: Self = Self {
        take: Take::NEW,
        sound: [[0.; BLOCK * OVERSAMPLING]; 2],
        from: [0.; 2],
        to: [0.; 2],
        coefficient: 0.,
    };
    fn add(&self, total: usize, bus: &mut [[f32; BLOCK * OVERSAMPLING]; 2]) {
        for (c, bus) in bus.iter_mut().enumerate() {
            let step = (self.to[c] - self.from[c]) / total as f32;
            let own = &self.sound[0][..total];
            for ((bus, x), count) in bus.iter_mut().zip(own).zip(&COUNT) {
                *bus += x * (self.from[c] + step * count);
            }
        }
    }
    /// The own Tone of several notes, side by side: every step of a filter waits for its last.
    fn tones(notes: &mut [Self; NOTES], lows: &mut [[f32; 2]; NOTES], total: usize) {
        let keep: [f32; NOTES] = std::array::from_fn(|n| 1. - notes[n].coefficient);
        // Exactly what is left of 1, so a steady level stays where it is.
        let coefficient = keep.map(|keep| 1. - keep);
        let (keep, coefficient) = (Four::new(keep), Four::new(coefficient));
        let mut one = Four::new(lows.map(|low| low[0]));
        let mut two = Four::new(lows.map(|low| low[1]));
        for t in 0..total {
            let x = Four::new(std::array::from_fn(|n| notes[n].sound[0][t]));
            one = one * keep + coefficient * x;
            two = two * keep + coefficient * one;
            for (note, x) in notes.iter_mut().zip(two.array()) {
                note.sound[0][t] = x;
            }
        }
        let (one, two) = (one.array(), two.array());
        *lows = std::array::from_fn(|n| [one[n], two[n]]);
    }
}
/// How many notes play side by side where that is faster.
const NOTES: usize = 4;
/// 1, 2, 3...
const COUNT: [f32; BLOCK * OVERSAMPLING] = {
    let mut count = [0.; BLOCK * OVERSAMPLING];
    let mut k = 0;
    while k < count.len() {
        count[k] = (k + 1) as f32;
        k += 1;
    }
    count
};
impl Voice {
    /// Go on with the sources by `dt` seconds.
    fn move_sources(
        &mut self,
        m: &Modulation,
        clock: &Clock,
        dt: f32,
        wheels: &[Glider; 16],
        pressures: &[f32; 16],
    ) {
        let channel = self.channel as usize;
        let key = ((self.frequency / 261.6256).log2() / 4.).clamp(-1., 1.);
        let played = [
            self.velocity,
            wheels[channel].value,
            key,
            self.pressure.max(pressures[channel]),
        ];
        let held = self.held || self.sustained;
        self.mods.advance(m, clock, dt, held, played);
    }
    /// `render_block` with the routes of `m`, for a few samples in which they stand still.
    /// The note goes to `buses[0]`, and to `buses[1]` through Tone filters of its own.
    #[allow(clippy::too_many_arguments)]
    fn render_modulated(
        &mut self,
        sr: f32,
        len: usize,
        s: &Settings,
        m: &Modulation,
        moved: &Moved,
        pitch: f32,
        wheel: f32,
        falls: Falls,
        own_tone: bool,
        middle: Option<[f32; 2]>,
        note: &mut Note,
    ) {
        let mut s = *s;
        let level = self.mods.apply(m, moved, &mut s);
        let pitch = pitch * self.mods.pitch(m, moved);
        self.oscillator.keep_level = moved[Target::Points as usize];
        if self.link.0 != s.interact.amount || self.link.1 != s.interact.mode {
            self.link = (
                s.interact.amount,
                s.interact.mode,
                Link::new(&s.interact, sr),
            );
        }
        let link = self.link.2;
        let second_base = link.map(|_| {
            let mut second = s;
            s.interact.second.apply(&mut second);
            second
        });
        let slide = 1. / (DECLICK * sr);
        self.place += (self.pan - self.place) * (1. - (1. - slide).powi(len as i32));
        if (self.pan - self.place).abs() < 1e-6 {
            self.place = self.pan;
        }
        let to = middle
            .unwrap_or_else(|| self.pan_gains_for(s.width))
            .map(|gain| gain * level);
        let from = if self.new_onset && !self.restart {
            to
        } else {
            self.gains
        };
        self.gains = to;
        (note.from, note.to) = (from, to);
        self.render_block(
            sr,
            len,
            &s,
            second_base.as_ref(),
            pitch,
            wheel,
            falls,
            slide,
            link.as_ref(),
            Some([1., 0.]),
            &mut note.take,
        );
        if own_tone {
            note.coefficient =
                1. - (-TAU * s.tone.clamp(80., sr * 0.45) / (sr * OVERSAMPLING as f32)).exp();
        } else {
            self.low = [f32::NAN; 2];
        }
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
/// A controller value that follows its target over a few milliseconds.
#[derive(Clone, Copy, Default)]
struct Glider {
    value: f32,
    target: f32,
}
impl Glider {
    fn advance(&mut self, coefficient: f32) {
        self.value += (self.target - self.value) * coefficient;
        if (self.target - self.value).abs() < 1e-4 {
            self.value = self.target;
        }
    }
}
/// Pitch bend of one channel. The wheel position stays apart from the range, so changing
/// the range moves a held bend too.
#[derive(Clone, Copy)]
struct Bend {
    position: f32,
    semitones: Glider,
    ratio: f32,
}
impl Default for Bend {
    fn default() -> Self {
        Self {
            position: 0.,
            semitones: Glider::default(),
            ratio: 1.,
        }
    }
}
impl Bend {
    fn advance(&mut self, range: f32, coefficient: f32) {
        self.semitones.target = self.position * range;
        if self.semitones.value != self.semitones.target {
            self.semitones.advance(coefficient);
            self.ratio = 2f32.powf(self.semitones.value / 12.);
        }
    }
}
/// What the envelope is multiplied by on every sample while it falls.
#[derive(Clone, Copy)]
struct Falls {
    decay: f32,
    release: f32,
}
impl Falls {
    const NONE: Self = Self {
        decay: 1.,
        release: 1.,
    };
}
/// All voices, by the seeds of their walks. Built one by one, never all on the stack.
fn voices(seed: impl Fn(u64) -> u64) -> Box<[Voice]> {
    (0..VOICES as u64).map(|i| Voice::new(seed(i))).collect()
}
pub struct Engine {
    /// Boxed: together they are larger than the stack a host may give the thread it loads on.
    voices: Box<[Voice]>,
    /// Stolen voices, fading out while the new notes attack.
    /// Room to work in, for as many notes as play side by side.
    takes: Box<[Take; NOTES]>,
    notes: Box<[Note; NOTES]>,
    ghosts: Box<[Voice]>,
    keys: [HeldNote; 16 * 128],
    mono: bool,
    glide: f32,
    drone: Voice,
    pub sample_rate: f32,
    age: u64,
    sustain: [bool; 16],
    bends: [Bend; 16],
    wheels: [Glider; 16],
    pressures: [f32; 16],
    decimator: Decimator,
    lowpass: [f32; 2],
    lowpass2: [f32; 2],
    dc_x: [f32; 2],
    dc_y: [f32; 2],
    dc_coeff: f32,
    tone_coeff: f32,
    last_tone: f32,
    last_transpose: f32,
    pitch_ratio: f32,
    last_falls: [f32; 2],
    falls: Falls,
    last_interact_amount: f32,
    last_interact_mode: Interaction,
    cached_link: Option<Link>,
    idle_samples: u32,
    drone_on: bool,
    /// Resets so far, the seed of the random shapes.
    resets: u64,
    /// The newest note's sources, which go on when it is over; and slower, for the effects.
    lead: Mods,
    shared: [f32; SOURCES],
    /// For how many samples every note has had its own Tone filters (0: they share Tone), and
    /// what these notes go through instead.
    split: u32,
    own_decimator: Decimator,
    own_dc: ([f32; 2], [f32; 2]),
    modulated: bool,
    pub peak: f32,
}
impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: voices(|i| 0x123456789abc + i * 7777),
            takes: Box::new([Take::NEW; NOTES]),
            notes: Box::new([Note::NEW; NOTES]),
            ghosts: voices(|i| 1 + i),
            keys: [HeldNote::default(); 16 * 128],
            mono: false,
            glide: 0.,
            drone: Voice::new(0xFEDCBA987654),
            sample_rate,
            age: 0,
            sustain: [false; 16],
            bends: [Bend::default(); 16],
            wheels: [Glider::default(); 16],
            pressures: [0.; 16],
            decimator: Decimator::new(),
            lowpass: [0.; 2],
            lowpass2: [0.; 2],
            dc_x: [0.; 2],
            dc_y: [0.; 2],
            dc_coeff: (-TAU * DC_CUTOFF / sample_rate).exp(),
            tone_coeff: 0.,
            last_tone: -1.,
            last_transpose: 0.,
            pitch_ratio: 1.,
            last_falls: [-1.; 2],
            falls: Falls::NONE,
            last_interact_amount: -1.,
            last_interact_mode: Interaction::Fm,
            cached_link: None,
            idle_samples: 0,
            drone_on: false,
            resets: 0,
            lead: Mods::new(3),
            shared: [0.; SOURCES],
            split: 0,
            own_decimator: Decimator::new(),
            own_dc: ([0.; 2], [0.; 2]),
            modulated: false,
            peak: 0.,
        }
    }
    /// Clear transport state without allocating on the audio thread.
    pub fn reset(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
            v.envelope = 0.;
            v.held = false;
            v.sustained = false;
        }
        for v in self.ghosts.iter_mut() {
            v.active = false;
        }
        self.drone.active = false;
        self.drone.envelope = 0.;
        self.drone.held = false;
        self.drone_on = false;
        self.keys.fill(HeldNote::default());
        self.sustain.fill(false);
        self.bends.fill(Bend::default());
        self.wheels.fill(Glider::default());
        self.pressures.fill(0.);
        self.lead = Mods::new(3);
        self.shared.fill(0.);
        self.split = 0;
        self.decimator.clear();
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
        for v in self.voices.iter_mut() {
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
        if cc == 1 {
            self.wheels[channel as usize].target = value.clamp(0., 1.);
        } else if cc == 64 {
            self.sustain[channel as usize] = value >= 0.5;
            if value < 0.5 {
                for k in &mut self.keys[channel as usize * 128..(channel as usize + 1) * 128] {
                    k.sustained = false;
                }
                for v in self.voices.iter_mut() {
                    if v.channel == channel {
                        v.sustained = false;
                    }
                }
            }
        } else if cc == 120 || cc == 123 {
            self.sustain[channel as usize] = false;
            self.keys[channel as usize * 128..(channel as usize + 1) * 128]
                .fill(HeldNote::default());
            for v in self.voices.iter_mut() {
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
        for v in self.voices.iter_mut() {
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
            self.bends[channel as usize].position = normalized.clamp(0., 1.) * 2. - 1.;
        }
    }
    /// Aftertouch of a channel, or of one note of it.
    pub fn pressure(&mut self, channel: u8, note: Option<u8>, value: f32) {
        if channel >= 16 {
            return;
        }
        let value = value.clamp(0., 1.);
        let Some(note) = note else {
            self.pressures[channel as usize] = value;
            return;
        };
        for v in self.voices.iter_mut() {
            if v.active && v.note == note && v.channel == channel {
                v.pressure = value;
            }
        }
    }
    pub fn drone(&mut self, on: bool, note: u8) {
        self.drone_tuned(on, 0, note, Some(equal_tempered(note)));
    }
    pub fn drone_tuned(&mut self, on: bool, channel: u8, note: u8, frequency: Option<f32>) {
        let hz = frequency.filter(|hz| valid_frequency(*hz));
        let on = on && channel < 16 && note <= 127 && hz.is_some();
        if on {
            let new_note =
                !self.drone_on || self.drone.note != note || self.drone.channel != channel;
            let glide = if self.drone.active && self.mono {
                self.glide
            } else {
                0.
            };
            if new_note {
                self.drone
                    .start(channel, note, 0.75, 0, self.drone_on && self.mono);
            }
            self.drone.tune(hz.unwrap(), glide, self.sample_rate);
        } else {
            self.drone.held = false;
        }
        self.drone_on = on;
    }
    /// Every voice and the drone start over from `shape`, then evolve from there.
    pub fn restart_shapes(&mut self, shape: Shape, points: usize) {
        self.resets += 1;
        let seed = self.resets.wrapping_mul(0x9e3779b97f4a7c15);
        for v in self.voices.iter_mut().chain([&mut self.drone]) {
            v.restart_shape(shape, points, seed);
        }
    }
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count() + usize::from(self.drone.active)
    }
    /// Where every sounding voice sits before Width (0 left, 1 right) and how loud it is (0..1),
    /// with the drone in the middle, for a picture.
    pub fn display_places(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        let loudness = |v: &Voice| v.envelope * v.level * v.fade;
        self.voices
            .iter()
            .filter(|v| v.active)
            .map(move |v| (v.place, loudness(v)))
            .chain(self.drone.active.then(move || (0.5, loudness(&self.drone))))
    }
    /// Both oscillators of the newest voice, or of the drone, for a picture.
    pub fn display_oscillators(&self) -> [&Oscillator; 2] {
        let voice = self
            .voices
            .iter()
            .filter(|v| v.active)
            .max_by_key(|v| v.age)
            .unwrap_or(&self.drone);
        [&voice.oscillator, &voice.second.oscillator]
    }
    #[inline]
    fn update_cached(&mut self, s: &Settings) {
        if (self.last_tone - s.tone).abs() > 0.1 {
            self.last_tone = s.tone;
            self.tone_coeff =
                1. - (-TAU * s.tone.clamp(80., self.sample_rate * 0.45) / self.sample_rate).exp();
        }
        if self.last_transpose != s.transpose {
            self.last_transpose = s.transpose;
            self.pitch_ratio = 2f32.powf(s.transpose / 12.);
        }
        if self.last_falls != [s.decay, s.release] {
            self.last_falls = [s.decay, s.release];
            let fall = |seconds: f32| (-6.907755 / (seconds.max(0.01) * self.sample_rate)).exp();
            self.falls = Falls {
                decay: fall(s.decay),
                release: fall(s.release),
            };
        }
        if self.last_interact_amount != s.interact.amount
            || self.last_interact_mode != s.interact.mode
        {
            self.last_interact_amount = s.interact.amount;
            self.last_interact_mode = s.interact.mode;
            self.cached_link = Link::new(&s.interact, self.sample_rate);
        }
    }
    /// Render a block of stereo frames in voice-major chunks of up to 32 samples, keeping each
    /// active voice hot in L1 cache. Bit-for-bit equivalent to calling `sample` repeatedly.
    pub fn render_block(&mut self, s: &Settings, out: &mut [[f32; 2]]) {
        let slide = 1. / (DECLICK * self.sample_rate);
        for chunk in out.chunks_mut(BLOCK) {
            let len = chunk.len();
            let any_wheel_gliding = self.wheels.iter().any(|w| w.value != w.target);
            let any_bend_gliding = self
                .bends
                .iter()
                .any(|b| b.semitones.value != b.position * s.bend_range);
            if any_wheel_gliding || any_bend_gliding {
                for frame in chunk.iter_mut() {
                    *frame = self.sample(s);
                }
                continue;
            }
            let any_active = self.drone.active
                || self.voices.iter().any(|v| v.active)
                || self.ghosts.iter().any(|v| v.active);
            if !any_active {
                if self.idle_samples > 256
                    && self.lowpass2[0].abs().max(self.lowpass2[1].abs()) < 1e-10
                    && self.dc_y[0].abs().max(self.dc_y[1].abs()) < 1e-10
                {
                    self.peak *= 0.9995f32.powi(len as i32);
                    chunk.fill([0., 0.]);
                    continue;
                }
                self.idle_samples = self.idle_samples.saturating_add(len as u32);
            } else {
                self.idle_samples = 0;
            }
            self.update_cached(s);
            let pitch = self.pitch_ratio;
            let falls = self.falls;
            let link = self.cached_link;
            let second_base = link.map(|_| {
                let mut sec = *s;
                s.interact.second.apply(&mut sec);
                sec
            });
            let mut bus = [[0f32; BLOCK * OVERSAMPLING]; 2];
            if any_active {
                // The drone wasn't played at any velocity.
                let steady = self.drone.active.then_some(Settings {
                    velocity_squeeze: 0.,
                    sustain: 1.,
                    ..*s
                });
                let drone_second = link.and(steady.as_ref()).map(|steady| {
                    let mut second = *steady;
                    steady.interact.second.apply(&mut second);
                    second
                });
                let sr = self.sample_rate;
                let voices = self.voices.iter_mut().chain(self.ghosts.iter_mut());
                let voices = voices.map(|v| (v, false)).chain([(&mut self.drone, true)]);
                let mut voices = voices.filter(|(v, _)| v.active);
                loop {
                    let mut group: [Option<(&mut Voice, bool)>; NOTES] =
                        std::array::from_fn(|_| voices.next());
                    for (v, take) in group.iter_mut().zip(&mut *self.takes) {
                        let Some((v, is_drone)) = v else { continue };
                        let channel = v.channel as usize;
                        let (s, second, bend, middle) =
                            if let (true, Some(s)) = (*is_drone, &steady) {
                                (s, &drone_second, 1., Some([0.24 * 0.707; 2]))
                            } else {
                                (s, &second_base, self.bends[channel].ratio, None)
                            };
                        let (pitch, wheel) = (pitch * bend, self.wheels[channel].value);
                        let (second, link) = (second.as_ref(), link.as_ref());
                        v.render_block(
                            sr, len, s, second, pitch, wheel, falls, slide, link, middle, take,
                        );
                    }
                    let playing = group.iter_mut().flatten().map(|(v, _)| &mut **v);
                    play_waiting(sr, Groups::Any, playing.zip(&mut *self.takes));
                    let there = group.iter().flatten().count();
                    for take in &self.takes[..there] {
                        take.add(&mut bus);
                    }
                    if there < NOTES {
                        break;
                    }
                }
            }
            self.decimator.process_block(&bus, len, chunk);
            if std::mem::take(&mut self.modulated) {
                for v in self.voices.iter_mut().chain([&mut self.drone]) {
                    v.oscillator.keep_level = false;
                }
            }
            self.split = 0;
            self.finish(chunk, s.gain);
        }
    }
    /// `sample` for every one of `settings`, bit for bit, but voice by voice: for knobs that move.
    /// Only what glides may differ between them, not switches, Attack, Decay, Sustain or Release.
    pub fn render_moving(&mut self, settings: &[Settings], out: &mut [[f32; 2]]) {
        let slide = 1. / (DECLICK * self.sample_rate);
        for (settings, chunk) in settings.chunks(BLOCK).zip(out.chunks_mut(BLOCK)) {
            let gliding = self.wheels.iter().any(|w| w.value != w.target)
                || self.bends.iter().any(|b| {
                    let still = |s: &Settings| b.semitones.value == b.position * s.bend_range;
                    !settings.iter().all(still)
                });
            if gliding || !(self.drone.active || self.any_active()) {
                for (frame, s) in chunk.iter_mut().zip(settings) {
                    *frame = self.sample(s);
                }
                continue;
            }
            let len = chunk.len();
            let mut tones = [0f32; BLOCK];
            let mut links = [None; BLOCK];
            for ((s, tone), link) in settings.iter().zip(&mut tones).zip(&mut links) {
                self.update_cached(s);
                (*tone, *link) = (self.tone_coeff, self.cached_link);
            }
            let (pitch, falls) = (self.pitch_ratio, self.falls);
            let second_of = |s: &Settings| {
                let mut second = *s;
                s.interact.second.apply(&mut second);
                second
            };
            let linked = links[..len].iter().any(|l| l.is_some());
            let seconds_of = |settings: &[Settings]| {
                let mut seconds = [Settings::default(); BLOCK];
                for (second, s) in seconds.iter_mut().zip(settings) {
                    *second = second_of(s);
                }
                seconds
            };
            // Only what is needed: these are big.
            let seconds = linked.then(|| seconds_of(settings));
            let drone = self.drone.active.then(|| {
                let mut steady = [Settings::default(); BLOCK];
                for (steady, s) in steady.iter_mut().zip(settings) {
                    *steady = Settings {
                        velocity_squeeze: 0.,
                        sustain: 1.,
                        ..*s
                    };
                }
                (steady, linked.then(|| seconds_of(&steady[..len])))
            });
            // With two oscillators: do they play the whole block alike?
            let as_one = linked
                && links[..len].iter().all(|link| link == &links[0])
                && settings.iter().all(|s| s.plays_like(&settings[0]));
            let mut bus = [[0f32; BLOCK * OVERSAMPLING]; 2];
            let mut there = 0;
            {
                let sr = self.sample_rate;
                let voices = self.voices.iter_mut().chain(self.ghosts.iter_mut());
                let voices = voices.map(|v| (v, false)).chain([(&mut self.drone, true)]);
                let mut voices = voices.filter(|(v, _)| v.active);
                loop {
                    let mut group: [Option<(&mut Voice, bool)>; NOTES] =
                        std::array::from_fn(|_| voices.next());
                    for (v, take) in group.iter_mut().zip(&mut *self.takes) {
                        let Some((v, is_drone)) = v else { continue };
                        let channel = v.channel as usize;
                        let (settings, seconds, bend) = match &drone {
                            Some((steady, seconds)) if *is_drone => (&steady[..len], seconds, 1.),
                            _ => (settings, &seconds, self.bends[channel].ratio),
                        };
                        let seconds = seconds.as_ref().map_or(&[][..], |seconds| &seconds[..len]);
                        there = there.max(v.render_moving(
                            sr,
                            settings,
                            seconds,
                            &links,
                            as_one,
                            pitch * bend,
                            self.wheels[channel].value,
                            falls,
                            slide,
                            *is_drone,
                            take,
                        ));
                    }
                    let playing = group.iter_mut().flatten().map(|(v, _)| &mut **v);
                    play_waiting(sr, Groups::Whole(0), playing.zip(&mut *self.takes));
                    for ((_, is_drone), take) in group.iter().flatten().zip(&*self.takes) {
                        take.add_moving(*is_drone, &mut bus);
                    }
                    if group[NOTES - 1].is_none() {
                        break;
                    }
                }
            }
            self.idle_samples = (len - there) as u32;
            self.decimator.process_block(&bus, len, chunk);
            for ((frame, s), tone) in chunk.iter_mut().zip(settings).zip(tones) {
                self.tone_coeff = tone;
                self.block_dc_and_tone(std::slice::from_mut(frame));
                self.limit(std::slice::from_mut(frame), s.gain);
            }
        }
    }
    /// DC blocker, Tone, Output and the soft limit.
    #[inline]
    fn finish(&mut self, chunk: &mut [[f32; 2]], gain: f32) {
        self.block_dc_and_tone(chunk);
        self.limit(chunk, gain);
    }
    #[inline]
    fn block_dc_and_tone(&mut self, chunk: &mut [[f32; 2]]) {
        let (dc_coeff, tone_coeff) = (self.dc_coeff, self.tone_coeff);
        for frame in chunk.iter_mut() {
            for (c, out) in frame.iter_mut().enumerate() {
                let x = *out;
                let dc = x - self.dc_x[c] + dc_coeff * self.dc_y[c];
                self.dc_x[c] = x;
                self.dc_y[c] = dc;
                self.lowpass[c] += tone_coeff * (dc - self.lowpass[c]);
                self.lowpass2[c] += tone_coeff * (self.lowpass[c] - self.lowpass2[c]);
                *out = self.lowpass2[c];
            }
        }
    }
    #[inline]
    fn limit(&mut self, chunk: &mut [[f32; 2]], gain: f32) {
        let mut peak = self.peak;
        for frame in chunk.iter_mut() {
            *frame = frame.map(|x| fast_tanh(x * gain));
            peak = (peak * 0.9995).max(frame[0].abs().max(frame[1].abs()));
        }
        self.peak = peak;
    }
    /// From the shared Tone (already in `chunk`) to the notes' own, in `own`: these first run
    /// along unheard until they have settled, then the one fades into the other.
    fn cross_to_own_tone(&mut self, chunk: &mut [[f32; 2]], own: &[[f32; 2]]) {
        let (settled, fade) = self.split_times();
        let (dc_x, dc_y) = &mut self.own_dc;
        for (out, own) in chunk.iter_mut().zip(own) {
            self.split = self.split.saturating_add(1);
            if self.split <= settled {
                (*dc_x, *dc_y) = (*own, *out);
                continue;
            }
            let blend = ((self.split - settled) as f32 / fade as f32).min(1.);
            for c in 0..2 {
                let dc = own[c] - dc_x[c] + self.dc_coeff * dc_y[c];
                dc_x[c] = own[c];
                dc_y[c] = dc;
                out[c] = if blend < 1. {
                    out[c] + (dc - out[c]) * blend
                } else {
                    dc
                };
                if blend >= 1. {
                    // Where the shared Tone goes on when it is needed again.
                    self.dc_x[c] = 0.;
                    self.dc_y[c] = dc;
                    self.lowpass[c] = dc;
                    self.lowpass2[c] = dc;
                }
            }
        }
    }
    /// In samples: until the notes' own filters have settled, and how long the fade is.
    fn split_times(&self) -> (u32, u32) {
        (
            (0.015 * self.sample_rate) as u32,
            (0.015 * self.sample_rate) as u32,
        )
    }
    fn any_active(&self) -> bool {
        self.active_voices() > 0 || self.ghosts.iter().any(|v| v.active)
    }
    /// Whether `render_modulated` has something to finish, also without routes.
    pub fn modulating(&self) -> bool {
        self.split > 0 && self.any_active()
    }
    /// `render_block` with modulation: the routes move every `STEP` samples.
    pub fn render_modulated(
        &mut self,
        s: &Settings,
        m: &Modulation,
        clock: &Clock,
        out: &mut [[f32; 2]],
    ) {
        const STEP: usize = 8;
        let sr = self.sample_rate;
        let slide = 1. / (DECLICK * sr);
        let mut clock = *clock;
        if !self.modulated {
            self.modulated = true;
            // The levels go on from where `render_block` had them.
            for v in self.voices.iter_mut().chain(self.ghosts.iter_mut()) {
                v.gains = v.pan_gains_for(s.width);
            }
            self.drone.gains = [0.24 * 0.707; 2];
        }
        let moved = m.moved();
        let mut buses = [[[0f32; BLOCK * OVERSAMPLING]; 2]; 2];
        // The drone wasn't played at any velocity.
        let steady = Settings {
            velocity_squeeze: 0.,
            sustain: 1.,
            ..*s
        };
        for chunk in out.chunks_mut(STEP) {
            let len = chunk.len();
            let near = 1. - (1. - slide).powi(len as i32);
            for wheel in &mut self.wheels {
                wheel.advance(near);
            }
            for bend in &mut self.bends {
                bend.advance(s.bend_range, near);
            }
            self.move_sources(m, &clock, len);
            if let Some(beat) = &mut clock.beat {
                *beat += len as f64 / sr as f64 * clock.tempo as f64 / 60.;
            }
            let any_active = self.any_active();
            if !any_active {
                if self.idle_samples > 256
                    && self.lowpass2[0].abs().max(self.lowpass2[1].abs()) < 1e-10
                    && self.dc_y[0].abs().max(self.dc_y[1].abs()) < 1e-10
                {
                    self.peak *= 0.9995f32.powi(len as i32);
                    chunk.fill([0., 0.]);
                    continue;
                }
                self.idle_samples = self.idle_samples.saturating_add(len as u32);
            } else {
                self.idle_samples = 0;
            }
            // Going back would click, so it waits for a silence.
            let split = m.moves(Target::Tone) || (self.split > 0 && any_active);
            if split && self.split == 0 {
                self.own_decimator.clear();
            } else if !split {
                self.split = 0;
            }
            let (settled, fade) = self.split_times();
            let shared = !split || self.split < settled + fade;
            self.update_cached(s);
            let (pitch, falls) = (self.pitch_ratio, self.falls);
            let total = len * OVERSAMPLING;
            for bus in buses.iter_mut().flatten() {
                bus[..total].fill(0.);
            }
            {
                let notes = &mut *self.notes;
                let voices = self.voices.iter_mut().chain(self.ghosts.iter_mut());
                let voices = voices.map(|v| (v, false)).chain([(&mut self.drone, true)]);
                let mut voices = voices.filter(|(v, _)| v.active);
                loop {
                    let mut group: [Option<(&mut Voice, bool)>; NOTES] =
                        std::array::from_fn(|_| voices.next());
                    let mut lows = [[0f32; 2]; NOTES];
                    for (v, note) in group.iter_mut().zip(&mut *notes) {
                        let Some((v, is_drone)) = v else { continue };
                        let channel = v.channel as usize;
                        let (s, bend, middle) = if *is_drone {
                            (&steady, 1., Some([0.24 * 0.707; 2]))
                        } else {
                            (s, self.bends[channel].ratio, None)
                        };
                        let wheel = self.wheels[channel].value;
                        let pitch = pitch * bend;
                        v.render_modulated(
                            sr, len, s, m, &moved, pitch, wheel, falls, split, middle, note,
                        );
                    }
                    let playing = group.iter_mut().flatten().map(|(v, _)| &mut **v);
                    play_waiting(
                        sr,
                        Groups::Any,
                        playing.zip(notes.iter_mut().map(|note| &mut note.take)),
                    );
                    let playing = group.iter_mut().flatten();
                    for (((v, _), note), low) in playing.zip(&mut *notes).zip(&mut lows) {
                        note.sound[0][..total].fill(0.);
                        note.take.add(&mut note.sound);
                        if split && v.low[0].is_nan() {
                            v.low = [note.sound[0][0]; 2];
                        }
                        *low = v.low;
                        if shared {
                            note.add(total, &mut buses[0]);
                        }
                    }
                    let there = group.iter().flatten().count();
                    if split && there > 0 {
                        Note::tones(notes, &mut lows, total);
                        for (((v, _), note), low) in
                            group.iter_mut().flatten().zip(&*notes).zip(lows)
                        {
                            v.low = low;
                            note.add(total, &mut buses[1]);
                        }
                    }
                    if there < NOTES {
                        break;
                    }
                }
            }
            // Once the notes have their own Tone, nobody hears the shared one any more.
            if shared {
                self.decimator.process_block(&buses[0], len, chunk);
                self.block_dc_and_tone(chunk);
            } else {
                self.decimator.process_silence(len);
            }
            if split {
                let mut own = [[0f32; 2]; STEP];
                self.own_decimator
                    .process_block(&buses[1], len, &mut own[..len]);
                self.cross_to_own_tone(chunk, &own[..len]);
            }
            self.limit(chunk, s.gain);
        }
    }
    /// The sources of every sounding note go on by `len` samples. Call it beside `render_block`
    /// while nothing is routed, so they are where they should be when something is.
    pub fn move_sources(&mut self, m: &Modulation, clock: &Clock, len: usize) {
        let dt = len as f32 / self.sample_rate;
        let mut newest: Option<&Voice> = None;
        for v in self.voices.iter_mut().chain([&mut self.drone]) {
            if v.active {
                v.move_sources(m, clock, dt, &self.wheels, &self.pressures);
                if newest.is_none_or(|n| v.age > n.age) {
                    newest = Some(v);
                }
            }
        }
        for v in self.ghosts.iter_mut() {
            if v.active {
                v.move_sources(m, clock, dt, &self.wheels, &self.pressures);
            }
        }
        match newest {
            Some(v) => self.lead.clone_from(&v.mods),
            None => {
                let [_, _, _, velocity, _, key, _] = self.lead.now;
                let played = [velocity, self.wheels[0].value, key, self.pressures[0]];
                self.lead.advance(m, clock, dt, false, played);
            }
        }
        // A new note takes the effects along in about 10 ms.
        let near = dt / (dt + 0.01);
        for (now, next) in self.shared.iter_mut().zip(self.lead.now) {
            *now += (next - *now) * near;
        }
    }
    /// How far the newest note moves one of `Target::SHARED`.
    pub fn shared(&self, m: &Modulation, target: Target) -> f32 {
        m.sum(target, &self.shared)
    }
    /// The newest note's sources, for a picture.
    pub fn display_sources(&self) -> SourcePicture {
        self.lead.picture()
    }
    /// Note, velocity and whether it is held, of every sounding voice and the drone.
    pub fn display_notes(&self) -> impl Iterator<Item = (u8, f32, bool)> + '_ {
        self.voices
            .iter()
            .chain([&self.drone])
            .filter(|v| v.active)
            .map(|v| (v.note, v.velocity, v.held || v.sustained))
    }
    #[inline]
    pub fn sample(&mut self, s: &Settings) -> [f32; 2] {
        let slide = 1. / (DECLICK * self.sample_rate);
        for wheel in &mut self.wheels {
            if wheel.value != wheel.target {
                wheel.advance(slide);
            }
        }
        for bend in &mut self.bends {
            let target = bend.position * s.bend_range;
            if bend.semitones.value != target {
                bend.advance(s.bend_range, slide);
            }
        }
        let any_active = self.drone.active
            || self.voices.iter().any(|v| v.active)
            || self.ghosts.iter().any(|v| v.active);
        if !any_active {
            if self.idle_samples > 256
                && self.lowpass2[0].abs().max(self.lowpass2[1].abs()) < 1e-10
                && self.dc_y[0].abs().max(self.dc_y[1].abs()) < 1e-10
            {
                self.peak *= 0.9995;
                return [0., 0.];
            }
            self.idle_samples = self.idle_samples.saturating_add(1);
        } else {
            self.idle_samples = 0;
        }
        self.update_cached(s);
        let pitch = self.pitch_ratio;
        let falls = self.falls;
        let link = self.cached_link;
        let mut bus = [[0.; OVERSAMPLING]; 2];
        if any_active {
            let second_base = link.map(|_| {
                let mut sec = *s;
                s.interact.second.apply(&mut sec);
                sec
            });
            for v in self.voices.iter_mut().chain(self.ghosts.iter_mut()) {
                if !v.active {
                    continue;
                }
                let channel = v.channel as usize;
                let x = v.sample(
                    self.sample_rate,
                    s,
                    second_base.as_ref(),
                    pitch * self.bends[channel].ratio,
                    self.wheels[channel].value,
                    falls,
                    link.as_ref(),
                );
                if v.place != v.pan {
                    v.place += (v.pan - v.place) * slide;
                    if (v.pan - v.place).abs() < 1e-6 {
                        v.place = v.pan;
                    }
                }
                let gains = v.pan_gains_for(s.width);
                for (bus, gain) in bus.iter_mut().zip(gains) {
                    for (bus, x) in bus.iter_mut().zip(x) {
                        *bus += x * gain;
                    }
                }
            }
            if self.drone.active {
                // The drone answers to the wheel of the channel it was set from.
                let wheel = self.wheels[self.drone.channel as usize].value;
                // It wasn't played at any velocity.
                let steady = Settings {
                    velocity_squeeze: 0.,
                    sustain: 1.,
                    ..*s
                };
                let drone_sec = link.map(|_| {
                    let mut sec = steady;
                    steady.interact.second.apply(&mut sec);
                    sec
                });
                let drone = self.drone.sample(
                    self.sample_rate,
                    &steady,
                    drone_sec.as_ref(),
                    pitch,
                    wheel,
                    falls,
                    link.as_ref(),
                );
                for bus in &mut bus {
                    for (bus, x) in bus.iter_mut().zip(drone) {
                        *bus += x * 0.24 * 0.707;
                    }
                }
            }
        }
        let mut out = self.decimator.process(&bus);
        for (c, out) in out.iter_mut().enumerate() {
            let dc = *out - self.dc_x[c] + self.dc_coeff * self.dc_y[c];
            self.dc_x[c] = *out;
            self.dc_y[c] = dc;
            self.lowpass[c] += self.tone_coeff * (dc - self.lowpass[c]);
            self.lowpass2[c] += self.tone_coeff * (self.lowpass[c] - self.lowpass2[c]);
            *out = fast_tanh(self.lowpass2[c] * s.gain);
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
        e.drone_tuned(true, 0, 60, Some(371.25));
        assert_eq!(e.drone.frequency, 371.25);
        e.drone_tuned(true, 0, 60, None);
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
            for note in 108 - VOICES as u8..108 {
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
            e.voices[0].oscillator.old_amp_ext = e.voices[0].oscillator.amp_ext;
            e.voices[0].oscillator.old_amp_diff = e.voices[0].oscillator.amp_diff;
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
