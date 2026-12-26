//! % of one core for eight notes in the parts of a note that `mode_cpu` doesn't see: while they
//! fall to Sustain, while they are let go, with the mod wheel up, while
//! a knob moves (settings of its own for every sample), and after a roll of the dice.
use gendy_dsp::*;
use std::time::Instant;

const BLOCKS: usize = 750;
fn run(s: &Settings, prepare: impl Fn(&mut Engine), moving: bool) -> f64 {
    let mut b = [[0f32; 2]; 64];
    (0..3)
        .map(|_| {
            let mut e = Engine::new(48000.);
            for i in 0..8 {
                e.note_on(0, 36 + 5 * i as u8, 0.8);
            }
            for _ in 0..100 {
                e.render_block(s, &mut b);
            }
            prepare(&mut e);
            let t = Instant::now();
            for _ in 0..BLOCKS {
                if moving {
                    e.render_moving(&[*s; 64], &mut b);
                } else {
                    e.render_block(s, &mut b);
                }
            }
            t.elapsed().as_secs_f64() / (BLOCKS as f64 * 64. / 48000.) * 100.
        })
        .fold(f64::MAX, f64::min)
}
fn main() {
    use Interaction::*;
    println!("% of a core, 8 notes  held falling let go  wheel  a knob moves");
    for (mode, amount) in [
        (Fm, 0.),
        (Fm, 0.7),
        (Pm, 0.7),
        (PhaseDistortion, 0.7),
        (Cross, 0.7),
    ] {
        let mut s = factory_preset(5);
        s.interact.mode = mode;
        s.interact.amount = amount;
        s.release = 8.;
        s.attack = 0.002;
        let held = run(&s, |_| (), false);
        let mut f = s;
        f.decay = 8.;
        f.sustain = 0.1;
        let falling = run(&f, |_| (), false);
        let gone = run(
            &s,
            |e| (0..8).for_each(|i| e.note_off(0, 36 + 5 * i)),
            false,
        );
        let wheel = run(&s, |e| e.cc(0, 1, 0.5), false);
        let moving = run(&s, |_| (), true);
        println!(
            "{:<20} {held:5.1} {falling:7.1} {gone:6.1} {wheel:6.1} {moving:13.1}",
            format!("{mode:?} {amount}")
        );
    }
    let mut costs: Vec<f64> = (0..60)
        .map(|seed| run(&random_sound(seed), |_| (), false))
        .collect();
    costs.sort_by(f64::total_cmp);
    println!(
        "60 rolls of the dice: middle {:.1}, one in ten {:.1}, most {:.1}",
        costs[30], costs[54], costs[59]
    );
}
