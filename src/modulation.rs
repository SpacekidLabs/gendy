//! Host parameters of the MOD page: three sources with settings, and an amount for every pair
//! of a source and a target.
use crate::{fx, percent, Limits, StartShape};
use gendy_dsp::{Envelope, Lfo, Modulation, Pace, SlowWalk, Target, Walk, SOURCES, TARGETS};
use nih_plug::prelude::*;
use std::sync::Arc;

pub const SOURCE_NAMES: [&str; SOURCES] = [
    "LFO", "Envelope", "Walk", "Velocity", "Wheel", "Key", "Pressure",
];
/// In the order of `gendy_dsp::Target`, as the host shows them.
pub const TARGET_NAMES: [&str; TARGETS] = [
    "Time drift",
    "Amplitude drift",
    "Points",
    "Roundness",
    "Evolution",
    "Smoothness",
    "Range",
    "Interact",
    "Pitch",
    "Tone",
    "Width",
    "Output",
    "Phaser centre",
    "Delay mix",
    "Reverb mix",
];
/// The effects behind the last three targets (`fx::SPECS` indices).
pub const TARGET_FX: [usize; 3] = [4, 2, 3];

/// Note values for SYNC, slowest first: the name and its length in beats.
const PACES: [(&str, f64); 14] = [
    ("8 bars", 32.),
    ("4 bars", 16.),
    ("2 bars", 8.),
    ("1 bar", 4.),
    ("1/2", 2.),
    ("1/2T", 4. / 3.),
    ("1/4", 1.),
    ("1/4T", 2. / 3.),
    ("1/8", 0.5),
    ("1/8T", 1. / 3.),
    ("1/16", 0.25),
    ("1/16T", 1. / 6.),
    ("1/32", 0.125),
    ("1/64", 0.0625),
];

