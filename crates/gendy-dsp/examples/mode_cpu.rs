//! How much of one core held notes take, per Interact mode: alone and with a route on the MOD
//! page, for 8 notes and for as many as there are. The last line steals notes all the time.
use gendy_dsp::*;
use std::time::Instant;

fn run(s: &Settings, notes: usize, routed: bool, stealing: bool) -> f64 {
    let mut e = Engine::new(48000.);
    let mut m = Modulation::default();
    if routed {
        m.routes[Source::Lfo as usize][Target::Tone as usize] = 0.3;
    }
    let clock = Clock {
        tempo: 120.,
        beat: None,
    };
    for i in 0..notes {
        e.note_on(0, 36 + 3 * i as u8, 0.8);
    }
    let mut b = [[0f32; 2]; 64];
    // The best of three: anything else on the computer only makes it slower.
    (0..3)
        .map(|_| {
            let t = Instant::now();
            for k in 0..1500 {
                if stealing && k % 8 == 0 {
                    e.note_on(0, 30 + (k / 8 % 60) as u8, 0.8);
                }
                if routed {
                    e.render_modulated(s, &m, &clock, &mut b);
                } else {
                    e.render_block(s, &mut b);
                }
            }
            t.elapsed().as_secs_f64() / 2. * 100.
        })
        .fold(f64::MAX, f64::min)
}
fn main() {
    use Interaction::*;
    let size = std::mem::size_of::<Engine>();
    println!("{} notes at once, an engine is {} kB", VOICES, size / 1024);
    println!("% of a core            8 notes   all   8 + MOD  all + MOD");
    for (mode, amount) in [
        (Fm, 0.),
        (Fm, 0.7),
        (Pm, 0.7),
        (PhaseDistortion, 0.7),
        (Ring, 0.7),
        (Sync, 0.7),
        (Cross, 0.7),
        (Shared, 0.7),
    ] {
        let mut s = factory_preset(5);
        s.interact.mode = mode;
        s.interact.amount = amount;
        let [a, b, c, d] = [(8, false), (VOICES, false), (8, true), (VOICES, true)]
            .map(|(notes, routed)| run(&s, notes, routed, false));
        let name = format!("{mode:?} {amount}");
        println!("{name:<21} {a:8.1} {b:8.1} {c:8.1} {d:8.1}");
        if mode == Cross {
            let most = run(&s, VOICES, true, true);
            println!("  the same, stealing a note every 11 ms: {most:.1}");
        }
    }
}
