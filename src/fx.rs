//! GENDY's FX tab: the five free SpaceKidLabs signature effects (DIODE, PHASER, CHORUS, DELAY,
//! REVERB), copied from ALIAS / MULTI 0.0.38 with only the free effects kept.
//!
//! What each strip shows (name, colour, modes, four knobs) and the chain that runs them. Every
//! engine is the signature plugin's own, copied into engines/. What a strip does not show stays at
//! that plugin's default.

use eng_chorus::chorus;
use eng_delay::engine as delay;
use eng_diode::{diode as diode_k, engine as diode};
use eng_phaser::phaser;
use eng_reverb::{comp as rcomp, engine as reverb, reverb as rmodes, wet as rwet};

pub const N: usize = 5;
pub const PHASER: usize = 4;
pub const KNOBS: usize = 4;
/// The add menu's order (MULTI's): DIODE, PHASER, CHORUS, DELAY, REVERB. PHASER is last in
/// SPECS so saved sessions, presets and MOD routes keep their effect numbers.
pub const DEFAULT_ORDER: [usize; N] = [0, PHASER, 1, 2, 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fmt {
    Pct,
    /// −100..100 %.
    Both,
    Db,
    Hz,
    Ms,
    Semis,
    Nf,
    Ratio,
    Note,
    Bits,
    Secs,
    /// Hz, or FULL at the top.
    Rate,
    /// C, L n, R n.
    Pan,
}

#[derive(Clone, Copy, Debug)]
pub struct Knob {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    /// FloatRange::skew_factor argument; 0 = linear.
    pub skew: f32,
    /// Step size; 0 = smooth.
    pub step: f32,
    pub fmt: Fmt,
    pub hint: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn k(
    name: &'static str,
    min: f32,
    max: f32,
    def: f32,
    skew: f32,
    step: f32,
    fmt: Fmt,
    hint: &'static str,
) -> Knob {
    Knob {
        name,
        min,
        max,
        def,
        skew,
        step,
        fmt,
        hint,
    }
}

pub struct Spec {
    /// The strip's title.
    pub name: &'static str,
    /// Sheet, band (a shade deeper), soft ink: the colour that effect's own plugin got.
    pub colour: [u32; 3],
    pub modes: &'static [&'static str],
    pub mode_hints: &'static [&'static str],
    pub def_mode: usize,
    pub knobs: [Knob; KNOBS],
    pub mix: f32,
    pub on: bool,
}

/// Note values for the delay's Time knob (as in DELAY), in beats.
pub const NOTES: [(&str, f32); 14] = [
    ("1/32", 0.125),
    ("1/16T", 1. / 6.),
    ("1/16", 0.25),
    ("3/32", 0.375),
    ("1/8T", 1. / 3.),
    ("1/8", 0.5),
    ("3/16", 0.75),
    ("1/4T", 2. / 3.),
    ("1/4", 1.),
    ("3/8", 1.5),
    ("1/2T", 4. / 3.),
    ("1/2", 2.),
    ("3/4", 3.),
    ("1/1", 4.),
];
pub const RATIOS: [f32; 4] = [2., 3., 4., 8.];
pub const RATE_FULL: f32 = 47_900.;

