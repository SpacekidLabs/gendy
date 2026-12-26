//! What each effect does with its knobs and its mode as they are now, for the strips on the FX
//! page. The diodes and the phaser are worked out with the engines' own maths. The chorus, the
//! delay and the reverb are simplified from how their modes work, on a time axis that the main knob
//! stretches, so that both its ends stay readable.
use crate::{
    fx::{Setting, NOTES, PHASER},
    fx_page::dim,
    theme::t,
    visuals::{area, Sweep},
};
use eng_diode::diode::{harmonics, Clipper, Kind, Side};
use eng_phaser::phaser;
use nih_plug_egui::egui::*;
use std::f32::consts::TAU;

/// Points in a unit square, y down.
type Line = Vec<(f32, f32)>;

const DIODES: [(Kind, Kind); 5] = [
    (Kind::Germanium, Kind::Led),
    (Kind::Silicon, Kind::Silicon),
    (Kind::Germanium, Kind::Germanium),
    (Kind::Led, Kind::Led),
    (Kind::Silicon, Kind::Germanium),
];
/// One cycle of a 440 Hz sine through the clipping circuit and the odd harmonics, at its own
/// peak: how loud it is, is up to the effect's auto-gain.
fn diode(s: &Setting) -> Line {
    const STEPS: usize = 160;
    let (up, down) = DIODES[s.mode.min(4)];
    let norm = 1. / (up.knee() + down.knee());
    let [up, down] = [up, down].map(|kind| Side {
        kind,
        cap: s.k[1] * 1e-9,
    });
    let (drive, bias, blend) = (10f32.powf(s.k[0] / 20.), s.k[2] / 100. * 0.6, s.k[3] / 100.);
    let mut clipper = Clipper::default();
    let mut wave = [0.; STEPS + 1];
    // The first cycle settles the capacitor.
    for i in 0..STEPS * 2 + 1 {
        let x = 0.5 * (i as f32 / STEPS as f32 * TAU).sin();
        let volts = x * drive * 0.5 + bias;
        let clipped = clipper.process(volts, &up, &down, 1. / (440. * STEPS as f32)) * norm;
        let odd = 0.5 * harmonics(x * 3.981, &[0.8, 0.7, 0.6, 0.45, 0.35]);
        if i >= STEPS {
            wave[i - STEPS] = clipped * (1. - blend) + odd * blend;
        }
    }
    let mean = wave[1..].iter().sum::<f32>() / STEPS as f32;
    let peak = wave
        .iter()
        .fold(1e-6f32, |peak, y| peak.max((y - mean).abs()));
    let points = wave.iter().enumerate();
    points
        .map(|(i, y)| (i as f32 / STEPS as f32, 0.5 - 0.46 * (y - mean) / peak))
        .collect()
}
/// How much of each pitch comes through, 40 Hz to 16 kHz, where the sweep is now.
fn notches(s: &Setting, sweep: &Sweep) -> Line {
    let (position, drift) = sweep.load();
    let base = phaser::sweep_hz(position, s.k[0] / 100., s.k[1]);
    let stages: [f32; Sweep::STAGES] =
        std::array::from_fn(|i| (base * phaser::SPREAD[i] * drift[i]).clamp(10., 20_000.));
    let mix = s.mix / 100.;
    let (dry, wet) = ((2. * (1. - mix)).min(1.), (2. * mix).min(1.));
    let feedback = (s.k[2] / 100.).min(phaser::MAX_FEEDBACK);
    (0..=180)
        .map(|i| i as f32 / 180.)
        .map(|x| {
            let hz = 40. * 400f32.powf(x);
            let level = phaser::response(
                hz,
                &stages,
                Sweep::STAGES,
                false,
                feedback,
                dry,
                wet,
                48_000.,
                true,
            );
            (
                x,
                (0.08 - level.max(1e-4).log10() * 20. / 42.).clamp(0., 1.),
            )
        })
        .collect()
}
/// The delay times of the two lines, as they move. Width sets them apart, Age makes them uneven.
fn lines(s: &Setting, rate: f32) -> [Line; 2] {
    const PHI: f32 = 1.618034;
    let (depth, width, age) = (s.k[1] / 100., s.k[2] / 100., s.k[3] / 100.);
    // The engine's triangle, rounded into a sine so that small swings stay readable.
    let swing = |turns: f32| (turns * TAU).sin();
    [0., 1.].map(|line| {
        (0..=140)
            .map(|i| i as f32 / 140.)
            .map(|x| {
                let wander = 0.12 * age * (x * 9. + line * 2.).sin();
                let t = (1. + rate * 3.) * x * (1. + line * (0.01 + 0.05 * age)) + wander;
                let plain = swing(t) * (1. - 2. * line);
                let golden = if line == 0. {
                    0.6 * plain + 0.5 * swing(t * PHI)
                } else {
                    0.6 * swing(t * PHI * PHI) + 0.5 * swing(t / PHI)
                } / 1.1;
                let y = if s.mode == 0 {
                    0.3 * plain + 0.7 * golden
                } else {
                    plain
                };
                let apart = (line - 0.5) * 0.3 * width;
                (x, 0.5 + apart - y * depth * 0.33)
            })
            .collect()
    })
}
/// One repeat: when, and how loud on the left and on the right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Echo {
    at: [f32; 2],
    level: [f32; 2],
    /// Plays backwards.
    reversed: bool,
}
/// The distance between repeats, a longer note further apart.
fn gap(s: &Setting) -> f32 {
    let beats = NOTES[(s.k[0].round().max(0.) as usize).min(13)].1;
    0.08 + 0.05 * (beats / NOTES[0].1).log2()
}
fn echoes(s: &Setting) -> Vec<Echo> {
    let (feedback, width) = (s.k[1] / 100., s.k[3] / 100.);
    let gap = gap(s);
    let mut all = Vec::new();
    let (mut at, mut step, mut level) = (0.04 + gap, gap, 1f32);
    let hot = feedback + (0.995 - feedback) * 0.68;
    for i in 0..24 {
        let (sides, reversed, late) = match s.mode {
            // Each repeat crosses to the other side and turns around again.
            3 => {
                let near = [1., 0.7 * (1. - width)];
                let sides = if i % 2 == 0 { near } else { [near[1], near[0]] };
                (sides, i % 2 == 0, 0.)
            }
            // A ball: the gaps shrink, side to side.
            4 => {
                const SIDE: [f32; 6] = [0., 0.96, 0.52, -0.69, -0.88, 0.22];
                let pan = (0.5 + 0.9 * width * SIDE[i % 6]).clamp(0.05, 0.95);
                ([1. - pan, pan].map(|v| (v * 1.6).min(1.)), false, 0.)
            }
            // The right side runs a little longer, so wide repeats split apart.
            _ => ([1.; 2], false, 0.012 * width * (i + 1) as f32),
        };
        if at > 0.97 || level < 0.04 {
            break;
        }
        all.push(Echo {
            at: [at, (at + late).min(0.985)],
            level: sides.map(|side| side * level),
            reversed,
        });
        level *= match s.mode {
            2 => hot,
            4 => 0.6 + 0.35 * feedback,
            _ => feedback.min(0.98),
        };
        if s.mode == 4 {
            step *= 0.78;
        }
        at += step;
    }
    all
}
/// The tail after its pre-delay, and the first reflections in front of it.
fn tail(s: &Setting, decay: f32, pre: f32) -> (Line, Line) {
    let start = 0.06 + pre * 0.28;
    let length = 0.08 + decay * 0.75;
    let drive = 3. * s.k[3] / 100.;
    let level = |t: f32| {
        let fall = (-2.6 * t / length).exp();
        let shape = match s.mode {
            // The springs drip: a chirp for every trip along the spring.
            3 => fall * (0.35 + 0.65 * (-(t * 9.).fract() * 3.).exp()),
            4 => fall * (0.6 + 0.4 * (-(t * 17.).fract() * 2.).exp()),
            // The tail swells up after the note.
            5 => fall * (1. - (-t * 14.).exp()) * 1.35,
            // The walls slide in and out.
            6 => fall * (1. + 0.16 * (t * 5. * TAU).sin()),
            _ => fall,
        };
        if drive > 0. {
            (shape * drive).tanh() / drive.tanh()
        } else {
            shape
        }
    };
    // A room is a few reflections first, then a shorter tail.
    let (size, delay) = match s.mode {
        0 => (0.45, 0.10),
        2 => (0.75, 0.14),
        _ => (1., 0.),
    };
    let from = (start + delay).min(0.9);
    let mut line = vec![(from, 1.)];
    line.extend((0..=140).map(|i| i as f32 / 140.).map(|u| {
        let t = u * (1. - from);
        let y = 1. - 0.92 * size * level(t);
        (from + t, y.clamp(0., 1.))
    }));
    let first = if delay > 0. {
        [(0., 0.9), (0.3, 0.55), (0.55, 0.72), (0.8, 0.4)]
            .map(|(t, y)| (start + t * delay, 1. - y))
            .to_vec()
    } else {
        Vec::new()
    };
    (line, first)
}

