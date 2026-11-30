//! Offline numbers for clicks, bass level, aliasing and CPU. Prints a report; plays nothing.
use gendy_dsp::{analysis::inharmonic, Engine, Settings};
use std::time::Instant;

fn frozen(curve: f32) -> Settings {
    Settings {
        freeze: true,
        curve,
        tone: 18000.,
        gain: 1.,
        ..Settings::default()
    }
}
fn max_step(e: &mut Engine, s: &Settings, n: usize, last: &mut f32) -> f32 {
    let mut step = 0f32;
    for _ in 0..n {
        let x = e.sample(s)[0];
        step = step.max((x - *last).abs());
        *last = x;
    }
    step
}
/// Largest sample step at an event and in the quiet stretch before it, over 60 phases.
fn click(name: &str, mono: bool, prepare: impl Fn(&mut Engine), event: impl Fn(&mut Engine)) {
    let s = frozen(0.55);
    let (mut normal, mut at) = (0f32, 0f32);
    for phase in 0..60 {
        let mut e = Engine::new(48000.);
        e.configure_voices(mono, 0.);
        prepare(&mut e);
        let mut last = 0.;
        max_step(&mut e, &s, 24000 + phase * 13, &mut last);
        normal = normal.max(max_step(&mut e, &s, 2000, &mut last));
        if name.starts_with("mono restrike") {
            e.note_off(0, 36);
            max_step(&mut e, &s, 1000, &mut last);
        }
        event(&mut e);
        at = at.max(max_step(&mut e, &s, 2000, &mut last));
    }
    println!("{name:32} normal {normal:.4}  event {at:.4}");
}
fn aliasing(hz: f32, points: usize) -> f64 {
    let mut worst = -200f64;
    for seed in 0..4 {
        let mut s = Settings {
            amplitude: 1.,
            time: 1.,
            rate: 1.,
            points,
            curve: 0.,
            tone: 18000.,
            ..Settings::default()
        };
        let mut e = Engine::new(48000.);
        e.note_on_tuned(0, 60, 0.5, Some(hz));
        for _ in 0..24000 + seed * 4801 {
            e.sample(&s);
        }
        s.freeze = true;
        for _ in 0..24000 {
            e.sample(&s);
        }
        let x: Vec<f32> = (0..1 << 16).map(|_| e.sample(&s)[0]).collect();
        worst = worst.max(inharmonic(&x, hz as f64, 48000.));
    }
    worst
}
fn bass(sr: f32) -> f64 {
    let s = frozen(0.55);
    let mut e = Engine::new(sr);
    e.note_on_tuned(0, 60, 0.5, Some(40.));
    for _ in 0..sr as usize * 2 {
        e.sample(&s);
    }
    let n = sr as usize * 2;
    let energy: f64 = (0..n).map(|_| (e.sample(&s)[0] as f64).powi(2)).sum();
    10. * (energy / n as f64).log10()
}
fn cpu(name: &str, s: &Settings) {
    let mut best = f64::MAX;
    for _ in 0..5 {
        let mut e = Engine::new(48000.);
        for n in [40, 47, 52, 56, 59, 64, 68, 71] {
            e.note_on(0, n, 0.8);
        }
        let start = Instant::now();
        let mut sum = 0.;
        for _ in 0..48000 * 2 {
            sum += e.sample(s)[0];
        }
        std::hint::black_box(sum);
        best = best.min(start.elapsed().as_secs_f64() / 2.);
    }
    println!("CPU {name:28} {:.2}% of one core", best * 100.);
}
fn main() {
    click(
        "mono restrike",
        true,
        |e| e.note_on(0, 36, 1.),
        |e| e.note_on(0, 36, 1.),
    );
    click(
        "mono legato 1.0 -> 0.1",
        true,
        |e| e.note_on(0, 36, 1.),
        |e| e.note_on(0, 38, 0.1),
    );
    click(
        "poly steal",
        false,
        |e| {
            e.note_on(0, 36, 1.);
            for n in 0..7 {
                e.note_on(0, 37 + n, 0.01);
            }
        },
        |e| e.note_on(0, 60, 0.1),
    );
    click(
        "mono -> poly",
        true,
        |e| e.note_on(0, 36, 1.),
        |e| e.configure_voices(false, 0.),
    );
    for sr in [44100., 48000., 96000., 192000.] {
        println!("40 Hz at {sr:6}: {:.2} dB", bass(sr));
    }
    for (name, hz) in [("C5", 523.251), ("C6", 1046.502), ("C7", 2093.005)] {
        for points in [12, 24] {
            println!(
                "off the harmonics at {name}, {points} points: {:.1} dB",
                aliasing(hz, points)
            );
        }
    }
    cpu("8 voices", &Settings::default());
    cpu(
        "8 voices, 24 points",
        &Settings {
            points: 24,
            ..Settings::default()
        },
    );
    cpu("8 voices, dual", &gendy_dsp::experimental_preset(1));
}