use Fmt::*;
pub const SPECS: [Spec; N] = [
    Spec {
        name: "DIODE",
        colour: [0xb99be8, 0xa888dd, 0x3e2a66],
        modes: &["GE·LED", "SI·SI", "GE·GE", "LED·LED", "SI·GE"],
        mode_hints: &[
            "Germanium up, LED down (ODD DIODE's default)",
            "Silicon both sides: even, firm",
            "Germanium both sides: soft",
            "LED both sides: hard and late",
            "Silicon up, germanium down",
        ],
        def_mode: 0,
        knobs: [
            k("DRIVE", 0., 36., 18., 0., 0.1, Db, "Into the diodes"),
            k(
                "CAP",
                1.,
                150.,
                22.,
                -1.5,
                0.1,
                Nf,
                "The capacitor on both sides: bigger is darker",
            ),
            k(
                "BIAS",
                -100.,
                100.,
                0.,
                0.,
                0.1,
                Both,
                "Leans the clipping to one side",
            ),
            k(
                "BLEND",
                0.,
                100.,
                35.,
                0.,
                0.1,
                Pct,
                "Diodes ↔ odd harmonics",
            ),
        ],
        mix: 100.,
        on: false,
    },
    Spec {
        name: "CHORUS",
        colour: [0x7fd3c4, 0x6cc4b4, 0x2f6e66],
        modes: &["GOLDEN", "PLAIN"],
        mode_hints: &[
            "Golden-ratio motion that never repeats (70 %)",
            "Plain BBD motion",
        ],
        def_mode: 0,
        knobs: [
            k("RATE", 0.03, 8., 0.42, -2., 0.01, Hz, "Speed"),
            k(
                "DEPTH",
                0.,
                100.,
                62.,
                0.,
                0.1,
                Pct,
                "How far the lines move",
            ),
            k(
                "WIDTH",
                0.,
                100.,
                45.,
                0.,
                0.1,
                Pct,
                "BBD anti-phase ↔ Dimension crossed",
            ),
            k(
                "AGE",
                0.,
                100.,
                30.,
                0.,
                0.1,
                Pct,
                "New ↔ old unit: drift, darker, hotter",
            ),
        ],
        mix: 40.,
        on: true,
    },
    Spec {
        name: "DELAY",
        colour: [0x9cc4f2, 0x86b3ea, 0x2c4f7c],
        modes: &["TAPE", "BBD", "DUB", "REVERSE", "BOUNCE"],
        mode_hints: &[
            "Tape echo",
            "Bucket brigade with the germanium diode in the loop",
            "Dub: the repeats feed back hot",
            "Backwards repeats",
            "A ball bouncing: faster and quieter",
        ],
        def_mode: 0,
        knobs: [
            k(
                "TIME",
                0.,
                13.,
                6.,
                0.,
                1.,
                Note,
                "Note value at the host tempo (modulation glides between them)",
            ),
            k("FEEDBK", 0., 100., 45., 0., 0.1, Pct, "Repeats"),
            k(
                "TONE",
                800.,
                16_000.,
                1_600.,
                -1.6,
                1.,
                Hz,
                "Top of the repeats",
            ),
            k(
                "WIDTH",
                0.,
                100.,
                70.,
                0.,
                0.1,
                Pct,
                "Stereo spread of the repeats",
            ),
        ],
        mix: 30.,
        on: true,
    },
    Spec {
        name: "REVERB",
        colour: [0xe3d3b0, 0xd8c59c, 0x6a5732],
        modes: &[
            "ROOM",
            "HALL",
            "ROOM HALL",
            "SPRING A",
            "SPRING B",
            "BLOOM",
            "MOVING",
        ],
        mode_hints: &[
            "Room",
            "Hall",
            "Room into hall",
            "Spring A",
            "Spring B",
            "Bloom: the tail swells",
            "Moving: the tail drifts",
        ],
        def_mode: 1,
        knobs: [
            k("DECAY", 0.2, 20., 2.4, -2., 0.01, Secs, "Tail length"),
            k("PRE", 0., 250., 20., -1., 0.1, Ms, "Pre-delay"),
            k(
                "TONE",
                1_000.,
                16_000.,
                6_500.,
                -1.2,
                1.,
                Hz,
                "Top of the tail",
            ),
            k(
                "DRIVE",
                0.,
                100.,
                0.,
                0.,
                0.1,
                Pct,
                "Diode drive on the wet",
            ),
        ],
        mix: 22.,
        on: true,
    },
    Spec {
        name: "PHASER",
        colour: [0xcfe27a, 0xbfd45f, 0x4f5c14],
        modes: &["FREE", "SYNC", "HITS"],
        mode_hints: &[
            "An LFO at 0.2 Hz",
            "One sweep every 2 bars",
            "The drums push the notches up",
        ],
        def_mode: 1,
        knobs: [
            k(
                "DEPTH",
                0.,
                100.,
                76.,
                0.,
                0.1,
                Pct,
                "How far the notches sweep",
            ),
            k(
                "CENTRE",
                100.,
                5_000.,
                725.,
                -1.5,
                1.,
                Hz,
                "Middle of the sweep",
            ),
            k("FEEDBK", 0., 90., 60., 0., 0.1, Pct, "Sharper notches"),
            k(
                "DRIFT",
                0.,
                100.,
                50.,
                0.,
                0.1,
                Pct,
                "Each stage wanders on its own",
            ),
        ],
        mix: 50.,
        on: true,
    },
];

pub fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// A knob's value as the strip shows it.
pub fn text(fmt: Fmt, v: f32) -> String {
    let sign = |v: f32| {
        if v < -0.005 {
            "−"
        } else if v > 0.005 {
            "+"
        } else {
            ""
        }
    };
    match fmt {
        Pct => format!("{v:.0}%"),
        Both => format!("{}{:.0}%", sign(v), v.abs()),
        Db => format!("{}{:.1} dB", sign(v), v.abs()),
        Hz | Rate if fmt == Rate && v >= RATE_FULL => "FULL".into(),
        Hz | Rate => {
            if v >= 1000. {
                format!("{:.1} kHz", v / 1000.)
            } else if v >= 10. {
                format!("{v:.0} Hz")
            } else {
                format!("{v:.2} Hz")
            }
        }
        Ms => {
            if v < 1. {
                format!("{v:.2} ms")
            } else if v < 10. {
                format!("{v:.1} ms")
            } else {
                format!("{v:.0} ms")
            }
        }
        Semis => format!("{}{:.1} st", sign(v), v.abs()).replace(".0 st", " st"),
        Nf => format!("{v:.1} nF"),
        Ratio => format!("{:.0}:1", RATIOS[(v.round() as usize).min(3)]),
        Note => NOTES[(v.round() as usize).min(13)].0.into(),
        Bits => format!("{:.0} bit", v.round()),
        Secs => format!("{v:.1} s"),
        Pan => {
            if v.abs() < 0.5 {
                "C".into()
            } else {
                format!("{} {:.0}", if v < 0. { "L" } else { "R" }, v.abs())
            }
        }
    }
}

/// What one strip is set to right now (plain values; knobs already modulated).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Setting {
    pub on: bool,
    pub mode: usize,
    pub k: [f32; KNOBS],
    pub mix: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub tempo: f32,
    /// The host's beat, or None when it is not playing.
    pub beat: Option<f64>,
}

/// One effect's engine, and its on/off fade.
pub enum Engine {
    Diode(Box<diode::Engine>, diode::Controls),
    Chorus(Box<chorus::Engine>, chorus::Controls),
    Delay(Box<delay::Engine>, delay::Controls),
    Reverb(Box<reverb::Engine>, reverb::Controls),
    Phaser(Box<phaser::Engine>, phaser::Controls),
}

