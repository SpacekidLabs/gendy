use super::*;

fn render(s: &Settings) -> Vec<[f32; 2]> {
    let mut e = Engine::new(48000.);
    e.note_on(0, 60, 0.8);
    (0..12000).map(|_| e.sample(s)).collect()
}

#[test]
fn disabled_dual_ignores_all_its_controls() {
    let reference = render(&Settings::default());
    for i in 0..6 {
        let mut s = Settings {
            dual: experimental_preset(i).dual,
            ..Default::default()
        };
        s.dual.enabled = false;
        s.dual.ratio1 = 8.;
        s.dual.level1 = 0.;
        s.dual.freeze1 = true;
        assert_eq!(reference, render(&s));
    }
}

#[test]
fn zero_depth_is_identical_in_every_mode_direction_and_bandwidth() {
    let mut s = Settings::default();
    s.dual.enabled = true;
    s.dual.correlation_amplitude = 0.5;
    s.dual.correlation_time = 0.7;
    s.dual.ratio2 = 1.37;
    let reference = render(&s);
    for mode in [
        Interaction::Fm,
        Interaction::Pm,
        Interaction::PhaseDistortion,
    ] {
        for direction in [Direction::OneToTwo, Direction::TwoToOne] {
            for bw in [0.1, 18000.] {
                s.dual.mode = mode;
                s.dual.direction = direction;
                s.dual.bandwidth = bw;
                assert_eq!(reference, render(&s));
            }
        }
    }
}

#[test]
fn shared_driving_values_have_requested_correlation_and_separate_lanes() {
    for c in [0., 0.5, 1.] {
        let d = SharedDrive {
            seed: 7231,
            amplitude: c,
            time: c,
        };
        let mut a = Rng(93201);
        let mut b = Rng(2381);
        let mut sums = [0f64; 5];
        for i in 0..100000 {
            let ia = a.step(Distribution::Uniform);
            let ib = b.step(Distribution::Uniform);
            let x = d.combine(ia, i, 3, false) as f64;
            let y = d.combine(ib, i, 3, false) as f64;
            if c == 0. {
                assert_eq!(x as f32, ia);
                assert_eq!(y as f32, ib);
            }
            if c == 1. {
                assert_eq!(x, y);
            }
            sums[0] += x;
            sums[1] += y;
            sums[2] += x * x;
            sums[3] += y * y;
            sums[4] += x * y;
        }
        let [x, y, xx, yy, xy] = sums;
        let measured =
            (xy - x * y / 100000.) / ((xx - x * x / 100000.) * (yy - y * y / 100000.)).sqrt();
        assert!((measured - c as f64).abs() < 0.015, "{c}: {measured}");
        assert_ne!(d.value(20, 3, false), d.value(20, 3, true));
    }
}

#[test]
fn common_drive_reaches_breakpoints_but_preserves_parameter_differences() {
    let d = SharedDrive {
        seed: 7,
        amplitude: 1.,
        time: 1.,
    };
    let s = Settings::default();
    let mut a = Oscillator::new(15);
    let mut b = Oscillator::new(123);
    for _ in 0..100 {
        a.evolve(&s, 440., Some(&d));
        b.evolve(&s, 440., Some(&d));
    }
    assert_eq!(a.amplitudes, b.amplitudes);
    assert_eq!(a.durations, b.durations);
    let mut different = s;
    different.amplitude = 0.8;
    different.time = 0.7;
    b.evolve(&different, 440., Some(&d));
    a.evolve(&s, 440., Some(&d));
    assert_ne!(a.amplitudes, b.amplitudes);
    assert_ne!(a.durations, b.durations);
}

#[test]
fn pm_changes_read_phase_without_detuning_the_carrier_clock() {
    let s = Settings::default();
    let d = SharedDrive {
        seed: 43,
        amplitude: 0.4,
        time: 0.4,
    };
    let mut a = Oscillator::new(11);
    let mut b = a.clone();
    let shifted = |offset| Displacement { offset, warp: 0. };
    let mut difference = 0.;
    for i in 0..96000 {
        let offset = 0.15 * (TAU * i as f32 * 217. / 48000.).sin();
        let x = a.tick(432.123, 48000., &s, shifted(offset), Some(&d)).audio;
        let y = b.tick(432.123, 48000., &s, shifted(0.), Some(&d)).audio;
        difference += (x - y).abs();
        assert_eq!(a.phase, b.phase);
        assert_eq!(a.evolution_index, b.evolution_index);
    }
    assert!(difference > 100.);
    // Corners crossed on the way back stay in flight for three steps.
    for _ in 0..4 {
        a.tick(432.123, 48000., &s, shifted(0.), Some(&d));
        b.tick(432.123, 48000., &s, shifted(0.), Some(&d));
    }
    for _ in 0..1000 {
        assert_eq!(
            a.tick(432.123, 48000., &s, shifted(0.), Some(&d)).audio,
            b.tick(432.123, 48000., &s, shifted(0.), Some(&d)).audio
        );
    }
}

#[test]
fn bandwidth_changes_audio_and_muted_modulator_still_modulates() {
    for mode in [
        Interaction::Fm,
        Interaction::Pm,
        Interaction::PhaseDistortion,
    ] {
        let mut s = experimental_preset(2);
        s.dual.mode = mode;
        s.dual.mix = 0.;
        s.dual.level2 = 0.;
        s.dual.bandwidth = 18000.;
        let wide = render(&s);
        s.dual.bandwidth = 0.1;
        let narrow = render(&s);
        let delta: f32 = wide
            .iter()
            .zip(&narrow)
            .map(|(a, b)| (a[0] - b[0]).abs())
            .sum();
        assert!(delta > 1., "{mode:?}: {delta}");
        s.dual.depth = 0.;
        assert_ne!(wide, render(&s));
    }
}

#[test]
fn dual_extremes_automation_and_presets_remain_finite() {
    for sr in [22050., 44100., 48000., 96000.] {
        let mut e = Engine::new(sr);
        for n in [0, 24, 36, 60, 72, 84, 108, 127] {
            e.note_on(0, n, 1.);
        }
        for i in 0..6 {
            let mut s = experimental_preset(i);
            s.dual.depth = 1.;
            s.dual.ratio1 = 8.;
            s.dual.ratio2 = 0.125;
            s.dual.fine1 = 100.;
            s.dual.fine2 = -100.;
            s.amplitude = 1.;
            s.time = 1.;
            s.rate = 1.;
            s.distribution = Distribution::Cauchy;
            s.dual.second.amplitude = 1.;
            s.dual.second.time = 1.;
            s.dual.second.rate = 1.;
            s.dual.second.synthesis.enabled = true;
            s.dual.second.synthesis.amplitude_step = 2.;
            s.dual.second.synthesis.time_step = 2.;
            for j in 0..3000 {
                if j % 500 == 0 {
                    s.dual.direction = if j % 1000 == 0 {
                        Direction::OneToTwo
                    } else {
                        Direction::TwoToOne
                    };
                    s.dual.bandwidth = if j % 1000 == 0 { 0.1 } else { 18000. };
                    s.dual.correlation_amplitude = (j % 3) as f32 * 0.5;
                    s.dual.correlation_time = 1. - s.dual.correlation_amplitude;
                    s.points = if j % 1000 == 0 { 3 } else { 24 };
                }
                for x in e.sample(&s) {
                    assert!(x.is_finite() && x.abs() <= 1.01, "{sr} {i} {j}: {x}");
                }
            }
        }
    }
}
