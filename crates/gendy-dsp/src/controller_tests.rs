use super::*;

/// Mean change of a point per cycle over a second, for one note.
fn walked(s: &Settings, velocity: f32, wheel: f32) -> f32 {
    let mut e = Engine::new(48000.);
    e.cc(0, 1, wheel);
    for _ in 0..4800 {
        e.sample(s);
    }
    e.note_on(0, 48, velocity);
    let (mut change, mut cycles) = (0., 0);
    let mut last = e.voices[0].oscillator.amplitudes;
    for _ in 0..48000 {
        e.sample(s);
        let o = &e.voices[0].oscillator;
        if o.amplitudes != last {
            last = o.amplitudes;
            for i in 0..o.count {
                change += (o.amplitudes[i] - o.old_amp_ext[i]).abs();
            }
            cycles += o.count;
        }
    }
    change / cycles as f32
}

#[test]
fn the_mod_wheel_moves_the_mutation_amount() {
    let s = Settings::default();
    let still = walked(&s, 0.8, 0.);
    let half = walked(&s, 0.8, 0.5);
    let full = walked(&s, 0.8, 1.);
    assert!(
        half > 1.5 * still && full > 1.4 * half,
        "{still} {half} {full}"
    );
    // It also works from nothing, and its amount is a setting.
    let quiet = Settings {
        amplitude: 0.,
        time: 0.,
        ..s
    };
    assert!(walked(&quiet, 0.8, 0.5) > 0.5 * half);
    let off = Settings {
        wheel_mutation: 0.,
        ..s
    };
    assert!((walked(&off, 0.8, 1.) - still).abs() < 1e-6);
}

#[test]
fn harder_notes_walk_further() {
    let s = Settings {
        velocity_mutation: 1.,
        ..Settings::default()
    };
    let [soft, middle, hard] = [0.1, 0.5, 1.].map(|v| walked(&s, v, 0.));
    assert!(
        middle > 2. * soft && hard > 2. * middle,
        "{soft} {middle} {hard}"
    );
    let off = Settings::default();
    assert!((walked(&off, 0.5, 0.) - middle).abs() < 0.1 * middle);
    assert!((walked(&off, 0.1, 0.) - walked(&off, 1., 0.)).abs() < 1e-6);
    // Harder never takes a walk outside.
    let wild = Settings {
        amplitude: 1.,
        time: 1.,
        rate: 1.,
        ..s
    };
    let mut e = Engine::new(48000.);
    e.cc(0, 1, 1.);
    e.note_on(0, 60, 1.);
    for _ in 0..48000 {
        assert!(e
            .sample(&wild)
            .iter()
            .all(|x| x.is_finite() && x.abs() <= 1.));
        let o = &e.voices[0].oscillator;
        assert!(o.edges[..=o.count].windows(2).all(|w| w[1] > w[0]));
    }
}

#[test]
fn bend_range_is_chosen_and_bends_move_smoothly() {
    for range in [0., 2., 7., 24.] {
        let s = Settings {
            bend_range: range,
            ..Settings::default()
        };
        let mut e = Engine::new(48000.);
        e.note_on(3, 57, 1.);
        e.pitch_bend(3, 1.);
        let mut last = 1f32;
        for _ in 0..4800 {
            e.sample(&s);
            let ratio = e.bends[3].ratio;
            // No more than 1% of the whole bend in one sample.
            let step = 12. * (ratio / last).log2();
            assert!(step >= 0. && step <= 0.01 * range + 1e-3, "{range}: {step}");
            last = ratio;
        }
        assert!((last - 2f32.powf(range / 12.)).abs() < 1e-4, "{range}");
        assert_eq!(e.bends[0].ratio, 1.);
        // Automating the range moves a held bend, and the center is exact again.
        let wider = Settings {
            bend_range: 12.,
            ..s
        };
        for _ in 0..4800 {
            e.sample(&wider);
        }
        assert!((e.bends[3].ratio - 2.).abs() < 1e-3);
        e.pitch_bend(3, 0.5);
        for _ in 0..4800 {
            e.sample(&wider);
        }
        assert_eq!(e.bends[3].ratio, 1.);
    }
}

#[test]
fn the_wheel_moves_smoothly_and_per_channel() {
    let s = Settings::default();
    let mut e = Engine::new(48000.);
    e.cc(2, 1, 1.);
    let mut last = 0.;
    for _ in 0..2400 {
        e.sample(&s);
        let value = e.wheels[2].value;
        assert!(value >= last && value - last < 0.01);
        last = value;
    }
    assert_eq!(last, 1.);
    assert_eq!(e.wheels[0].value, 0.);
    e.reset();
    assert_eq!(e.wheels[2].value, 0.);
}