/// Each effect's engine with its controls at its own plugin's defaults.
pub fn make(i: usize, sr: f32) -> Engine {
    match i {
        0 => Engine::Diode(
            Box::new(diode::Engine::new(sr)),
            diode::Controls {
                up: diode_k::Side {
                    kind: diode_k::Kind::Germanium,
                    cap: 22e-9,
                },
                down: diode_k::Side {
                    kind: diode_k::Kind::Led,
                    cap: 22e-9,
                },
                drive: db(18.),
                bias: 0.,
                levels: [0.8, 0.7, 0.6, 0.45, 0.35],
                h_drive: db(12.),
                blend: 0.35,
                tone: 8_200.,
                mix: 1.,
                output: 1.,
            },
        ),
        1 => Engine::Chorus(
            Box::new(chorus::Engine::new(sr)),
            chorus::Controls {
                rate: 0.42,
                depth: 0.62,
                width: 0.45,
                golden: 0.7,
                age: 0.3,
                delay: [6.0, 6.2],
                tone: [9_000., 9_000.],
                pan: [-1., 1.],
                feedback: 0.,
                diffuse: false,
                diode: 0.,
                diode_place: chorus::DiodePlace::Post,
                mono_in: false,
                mix: 0.5,
                output: 1.,
            },
        ),
        2 => Engine::Delay(
            Box::new(delay::Engine::new(sr)),
            delay::Controls {
                mode: delay::Mode::Tape,
                time: 0.375,
                feedback: 0.6,
                tone: 16_000.,
                width: 0.5,
                mix: 0.35,
                age: 0.,
                wow: 0.3,
                dark: 0.,
                drive: 0.35,
                heat: 0.8,
                band: 1_200.,
                dub_reverse: false,
                chunk: 0.5,
                fall: 0.78,
                bounces: 14,
                diode: 0.5,
            },
        ),
        PHASER => Engine::Phaser(
            Box::new(phaser::Engine::new(sr)),
            phaser::Controls {
                motion: phaser::Motion::Sync,
                rate: 0.2,
                beats: 8.,
                depth: 0.76,
                centre: 725.,
                feedback: 0.6,
                stages: 8,
                dual: false,
                drift: 0.5,
                cross: 1.,
                sens: db(-12.),
                glide: 0.4,
                mix: 0.5,
                output: 1.,
                // PHASER 0.0.2's signature (its plugin's defaults): Space and Orbit at 50 %, Iron,
                // Round and Dark Top on.
                space: 0.5,
                orbit: 0.5,
                iron: true,
                round: true,
                dark: true,
            },
        ),
        _ => Engine::Reverb(
            Box::new(reverb::Engine::new(sr)),
            reverb_controls(1, 2.4, 20., 6_500., 0., 0.22),
        ),
    }
}

fn db(v: f32) -> f32 {
    10f32.powf(v / 20.)
}

/// REVERB's controls for the strip's values; the rest as REVERB's defaults.
fn reverb_controls(
    mode: usize,
    decay: f32,
    pre_ms: f32,
    tone: f32,
    drive: f32,
    mix: f32,
) -> reverb::Controls {
    reverb::Controls {
        mode: rmodes::Mode::from_index(mode),
        s: rmodes::Settings {
            decay,
            tone,
            size: 0.5 + 0.5,
            chorus: 0.35,
            early: 0.53 * 1.5,
            drip: 0.63,
            drive: 0.,
            swell: 0.9,
            breath: 0.12,
            rate: 0.17,
            rich: rmodes::Rich::SIGNATURE,
            polish: rmodes::Polish {
                soft_early: true,
                smooth: false,
                eq: true,
                duck: false,
            },
            spring_fix: rmodes::SpringFix::ALL,
        },
        predelay: pre_ms / 1000.,
        mix,
        comp: rcomp::CompSettings::knob(0., rcomp::CompStyle::Opto),
        diode: rwet::DiodeSettings::knob(drive, rwet::DiodeMode::SiSi),
    }
}

