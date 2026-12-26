//! What moves what: seven sources, fifteen targets, and an amount for every pair.
//! Every note has its own LFO, envelope and walk. The effects, which all notes share, follow
//! the newest note.
use super::{
    walk::{Track, HEIGHTS},
    Barrier, Rng, Settings, Shape, Walk, MAX_POINTS,
};
use std::f64::consts::TAU;

pub const SOURCES: usize = 7;
pub const TARGETS: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Lfo,
    Envelope,
    Walk,
    Velocity,
    Wheel,
    /// How far the note is from middle C, in four octaves up or down.
    Key,
    Pressure,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Time,
    Amplitude,
    Points,
    Curve,
    Rate,
    Smoothness,
    Range,
    Interact,
    Pitch,
    Tone,
    Width,
    Output,
    Phaser,
    Delay,
    Reverb,
}
impl Target {
    /// These belong to the effects: see `Engine::shared`.
    pub const SHARED: [Self; 3] = [Self::Phaser, Self::Delay, Self::Reverb];
}

/// How fast a source goes round (LFO) or takes a step (walk).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    Hz(f32),
    /// One every so many beats.
    Beats(f64),
}
#[derive(Clone, Copy, Debug)]
pub struct Lfo {
    pub shape: Shape,
    pub pace: Pace,
    /// Where in its cycle a note starts (0..=1).
    pub phase: f32,
    /// Seconds from the start of a note until the LFO is at full depth.
    pub fade: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct SlowWalk {
    pub pace: Pace,
    pub walk: Walk,
    pub barrier: Barrier,
}
#[derive(Clone, Copy, Debug)]
pub struct Modulation {
    pub lfo: Lfo,
    pub envelope: Envelope,
    pub walk: SlowWalk,
    /// -1..=1, by source and target. All 0 is no modulation at all.
    pub routes: [[f32; TARGETS]; SOURCES],
}
impl Default for Modulation {
    fn default() -> Self {
        Self {
            lfo: Lfo {
                shape: Shape::Sine,
                pace: Pace::Beats(1.),
                phase: 0.,
                fade: 0.,
            },
            envelope: Envelope {
                attack: 0.08,
                decay: 0.6,
                sustain: 0.4,
                release: 0.9,
            },
            walk: SlowWalk {
                pace: Pace::Beats(0.5),
                walk: Walk {
                    smoothness: 0.55,
                    range: 0.85,
                },
                barrier: Barrier::Reflect,
            },
            routes: [[0.; TARGETS]; SOURCES],
        }
    }
}
/// Which targets anything moves.
pub(crate) type Moved = [bool; TARGETS];
impl Modulation {
    pub fn active(&self) -> bool {
        self.routes.iter().flatten().any(|amount| *amount != 0.)
    }
    /// Whether anything moves this target.
    pub fn moves(&self, target: Target) -> bool {
        self.routes.iter().any(|row| row[target as usize] != 0.)
    }
    /// `moves` for every target.
    pub(crate) fn moved(&self) -> Moved {
        std::array::from_fn(|target| self.routes.iter().any(|row| row[target] != 0.))
    }
    /// How far the sources move a target.
    pub fn sum(&self, target: Target, now: &[f32; SOURCES]) -> f32 {
        let amounts = self.routes.iter().map(|row| row[target as usize]);
        amounts.zip(now).map(|(amount, now)| amount * now).sum()
    }
}
/// The host's tempo, and its place in the song while it plays.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub tempo: f32,
    pub beat: Option<f64>,
}
impl Pace {
    fn per_second(self, clock: &Clock) -> f64 {
        match self {
            Self::Hz(hz) => hz as f64,
            Self::Beats(beats) => clock.tempo as f64 / 60. / beats,
        }
    }
    /// Move `place` on by `dt` seconds and return where it was. In time with a playing song
    /// it is wherever the song is.
    fn advance(self, place: &mut f64, clock: &Clock, dt: f32) -> f64 {
        if let (Self::Beats(beats), Some(beat)) = (self, clock.beat) {
            *place = beat / beats;
        }
        let before = *place;
        *place += self.per_second(clock) * dt as f64;
        before
    }
}