/// What one source moves, and how far. Never renumber or rename the ids: sessions and presets
/// find the amounts by them.
#[derive(Params)]
pub struct RouteParams {
    #[id = "r-time"]
    time: FloatParam,
    #[id = "r-amp"]
    amplitude: FloatParam,
    #[id = "r-points"]
    points: FloatParam,
    #[id = "r-curve"]
    curve: FloatParam,
    #[id = "r-rate"]
    rate: FloatParam,
    #[id = "r-smooth"]
    smoothness: FloatParam,
    #[id = "r-range"]
    range: FloatParam,
    #[id = "r-int"]
    interact: FloatParam,
    #[id = "r-tone"]
    tone: FloatParam,
    #[id = "r-width"]
    width: FloatParam,
    #[id = "r-gain"]
    output: FloatParam,
    #[id = "r-phaser"]
    phaser: FloatParam,
    #[id = "r-delay"]
    delay: FloatParam,
    #[id = "r-reverb"]
    reverb: FloatParam,
}
/// The same for Pitch, which came later: apart, so hosts that go by place find the others where
/// they were.
#[derive(Params)]
pub struct PitchParams {
    #[id = "r-pitch"]
    pitch: FloatParam,
}
fn amount(source: usize, target: Target) -> FloatParam {
    let target = TARGET_NAMES[target as usize];
    FloatParam::new(
        format!("{} to {target}", SOURCE_NAMES[source]),
        0.,
        FloatRange::Linear { min: -1., max: 1. },
    )
    .with_smoother(SmoothingStyle::Linear(25.))
    .with_step_size(0.01)
    .with_value_to_string(Arc::new(signed))
    .with_string_to_value(Arc::new(|text| {
        let text = text.trim().trim_end_matches('%').replace('−', "-");
        text.trim().parse::<f32>().ok().map(|v| v / 100.)
    }))
}
impl RouteParams {
    fn new(source: usize) -> Self {
        let amount = |target| amount(source, target);
        Self {
            time: amount(Target::Time),
            amplitude: amount(Target::Amplitude),
            points: amount(Target::Points),
            curve: amount(Target::Curve),
            rate: amount(Target::Rate),
            smoothness: amount(Target::Smoothness),
            range: amount(Target::Range),
            interact: amount(Target::Interact),
            tone: amount(Target::Tone),
            width: amount(Target::Width),
            output: amount(Target::Output),
            phaser: amount(Target::Phaser),
            delay: amount(Target::Delay),
            reverb: amount(Target::Reverb),
        }
    }
}
impl ModParams {
    /// What a source moves, in the order of `gendy_dsp::Target`.
    pub fn amounts(&self, source: usize) -> [&FloatParam; TARGETS] {
        let route = &self.routes[source];
        [
            &route.time,
            &route.amplitude,
            &route.points,
            &route.curve,
            &route.rate,
            &route.smoothness,
            &route.range,
            &route.interact,
            &self.pitch[source].pitch,
            &route.tone,
            &route.width,
            &route.output,
            &route.phaser,
            &route.delay,
            &route.reverb,
        ]
    }
}
/// An amount with its sign.
pub fn signed(v: f32) -> String {
    match (v * 100.).round() as i32 {
        0 => "0%".into(),
        v if v < 0 => format!("−{}%", -v),
        v => format!("+{v}%"),
    }
}
/// One speed in two units: Hz, or a note value while SYNC is on.
#[derive(Params)]
pub struct PaceParams {
    #[id = "hz"]
    pub hz: FloatParam,
    #[id = "note"]
    pub note: IntParam,
    #[id = "sync"]
    pub sync: BoolParam,
}
impl PaceParams {
    fn new(name: &str, hz: f32, max: f32, note: i32) -> Self {
        Self {
            hz: FloatParam::new(
                name,
                hz,
                FloatRange::Skewed {
                    min: 0.02,
                    max,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_value_to_string(Arc::new(|v| {
                if v < 1. {
                    format!("{v:.2} Hz")
                } else {
                    format!("{v:.1} Hz")
                }
            })),
            note: IntParam::new(
                format!("{name} synced"),
                note,
                IntRange::Linear {
                    min: 0,
                    max: PACES.len() as i32 - 1,
                },
            )
            .with_value_to_string(Arc::new(|v| pace(v).0.to_owned())),
            sync: BoolParam::new(format!("{name} sync"), true),
        }
    }
    pub fn dsp(&self) -> Pace {
        if self.sync.value() {
            Pace::Beats(pace(self.note.value()).1)
        } else {
            Pace::Hz(self.hz.value())
        }
    }
}
fn pace(note: i32) -> (&'static str, f64) {
    PACES[(note.max(0) as usize).min(PACES.len() - 1)]
}
#[derive(Params)]
pub struct ModParams {
    #[id = "lfo-shape"]
    pub lfo_shape: EnumParam<StartShape>,
    #[nested(id_prefix = "lfo", group = "MOD")]
    pub lfo_pace: PaceParams,
    #[id = "lfo-phase"]
    pub lfo_phase: FloatParam,
    #[id = "lfo-fade"]
    pub lfo_fade: FloatParam,
    #[id = "env-attack"]
    pub attack: FloatParam,
    #[id = "env-decay"]
    pub decay: FloatParam,
    #[id = "env-sustain"]
    pub sustain: FloatParam,
    #[id = "env-release"]
    pub release: FloatParam,
    #[nested(id_prefix = "walk", group = "MOD")]
    pub walk_pace: PaceParams,
    #[id = "walk-smooth"]
    pub walk_smoothness: FloatParam,
    #[id = "walk-range"]
    pub walk_range: FloatParam,
    #[id = "walk-barriers"]
    pub walk_barriers: EnumParam<Limits>,
    /// By source.
    #[nested(array, group = "MOD amounts")]
    routes: [RouteParams; SOURCES],
    #[nested(array, group = "MOD amounts")]
    pitch: [PitchParams; SOURCES],
}
/// Milliseconds under a second.
fn seconds(v: f32) -> String {
    if v < 0.0005 {
        "Off".into()
    } else if v < 0.9995 {
        format!("{:.0} ms", v * 1000.)
    } else {
        format!("{v:.1} s")
    }
}
fn time(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    let factor = FloatRange::skew_factor(-2.);
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor })
        .with_value_to_string(Arc::new(seconds))
}
impl Default for ModParams {
    fn default() -> Self {
        Self {
            lfo_shape: EnumParam::new("LFO shape", StartShape::Sine),
            lfo_pace: PaceParams::new("LFO rate", 1., 20., 6),
            lfo_phase: FloatParam::new("LFO phase", 0., FloatRange::Linear { min: 0., max: 1. })
                .with_value_to_string(Arc::new(|v| format!("{:.0}°", v * 360.))),
            lfo_fade: time("LFO fade in", 0., 0., 10.),
            attack: time("Mod attack", 0.08, 0.001, 10.),
            decay: time("Mod decay", 0.6, 0.005, 10.),
            sustain: percent("Mod sustain", 0.4),
            release: time("Mod release", 0.9, 0.005, 10.),
            walk_pace: PaceParams::new("Walk speed", 4., 50., 8),
            walk_smoothness: percent("Walk smoothness", 0.55),
            walk_range: percent("Walk range", 0.85),
            walk_barriers: EnumParam::new("Walk barriers", Limits::Reflect),
            routes: std::array::from_fn(RouteParams::new),
            pitch: std::array::from_fn(|source| PitchParams {
                pitch: amount(source, Target::Pitch),
            }),
        }
    }
}
impl ModParams {
    /// Everything as the sound needs it; the amounts slide on by `steps` samples.
    pub fn dsp(&self, steps: u32) -> Modulation {
        Modulation {
            lfo: Lfo {
                shape: self.lfo_shape.value().dsp(),
                pace: self.lfo_pace.dsp(),
                phase: self.lfo_phase.value(),
                fade: self.lfo_fade.value(),
            },
            envelope: Envelope {
                attack: self.attack.value(),
                decay: self.decay.value(),
                sustain: self.sustain.value(),
                release: self.release.value(),
            },
            walk: SlowWalk {
                pace: self.walk_pace.dsp(),
                walk: Walk {
                    smoothness: self.walk_smoothness.value(),
                    range: self.walk_range.value(),
                },
                barrier: self.walk_barriers.value().dsp(),
            },
            routes: std::array::from_fn(|source| {
                self.amounts(source).map(|p| p.smoothed.next_step(steps))
            }),
        }
    }
}
/// Move one effect by what the MOD page sends to it (-1..=1 is the knob's whole way).
pub fn move_fx(effect: usize, by: f32, s: &mut fx::Setting) {
    if by == 0. {
        return;
    }
    if effect == TARGET_FX[0] {
        // The phaser's Centre.
        let range = crate::fx_range(&fx::SPECS[effect].knobs[1]);
        s.k[1] = range.unnormalize((range.normalize(s.k[1]) + by).clamp(0., 1.));
    } else {
        s.mix = (s.mix + by * 100.).clamp(0., 100.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gendy_dsp::Source;

    #[test]
    fn nothing_is_routed_until_you_do_it() {
        assert!(!ModParams::default().dsp(1).active());
    }
    #[test]
    fn the_amounts_are_in_the_order_of_the_sound() {
        let p = ModParams::default();
        let amounts = p.amounts(Source::Walk as usize);
        for (target, name) in [
            (Target::Time, "Walk to Time drift"),
            (Target::Curve, "Walk to Roundness"),
            (Target::Interact, "Walk to Interact"),
            (Target::Pitch, "Walk to Pitch"),
            (Target::Tone, "Walk to Tone"),
            (Target::Output, "Walk to Output"),
            (Target::Phaser, "Walk to Phaser centre"),
            (Target::Reverb, "Walk to Reverb mix"),
        ] {
            assert_eq!(amounts[target as usize].name(), name);
        }
        for (i, name) in ["PHASER", "DELAY", "REVERB"].into_iter().enumerate() {
            assert_eq!(fx::SPECS[TARGET_FX[i]].name, name);
        }
        assert_eq!(fx::SPECS[TARGET_FX[0]].knobs[1].name, "CENTRE");
    }
    #[test]
    fn amounts_read_as_they_are_written() {
        let p = RouteParams::new(0);
        for v in [-1., -0.35, 0., 0.07, 1.] {
            let text = signed(v);
            let back = p.time.string_to_normalized_value(&text).unwrap();
            assert!((p.time.preview_plain(back) - v).abs() < 1e-4, "{text}");
        }
    }
    #[test]
    fn effects_move_within_their_knobs() {
        let mut s = fx::Setting {
            on: true,
            mode: 0,
            k: fx::SPECS[4].knobs.map(|k| k.def),
            mix: 50.,
        };
        let before = s.k;
        move_fx(4, 0., &mut s);
        assert_eq!(s.k, before);
        move_fx(4, 0.2, &mut s);
        assert!(s.k[1] > before[1] && s.k[0] == before[0] && s.mix == 50.);
        move_fx(4, 1., &mut s);
        assert_eq!(s.k[1], 5000.);
        move_fx(3, -0.2, &mut s);
        assert!((s.mix - 30.).abs() < 1e-3);
        move_fx(2, 1., &mut s);
        assert_eq!(s.mix, 100.);
    }
}