/// Writes the strip's setting into an engine's controls.
fn apply(e: &mut Engine, s: &Setting, clock: &Clock) {
    let k = s.k;
    let pct = |v: f32| v / 100.;
    let mix = pct(s.mix);
    match e {
        Engine::Diode(e, c) => {
            // ALIAS: glides over one 32-sample control block (ODD DIODE 0.0.3), not a step.
            e.set_trim(db(fuzz_auto(s.mode, k[0], k[3], k[1], k[2])), 32);
            use diode_k::Kind::*;
            let (up, down) = [
                (Germanium, Led),
                (Silicon, Silicon),
                (Germanium, Germanium),
                (Led, Led),
                (Silicon, Germanium),
            ][s.mode.min(4)];
            c.up = diode_k::Side {
                kind: up,
                cap: k[1] * 1e-9,
            };
            c.down = diode_k::Side {
                kind: down,
                cap: k[1] * 1e-9,
            };
            c.drive = db(k[0]);
            c.bias = k[2] / 100. * 0.6;
            c.blend = pct(k[3]);
            c.mix = mix;
        }
        Engine::Chorus(_, c) => {
            c.golden = if s.mode == 0 { 0.7 } else { 0. };
            c.rate = k[0];
            c.depth = pct(k[1]);
            c.width = pct(k[2]);
            c.age = pct(k[3]);
            c.mix = mix;
        }
        Engine::Delay(_, c) => {
            c.mode = [
                delay::Mode::Tape,
                delay::Mode::Bbd,
                delay::Mode::Dub,
                delay::Mode::Reverse,
                delay::Mode::Bounce,
            ][s.mode.min(4)];
            // Between two note values the time glides (so an LFO on Time wobbles like tape).
            let t = k[0].clamp(0., 13.);
            let (i, f) = (t.floor() as usize, t.fract());
            let beats = NOTES[i].1 + (NOTES[(i + 1).min(13)].1 - NOTES[i].1) * f;
            c.time = (beats * 60. / clock.tempo.clamp(20., 400.)).min(delay::MAX_TIME);
            c.chunk = (0.5 * 60. / clock.tempo.clamp(20., 400.)).min(delay::MAX_CHUNK);
            c.feedback = pct(k[1]);
            c.tone = k[2];
            c.width = pct(k[3]);
            c.mix = mix;
        }
        Engine::Phaser(_, c) => {
            c.motion = [
                phaser::Motion::Free,
                phaser::Motion::Sync,
                phaser::Motion::Hits,
            ][s.mode.min(2)];
            c.depth = pct(k[0]);
            c.centre = k[1];
            c.feedback = pct(k[2]);
            c.drift = pct(k[3]);
            c.mix = mix;
        }
        Engine::Reverb(_, c) => {
            *c = reverb_controls(s.mode, k[0], k[1], k[2], pct(k[3]), mix);
        }
    }
}

impl Engine {
    fn prepare(&mut self) {
        match self {
            Engine::Diode(e, c) => e.prepare(c),
            Engine::Chorus(e, c) => e.prepare(c),
            Engine::Delay(e, c) => e.prepare(c),
            Engine::Reverb(e, c) => e.prepare(c),
            Engine::Phaser(_, _) => {}
        }
    }

    fn settle(&mut self) {
        match self {
            Engine::Phaser(e, c) => e.settle(c),
            _ => self.prepare(),
        }
    }

    fn reset(&mut self) {
        match self {
            Engine::Diode(e, _) => e.reset(),
            Engine::Chorus(e, _) => e.reset(),
            Engine::Delay(e, _) => e.reset(),
            Engine::Reverb(e, _) => e.reset(),
            Engine::Phaser(e, _) => e.reset(),
        }
        self.settle();
    }

    /// Silence in and nothing left inside: only what moves by itself (LFOs, drift) moves on, so
    /// the next note finds it where it would have been.
    fn idle(&mut self, n: usize, transport: impl Fn(usize) -> phaser::Transport) {
        match self {
            Engine::Diode(..) => {}
            Engine::Chorus(e, c) => e.idle(n, c),
            Engine::Delay(e, c) => e.idle(n, c),
            Engine::Reverb(e, _) => e.idle(n),
            Engine::Phaser(e, c) => e.idle(n, c, transport),
        }
    }

    fn latency(&self) -> u32 {
        match self {
            Engine::Diode(_, _) => diode_k::LATENCY as u32,
            _ => 0,
        }
    }

    #[inline]
    fn process(&mut self, x: [f32; 2], clock: &Clock) -> [f32; 2] {
        match self {
            Engine::Diode(e, c) => e.process(x, 2, c),
            Engine::Chorus(e, c) => e.process(x, 2, c),
            Engine::Delay(e, c) => e.process(x, 2, c),
            Engine::Reverb(e, c) => e.process(x, 2, c),
            Engine::Phaser(e, c) => e.process(
                x,
                2,
                c,
                &phaser::Transport {
                    tempo: clock.tempo,
                    beat: clock.beat,
                },
            ),
        }
    }
}

/// Level makeup per strip (dB) at Mix 0, 10 … 100 %, so a strip plays near the dry level
/// whatever its Mix (delay and reverb mixes take dry away). Measured with
/// each strip alone at its default knobs on a drum + chord clip
/// (`cargo test --release --lib calibrate -- --ignored --nocapture`), capped at ±6 dB.
pub const MAKEUP: [[f32; 11]; N] = [
    [0.0, 0.1, 0.2, 0.2, 0.2, 0.2, 0.2, 0.1, 0.0, -0.1, -0.2], // DIODE
    [0.0, 0.3, 0.4, 0.3, 0.1, -0.2, 1.2, 2.5, 3.6, 4.1, 3.7],  // CHORUS
    [0.0, 0.9, 1.7, 2.4, 3.0, 3.2, 3.2, 2.8, 2.2, 1.4, 0.5],   // DELAY
    [0.0, 0.9, 1.8, 2.8, 3.9, 5.1, 6.2, 7.2, 7.9, 8.0, 7.6],   // REVERB
    [-0.5, -0.5, -0.4, -0.3, -0.2, -0.1, 0.0, 0.1, 0.2, 0.3, 0.4], // PHASER (MULTI's)
];

