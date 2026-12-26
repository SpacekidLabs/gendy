//! What the die rolls besides the sound: MOD routes and effects, if you ticked them in its
//! right-click menu. Without them it clears both, as it always did.
use crate::{fx, sound::Value, GendyParams, Limits, StartShape};
use gendy_dsp::{Dice, Source, Target, SOURCES, TARGETS};
use nih_plug::prelude::*;
use std::path::{Path, PathBuf};

/// What is ticked. Remembered for every window, like the window size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    pub modulation: bool,
    pub fx: bool,
}
impl Extras {
    fn file() -> Option<PathBuf> {
        crate::update_check::settings_file("GENDY").map(|f| f.with_file_name("dice.txt"))
    }
    /// As last chosen, here or in another window.
    pub fn last() -> Option<Self> {
        Self::load(&Self::file()?)
    }
    pub fn remember(self) {
        if let Some(file) = Self::file() {
            self.save(&file);
        }
    }
    fn load(file: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(file).ok()?;
        let has = |word| text.split_whitespace().any(|w| w == word);
        Some(Self {
            modulation: has("mod"),
            fx: has("fx"),
        })
    }
    fn save(self, file: &Path) {
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let words = [(self.modulation, "mod "), (self.fx, "fx ")];
        let text: String = words.iter().filter(|w| w.0).map(|w| w.1).collect();
        let _ = std::fs::write(file, text);
    }
}

/// Every parameter of a new sound.
pub fn roll(p: &GendyParams, seed: u64, extras: Extras) -> Vec<Value> {
    let mut values = p.sound(&gendy_dsp::random_sound(seed));
    let effects = extras.fx.then(|| effects(seed));
    if let Some(effects) = &effects {
        for (setting, f) in effects.iter().zip(&p.fx).filter(|(s, _)| s.on) {
            put(&mut values, &f.on, true);
            put(&mut values, &f.mode, setting.mode as i32);
            for (j, k) in setting.k.iter().enumerate() {
                put(&mut values, f.knob(j), *k);
            }
            put(&mut values, &f.mix, setting.mix);
        }
    }
    if extras.modulation {
        // How far up a knob is, to move it to where it has room.
        let knob = |param: ParamPtr| {
            let value = values.iter().find(|v| v.param == param);
            value.map_or(0.5, |v| v.normalized)
        };
        let mut place = [None; TARGETS];
        place[Target::Amplitude as usize] = Some(knob(p.amplitude.as_ptr()));
        place[Target::Time as usize] = Some(knob(p.time.as_ptr()));
        place[Target::Points as usize] = Some(knob(p.points.as_ptr()));
        place[Target::Curve as usize] = Some(knob(p.curve.as_ptr()));
        place[Target::Rate as usize] = Some(knob(p.rate.as_ptr()));
        place[Target::Tone as usize] = Some(knob(p.tone.as_ptr()));
        place[Target::Width as usize] = Some(knob(p.width.as_ptr()));
        place[Target::Interact as usize] =
            Some(knob(p.interact.amount.as_ptr())).filter(|amount| *amount > 0.);
        for (target, effect) in Target::SHARED.into_iter().zip(crate::modulation::TARGET_FX) {
            if effects.as_ref().is_some_and(|effects| effects[effect].on) {
                let f = &p.fx[effect];
                let param = match target {
                    Target::Phaser => f.knob(1).as_ptr(),
                    _ => f.mix.as_ptr(),
                };
                place[target as usize] = Some(knob(param));
            }
        }
        let m = &p.modulation;
        let roll = routes(seed, &place);
        put(&mut values, &m.lfo_shape, roll.lfo_shape);
        put(&mut values, &m.lfo_pace.note, roll.lfo_note);
        put(&mut values, &m.lfo_fade, roll.lfo_fade);
        put(&mut values, &m.attack, roll.envelope[0]);
        put(&mut values, &m.decay, roll.envelope[1]);
        put(&mut values, &m.sustain, roll.envelope[2]);
        put(&mut values, &m.release, roll.envelope[3]);
        put(&mut values, &m.walk_pace.note, roll.walk_note);
        put(&mut values, &m.walk_smoothness, roll.walk_smoothness);
        put(&mut values, &m.walk_barriers, roll.walk_barriers);
        for (source, amounts) in roll.amounts.iter().enumerate() {
            for (param, amount) in m.amounts(source).into_iter().zip(amounts) {
                put(&mut values, param, *amount);
            }
        }
    }
    values
}
fn put<P: Param>(values: &mut [Value], param: &P, plain: P::Plain) {
    let ptr = param.as_ptr();
    if let Some(value) = values.iter_mut().find(|v| v.param == ptr) {
        value.normalized = param.preview_normalized(plain);
    }
}

