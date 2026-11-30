use super::*;

const BARRIERS: [Barrier; 3] = [Barrier::Reflect, Barrier::Wrap, Barrier::Fold];
fn sound(shape: Shape, squeeze: f32) -> Settings {
    Settings {
        amplitude: 0.6,
        time: 0.4,
        rate: 0.45,
        shape,
        velocity_squeeze: squeeze,
        ..Settings::default()
    }
}
/// RMS and roughness (RMS of the steps over RMS) of a held note.
fn played(s: &Settings, velocity: f32) -> (f32, f32) {
    let mut e = Engine::new(48000.);
    e.restart_shapes(s.shape, s.points);
    e.note_on(0, 48, velocity);
    for _ in 0..4800 {
        e.sample(s);
    }
    let (mut energy, mut steps, mut last) = (0., 0., 0.);
    for i in 0..96000 {
        let x = e.sample(s)[0];
        energy += x * x;
        if i > 0 {
            steps += (x - last) * (x - last);
        }
        last = x;
    }
    ((energy / 96000.).sqrt(), (steps / energy).sqrt())
}

#[test]
fn nothing_changes_at_full_velocity_or_at_zero() {
    for (a, b, velocity) in [(0., 1., 1.), (0., 0., 0.2)] {
        let (a, b) = (sound(Shape::Saw, a), sound(Shape::Saw, b));
        let mut engines = [Engine::new(48000.), Engine::new(48000.)];
        for e in &mut engines {
            e.note_on(0, 48, velocity);
        }
        for _ in 0..24000 {
            assert_eq!(engines[0].sample(&a), engines[1].sample(&b));
        }
    }
}
#[test]
fn soft_notes_change_tone_but_not_level() {
    for shape in Shape::ALL {
        for velocity in [0.1, 0.3, 0.6] {
            let plain = played(&sound(shape, 0.), velocity);
            let squeezed = played(&sound(shape, 1.), velocity);
            let db = 20. * (squeezed.0 / plain.0).log10();
            println!(
                "{shape:?} {velocity}: {db:+.2} dB, roughness {:.3} -> {:.3}",
                plain.1, squeezed.1
            );
            assert!(db.abs() < 2., "{shape:?} {velocity}: {db}");
        }
    }
    let (plain, squeezed) = (sound(Shape::Saw, 0.), sound(Shape::Saw, 1.));
    let change = |v| played(&squeezed, v).1 / played(&plain, v).1;
    assert!(change(0.1) > 1.1, "{}", change(0.1));
}
#[test]
fn the_wave_stays_within_its_limits_everywhere() {
    for sr in [22050., 48000., 96000.] {
        for (n, distribution) in [
            Distribution::Uniform,
            Distribution::Gaussian,
            Distribution::Cauchy,
            Distribution::Logistic,
            Distribution::Henon,
        ]
        .into_iter()
        .enumerate()
        {
            let mut s = sound(Shape::ALL[n], 1.);
            s.amplitude = 1.;
            s.time = 1.;
            s.rate = 1.;
            s.distribution = distribution;
            s.interact.amount = 0.3;
            let mut e = Engine::new(sr);
            for (i, note) in [0, 24, 48, 72, 96, 115, 127].into_iter().enumerate() {
                e.note_on(0, note, i as f32 / 6.);
            }
            for i in 0..18000 {
                if i % 700 == 0 {
                    let k = i / 700;
                    s.points = [3, 24, 12, 7][k % 4];
                    s.barrier = BARRIERS[k % 3];
                    s.walk.range = [1., 0., 0.4][k % 3];
                    s.walk.smoothness = [0., 1.][k % 2];
                    s.velocity_squeeze = [1., 0., 0.5][k / 2 % 3];
                }
                for x in e.sample(&s) {
                    assert!(x.is_finite() && x.abs() <= 1.);
                }
            }
            for o in e.voices.iter().map(|v| &v.oscillator) {
                assert!(o.amplitudes[..o.count].iter().all(|a| a.abs() <= 1.0001));
            }
        }
    }
}
#[test]
fn legato_velocity_changes_and_the_knob_do_not_click() {
    let run = |moving: bool| {
        let mut s = sound(Shape::Sine, 1.);
        s.curve = 1.;
        let mut e = Engine::new(48000.);
        e.configure_voices(true, 0.);
        e.note_on(0, 36, 1.);
        let (mut last, mut step) = (0f32, 0f32);
        for i in 0..96000 {
            if moving && i % 9600 == 4800 {
                e.note_on(0, 36, [0.1, 1., 0.4][i / 9600 % 3]);
            }
            if moving && i % 4800 == 0 {
                s.velocity_squeeze = [1., 0.2, 0.7][i / 4800 % 3];
            }
            let x = e.sample(&s)[0];
            step = step.max((x - last).abs());
            last = x;
        }
        step
    };
    let (still, moving) = (run(false), run(true));
    println!("{still} {moving}");
    assert!(moving < still * 1.5, "{still} {moving}");
}
#[test]
fn the_drone_is_left_alone() {
    let mut engines = [Engine::new(48000.), Engine::new(48000.)];
    for e in &mut engines {
        e.drone(true, 48);
    }
    let (a, b) = (sound(Shape::Saw, 0.), sound(Shape::Saw, 1.));
    for _ in 0..24000 {
        assert_eq!(engines[0].sample(&a), engines[1].sample(&b));
    }
}