/// DIODE's auto-gain: the dB that bring the fuzzed sound to the loudness it has at the default
/// knobs, for each mode x DRIVE (0, 6 .. 36 dB) x BLEND (0, 50, 100 %), measured on the drum +
/// chord clip (`cargo test --release --lib fuzz_auto_table -- --ignored --nocapture`).
pub const FUZZ_AUTO: [[[f32; 3]; 7]; 5] = [
    [
        [14.1, 5.3, 0.2],
        [8.7, 4.5, 0.2],
        [3.5, 3.0, 0.2],
        [-1.8, 0.5, 0.2],
        [-6.0, -1.9, 0.2],
        [-8.6, -3.7, 0.2],
        [-10.0, -4.8, 0.2],
    ], // GE·LED
    [
        [8.1, 4.2, 0.2],
        [2.2, 2.3, 0.2],
        [-2.6, 0.1, 0.2],
        [-6.1, -1.8, 0.2],
        [-8.2, -3.3, 0.2],
        [-9.5, -4.4, 0.2],
        [-10.3, -5.1, 0.2],
    ], // SI·SI
    [
        [2.9, 2.8, 0.2],
        [-1.1, 1.2, 0.2],
        [-4.2, -0.5, 0.2],
        [-6.4, -2.0, 0.2],
        [-8.2, -3.3, 0.2],
        [-9.5, -4.4, 0.2],
        [-10.7, -5.4, 0.2],
    ], // GE·GE
    [
        [17.3, 5.6, 0.2],
        [11.3, 4.9, 0.2],
        [5.3, 3.4, 0.2],
        [-0.5, 1.0, 0.2],
        [-5.1, -1.4, 0.2],
        [-8.1, -3.3, 0.2],
        [-9.6, -4.4, 0.2],
    ], // LED·LED
    [
        [6.4, 3.9, 0.2],
        [1.1, 2.0, 0.2],
        [-3.2, -0.2, 0.2],
        [-6.4, -2.0, 0.2],
        [-8.3, -3.5, 0.2],
        [-9.6, -4.5, 0.2],
        [-10.5, -5.2, 0.2],
    ], // SI·GE
];
/// The same for CAP (1, 5, 22, 68, 150 nF), on top.
pub const FUZZ_AUTO_CAP: [f32; 5] = [-0.0, -0.0, 0.0, 0.1, 0.3];
/// BIAS at -100, -50, +50, +100 % for each mode x DRIVE (BLEND 0; it fades out towards BLEND 100,
/// where the harmonics side has no bias).
pub const FUZZ_AUTO_BIAS: [[[f32; 4]; 7]; 5] = [
    [
        [-1.8, -1.8, 13.3, 21.1],
        [-2.4, -2.3, 9.5, 19.6],
        [-3.0, -2.4, 5.4, 12.5],
        [-2.4, -1.7, 2.8, 6.2],
        [-1.4, -0.9, 1.3, 2.8],
        [-0.5, -0.3, 0.5, 1.0],
        [-0.1, -0.1, 0.1, 0.3],
    ], // GE·LED
    [
        [11.2, 1.1, 1.2, 11.4],
        [9.0, 1.5, 1.6, 9.3],
        [5.8, 1.4, 1.4, 6.0],
        [3.0, 0.8, 0.8, 3.1],
        [1.1, 0.3, 0.3, 1.2],
        [0.3, 0.1, 0.1, 0.3],
        [0.1, 0.0, 0.0, 0.1],
    ], // SI·SI
    [
        [19.0, 10.9, 11.2, 19.1],
        [15.8, 6.4, 6.6, 16.2],
        [8.2, 2.9, 3.0, 8.4],
        [3.5, 1.0, 1.1, 3.6],
        [1.1, 0.3, 0.3, 1.2],
        [0.3, 0.1, 0.1, 0.3],
        [0.1, 0.0, 0.0, 0.1],
    ], // GE·GE
    [
        [0.0, 0.0, -0.0, -0.0],
        [0.0, 0.0, -0.0, -0.0],
        [0.0, 0.0, 0.0, 0.0],
        [0.3, 0.1, 0.1, 0.4],
        [0.4, 0.1, 0.1, 0.4],
        [0.2, 0.1, 0.1, 0.3],
        [0.1, 0.0, 0.0, 0.1],
    ], // LED·LED
    [
        [21.1, 13.1, -0.6, 9.5],
        [19.2, 9.1, -0.6, 6.8],
        [11.1, 4.7, -0.4, 3.5],
        [5.1, 2.1, -0.2, 1.5],
        [1.9, 0.7, -0.1, 0.5],
        [0.5, 0.2, -0.0, 0.1],
        [0.1, 0.0, -0.0, 0.0],
    ], // SI·GE
];
pub const FUZZ_CAPS: [f32; 5] = [1., 5., 22., 68., 150.];

