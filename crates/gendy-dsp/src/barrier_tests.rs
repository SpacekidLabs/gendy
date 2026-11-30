use super::*;

const ALL: [Barrier; 3] = [Barrier::Reflect, Barrier::Wrap, Barrier::Fold];

#[test]
fn every_barrier_keeps_every_overshoot_inside() {
    for barrier in ALL {
        for i in -20000..20000 {
            let x = barrier.bound(i as f32 * 0.0137, 0.05, 1.01);
            assert!((0.05..=1.01).contains(&x), "{barrier:?} {i}: {x}");
        }
        for x in [f32::NAN, f32::INFINITY, -1e30] {
            assert!((-1. ..=1.).contains(&barrier.bound(x, -1., 1.)));
        }
        // Inside, and exactly on a barrier, nothing happens.
        for x in [-1., -0.3, 0., 1.] {
            assert_eq!(barrier.bound(x, -1., 1.), x);
        }
    }
    let at = |b: Barrier| b.bound(1.2, -1., 1.);
    assert!((at(Barrier::Reflect) - 0.8).abs() < 1e-6);
    assert!((at(Barrier::Wrap) + 0.8).abs() < 1e-6);
    assert!((at(Barrier::Fold) - 0.951).abs() < 1e-3);
}

#[test]
fn each_choice_is_different_with_large_steps() {
    // Share of points near a limit, and the mean change of a point per cycle.
    let measure = |barrier| {
        let s = Settings {
            amplitude: 1.,
            time: 1.,
            rate: 1.,
            barrier,
            ..Settings::default()
        };
        let mut o = Oscillator::new(9);
        let (mut near, mut change, mut total) = (0, 0., 0);
        for _ in 0..4000 {
            o.evolve(&s, 200., None);
            for i in 0..o.count {
                near += usize::from(o.amplitudes[i].abs() > 0.9);
                change += (o.amplitudes[i] - o.old[i]).abs();
                total += 1;
                assert!((0.25..=2.).contains(&o.durations[i]));
            }
            assert!(o.edges[..=o.count].windows(2).all(|w| w[1] > w[0]));
        }
        (near as f32 / total as f32, change / total as f32)
    };
    let [reflect, wrap, fold] = ALL.map(measure);
    // Folding clings to the barriers, wrapping leaps across.
    assert!(fold.0 > 1.4 * reflect.0, "{fold:?} {reflect:?}");
    assert!(fold.0 > 1.4 * wrap.0, "{fold:?} {wrap:?}");
    assert!(wrap.1 > 1.4 * reflect.1, "{wrap:?} {reflect:?}");
}

#[test]
fn durations_stay_positive_with_the_widest_limits() {
    for barrier in ALL {
        let mut s = Settings {
            amplitude: 1.,
            time: 1.,
            rate: 1.,
            points: 24,
            distribution: Distribution::Cauchy,
            barrier,
            ..Settings::default()
        };
        s.synthesis.enabled = true;
        s.synthesis.duration_min = 0.05;
        s.synthesis.duration_max = 4.;
        s.synthesis.time_step = 2.;
        let mut o = Oscillator::new(42);
        for _ in 0..200_000 {
            o.sample(2000., 48000., &s);
            assert!(o.edges[..=o.count].windows(2).all(|w| w[1] > w[0]));
        }
        assert_eq!(o.edges[o.count], 1.);
    }
}

#[test]
fn switching_does_not_click() {
    let mut s = Settings {
        amplitude: 0.8,
        time: 0.5,
        rate: 0.6,
        curve: 1.,
        ..Settings::default()
    };
    let mut run = |switch: bool| {
        let mut e = Engine::new(48000.);
        e.note_on(0, 36, 1.);
        let (mut last, mut step) = (0f32, 0f32);
        for i in 0..96000 {
            if switch && i % 1111 == 0 {
                s.barrier = ALL[i / 1111 % 3];
            }
            let x = e.sample(&s)[0];
            step = step.max((x - last).abs());
            last = x;
        }
        step
    };
    let (still, switching) = (run(false), run(true));
    assert!(switching < still * 1.5, "{still} {switching}");
}
