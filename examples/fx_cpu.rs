//! % of one core for each effect of the FX page, while a chord plays and once it is over.
//! With a name, a mode and seconds it runs only that, to look at it with a profiler.
use gendy1::fx::{self, Chain, Clock, Setting, N, SPECS};
use gendy_dsp::{factory_preset, Engine};
use std::time::Instant;

const BLOCK: usize = 32;
const PAD: f32 = 0.5;

fn settings(on: impl Fn(usize) -> bool, mode: usize) -> [Setting; N] {
    std::array::from_fn(|i| Setting {
        on: on(i),
        mode: mode % SPECS[i].modes.len().max(1),
        k: std::array::from_fn(|j| SPECS[i].knobs[j].def),
        mix: SPECS[i].mix,
    })
}
/// The knob that makes a mode the heaviest, and how heavy: all the way up, or on the move.
fn worst(i: usize, mode: usize, sound: &[[f32; 2]], moving: bool) -> (f64, &'static str) {
    let still = settings(|k| k == i, mode);
    let costs = SPECS[i].knobs.iter().enumerate().map(|(j, knob)| {
        let mut s = still;
        s[i].k[j] = knob.max;
        let from = if moving { knob.min } else { knob.max };
        let glide = |x: f32| {
            let mut s = s;
            s[i].k[j] = from + (knob.max - from) * x;
            s
        };
        (run_moving(glide, sound, 2), knob.name)
    });
    costs.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}
fn run(s: &[Setting; N], sound: &[[f32; 2]], times: usize) -> f64 {
    run_moving(|_| *s, sound, times)
}
/// `s` gets 0 to 1 and back, about twice a second.
fn run_moving(s: impl Fn(f32) -> [Setting; N], sound: &[[f32; 2]], times: usize) -> f64 {
    let clock = Clock {
        tempo: 120.,
        beat: None,
    };
    let mut chain = Chain::new(48000.);
    chain.settle(&s(0.), &clock);
    let mut best = f64::MAX;
    for _ in 0..times {
        let t = Instant::now();
        for (n, block) in sound.chunks_exact(BLOCK).enumerate() {
            let mut b: [[f32; 2]; BLOCK] = block.try_into().unwrap();
            chain.update(&s(0.5 - 0.5 * (n as f32 * 0.008).cos()), &clock);
            chain.process_block(&mut b, &fx::DEFAULT_ORDER, 120., None, 0.);
            std::hint::black_box(&b);
        }
        best = best.min(t.elapsed().as_secs_f64() / (sound.len() as f64 / 48000.) * 100.);
    }
    best
}
fn main() {
    let mut sound = vec![[0f32; 2]; 48000 * 2];
    let mut e = Engine::new(48000.);
    for note in [45, 52, 57, 61] {
        e.note_on(0, note, 0.8);
    }
    e.render_block(&factory_preset(5), &mut sound);
    sound.iter_mut().flatten().for_each(|x| *x *= PAD);
    let silence = vec![[0f32; 2]; sound.len()];
    let mut args = std::env::args().skip(1);
    if let Some(name) = args.next() {
        let i = (0..N).find(|i| SPECS[*i].name == name).unwrap();
        let mode = args.next().unwrap_or_default();
        let mode = SPECS[i].modes.iter().position(|m| **m == *mode);
        let mode = mode.unwrap_or(SPECS[i].def_mode);
        let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5.);
        let start = Instant::now();
        while start.elapsed().as_secs_f64() < seconds {
            run(&settings(|k| k == i, mode), &sound, 20);
        }
        return;
    }
    println!("% of a core           a chord  silence   heaviest knob all the way up / on the move");
    for (i, spec) in SPECS.iter().enumerate() {
        for mode in 0..spec.modes.len() {
            let now = settings(|k| k == i, mode);
            let (loud, quiet) = (run(&now, &sound, 3), run(&now, &silence, 5));
            let (up, up_knob) = worst(i, mode, &sound[..24000], false);
            let (move_, move_knob) = worst(i, mode, &sound[..24000], true);
            let name = format!("{} {}", spec.name, spec.modes[mode]);
            println!(
                "{name:<20} {loud:8.2} {quiet:8.2}   {up:.2} {up_knob:<10} {move_:.2} {move_knob}"
            );
        }
    }
    let all: [Setting; N] = std::array::from_fn(|i| settings(|_| true, SPECS[i].def_mode)[i]);
    println!(
        "{:<20} {:8.2} {:8.2}",
        "all",
        run(&all, &sound, 3),
        run(&all, &silence, 5)
    );
}