struct Routes {
    lfo_shape: StartShape,
    lfo_note: i32,
    lfo_fade: f32,
    /// Attack, decay, sustain, release.
    envelope: [f32; 4],
    walk_note: i32,
    walk_smoothness: f32,
    walk_barriers: Limits,
    amounts: [[f32; TARGETS]; SOURCES],
}
/// Two to four routes to targets that are heard now: those with a place, how far up they are.
/// Never Pitch, which is for tuning, nor Output, which is for the level.
fn routes(seed: u64, place: &[Option<f32>; TARGETS]) -> Routes {
    // Not the numbers that made the sound.
    let mut d = Dice::new(seed ^ 0x6d6f_6475_6c61_7465);
    let mut amounts = [[0.; TARGETS]; SOURCES];
    // More than once: more often.
    const FIRST: [Target; 8] = [
        Target::Tone,
        Target::Tone,
        Target::Curve,
        Target::Curve,
        Target::Points,
        Target::Interact,
        Target::Interact,
        Target::Amplitude,
    ];
    const LATER: [Target; 7] = [
        Target::Width,
        Target::Time,
        Target::Rate,
        Target::Phaser,
        Target::Phaser,
        Target::Delay,
        Target::Reverb,
    ];
    const MOVERS: [Source; 3] = [Source::Lfo, Source::Envelope, Source::Walk];
    const PLAYED: [Source; 3] = [Source::Velocity, Source::Velocity, Source::Key];
    let heard = |from: &[Target]| -> Vec<Target> {
        let heard = from.iter().filter(|t| place[**t as usize].is_some());
        heard.copied().collect()
    };
    let (first, mut all) = (heard(&FIRST), heard(&FIRST));
    all.extend(heard(&LATER));
    if first.is_empty() {
        all.clear();
    }
    let count = d.pick(&[2, 2, 3, 3, 4]);
    for n in 0..count {
        if all.is_empty() {
            break;
        }
        // The first one moves by itself and is easy to hear.
        let target = d.pick(if n == 0 { &first } else { &all });
        all.retain(|t| *t != target);
        let source = if n > 0 && d.chance(0.25) {
            d.pick(&PLAYED)
        } else {
            d.pick(&MOVERS)
        };
        let shared = Target::SHARED.contains(&target);
        let size = d.between(0.15, if shared { 0.4 } else { 0.6 });
        let at = place[target as usize].unwrap_or(0.5);
        let up = d.chance(if at < 0.35 {
            1.
        } else if at > 0.65 {
            0.
        } else {
            0.5
        });
        amounts[source as usize][target as usize] = if up { size } else { -size };
    }
    Routes {
        lfo_shape: d.pick(&[
            StartShape::Sine,
            StartShape::Sine,
            StartShape::Triangle,
            StartShape::Saw,
            StartShape::Pulse,
            StartShape::Random,
        ]),
        // Four bars to 1/16, mostly between a bar and 1/8.
        lfo_note: d.pick(&[1, 2, 3, 3, 4, 4, 6, 6, 8, 8, 10]),
        lfo_fade: if d.chance(0.25) { d.ratio(0.2, 3.) } else { 0. },
        envelope: [
            if d.chance(0.6) {
                d.ratio(0.002, 0.05)
            } else {
                d.ratio(0.05, 1.5)
            },
            d.ratio(0.08, 2.5),
            d.between(0., 0.8),
            d.ratio(0.1, 2.5),
        ],
        walk_note: d.pick(&[4, 6, 6, 8, 8, 10, 12]),
        walk_smoothness: d.between(0.1, 0.9),
        walk_barriers: d.pick(&[Limits::Reflect, Limits::Reflect, Limits::Wrap, Limits::Fold]),
        amounts,
    }
}
/// One to three effects, in the middle of what their knobs do.
fn effects(seed: u64) -> [fx::Setting; fx::N] {
    let mut d = Dice::new(seed ^ 0x6566_6665_6374_7321);
    let mut effects: [fx::Setting; fx::N] = std::array::from_fn(|i| {
        let spec = &fx::SPECS[i];
        let mut between = |low, high| d.between(low, high);
        let (k, mix) = match spec.name {
            // Drive, Cap, Bias, Blend.
            "DIODE" => (
                [
                    between(12., 26.),
                    12. * 5f32.powf(between(0., 1.)),
                    between(-25., 25.),
                    between(10., 50.),
                ],
                between(25., 65.),
            ),
            // Rate, Depth, Width, Age.
            "CHORUS" => (
                [
                    0.1 * 30f32.powf(between(0., 1.)),
                    between(20., 85.),
                    between(0., 100.),
                    between(0., 70.),
                ],
                between(20., 60.),
            ),
            // Time (1/16 to 3/4), Feedback, Tone, Width.
            "DELAY" => (
                [
                    between(2., 12.99).floor(),
                    between(15., 60.),
                    1000. * 9f32.powf(between(0., 1.)),
                    between(20., 100.),
                ],
                between(12., 40.),
            ),
            // Decay, Pre, Tone, Drive.
            "REVERB" => (
                [
                    0.6 * 12f32.powf(between(0., 1.)),
                    between(0., 60.),
                    2500. * 5f32.powf(between(0., 1.)),
                    (between(-90., 45.)).max(0.),
                ],
                between(10., 45.),
            ),
            // Depth, Centre, Feedback, Drift.
            _ => (
                [
                    between(30., 100.),
                    300. * 8f32.powf(between(0., 1.)),
                    between(0., 70.),
                    between(0., 100.),
                ],
                between(30., 70.),
            ),
        };
        let mode = (between(0., 1.) * spec.modes.len() as f32) as usize;
        fx::Setting {
            on: false,
            mode: mode.min(spec.modes.len() - 1),
            k,
            mix,
        }
    });
    // Reverb and delay more often than the diodes.
    let mut left = vec![0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4];
    for _ in 0..d.pick(&[1, 2, 2, 3]) {
        let effect = d.pick(&left);
        left.retain(|e| *e != effect);
        effects[effect].on = true;
    }
    effects
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound;
    use gendy_dsp::{Clock, Engine, Envelope, Lfo, Modulation, Pace, SlowWalk, Walk};

    const BOTH: Extras = Extras {
        modulation: true,
        fx: true,
    };
    fn only(modulation: bool, fx: bool) -> Extras {
        Extras { modulation, fx }
    }
    fn plain(values: &[Value], param: ParamPtr) -> f32 {
        let value = values.iter().find(|v| v.param == param).unwrap();
        unsafe { param.preview_plain(value.normalized) }
    }
    #[test]
    fn without_ticks_it_rolls_as_it_always_did_and_ticks_only_add() {
        let p = GendyParams::default();
        let is_extra = |param: ParamPtr| {
            let m = &p.modulation;
            let mut own: Vec<ParamPtr> = m.param_map().into_iter().map(|(_, p, _)| p).collect();
            own.extend(p.fx.iter().flat_map(|f| f.param_map()).map(|(_, p, _)| p));
            own.contains(&param)
        };
        for seed in 0..100 {
            let before = p.sound(&gendy_dsp::random_sound(seed));
            for extras in [
                Extras::default(),
                only(true, false),
                only(false, true),
                BOTH,
            ] {
                let now = roll(&p, seed, extras);
                assert_eq!(now.len(), before.len());
                for (a, b) in now.iter().zip(&before) {
                    assert!(a.param == b.param && (0. ..=1.).contains(&a.normalized));
                    if extras == Extras::default() || !is_extra(a.param) {
                        assert_eq!(a.normalized.to_bits(), b.normalized.to_bits());
                    }
                }
                let on = p.fx.iter().filter(|f| plain(&now, f.on.as_ptr()) > 0.5);
                assert_eq!((1..=3).contains(&on.count()), extras.fx);
                let amounts = (0..SOURCES).flat_map(|source| p.modulation.amounts(source));
                let routes = amounts.filter(|a| plain(&now, a.as_ptr()) != 0.).count();
                assert_eq!((2..=4).contains(&routes), extras.modulation, "{routes}");
                for source in 0..SOURCES {
                    let amounts = p.modulation.amounts(source);
                    for target in [Target::Pitch, Target::Output] {
                        assert_eq!(plain(&now, amounts[target as usize].as_ptr()), 0.);
                    }
                    // Nothing goes to an effect that is off.
                    for (target, effect) in
                        Target::SHARED.into_iter().zip(crate::modulation::TARGET_FX)
                    {
                        let to = plain(&now, amounts[target as usize].as_ptr());
                        assert!(to == 0. || plain(&now, p.fx[effect].on.as_ptr()) > 0.5);
                    }
                }
            }
        }
        // Back returns to it: every parameter is one that Undo keeps.
        assert_eq!(sound::current(&p).len(), roll(&p, 1, BOTH).len());
    }
    /// Level and peak of a chord with everything on it, as the plugin plays it.
    fn level(seed: u64, extras: Extras) -> (f32, f32) {
        let p = GendyParams::default();
        let values = roll(&p, seed, extras);
        let plain = |param: ParamPtr| plain(&values, param);
        let s = gendy_dsp::random_sound(seed);
        let m = &p.modulation;
        // The sources' own settings come from the same roll as the values.
        let own = routes(seed, &[Some(0.5); TARGETS]);
        let beats = |note: i32| {
            [
                32.,
                16.,
                8.,
                4.,
                2.,
                4. / 3.,
                1.,
                2. / 3.,
                0.5,
                1. / 3.,
                0.25,
                1. / 6.,
                0.125,
            ][note as usize]
        };
        let modulation = Modulation {
            lfo: Lfo {
                shape: own.lfo_shape.dsp(),
                pace: Pace::Beats(beats(plain(m.lfo_pace.note.as_ptr()).round() as i32)),
                phase: 0.,
                fade: plain(m.lfo_fade.as_ptr()),
            },
            envelope: Envelope {
                attack: plain(m.attack.as_ptr()),
                decay: plain(m.decay.as_ptr()),
                sustain: plain(m.sustain.as_ptr()),
                release: plain(m.release.as_ptr()),
            },
            walk: SlowWalk {
                pace: Pace::Beats(beats(plain(m.walk_pace.note.as_ptr()).round() as i32)),
                walk: Walk {
                    smoothness: plain(m.walk_smoothness.as_ptr()),
                    range: plain(m.walk_range.as_ptr()),
                },
                barrier: own.walk_barriers.dsp(),
            },
            routes: std::array::from_fn(|source| m.amounts(source).map(|a| plain(a.as_ptr()))),
        };
        let effects: [fx::Setting; fx::N] = std::array::from_fn(|i| fx::Setting {
            on: plain(p.fx[i].on.as_ptr()) > 0.5,
            mode: plain(p.fx[i].mode.as_ptr()).round() as usize,
            k: std::array::from_fn(|j| plain(p.fx[i].knob(j).as_ptr())),
            mix: plain(p.fx[i].mix.as_ptr()),
        });
        let mut e = Engine::new(48000.);
        e.restart_shapes(s.shape, s.points);
        let mut chain = fx::Chain::new(48000.);
        let clock = fx::Clock {
            tempo: 120.,
            beat: None,
        };
        chain.settle(&effects, &clock);
        for note in [48, 60, 67] {
            e.note_on(0, note, 0.8);
        }
        let place = Clock {
            tempo: 120.,
            beat: None,
        };
        let (mut energy, mut peak, mut count) = (0., 0f32, 0f32);
        let start = (s.attack * 48000.) as usize + 4800;
        for block in 0..(start + 96_000) / 32 {
            let mut b = [[0f32; 2]; 32];
            let mut now = effects;
            for (target, effect) in Target::SHARED.into_iter().zip(crate::modulation::TARGET_FX) {
                crate::modulation::move_fx(effect, e.shared(&modulation, target), &mut now[effect]);
            }
            chain.update(&now, &clock);
            if modulation.active() {
                e.render_modulated(&s, &modulation, &place, &mut b);
            } else {
                e.render_block(&s, &mut b);
            }
            if chain.any_running() {
                b.iter_mut().flatten().for_each(|x| *x *= crate::FX_PAD);
                chain.process_block(&mut b, &fx::DEFAULT_ORDER, 120., None, 0.);
                let out = b.iter_mut().flatten();
                out.for_each(|x| *x = crate::limit(*x / crate::FX_PAD));
            }
            for x in b.iter().flatten() {
                assert!(x.is_finite(), "{seed}");
                peak = peak.max(x.abs());
                if block * 32 >= start {
                    energy += x * x;
                    count += 1.;
                }
            }
        }
        (10. * (energy / count).log10(), 20. * peak.log10())
    }
    #[test]
    fn rolls_with_mod_and_effects_are_about_as_loud_as_without() {
        let check = |extras: Extras, seeds: std::ops::Range<u64>| {
            for seed in seeds {
                let (alone, _) = level(seed, Extras::default());
                let (rms, peak) = level(seed, extras);
                let apart = rms - alone;
                // The die alone allows as much between two sounds.
                assert!((-15. ..9.).contains(&apart), "{extras:?} {seed}: {apart}");
                assert!(peak < -3., "{extras:?} {seed}: {peak}");
            }
        };
        std::thread::scope(|scope| {
            for extras in [only(true, false), only(false, true), BOTH] {
                scope.spawn(move || check(extras, 0..12));
                scope.spawn(move || check(extras, 40..52));
            }
        });
    }
    #[test]
    fn the_ticks_are_remembered() {
        let folder = std::env::temp_dir().join(format!("gendy-dice-{}", std::process::id()));
        let file = folder.join("GENDY/dice.txt");
        assert_eq!(Extras::load(&file), None);
        for extras in [
            BOTH,
            only(true, false),
            only(false, true),
            Extras::default(),
        ] {
            extras.save(&file);
            assert_eq!(Extras::load(&file), Some(extras));
        }
        std::fs::write(&file, "nonsense modfx").unwrap();
        assert_eq!(Extras::load(&file), Some(Extras::default()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