/// Effect `fx` at the setting `s`, dimmed while it's off. `knobs` is where its knobs are, 0..1.
pub(crate) fn show(ui: &Ui, r: Rect, fx: usize, s: &Setting, knobs: [f32; 4], sweep: &Sweep) {
    let (ink, round) = (dim(t().drawn, s.on), t().round(10));
    ui.painter().rect_filled(r, round, dim(t().screen, s.on));
    let plot = r.shrink2(vec2(11., 10.));
    let paper = Stroke::new(0.7, dim(t().grid, s.on));
    for i in 0..=4 {
        let x = plot.left() + plot.width() * i as f32 / 4.;
        ui.painter().vline(x, plot.y_range(), paper);
    }
    for i in 0..=2 {
        let y = plot.top() + plot.height() * i as f32 / 2.;
        ui.painter().hline(plot.x_range(), y, paper);
    }
    let colour = dim(t().strip_picture(fx), s.on);
    let fill = colour.gamma_multiply(0.45);
    let place = |line: Line| -> Vec<Pos2> {
        line.into_iter()
            .map(|(x, y)| plot.lerp_inside(vec2(x, y)))
            .collect()
    };
    let draw = |line: Vec<Pos2>| {
        ui.painter().add(Shape::line(line, Stroke::new(1.9, ink)));
    };
    let dashes = |line: &[Pos2], width: f32| {
        ui.painter()
            .extend(Shape::dashed_line(line, Stroke::new(width, ink), 4., 4.));
    };
    let middle = plot.center().y;
    match fx {
        0 => {
            let sine = (0..=60).map(|i| i as f32 / 60.);
            let before = place(sine.map(|x| (x, 0.5 - 0.3 * (x * TAU).sin())).collect());
            let after = place(diode(s));
            area(ui, &after, middle, fill);
            dashes(&before, 1.2);
            draw(after);
        }
        PHASER => {
            let line = place(notches(s, sweep));
            area(ui, &line, plot.bottom(), fill);
            draw(line);
        }
        1 => {
            let [a, b] = lines(s, knobs[0]).map(place);
            dashes(&b, 1.7);
            draw(a);
        }
        2 => {
            ui.painter()
                .hline(plot.x_range(), middle, Stroke::new(1.1, ink));
            let half = plot.height() * 0.48;
            // Left goes up from the middle, right goes down.
            let bar = |at: f32, up: f32, down: f32, fill: Color32| {
                let x = plot.left() + at * plot.width();
                let bar = Rect::from_x_y_ranges(
                    (x - 3.5)..=(x + 3.5),
                    (middle - up * half)..=(middle + down * half),
                );
                ui.painter().rect_filled(bar, 1, fill);
                ui.painter()
                    .rect_stroke(bar, 1, Stroke::new(1.3, ink), StrokeKind::Inside);
            };
            bar(0.025, 1., 1., dim(t().idle, s.on));
            let long = (gap(s) * plot.width() * 0.62).max(7.);
            for echo in echoes(s) {
                for (side, (at, level)) in echo.at.into_iter().zip(echo.level).enumerate() {
                    let height = level * half;
                    if height < 1. {
                        continue;
                    }
                    let up = if side == 0 { -1. } else { 1. };
                    if s.mode == 3 {
                        // A ramp up is a repeat played backwards.
                        let x = plot.left() + at * plot.width();
                        let (a, b) = (x - long / 2., (x + long / 2.).min(plot.right()));
                        let tip = if echo.reversed { b } else { a };
                        let ramp = vec![
                            pos2(a, middle),
                            pos2(tip, middle + up * height),
                            pos2(b, middle),
                        ];
                        ui.painter().add(Shape::convex_polygon(
                            ramp,
                            colour,
                            Stroke::new(1.3, ink),
                        ));
                    } else if side == 0 {
                        bar(at, level, 0., colour);
                    } else {
                        bar(at, 0., level, colour);
                    }
                }
            }
        }
        _ => {
            let (line, first) = tail(s, knobs[0], knobs[1]);
            let line = place(line);
            area(ui, &line, plot.bottom(), fill);
            draw(line);
            for p in place(first) {
                ui.painter()
                    .vline(p.x, p.y..=plot.bottom(), Stroke::new(1.6, ink));
            }
            // The note itself.
            let x = plot.left() + 0.015 * plot.width();
            ui.painter().vline(x, plot.y_range(), Stroke::new(2.4, ink));
        }
    }
    if t().outline > 0. {
        let edge = Stroke::new(1.8 * t().outline / 2., dim(t().line, s.on));
        ui.painter().rect_stroke(r, round, edge, StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::{N, SPECS};

    /// Every mode with every knob at its least, default and most.
    fn settings(fx: usize) -> Vec<(Setting, [f32; 4])> {
        let spec = &SPECS[fx];
        let mut all = Vec::new();
        for mode in 0..spec.modes.len() {
            for i in 0..81usize {
                let at = [i % 3, i / 3 % 3, i / 9 % 3, i / 27].map(|v| v as f32 / 2.);
                let k = std::array::from_fn(|j| {
                    let knob = &spec.knobs[j];
                    [knob.min, knob.def, knob.max][(at[j] * 2.) as usize]
                });
                for mix in [0., 50., 100.] {
                    let on = true;
                    all.push((Setting { on, mode, k, mix }, at));
                }
            }
        }
        all
    }
    fn inside(line: &Line, what: &str, s: &Setting) {
        for (x, y) in line {
            let ok = (-0.001..=1.001).contains(x) && (-0.001..=1.001).contains(y);
            assert!(ok, "{what} at {x} {y}: {s:?}");
        }
    }

    #[test]
    fn every_picture_stays_inside_its_frame() {
        let swept = Sweep::default();
        swept.store(Some((1., [1.24; Sweep::STAGES])));
        for fx in 0..N {
            for (s, at) in settings(fx) {
                match fx {
                    0 => inside(&diode(&s), "diode", &s),
                    PHASER => {
                        for sweep in [&Sweep::default(), &swept] {
                            inside(&notches(&s, sweep), "phaser", &s);
                        }
                    }
                    1 => lines(&s, at[0])
                        .iter()
                        .for_each(|l| inside(l, "chorus", &s)),
                    2 => {
                        let all = echoes(&s);
                        assert!(!all.is_empty(), "{s:?}");
                        for e in all {
                            for (at, level) in e.at.into_iter().zip(e.level) {
                                inside(&vec![(at, level)], "delay", &s);
                            }
                        }
                    }
                    _ => {
                        let (line, first) = tail(&s, at[0], at[1]);
                        inside(&line, "reverb", &s);
                        inside(&first, "reflections", &s);
                    }
                }
            }
        }
    }
    #[test]
    fn every_mode_has_its_own_picture() {
        let of = |fx: usize, mode: usize| {
            let spec = &SPECS[fx];
            let s = Setting {
                on: true,
                mode,
                k: std::array::from_fn(|j| spec.knobs[j].def),
                mix: spec.mix,
            };
            match fx {
                0 => format!("{:?}", diode(&s)),
                1 => format!("{:?}", lines(&s, 0.3)),
                2 => format!("{:?}", echoes(&s)),
                _ => format!("{:?}", tail(&s, 0.4, 0.2)),
            }
        };
        for (fx, spec) in SPECS.iter().enumerate().filter(|(fx, _)| *fx != PHASER) {
            let mut seen: Vec<String> = (0..spec.modes.len()).map(|m| of(fx, m)).collect();
            seen.sort();
            seen.dedup();
            // Tape and BBD repeat alike: they differ in tone.
            let alike = usize::from(fx == 2);
            assert_eq!(seen.len(), spec.modes.len() - alike, "{}", spec.name);
        }
    }
    #[test]
    fn the_phaser_picture_has_the_engines_notches() {
        let s = Setting {
            on: true,
            mode: 1,
            k: [76., 725., 0., 0.],
            mix: 50.,
        };
        let line = notches(&s, &Sweep::default());
        // Eight stages make four notches.
        let dips = line
            .windows(3)
            .filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1 && w[1].1 > 0.3)
            .count();
        assert_eq!(dips, 4);
    }
}
