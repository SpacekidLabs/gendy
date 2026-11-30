use super::*;

const MAPS: [Distribution; 2] = [Distribution::Logistic, Distribution::Henon];

#[test]
fn chaotic_walks_keep_moving_and_stay_inside_for_a_long_time() {
    for distribution in MAPS {
        for barrier in [Barrier::Reflect, Barrier::Wrap, Barrier::Fold] {
            let s = Settings {
                amplitude: 1.,
                time: 1.,
                rate: 1.,
                distribution,
                barrier,
                ..Settings::default()
            };
            let mut o = Oscillator::new(21);
            for cycle in 0..60_000 {
                let before = o.amplitudes;
                o.evolve(&s, 220., None);
                assert!(o.amplitudes[..o.count].iter().all(|a| a.abs() <= 1.));
                assert!(o.durations[..o.count]
                    .iter()
                    .all(|d| (0.25..=2.).contains(d)));
                if cycle % 1000 == 0 {
                    let moved = (0..o.count).filter(|&i| before[i] != o.amplitudes[i]);
                    assert!(moved.count() >= o.count - 1, "{distribution:?} {cycle}");
                    // Not all piled up at one level: there is a wave to hear.
                    let low = o.amplitudes[..o.count].iter().copied().fold(1f32, f32::min);
                    let high = o.amplitudes[..o.count]
                        .iter()
                        .copied()
                        .fold(-1f32, f32::max);
                    assert!(high - low > 0.1, "{distribution:?} {barrier:?} {cycle}");
                }
            }
        }
    }
}

/// How much a point's change in one cycle predicts its change in the next one, and how
/// much a change in height predicts the next change in time.
fn structure(distribution: Distribution) -> (f32, f32) {
    let s = Settings {
        amplitude: 0.05,
        time: 0.05,
        rate: 0.5,
        distribution,
        ..Settings::default()
    };
    let mut o = Oscillator::new(8);
    let mut last = [0f32; MAX_POINTS];
    let mut sums = [0f32; 5];
    for _ in 0..4000 {
        let durations = o.durations;
        o.evolve(&s, 220., None);
        for i in 0..o.count {
            let change = o.amplitudes[i] - o.old[i];
            let time = o.durations[i] - durations[i];
            sums[0] += change * last[i];
            sums[1] += change * change;
            sums[2] += time * last[i];
            sums[3] += time * time;
            sums[4] += last[i] * last[i];
            last[i] = change;
        }
    }
    (sums[0] / sums[1], sums[2] / (sums[3] * sums[4]).sqrt())
}

#[test]
fn each_drive_is_clearly_different_from_random() {
    for d in [
        Distribution::Uniform,
        Distribution::Gaussian,
        Distribution::Cauchy,
    ] {
        let (next, linked) = structure(d);
        assert!(next.abs() < 0.1 && linked.abs() < 0.1, "{d:?}");
    }
    let (next, _) = structure(Distribution::Logistic);
    assert!(next < -0.6, "{next}");
    let (next, linked) = structure(Distribution::Henon);
    assert!(next < -0.2 && linked > 0.9, "{next} {linked}");
}

#[test]
fn the_logistic_drive_sounds_at_half_the_pitch_too() {
    // Energy at odd multiples of f/2, relative to the multiples of f.
    let half = |distribution| {
        let s = Settings {
            amplitude: 0.5,
            time: 0.1,
            rate: 0.7,
            distribution,
            ..Settings::default()
        };
        let mut e = Engine::new(48000.);
        e.note_on_tuned(0, 60, 0.6, Some(200.));
        for _ in 0..24000 {
            e.sample(&s);
        }
        let x: Vec<f32> = (0..48000).map(|_| e.sample(&s)[0]).collect();
        let energy = |hz: f64| {
            let (mut re, mut im) = (0., 0.);
            for (i, x) in x.iter().enumerate() {
                let (a, b) = (std::f64::consts::TAU * hz * i as f64 / 48000.).sin_cos();
                re += *x as f64 * a;
                im += *x as f64 * b;
            }
            re * re + im * im
        };
        let around = |hz: f64| (-5..=5).map(|k| energy(hz + k as f64)).sum::<f64>();
        (around(300.) + around(500.)) / (around(400.) + around(600.))
    };
    let (random, logistic) = (half(Distribution::Uniform), half(Distribution::Logistic));
    assert!(logistic > 4. * random, "{random} {logistic}");
}

#[test]
fn chaotic_drives_are_reproducible_and_finite_in_the_engine() {
    for distribution in MAPS {
        let s = Settings {
            amplitude: 1.,
            time: 1.,
            rate: 1.,
            points: 24,
            distribution,
            ..Settings::default()
        };
        let run = || {
            let mut e = Engine::new(48000.);
            for n in 40..48 {
                e.note_on(0, n, 1.);
            }
            (0..48000).map(|_| e.sample(&s)).collect::<Vec<_>>()
        };
        let a = run();
        assert!(a.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.));
        assert_eq!(a, run());
    }
}