/// The auto-gain (dB) for DIODE's knobs as they show.
pub fn fuzz_auto(mode: usize, drive_db: f32, blend_pct: f32, cap_nf: f32, bias_pct: f32) -> f32 {
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let m = &FUZZ_AUTO[mode.min(4)];
    let d = (drive_db / 6.).clamp(0., 6.);
    let di = (d.floor() as usize).min(5);
    let b = (blend_pct / 50.).clamp(0., 2.);
    let bi = (b.floor() as usize).min(1);
    let row = |i: usize| lerp(m[i][bi], m[i][bi + 1], b - bi as f32);
    let main = lerp(row(di), row(di + 1), d - di as f32);
    // CAP on a log scale between the measured values.
    let c = cap_nf.clamp(FUZZ_CAPS[0], FUZZ_CAPS[4]);
    let ci = (0..4).rev().find(|&i| c >= FUZZ_CAPS[i]).unwrap_or(0);
    let ct = (c / FUZZ_CAPS[ci]).ln() / (FUZZ_CAPS[ci + 1] / FUZZ_CAPS[ci]).ln();
    let cap = lerp(FUZZ_AUTO_CAP[ci], FUZZ_AUTO_CAP[ci + 1], ct);
    // BIAS: between the measured points (0 % in the middle is no change), at this mode and drive.
    let bt = &FUZZ_AUTO_BIAS[mode.min(4)];
    let at = |i: usize, j: usize| match j {
        0 => bt[i][0],
        1 => bt[i][1],
        2 => 0.,
        3 => bt[i][2],
        _ => bt[i][3],
    };
    let p = ((bias_pct + 100.) / 50.).clamp(0., 4.);
    let pi = (p.floor() as usize).min(3);
    let brow = |i: usize| lerp(at(i, pi), at(i, pi + 1), p - pi as f32);
    // It fades out fast with BLEND: the harmonics side soon carries the level.
    let bias = lerp(brow(di), brow(di + 1), d - di as f32)
        * (1. - (blend_pct / 100.).clamp(0., 1.)).powi(3);
    (main + cap + bias).clamp(-24., 24.)
}

/// The makeup gain for a strip at a Mix (%).
pub fn makeup(i: usize, mix: f32) -> f32 {
    let x = (mix / 10.).clamp(0., 10.);
    let k = (x.floor() as usize).min(9);
    let row = &MAKEUP[i];
    let d = row[k] + (row[k + 1] - row[k]) * (x - k as f32);
    db(d.clamp(-6., 6.))
}

/// How long switching an effect on or off fades (s).
const FADE: f32 = 0.02;

/// DIODE starts from silence by running a little silence through it, so the DC blocker begins at
/// its steady offset.
/// `n` silent samples through DIODE so its DC blocker starts settled (4096 when there is time;
/// 1024 when it is switched on in the audio thread, where 4096 cost 2 ms).
fn prime(slot: &mut Slot, clock: &Clock, n: usize) {
    if matches!(slot.engine, Engine::Diode(..)) {
        let mut y = [0f32; 2];
        for _ in 0..n {
            y = slot.engine.process([0.; 2], clock);
        }
        slot.dc = Some(y);
    }
}

/// Below this an effect's input and output count as silence. Filters get stuck a hair above 0,
/// so not just 0; but any higher, and what is left inside could still turn a last digit of the
/// next note.
const SILENT: f32 = 1e-34;
/// How long both have to be silent before an effect falls asleep, in seconds: longer than any
/// gap inside it (DELAY's line holds 6 s).
const SLEEP_AFTER: [f32; N] = [1., 0.5, 6.5, 3., 0.5];

fn is_silent(buf: &[[f32; 2]]) -> bool {
    buf.iter().flatten().all(|x| x.abs() < SILENT)
}

struct Slot {
    engine: Engine,
    /// Samples it has been silent for with these settings (and tempo, and DIODE quality).
    silent_for: usize,
    settings: (Setting, f32, bool),
    /// 0 = off .. 1 = on.
    gain: f32,
    on: bool,
    /// Engine running (on, or still fading out).
    running: bool,
    /// DIODE with Bias puts out a steady offset (also when nothing comes in): a DC blocker on its
    /// output, started at the first value so the offset never leaves the slot (silence in,
    /// silence out). `None` until the first sample after a reset.
    dc: Option<[f32; 2]>,
    /// DIODE only: its input's level (instant up, 60 ms down). With no input it gives no output,
    /// so a modulated Bias cannot thump into the delay and reverb.
    heard: f32,
    /// Makeup gain now and where it is heading (set every block from the Mix).
    makeup: f32,
    makeup_to: f32,
}

pub struct Chain {
    slots: Vec<Slot>,
    /// `SLEEP_AFTER` in samples.
    sleep_after: [usize; N],
    step: f32,
    /// Makeup glide per sample (about 20 ms).
    makeup_k: f32,
    /// DC blocker coefficient (8 Hz).
    dc_k: f32,
    /// Peak of each effect's output (for the strips' meters), cleared by the reader.
    pub peaks: [f32; N],
    /// DIODE's quality: LIGHT (2x oversampling) instead of HIGH (4x, the default).
    pub fuzz_light: bool,
}

impl Chain {
    pub fn new(sr: f32) -> Self {
        Self {
            slots: (0..N)
                .map(|i| Slot {
                    engine: make(i, sr),
                    silent_for: 0,
                    settings: Default::default(),
                    gain: 0.,
                    on: false,
                    running: false,
                    dc: None,
                    makeup: 1.,
                    makeup_to: 1.,
                    heard: 0.,
                })
                .collect(),
            sleep_after: SLEEP_AFTER.map(|s| (s * sr) as usize),
            step: 1. / (FADE * sr),
            dc_k: 1. - (-std::f32::consts::TAU * 8. / sr).exp(),
            makeup_k: 1. - (-1. / (0.02 * sr)).exp(),
            peaks: [0.; N],
            fuzz_light: false,
        }
    }