/// A height that depends on nothing but the seed and the number.
fn height(seed: u32, number: i64) -> f32 {
    let mut x = (number as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (seed as u64) << 17;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / 8_388_608. - 1.
}
/// The LFO (-1..=1) after so many cycles.
pub fn lfo_wave(shape: Shape, cycles: f64, seed: u32) -> f32 {
    let phase = (cycles - cycles.floor()) as f32;
    // Random and Noise go through new heights in every cycle.
    let heights = |per_cycle: f64| {
        let place = cycles * per_cycle;
        let at = place.floor();
        let (a, b) = (height(seed, at as i64), height(seed, at as i64 + 1));
        a + (b - a) * (place - at) as f32
    };
    match shape {
        Shape::Sine => (cycles.fract() * TAU).sin() as f32,
        Shape::Triangle => 1. - 4. * ((phase + 0.25).fract() - 0.5).abs(),
        Shape::Saw => phase * 2. - 1.,
        Shape::Pulse => {
            if phase < 0.5 {
                1.
            } else {
                -1.
            }
        }
        Shape::Random => heights(4.),
        Shape::Noise => heights(16.),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Attack,
    Decay,
    Release,
}
/// The sources of one note.
#[derive(Clone)]
pub(crate) struct Mods {
    /// Seconds since the note started, and since the envelope came to its stage.
    time: f32,
    stage_time: f32,
    stage: Stage,
    level: f32,
    seed: u32,
    cycles: f64,
    rng: Rng,
    track: Track,
    place: f64,
    step: i64,
    ends: [f32; 2],
    fresh: bool,
    /// Where every source is now.
    pub now: [f32; SOURCES],
}
/// Seconds in which a source that jumps gets there, so nothing clicks.
const SLEW: f32 = 0.003;
impl Mods {
    pub fn new(seed: u64) -> Self {
        Self {
            time: 0.,
            stage_time: 0.,
            stage: Stage::Attack,
            level: 0.,
            seed: (seed ^ (seed >> 32)) as u32,
            cycles: 0.,
            rng: Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).max(1)),
            track: Track::new(),
            place: 0.,
            step: 0,
            ends: [0.; 2],
            fresh: true,
            now: [0.; SOURCES],
        }
    }
    /// A new note. The walk goes on; `silent` is false if the voice still sounds.
    pub fn start(&mut self, silent: bool) {
        self.time = 0.;
        self.stage_time = 0.;
        self.stage = Stage::Attack;
        self.cycles = 0.;
        if silent {
            self.level = 0.;
            self.fresh = true;
        }
    }
    /// Go on by `dt` seconds. `played` is velocity, wheel, key and pressure.
    pub fn advance(
        &mut self,
        m: &Modulation,
        clock: &Clock,
        dt: f32,
        held: bool,
        played: [f32; 4],
    ) {
        let cycles = m.lfo.pace.advance(&mut self.cycles, clock, dt);
        let depth = if m.lfo.fade > 0. {
            (self.time / m.lfo.fade).min(1.)
        } else {
            1.
        };
        let lfo = lfo_wave(m.lfo.shape, cycles + m.lfo.phase as f64, self.seed) * depth;
        self.time += dt;

        self.envelope(&m.envelope, dt, held);

        let place = m.walk.pace.advance(&mut self.place, clock, dt);
        let step = place.floor();
        if step as i64 != self.step {
            self.step = step as i64;
            let random = self.rng.next() * 2. - 1.;
            // From the middle, half of the range already reaches both limits.
            let walk = Walk {
                range: m.walk.walk.range * 0.5,
                ..m.walk.walk
            };
            let next =
                self.track
                    .advance(0, self.ends[1], random, 0.4, walk, HEIGHTS, m.walk.barrier);
            self.ends = [self.ends[1], next];
        }
        let walk = self.ends[0] + (self.ends[1] - self.ends[0]) * (place - step) as f32;

        let [velocity, wheel, key, pressure] = played;
        let next = [lfo, self.level, walk, velocity, wheel, key, pressure];
        let slew = if self.fresh { 1. } else { dt / (dt + SLEW) };
        self.fresh = false;
        for (now, next) in self.now.iter_mut().zip(next) {
            *now += (next - *now) * slew;
        }
    }
    /// A straight attack, then falls that are nearly over (-43 dB) after Decay and Release.
    fn envelope(&mut self, e: &Envelope, dt: f32, held: bool) {
        self.stage_time += dt;
        let fall = |seconds: f32| (-5. * dt / seconds.max(0.001)).exp();
        let stage = self.stage;
        if !held {
            self.stage = Stage::Release;
            self.level *= fall(e.release);
        } else if self.stage == Stage::Attack {
            self.level += dt / e.attack.max(0.001);
            if self.level >= 1. {
                self.level = 1.;
                self.stage = Stage::Decay;
            }
        } else {
            // Also when a pedal catches a note that was just let go.
            self.stage = Stage::Decay;
            self.level = e.sustain + (self.level - e.sustain) * fall(e.decay);
        }
        if self.stage != stage {
            self.stage_time = 0.;
        }
    }
    /// What Pitch's sources multiply the note's frequency by: an octave at 100%.
    pub fn pitch(&self, m: &Modulation, moved: &Moved) -> f32 {
        if !moved[Target::Pitch as usize] {
            return 1.;
        }
        let octaves = m.sum(Target::Pitch, &self.now);
        if octaves == 0. {
            return 1.;
        }
        octaves.clamp(-PITCH, PITCH).exp2()
    }
    /// Move the settings of a note, and return the gain that Output's targets add to it.
    pub fn apply(&self, m: &Modulation, moved: &Moved, s: &mut Settings) -> f32 {
        let sum = |target| {
            if moved[target as usize] {
                m.sum(target, &self.now)
            } else {
                0.
            }
        };
        for (value, target) in [
            (&mut s.time, Target::Time),
            (&mut s.amplitude, Target::Amplitude),
            (&mut s.curve, Target::Curve),
            (&mut s.rate, Target::Rate),
            (&mut s.walk.smoothness, Target::Smoothness),
            (&mut s.walk.range, Target::Range),
            (&mut s.interact.amount, Target::Interact),
            (&mut s.width, Target::Width),
        ] {
            *value = (*value + sum(target)).clamp(0., 1.);
        }
        let points = s.points as f32 + sum(Target::Points) * (MAX_POINTS - 3) as f32;
        s.points = points.round().clamp(3., MAX_POINTS as f32) as usize;
        let tone = sum(Target::Tone);
        if tone != 0. {
            // 100% is the whole way from one end of the knob to the other, in octaves.
            let [low, high] = TONE;
            s.tone = (s.tone * (high / low).powf(tone)).clamp(low, high);
        }
        let output = sum(Target::Output);
        if output == 0. || s.gain <= 0. {
            return 1.;
        }
        let [low, high] = OUTPUT;
        let db = 20. * s.gain.log10();
        let moved = (db + output * (high - low)).min(high.max(db));
        if moved <= low {
            0.
        } else {
            10f32.powf((moved - db) / 20.)
        }
    }
    pub fn picture(&self) -> SourcePicture {
        SourcePicture {
            now: self.now,
            cycles: self.cycles,
            seed: self.seed,
            stage: match self.stage {
                Stage::Attack => 0,
                Stage::Decay => 1,
                Stage::Release => 2,
            },
            stage_time: self.stage_time,
        }
    }
}
/// The ends of the Tone (Hz) and Output (dB) knobs. The bottom of Output is silence.
const TONE: [f32; 2] = [150., 18_000.];
const OUTPUT: [f32; 2] = [-36., 6.];
/// However many sources move Pitch, it stays within so many octaves of the note.
const PITCH: f32 = 4.;

/// The sources of the newest note, for a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourcePicture {
    pub now: [f32; SOURCES],
    /// How far the LFO is, without its phase, and the seed of its random shapes.
    pub cycles: f64,
    pub seed: u32,
    /// The envelope's: 0 attack, 1 decay and sustain, 2 release; and the seconds in it.
    pub stage: u32,
    pub stage_time: f32,
}
