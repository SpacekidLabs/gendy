use super::*;

const SR: f32 = 48000.;
const ALL: [Target; TARGETS] = [
    Target::Time,
    Target::Amplitude,
    Target::Points,
    Target::Curve,
    Target::Rate,
    Target::Smoothness,
    Target::Range,
    Target::Interact,
    Target::Pitch,
    Target::Tone,
    Target::Width,
    Target::Output,
    Target::Phaser,
    Target::Delay,
    Target::Reverb,
];
fn route(source: Source, target: Target, amount: f32) -> Modulation {
    let mut m = Modulation::default();
    m.routes[source as usize][target as usize] = amount;
    m
}
fn clock() -> Clock {
    Clock {
        tempo: 120.,
        beat: None,
    }
}
fn render(e: &mut Engine, s: &Settings, m: &Modulation, n: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0f32; 2]; n];
    for block in out.chunks_mut(32) {
        e.render_modulated(s, m, &clock(), block);
    }
    out
}
fn rms(x: &[[f32; 2]]) -> f32 {
    (x.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / x.len() as f32).sqrt()
}
fn largest_step(x: &[[f32; 2]]) -> f32 {
    x.windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0., f32::max)
}

#[test]
fn no_routes_sound_as_without_modulation() {
    for amount in [0., 0.6] {
        let mut s = Settings::default();
        s.interact.amount = amount;
        let (mut a, mut b) = (Engine::new(SR), Engine::new(SR));
        let m = Modulation::default();
        assert!(!m.active());
        for round in 0..3 {
            for e in [&mut a, &mut b] {
                e.note_on(0, 48 + round * 7, 0.8);
                e.note_off(0, 41 + round * 7);
            }
            let y = render(&mut b, &s, &m, 9600);
            let mut x = vec![[0f32; 2]; 9600];
            a.render_block(&s, &mut x);
            for (x, y) in x.iter().zip(&y) {
                assert!((x[0] - y[0]).abs() < 2e-4 && (x[1] - y[1]).abs() < 2e-4);
            }
        }
    }
}
#[test]
fn every_source_moves_every_target_of_a_note() {
    let notes = |e: &mut Engine| {
        e.cc(0, 1, 0.7);
        e.pressure(0, None, 0.8);
        e.note_on(0, 40, 0.7);
        e.note_on(0, 67, 0.9);
    };
    let mut s = Settings {
        wheel_mutation: 0.,
        amplitude: 0.5,
        time: 0.5,
        rate: 0.7,
        ..Settings::default()
    };
    s.interact.amount = 0.3;
    s.walk.smoothness = 0.4;
    s.walk.range = 0.4;
    let mut plain = Engine::new(SR);
    notes(&mut plain);
    let plain = render(&mut plain, &s, &Modulation::default(), 48000);
    let sources = [
        Source::Lfo,
        Source::Envelope,
        Source::Walk,
        Source::Velocity,
        Source::Wheel,
        Source::Key,
        Source::Pressure,
    ];
    for source in sources {
        for target in ALL {
            for amount in [0.5, -1.] {
                let mut e = Engine::new(SR);
                notes(&mut e);
                let m = route(source, target, amount);
                let x = render(&mut e, &s, &m, 48000);
                assert!(x.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.));
                if Target::SHARED.contains(&target) {
                    assert!(x == plain || rms(&x) > 0.);
                    // Middle C is where Key is 0; the newest note is above it.
                    assert!(
                        source == Source::Lfo || e.shared(&m, target).abs() > 0.01,
                        "{source:?} {target:?}"
                    );
                } else {
                    let far: f32 = x.iter().zip(&plain).map(|(a, b)| (a[0] - b[0]).abs()).sum();
                    assert!(far / 48000. > 3e-5, "{source:?} {target:?} {amount} {far}");
                }
            }
        }
    }
}
#[test]
fn the_lfo_keeps_time() {
    let mut mods = Mods::new(1);
    let count = |mods: &mut Mods, m: &Modulation, beat: Option<f64>| {
        let (mut ups, mut last) = (0, 0.);
        for i in 0..6000 {
            let beat = beat.map(|b| b + i as f64 * 8. / 48000. * 2.);
            mods.advance(m, &Clock { tempo: 120., beat }, 8. / SR, true, [0.; 4]);
            ups += usize::from(last <= 0. && mods.now[0] > 0.);
            last = mods.now[0];
        }
        ups
    };
    let mut m = Modulation::default();
    // One second of quarter notes at 120 BPM.
    assert_eq!(count(&mut mods, &m, None), 2);
    mods.start(true);
    m.lfo.pace = Pace::Hz(7.);
    assert_eq!(count(&mut mods, &m, None), 7);
    // In a playing song it is where the song is, whenever the note came.
    m.lfo.pace = Pace::Beats(4.);
    count(&mut mods, &m, Some(16.));
    assert!((mods.picture().cycles - 4.5).abs() < 1e-3);
    mods.start(false);
    mods.advance(
        &m,
        &Clock {
            tempo: 120.,
            beat: Some(17.),
        },
        8. / SR,
        true,
        [0.; 4],
    );
    assert!((mods.picture().cycles - 4.25).abs() < 1e-3);
}
#[test]
fn every_lfo_shape_stays_within_its_limits_and_uses_them() {
    for shape in [
        Shape::Sine,
        Shape::Triangle,
        Shape::Saw,
        Shape::Pulse,
        Shape::Random,
        Shape::Noise,
    ] {
        let x: Vec<f32> = (-500..50000)
            .map(|i| lfo_wave(shape, i as f64 / 1000., 77))
            .collect();
        assert!(x.iter().all(|x| x.abs() <= 1.001));
        let (low, high) = x
            .iter()
            .fold((0f32, 0f32), |(l, h), x| (l.min(*x), h.max(*x)));
        assert!(low < -0.8 && high > 0.8, "{shape:?} {low} {high}");
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        assert!(mean.abs() < 0.12, "{shape:?} {mean}");
    }
    // Sine and triangle start in the middle, going up.
    for shape in [Shape::Sine, Shape::Triangle] {
        assert!(lfo_wave(shape, 0., 1).abs() < 1e-6 && lfo_wave(shape, 0.1, 1) > 0.1);
    }
}
#[test]
fn the_envelope_goes_through_its_stages_and_the_fade_brings_the_lfo_in() {
    let mut m = Modulation {
        envelope: Envelope {
            attack: 0.1,
            decay: 0.2,
            sustain: 0.4,
            release: 0.3,
        },
        ..Modulation::default()
    };
    m.lfo.fade = 1.;
    m.lfo.pace = Pace::Hz(10.);
    let mut mods = Mods::new(1);
    let mut run = |seconds: f32, held: bool| {
        let mut most = 0f32;
        for _ in 0..(seconds * 6000.) as usize {
            mods.advance(&m, &clock(), 1. / 6000., held, [0.; 4]);
            most = most.max(mods.now[0]);
        }
        (mods.now[1], most)
    };
    let (half, early) = run(0.05, true);
    assert!((half - 0.5).abs() < 0.05 && early < 0.1);
    assert!(run(0.052, true).0 > 0.95);
    assert!((run(0.3, true).0 - 0.4).abs() < 0.02);
    assert!(run(1., true).1 > 0.95);
    assert!(run(0.3, false).0 < 0.01);
}
#[test]
fn the_walk_keeps_its_range_and_every_note_has_its_own() {
    let mut m = Modulation::default();
    m.walk.pace = Pace::Hz(30.);
    m.walk.walk = Walk {
        smoothness: 0.5,
        range: 0.4,
    };
    for barrier in [Barrier::Reflect, Barrier::Wrap, Barrier::Fold] {
        m.walk.barrier = barrier;
        let (mut a, mut b) = (Mods::new(1), Mods::new(2));
        let (mut most, mut apart) = (0f32, 0f32);
        for _ in 0..60000 {
            for mods in [&mut a, &mut b] {
                mods.advance(&m, &clock(), 8. / SR, true, [0.; 4]);
                most = most.max(mods.now[2].abs());
            }
            apart = apart.max((a.now[2] - b.now[2]).abs());
        }
        assert!(
            most <= 0.401 && most > 0.3 && apart > 0.2,
            "{barrier:?} {most} {apart}"
        );
    }
}
#[test]
fn tone_is_moved_for_each_note_alone() {
    // A held low note must not change when a new note's envelope opens its own filter.
    let s = Settings {
        tone: 400.,
        freeze: true,
        width: 0.,
        ..Settings::default()
    };
    let mut m = route(Source::Velocity, Target::Tone, 0.8);
    m.envelope.attack = 0.001;
    let brightness = |velocities: &[(u8, f32)]| {
        let mut e = Engine::new(SR);
        for (note, velocity) in velocities {
            e.note_on(0, *note, *velocity);
        }
        render(&mut e, &s, &m, 24000);
        render(&mut e, &s, &m, 48000)
    };
    let soft = brightness(&[(36, 0.2)]);
    let hard = brightness(&[(72, 1.)]);
    let both = brightness(&[(36, 0.2), (72, 1.)]);
    // The soft limiter is nearly straight at this level, so the two add up.
    let error: Vec<[f32; 2]> = (0..48000)
        .map(|i| [soft[i][0] + hard[i][0] - both[i][0], 0.])
        .collect();
    assert!(
        rms(&error) < 0.03 * rms(&both),
        "{} {}",
        rms(&error),
        rms(&both)
    );
}
#[test]
fn output_never_goes_over_the_knobs_end_and_its_bottom_is_silence() {
    let s = Settings::default();
    let gain = |amount: f32| {
        let mut mods = Mods::new(1);
        mods.now[Source::Wheel as usize] = 1.;
        mods.apply(
            &route(Source::Wheel, Target::Output, amount),
            &route(Source::Wheel, Target::Output, amount).moved(),
            &mut s.clone(),
        )
    };
    assert_eq!(gain(0.), 1.);
    assert!((s.gain * gain(1.) - 10f32.powf(6. / 20.)).abs() < 1e-3);
    assert_eq!(gain(-1.), 0.);
    let six = gain(-6. / 42.);
    assert!((20. * six.log10() + 6.).abs() < 1e-3);
}
#[test]
fn routes_come_and_go_without_a_click() {
    let s = Settings {
        freeze: true,
        curve: 1.,
        attack: 0.01,
        ..Settings::default()
    };
    for (target, amount) in [
        (Target::Tone, 0.05),
        (Target::Output, -0.05),
        (Target::Width, -0.1),
    ] {
        let mut e = Engine::new(SR);
        e.note_on(0, 45, 1.);
        let mut quiet = vec![[0f32; 2]; 48000];
        e.render_block(&s, &mut quiet);
        let normal = largest_step(&quiet[24000..]);
        let m = route(Source::Velocity, target, amount);
        let mut x = quiet[47999..].to_vec();
        for _ in 0..20 {
            // As a playing plugin does: the sources go on, routed or not.
            // The plugin slides an amount to its new place, too.
            for step in (1..=30).chain([30; 30]).chain((0..30).rev()) {
                let mut m = m;
                m.routes[Source::Velocity as usize][target as usize] *= step as f32 / 30.;
                x.extend(render(&mut e, &s, &m, 32));
            }
            if e.modulating() {
                x.extend(render(&mut e, &s, &Modulation::default(), 1009));
                continue;
            }
            let mut out = vec![[0f32; 2]; 1009];
            e.move_sources(&m, &clock(), 1009);
            e.render_block(&s, &mut out);
            x.extend(out);
        }
        let step = largest_step(&x);
        assert!(step < 1.35 * normal, "{target:?} {step} {normal}");
    }
}
#[test]
fn moving_points_do_not_wear_the_wave_down() {
    for freeze in [false, true] {
        let s = Settings {
            freeze,
            curve: 0.1,
            shape: Shape::Saw,
            points: 9,
            ..Settings::default()
        };
        let mut m = route(Source::Lfo, Target::Points, 0.5);
        m.lfo.shape = Shape::Random;
        m.lfo.pace = Pace::Hz(6.);
        let play = |m: &Modulation| {
            let mut e = Engine::new(SR);
            e.restart_shapes(Shape::Saw, 9);
            e.note_on(0, 57, 0.8);
            render(&mut e, &s, m, 4 * SR as usize)[2 * SR as usize..].to_vec()
        };
        let level = |x: &[[f32; 2]]| {
            let power: f32 = x.iter().map(|x| x[0] * x[0]).sum();
            10. * (power / x.len() as f32).log10()
        };
        // What is left below the note: an average over whole cycles of 220 Hz.
        let low = |x: &[[f32; 2]]| {
            let window = (5. * SR / 220.).round() as usize;
            x.chunks_exact(window)
                .map(|x| (x.iter().map(|x| x[0]).sum::<f32>() / window as f32).abs())
                .fold(0f32, f32::max)
        };
        let (still, moving) = (play(&route(Source::Lfo, Target::Points, 1e-6)), play(&m));
        let lost = level(&still) - level(&moving);
        assert!(lost.abs() < 2.5, "freeze {freeze}: {lost} dB");
        assert!(low(&moving) < 0.02, "freeze {freeze}: {}", low(&moving));
    }
}
/// The largest kink: what a click adds to a dark sound.
fn largest_kink(x: &[[f32; 2]]) -> f32 {
    x.windows(4)
        .map(|w| (w[3][0] - 3. * w[2][0] + 3. * w[1][0] - w[0][0]).abs())
        .fold(0., f32::max)
}
#[test]
fn a_tone_route_takes_over_a_dark_sound_unheard() {
    let s = Settings {
        // The wave stays, so only the filters can make a difference.
        freeze: true,
        tone: 900.,
        ..Settings::default()
    };
    let mut e = Engine::new(SR);
    for note in [45, 57, 64] {
        e.note_on(0, note, 0.8);
    }
    let mut quiet = vec![[0f32; 2]; 48000];
    e.render_block(&s, &mut quiet);
    let normal = largest_kink(&quiet[24000..]);
    let mut x = quiet[47990..].to_vec();
    let m = route(Source::Velocity, Target::Tone, -0.5);
    for step in (1..=240).chain([240; 200]).chain((0..240).rev()) {
        let mut m = m;
        m.routes[Source::Velocity as usize][Target::Tone as usize] *= step as f32 / 240.;
        x.extend(render(&mut e, &s, &m, 8));
    }
    x.extend(render(&mut e, &s, &Modulation::default(), 9600));
    let kink = largest_kink(&x);
    assert!(kink < 1.5 * normal, "{kink} {normal}");
    // And back to the shared Tone once it is silent.
    for note in [45, 57, 64] {
        e.note_off(0, note);
    }
    let silence = |x: &[[f32; 2]]| x.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
    let mut end = render(&mut e, &s, &Modulation::default(), 96000);
    assert!(!e.modulating());
    let before = silence(&end[95000..]);
    e.render_block(&s, &mut end);
    assert!(before < 1e-4 && silence(&end) < 1e-4);
}
#[test]
fn hard_edges_of_a_source_are_rounded() {
    // A pulse LFO on Output and Tone, and mono restrikes, against the frozen wave's own steps.
    let s = Settings {
        freeze: true,
        curve: 1.,
        ..Settings::default()
    };
    let mut e = Engine::new(SR);
    e.note_on(0, 45, 1.);
    let normal = largest_step(&render(&mut e, &s, &Modulation::default(), 48000));
    for target in [Target::Output, Target::Tone, Target::Width, Target::Curve] {
        let mut m = route(Source::Lfo, target, -0.2);
        m.lfo.shape = Shape::Pulse;
        m.lfo.pace = Pace::Hz(9.);
        let mut e = Engine::new(SR);
        e.note_on(0, 45, 1.);
        let x = render(&mut e, &s, &m, 48000);
        // At most what the gain itself adds (8.4 dB on Output).
        assert!(
            largest_step(&x) < 2.9 * normal,
            "{target:?} {} {normal}",
            largest_step(&x)
        );
    }
}
#[test]
fn aftertouch_reaches_its_channel_or_its_note() {
    let m = Modulation::default();
    let mut e = Engine::new(SR);
    e.note_on(2, 50, 1.);
    e.note_on(2, 57, 1.);
    e.pressure(2, Some(50), 0.9);
    render(&mut e, &Settings::default(), &m, 4800);
    let at = Source::Pressure as usize;
    let of = |e: &Engine, note: u8| {
        let v = e
            .voices
            .iter()
            .find(|v| v.active && v.note == note)
            .unwrap();
        v.mods.now[at]
    };
    assert!(of(&e, 50) > 0.89 && of(&e, 57) < 0.01);
    e.pressure(2, None, 0.5);
    render(&mut e, &Settings::default(), &m, 4800);
    assert!(of(&e, 50) > 0.89 && (of(&e, 57) - 0.5).abs() < 0.01);
    e.pressure(40, None, 1.);
    e.reset();
    assert_eq!(e.display_sources().now, [0.; SOURCES]);
}
#[test]
fn the_sources_go_on_after_the_last_note() {
    let mut e = Engine::new(SR);
    let m = route(Source::Lfo, Target::Reverb, 1.);
    e.note_on(0, 60, 1.);
    render(&mut e, &Settings::default(), &m, 4800);
    e.note_off(0, 60);
    render(&mut e, &Settings::default(), &m, 96000);
    assert_eq!(e.active_voices(), 0);
    let before = e.display_sources().cycles;
    render(&mut e, &Settings::default(), &m, 24000);
    assert!((e.display_sources().cycles - before - 1.).abs() < 0.01);
    let most = (0..100).fold(0f32, |most, _| {
        render(&mut e, &Settings::default(), &m, 480);
        most.max(e.shared(&m, Target::Reverb))
    });
    assert!(most > 0.9);
}
/// Cycles of a still sine in a second.
fn cycles(m: &Modulation, drone: bool, velocity: f32) -> f32 {
    let s = Settings {
        freeze: true,
        curve: 1.,
        attack: 0.002,
        points: 24,
        ..Settings::default()
    };
    let mut e = Engine::new(SR);
    if drone {
        e.drone(true, 60);
    } else {
        e.note_on(0, 60, velocity);
    }
    let x = render(&mut e, &s, m, 52800);
    x[4800..]
        .windows(2)
        .filter(|w| w[0][0] < 0. && w[1][0] >= 0.)
        .count() as f32
}
#[test]
fn pitch_moves_an_octave_at_100_percent() {
    let plain = cycles(&Modulation::default(), false, 1.);
    assert!((plain - 261.6).abs() < 2., "{plain}");
    for (amount, velocity, ratio) in [
        (1., 1., 2.),
        (-1., 1., 0.5),
        (0.5, 1., std::f32::consts::SQRT_2),
        (1., 0.5, std::f32::consts::SQRT_2),
    ] {
        let m = route(Source::Velocity, Target::Pitch, amount);
        let moved = cycles(&m, false, velocity);
        assert!(
            (moved / plain / ratio - 1.).abs() < 0.01,
            "{amount}: {moved}"
        );
    }
    // The drone's envelope is all the way up when it holds.
    let mut m = route(Source::Envelope, Target::Pitch, 1.);
    m.envelope.sustain = 1.;
    let drone = cycles(&m, true, 1.);
    assert!((drone / plain - 2.).abs() < 0.03, "{drone}");
}
#[test]
fn every_source_on_pitch_at_the_top_of_the_keyboard_stays_finite() {
    for sr in [22050., 48000., 96000.] {
        let mut m = Modulation::default();
        for row in &mut m.routes {
            row[Target::Pitch as usize] = 1.;
        }
        let mut e = Engine::new(sr);
        for n in 0..VOICES as u8 {
            e.note_on(0, 127 - n, 1.);
        }
        e.cc(0, 1, 1.);
        e.pressure(0, None, 1.);
        let s = factory_preset(6);
        let x = render(&mut e, &s, &m, 24000);
        assert!(x.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.));
    }
}
#[test]
fn a_slow_pitch_lfo_makes_no_clicks() {
    let s = Settings {
        freeze: true,
        curve: 1.,
        points: 24,
        ..Settings::default()
    };
    let biggest = |m: &Modulation| {
        let mut e = Engine::new(SR);
        e.note_on(0, 60, 1.);
        let x = render(&mut e, &s, m, 48000);
        let steps = x[9600..].windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        steps.fold(0., f32::max)
    };
    let still = biggest(&Modulation::default());
    let mut m = route(Source::Lfo, Target::Pitch, 0.5);
    m.lfo.pace = Pace::Hz(5.);
    let moving = biggest(&m);
    // As steep as half an octave higher, and no steeper.
    assert!(moving < still * 1.5, "{still} {moving}");
}