    /// Before audio starts: the settings in, every engine settled, no fades.
    pub fn settle(&mut self, s: &[Setting; N], clock: &Clock) {
        let light = self.fuzz_light;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if let Engine::Diode(e, _) = &mut slot.engine {
                e.set_light(light);
            }
            apply(&mut slot.engine, &s[i], clock);
            slot.silent_for = 0;
            slot.engine.settle();
            prime(slot, clock, 4096);
            slot.makeup = makeup(i, s[i].mix);
            slot.makeup_to = slot.makeup;
            slot.on = s[i].on;
            slot.running = s[i].on;
            slot.gain = if s[i].on { 1. } else { 0. };
        }
    }

    pub fn reset(&mut self) {
        let clock = Clock {
            tempo: 120.,
            beat: None,
        };
        for slot in &mut self.slots {
            slot.silent_for = 0;
            slot.engine.reset();
            prime(slot, &clock, 4096);
        }
    }

    /// Latency of the effects that are on (samples).
    pub fn latency(&self) -> u32 {
        self.slots
            .iter()
            .filter(|s| s.on)
            .map(|s| s.engine.latency())
            .sum()
    }

    /// Where the phaser's sweep is (0..1) and how far each stage has drifted (a ratio), for a
    /// picture; `None` while it's off.
    pub fn sweep(&self) -> Option<(f32, [f32; 8])> {
        let slot = &self.slots[PHASER];
        let Engine::Phaser(e, c) = &slot.engine else {
            return None;
        };
        if !slot.running {
            return None;
        }
        let base = e.now.base[0];
        let octaves = (base / c.centre).log2() / 6.;
        let position = (octaves / c.depth.max(0.01) + 0.5).clamp(0., 1.);
        let drift = std::array::from_fn(|i| e.now.fc[0][i] / (base * phaser::SPREAD[i]));
        Some((position, drift))
    }

    /// How many effects are on but asleep.
    pub fn asleep(&self) -> usize {
        let slots = self.slots.iter().zip(self.sleep_after);
        slots
            .filter(|(s, n)| s.running && s.silent_for >= *n)
            .count()
    }

    /// True while any effect is active or still fading out.
    pub fn any_running(&self) -> bool {
        self.slots.iter().any(|s| s.running)
    }

    /// New settings, every 32 samples.
    pub fn update(&mut self, s: &[Setting; N], clock: &Clock) {
        let light = self.fuzz_light;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let settings = (s[i], clock.tempo, light);
            if settings != slot.settings {
                slot.settings = settings;
                slot.silent_for = 0;
            } else if slot.running && slot.silent_for >= self.sleep_after[i] {
                slot.engine.prepare();
                continue;
            }
            if let Engine::Diode(e, _) = &mut slot.engine {
                e.set_light(light);
            }
            if s[i].on && !slot.on && !slot.running {
                // Switched on from quiet: start clean.
                apply(&mut slot.engine, &s[i], clock);
                slot.engine.reset();
                prime(slot, clock, 1024);
                slot.running = true;
            }
            slot.on = s[i].on;
            slot.makeup_to = makeup(i, s[i].mix);
            if slot.running {
                apply(&mut slot.engine, &s[i], clock);
                slot.engine.prepare();
            }
        }
    }

    /// One sample through the chain in `order`.
    #[inline]
    pub fn process(&mut self, mut x: [f32; 2], order: &[usize; N], clock: &Clock) -> [f32; 2] {
        for &i in order {
            let slot = &mut self.slots[i];
            if !slot.running {
                continue;
            }
            slot.silent_for = 0;
            let mut y = slot.engine.process(x, clock);
            if matches!(slot.engine, Engine::Diode(..)) {
                let m = slot.dc.get_or_insert(y);
                for c in 0..2 {
                    m[c] += (y[c] - m[c]) * self.dc_k;
                    y[c] -= m[c];
                }
                // Open above -70 dBFS of input, closed at silence.
                let level = x[0].abs().max(x[1].abs());
                slot.heard = if level > slot.heard {
                    level
                } else {
                    slot.heard + (level - slot.heard) * self.dc_k * 0.33
                };
                let open = (slot.heard / 3e-4).min(1.);
                y = [y[0] * open, y[1] * open];
            }
            slot.makeup += (slot.makeup_to - slot.makeup) * self.makeup_k;
            y = [y[0] * slot.makeup, y[1] * slot.makeup];
            let target = if slot.on { 1. } else { 0. };
            if slot.gain != target {
                slot.gain = if slot.gain < target {
                    (slot.gain + self.step).min(1.)
                } else {
                    (slot.gain - self.step).max(0.)
                };
            }
            let g = slot.gain;
            x = [x[0] + (y[0] - x[0]) * g, x[1] + (y[1] - x[1]) * g];
            if g == 0. && !slot.on {
                slot.running = false;
            }
            let p = x[0].abs().max(x[1].abs());
            if p > self.peaks[i] {
                self.peaks[i] = p;
            }
        }
        x
    }

    /// Process a block of stereo frames effect-major in `order`, keeping each active effect
    /// engine hot in L1 cache and eliminating per-sample enum dispatch.
    pub fn process_block(
        &mut self,
        buf: &mut [[f32; 2]],
        order: &[usize; N],
        tempo: f32,
        start_beat: Option<f64>,
        per_beat: f64,
    ) {
        let step = self.step;
        let makeup_k = self.makeup_k;
        let dc_k = self.dc_k;
        for &i in order {
            let slot = &mut self.slots[i];
            if !slot.running {
                continue;
            }
            let transport = |idx: usize| phaser::Transport {
                tempo,
                beat: start_beat.map(|b| b + idx as f64 * per_beat),
            };
            let silent = is_silent(buf);
            if !silent {
                slot.silent_for = 0;
            } else if slot.silent_for >= self.sleep_after[i] {
                slot.engine.idle(buf.len(), transport);
                continue;
            }
            let target = if slot.on { 1. } else { 0. };
            let mut peak = self.peaks[i];
            let mut gain = slot.gain;
            let mut makeup = slot.makeup;
            let makeup_to = slot.makeup_to;

            macro_rules! finish_sample {
                ($x:expr, $y:expr) => {{
                    makeup += (makeup_to - makeup) * makeup_k;
                    let y = [$y[0] * makeup, $y[1] * makeup];
                    if gain != target {
                        gain = if gain < target {
                            (gain + step).min(1.)
                        } else {
                            (gain - step).max(0.)
                        };
                    }
                    let out = if gain == 1. {
                        y
                    } else {
                        [$x[0] + (y[0] - $x[0]) * gain, $x[1] + (y[1] - $x[1]) * gain]
                    };
                    let p = out[0].abs().max(out[1].abs());
                    if p > peak {
                        peak = p;
                    }
                    out
                }};
            }

            match &mut slot.engine {
                Engine::Diode(e, c) => {
                    for frame in buf.iter_mut() {
                        let x = *frame;
                        let mut y = e.process(x, 2, c);
                        let m = slot.dc.get_or_insert(y);
                        m[0] += (y[0] - m[0]) * dc_k;
                        y[0] -= m[0];
                        m[1] += (y[1] - m[1]) * dc_k;
                        y[1] -= m[1];
                        let level = x[0].abs().max(x[1].abs());
                        slot.heard = if level > slot.heard {
                            level
                        } else {
                            slot.heard + (level - slot.heard) * dc_k * 0.33
                        };
                        let open = (slot.heard / 3e-4).min(1.);
                        y = [y[0] * open, y[1] * open];
                        *frame = finish_sample!(x, y);
                        if gain == 0. && !slot.on {
                            slot.running = false;
                            break;
                        }
                    }
                }
                Engine::Chorus(e, c) => {
                    for frame in buf.iter_mut() {
                        let x = *frame;
                        let y = e.process(x, 2, c);
                        *frame = finish_sample!(x, y);
                        if gain == 0. && !slot.on {
                            slot.running = false;
                            break;
                        }
                    }
                }
                Engine::Delay(e, c) => {
                    for frame in buf.iter_mut() {
                        let x = *frame;
                        let y = e.process(x, 2, c);
                        *frame = finish_sample!(x, y);
                        if gain == 0. && !slot.on {
                            slot.running = false;
                            break;
                        }
                    }
                }
                Engine::Reverb(e, c) => {
                    let mut tmp = [[0f32; 2]; 32];
                    for chunk in buf.chunks_mut(32) {
                        let len = chunk.len();
                        tmp[..len].copy_from_slice(chunk);
                        e.process_block(&mut tmp[..len], c);
                        for (frame, &y) in chunk.iter_mut().zip(&tmp[..len]) {
                            let x = *frame;
                            *frame = finish_sample!(x, y);
                            if gain == 0. && !slot.on {
                                slot.running = false;
                                break;
                            }
                        }
                        if !slot.running {
                            break;
                        }
                    }
                }
                Engine::Phaser(e, c) => {
                    for (idx, frame) in buf.iter_mut().enumerate() {
                        let x = *frame;
                        let y = e.process(x, 2, c, &transport(idx));
                        *frame = finish_sample!(x, y);
                        if gain == 0. && !slot.on {
                            slot.running = false;
                            break;
                        }
                    }
                }
            }
            slot.gain = gain;
            slot.makeup = makeup;
            self.peaks[i] = peak;
            // With hardly any of the effect in the mix, what it still holds would go unnoticed.
            if silent && slot.on && slot.settings.0.mix >= 1. && is_silent(buf) {
                slot.silent_for += buf.len();
            } else {
                slot.silent_for = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_sleep_in_silence_and_wake_with_the_next_note() {
        let clock = Clock {
            tempo: 120.,
            beat: None,
        };
        // Everything with little that rings: PLAIN chorus, a quiet room and no repeats.
        let settings: [Setting; N] = std::array::from_fn(|i| Setting {
            on: SPECS[i].name != "DELAY" && SPECS[i].name != "REVERB",
            mode: SPECS[i].def_mode,
            k: std::array::from_fn(|j| SPECS[i].knobs[j].def),
            mix: SPECS[i].mix,
        });
        let on = settings.iter().filter(|s| s.on).count();
        let mut chain = Chain::new(48000.);
        chain.settle(&settings, &clock);
        let mut play = |loud: bool, blocks: usize| {
            let (mut most, mut t) = (0f32, 0);
            for _ in 0..blocks {
                let mut b = [[0f32; 2]; 32];
                for x in &mut b {
                    *x = [if loud {
                        (t as f32 * 0.05).sin() * 0.3
                    } else {
                        0.
                    }; 2];
                    t += 1;
                }
                chain.update(&settings, &clock);
                chain.process_block(&mut b, &DEFAULT_ORDER, 120., None, 0.);
                most = b.iter().flatten().fold(most, |most, x| most.max(x.abs()));
            }
            (most, chain.asleep())
        };
        assert_eq!(play(true, 300).1, 0);
        assert_eq!(play(false, 60 * 1500).1, on, "all asleep a minute later");
        let (most, asleep) = play(true, 300);
        assert_eq!(asleep, 0);
        assert!(most > 0.05, "{most}");
    }
}
