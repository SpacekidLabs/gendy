use super::*;

const BARRIERS: [Barrier; 3] = [Barrier::Reflect, Barrier::Wrap, Barrier::Fold];
const DRIVES: [Distribution; 5] = [
    Distribution::Uniform,
    Distribution::Gaussian,
    Distribution::Cauchy,
    Distribution::Logistic,
    Distribution::Henon,
];
fn wild(distribution: Distribution, barrier: Barrier, walk: Walk) -> Settings {
    Settings {
        amplitude: 1.,
        time: 1.,
        rate: 1.,
        distribution,
        barrier,
        walk,
        ..Settings::default()
    }
}

#[test]
fn neutral_macros_are_the_plain_walk_between_the_full_limits() {
    for distribution in [Distribution::Uniform, Distribution::Cauchy] {
        let s = wild(distribution, Barrier::Reflect, Walk::default());
        let mut o = Oscillator::new(7);
        let (mut a, mut d) = (o.amplitudes, o.durations);
        let mut rng = o.rng;
        for _ in 0..500 {
            o.evolve(&s, 261.);
            for i in 0..o.count {
                a[i] = reflect(a[i] + rng.step(distribution) * 0.65, -1., 1.);
                d[i] = reflect(d[i] + rng.step(distribution) * 1.3, 0.25, 2.);
                assert!((o.amplitudes[i] - a[i]).abs() < 1e-5);
                assert!((o.durations[i] - d[i]).abs() < 1e-5);
            }
            (a, d) = (o.amplitudes, o.durations);
        }
    }
}
#[test]
fn range_keeps_every_point_near_its_starting_shape() {
    for range in [0., 0.1, 0.5] {
        for barrier in BARRIERS {
            for shape in Shape::ALL {
                let walk = Walk {
                    smoothness: 0.,
                    range,
                };
                let s = wild(Distribution::Cauchy, barrier, walk);
                let mut o = Oscillator::new(3);
                o.initialize(12, shape, 5);
                let (a, d) = (o.amplitudes, o.durations);
                for _ in 0..3000 {
                    o.evolve(&s, 261.);
                    for i in 0..12 {
                        let reach = range.max(0.02);
                        assert!((o.amplitudes[i] - a[i]).abs() <= 2. * reach + 1e-5);
                        assert!((o.durations[i] - d[i]).abs() <= 1.75 * reach + 1e-5);
                        assert!(o.amplitudes[i].abs() <= 1.);
                        assert!((0.25..=2.).contains(&o.durations[i]));
                    }
                }
            }
        }
    }
}
#[test]
fn smoothness_makes_the_walk_change_direction_less_often() {
    let turns = |smoothness| {
        let walk = Walk {
            smoothness,
            range: 1.,
        };
        let mut s = wild(Distribution::Uniform, Barrier::Reflect, walk);
        s.rate = 0.3;
        let mut o = Oscillator::new(9);
        let (mut last, mut direction, mut turns) = (o.amplitudes[3], 0f32, 0);
        for _ in 0..4000 {
            o.evolve(&s, 261.);
            let move_ = o.amplitudes[3] - last;
            turns += usize::from(move_ * direction < 0.);
            (last, direction) = (o.amplitudes[3], move_);
        }
        turns
    };
    let counts = [0., 0.5, 0.9, 1.].map(turns);
    println!("turns {counts:?}");
    assert!(
        counts.windows(2).all(|c| c[1] * 10 < c[0] * 9),
        "{counts:?}"
    );
    assert!(counts[3] * 5 < counts[0], "{counts:?}");
}
#[test]
fn every_macro_position_stays_stable() {
    for sr in [22050., 48000., 96000.] {
        for (n, distribution) in DRIVES.into_iter().enumerate() {
            let mut e = Engine::new(sr);
            for note in [0, 24, 48, 72, 96, 115, 127] {
                e.note_on(0, note, 1.);
            }
            let mut s = wild(distribution, BARRIERS[n % 3], Walk::default());
            s.even = true;
            s.interact.amount = 0.4;
            for i in 0..18000 {
                if i % 500 == 0 {
                    let k = i / 500;
                    s.walk = Walk {
                        smoothness: [0., 0.5, 1.][k % 3],
                        range: [1., 0., 0.3, 0.7][k % 4],
                    };
                    s.interact.second.walk = Walk {
                        smoothness: [1., 0., 0.5][k % 3],
                        range: [0., 1., 0.5][k / 3 % 3],
                    };
                    s.points = [3, 24, 12, 7][k / 2 % 4];
                    s.barrier = BARRIERS[k % 3];
                }
                for x in e.sample(&s) {
                    assert!(x.is_finite() && x.abs() <= 1.);
                }
            }
            for voice in &e.voices {
                let o = &voice.oscillator;
                assert!(o.edges[..=o.count].windows(2).all(|p| p[1] > p[0]));
            }
        }
    }
}
#[test]
fn moving_the_macros_does_not_click() {
    let run = |moving: bool| {
        let mut s = Settings {
            amplitude: 0.5,
            time: 0.4,
            rate: 0.5,
            curve: 1.,
            ..Settings::default()
        };
        let mut e = Engine::new(48000.);
        e.note_on(0, 36, 1.);
        let (mut last, mut step) = (0f32, 0f32);
        for i in 0..96000 {
            if moving && i % 4800 == 0 {
                s.walk.range = [1., 0.1, 0.6, 0.][i / 4800 % 4];
                s.walk.smoothness = [0., 1., 0.4][i / 4800 % 3];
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
fn note_retrigger_repeats_stochastic_history_across_voice_allocations() {
    let s = Settings {
        seed: 42,
        retrigger: true,
        ..Default::default()
    };
    let mut a = Voice::new(12);
    let mut b = Voice::new(97);
    a.start(0, 60, 0.8, 1, false);
    b.start(0, 60, 0.8, 1, false);
    a.tune(301.25, 0., 48000.);
    b.tune(301.25, 0., 48000.);
    for _ in 0..12000 {
        assert_eq!(
            a.sample(48000., &s, None, 1., 0., Falls::NONE, None),
            b.sample(48000., &s, None, 1., 0., Falls::NONE, None)
        );
    }
    b.start(0, 60, 0.8, 2, false);
    let mut fresh = Voice::new(778);
    fresh.start(0, 60, 0.8, 1, false);
    fresh.tune(301.25, 0., 48000.);
    // Compare oscillator histories; the amplitude envelope may continue on a reused voice.
    for _ in 0..12000 {
        b.sample(48000., &s, None, 1., 0., Falls::NONE, None);
        fresh.sample(48000., &s, None, 1., 0., Falls::NONE, None);
    }
    assert_eq!(b.oscillator.amplitudes, fresh.oscillator.amplitudes);
    assert_eq!(b.oscillator.edges, fresh.oscillator.edges);
}
