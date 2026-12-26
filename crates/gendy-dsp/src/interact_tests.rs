use super::*;

const MODES: [Interaction; 7] = [
    Interaction::Fm,
    Interaction::Pm,
    Interaction::PhaseDistortion,
    Interaction::Ring,
    Interaction::Sync,
    Interaction::Cross,
    Interaction::Shared,
];
fn with(amount: f32, mode: Interaction) -> Settings {
    let mut s = Settings::default();
    s.interact.amount = amount;
    s.interact.mode = mode;
    s
}
fn render(s: &Settings) -> Vec<f32> {
    let mut e = Engine::new(48000.);
    e.note_on(0, 60, 0.8);
    (0..24000).map(|_| e.sample(s)[0]).collect()
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
}
fn distance(a: &[f32], b: &[f32]) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    rms(&d) / rms(a)
}

#[test]
fn at_0_the_second_oscillator_does_not_run() {
    let reference = render(&Settings::default());
    for mode in MODES {
        let mut s = with(0., mode);
        s.interact.second.amplitude = 1.;
        s.interact.second.points = 24;
        assert_eq!(reference, render(&s));
        let mut e = Engine::new(48000.);
        e.note_on(0, 60, 0.8);
        for _ in 0..4800 {
            e.sample(&s);
        }
        assert_eq!(e.voices[0].second.oscillator.phase, 0.);
        s.interact.amount = 0.01;
        for _ in 0..480 {
            e.sample(&s);
        }
        assert_ne!(e.voices[0].second.oscillator.phase, 0.);
    }
}

#[test]
fn every_mode_goes_from_subtle_to_extreme() {
    // Frozen, so only the interaction differs.
    let frozen = |amount, mode| Settings {
        freeze: true,
        ..with(amount, mode)
    };
    for mode in MODES {
        let dry = render(&frozen(0., mode));
        let wet = |amount| render(&frozen(amount, mode));
        let close = distance(&dry, &wet(0.02));
        // Sync speeds the first oscillator up from the start: a little further, still subtle.
        let limit = if mode == Interaction::Sync {
            0.15
        } else {
            0.06
        };
        assert!(close < limit, "{mode:?}: {close}");
        // Brighter and further away towards the end, at about the same level.
        let high = |x: &[f32]| {
            let d: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
            rms(&d) / rms(x)
        };
        let levels: Vec<Vec<f32>> = [0.25, 0.5, 0.75, 1.].map(wet).into();
        let mut last = close;
        for x in &levels {
            let d = distance(&dry, x);
            assert!(d > 0.8 * last, "{mode:?}: {d} after {last}");
            last = d;
            let level = 20. * (rms(x) / rms(&dry)).log10();
            assert!(level.abs() < 6., "{mode:?}: {level} dB");
        }
        assert!(last > 0.3, "{mode:?}: {last}");
        let brightness = high(&levels[3]) / high(&dry);
        assert!(brightness > 1.2, "{mode:?}: {brightness}");
    }
}

#[test]
fn moving_the_amount_and_changing_mode_do_not_click() {
    let smooth = |amount, mode| {
        let mut s = Settings {
            freeze: true,
            curve: 1.,
            tone: 18000.,
            gain: 1.,
            ..with(amount, mode)
        };
        s.interact.second.curve = 1.;
        s
    };
    for a in MODES {
        for b in MODES {
            let mut e = Engine::new(48000.);
            e.note_on(0, 36, 1.);
            let (mut still, mut moving, mut last) = (0f32, 0f32, 0f32);
            for i in 0..48000 {
                // Like the plugin's 25 ms smoother.
                let amount = match i {
                    0..=19999 => 0.5,
                    20000..=39999 => 0.5,
                    40000..=41199 => 0.5 * (41199 - i) as f32 / 1199.,
                    _ => 0.,
                };
                let x = e.sample(&smooth(amount, if i < 20000 { a } else { b }))[0];
                let step = (x - last).abs();
                last = x;
                let event = (20000..22000).contains(&i) || (39990..41300).contains(&i);
                if event {
                    moving = moving.max(step);
                } else {
                    still = still.max(step);
                }
            }
            assert!(moving < still * 1.5, "{a:?} {b:?}: {still} {moving}");
        }
    }
}

#[test]
fn turning_it_up_from_0_starts_from_the_single_oscillator() {
    for mode in MODES {
        let mut e = Engine::new(48000.);
        let mut plain = Engine::new(48000.);
        for engine in [&mut e, &mut plain] {
            engine.note_on(0, 48, 1.);
            for _ in 0..12000 {
                engine.sample(&Settings::default());
            }
        }
        // The first milliseconds of a slow ramp are still the same wave.
        for i in 0..480 {
            let a = e.sample(&with(i as f32 / 48000., mode))[0];
            let b = plain.sample(&Settings::default())[0];
            assert!((a - b).abs() < 0.01, "{mode:?} {i}: {a} {b}");
        }
    }
}

#[test]
fn pm_changes_read_phase_without_detuning_the_carrier_clock() {
    let s = Settings::default();
    let mut a = Oscillator::new(11);
    let mut b = a.clone();
    let mut difference = 0.;
    let shifted = |offset| Displacement { offset, warp: 0. };
    for i in 0..96000 {
        let offset = 0.15 * (TAU * i as f32 * 217. / 48000.).sin();
        let x = a.tick(432.123, 48000., &s, shifted(offset)).audio;
        let y = b.tick(432.123, 48000., &s, shifted(0.)).audio;
        difference += (x - y).abs();
        assert_eq!(a.phase, b.phase);
        assert_eq!(a.amplitudes, b.amplitudes);
    }
    assert!(difference > 100.);
    // Corners crossed on the way back stay in flight for three steps.
    for _ in 0..4 {
        a.tick(432.123, 48000., &s, shifted(0.));
        b.tick(432.123, 48000., &s, shifted(0.));
    }
    for _ in 0..1000 {
        assert_eq!(
            a.tick(432.123, 48000., &s, shifted(0.)).audio,
            b.tick(432.123, 48000., &s, shifted(0.)).audio
        );
    }
}

#[test]
fn the_six_dual_presets_keep_their_character() {
    // Depths that 0.5.1 used, in the same order.
    let depths = [0.08, 0.18, 0.78, 0.035, 1., 0.025];
    for (i, depth) in depths.into_iter().enumerate() {
        let s = factory_preset(5 + i);
        let link = Link::new(&s.interact, 48000.).unwrap();
        assert!(
            (link.depth - depth).abs() < 0.04,
            "{}: {}",
            FACTORY_NAMES[5 + i],
            link.depth
        );
        let x = render(&s);
        assert!(rms(&x) > 0.01);
    }
    let ratio = |i| {
        Link::new(&factory_preset(i).interact, 48000.)
            .unwrap()
            .ratio
    };
    assert!((ratio(5) - 1.).abs() < 0.01 && (ratio(10) - 1.).abs() < 0.01);
    assert!((ratio(7) - 3.71).abs() < 0.5 && (ratio(9) - 2.37).abs() < 0.02);
}

#[test]
fn extremes_automation_and_presets_remain_finite() {
    for sr in [22050., 44100., 48000., 96000.] {
        let mut e = Engine::new(sr);
        for n in [0, 24, 36, 60, 72, 84, 108, 127] {
            e.note_on(0, n, 1.);
        }
        for i in 5..11 {
            let mut s = factory_preset(i);
            s.amplitude = 1.;
            s.time = 1.;
            s.rate = 1.;
            s.distribution = Distribution::Cauchy;
            s.interact.second.amplitude = 1.;
            s.interact.second.time = 1.;
            s.interact.second.rate = 1.;
            s.interact.second.walk.smoothness = 1.;
            for j in 0..7000 {
                if j % 500 == 0 {
                    s.interact.mode = MODES[j / 500 % 7];
                    s.interact.amount = [1., 0., 0.3][j / 500 % 3];
                    s.points = if j % 1000 == 0 { 3 } else { 24 };
                }
                for x in e.sample(&s) {
                    assert!(x.is_finite() && x.abs() <= 1., "{sr} {i} {j}: {x}");
                }
            }
        }
    }
}

#[test]
fn changing_modes_faster_than_they_fade_does_not_click() {
    let mut e = Engine::new(48000.);
    e.note_on(0, 36, 1.);
    let set = |mode| {
        let mut s = Settings {
            freeze: true,
            curve: 1.,
            tone: 18000.,
            gain: 1.,
            ..with(0.5, mode)
        };
        s.interact.second.curve = 1.;
        s
    };
    let (mut still, mut moving, mut last) = (0f32, 0f32, 0f32);
    for i in 0..96000 {
        // Every mode alone first, then a new one every 5 ms.
        let mode = if i < 56000 {
            MODES[i / 8000]
        } else {
            MODES[i / 240 * 3 % 7]
        };
        let x = e.sample(&set(mode))[0];
        let step = (x - last).abs();
        last = x;
        if i >= 56000 {
            moving = moving.max(step);
        } else if i % 8000 > 2000 {
            still = still.max(step);
        }
    }
    assert!(moving < still * 1.5, "{still} {moving}");
}

#[test]
fn a_frozen_wave_comes_back_when_shared_points_ends() {
    let mut e = Engine::new(48000.);
    e.note_on(0, 48, 1.);
    let mut s = Settings {
        freeze: true,
        ..with(0., Interaction::Shared)
    };
    let run = |e: &mut Engine, s: &Settings| {
        for _ in 0..4800 {
            e.sample(s);
        }
    };
    run(&mut e, &s);
    let shape = |e: &Engine| {
        (
            *e.voices[0].oscillator.heights(),
            e.voices[0].oscillator.edges,
        )
    };
    let before = shape(&e);
    s.interact.amount = 0.8;
    run(&mut e, &s);
    assert_ne!(before, shape(&e));
    s.interact.mode = Interaction::Fm;
    run(&mut e, &s);
    assert_eq!(before, shape(&e));
    s.interact.mode = Interaction::Shared;
    run(&mut e, &s);
    s.interact.amount = 0.;
    run(&mut e, &s);
    assert_eq!(before, shape(&e));
}

#[test]
fn blocks_and_single_samples_are_the_same_in_every_mode() {
    for mode in MODES {
        let mut e = [Engine::new(48000.), Engine::new(48000.)];
        for e in &mut e {
            for n in [40, 52, 59] {
                e.note_on(0, n, 0.8);
            }
        }
        for (i, amount) in [0.4, 0.9, 0., 0.7].into_iter().enumerate() {
            let s = with(amount, if i == 3 { Interaction::Fm } else { mode });
            let mut block = vec![[0f32; 2]; 4096];
            e[0].render_block(&s, &mut block);
            for (k, x) in block.into_iter().enumerate() {
                let y = e[1].sample(&s);
                let apart = (x[0] - y[0]).abs().max((x[1] - y[1]).abs());
                assert!(apart < 1e-3, "{mode:?} {i} {k}: {x:?} {y:?}");
            }
        }
    }
}
#[test]
fn an_oscillator_that_is_moved_reads_from_its_new_place_at_once() {
    let s = Settings::default();
    let mut o = Oscillator::new(5);
    for _ in 0..5000 {
        o.sample(100., 192000., &s);
    }
    for phase in [0.9, 0.1, 0.55, 0.02, 0.7] {
        o.displacement = 0.4;
        o.go_to(phase);
        let mut truth = o.clone();
        let (a, b) = truth.shapes(phase + 1e-4, s.curve);
        let expected = a + (b - a) * (phase + 1e-4);
        o.tick_plain(1e-4, 1., 1., &s);
        assert!((o.last - expected).abs() < 1e-5, "{phase}: {}", o.last);
    }
}
#[test]
fn a_block_is_the_same_as_its_samples_in_every_mode() {
    use Interaction::*;
    for mode in [Fm, Pm, PhaseDistortion, Ring, Sync, Cross, Shared] {
        for amount in [0.2, 0.6, 1.] {
            let mut s = Settings {
                sustain: 0.5,
                decay: 0.3,
                release: 0.2,
                ..Settings::default()
            };
            s.interact.mode = mode;
            s.interact.amount = amount;
            let mut e = [Engine::new(48000.), Engine::new(48000.)];
            for e in &mut e {
                e.note_on(0, 38, 0.9);
                e.note_on(0, 71, 0.6);
            }
            let (mut block, mut worst) = ([[0f32; 2]; 32], 0f32);
            for k in 0..900 {
                if k == 600 {
                    e.iter_mut().for_each(|e| e.note_off(0, 38));
                }
                e[0].render_block(&s, &mut block);
                for x in block {
                    let y = e[1].sample(&s);
                    worst = worst.max((x[0] - y[0]).abs()).max((x[1] - y[1]).abs());
                }
            }
            assert!(worst < 1e-5, "{mode:?} {amount}: {worst}");
        }
    }
}
#[test]
fn moving_knobs_sound_the_same_in_a_block_to_the_last_bit() {
    for mode in MODES {
        for amount in [0., 0.7] {
            let settings: Vec<Settings> = (0..24_000)
                .map(|t| {
                    let mut s = with(amount, mode);
                    let w = 0.5 + 0.5 * (t as f32 * 0.0007).sin();
                    s.tone = 400. + 9000. * w;
                    match t / 6000 {
                        1 => s.curve = w,
                        2 => s.interact.second.time = w,
                        3 => s.interact.amount = amount * w,
                        _ => s.gain *= w,
                    }
                    s
                })
                .collect();
            let mut e = [Engine::new(48000.), Engine::new(48000.)];
            for e in &mut e {
                for note in [38, 50, 57, 65, 74] {
                    e.note_on(0, note, 0.8);
                }
            }
            let mut block = vec![[0f32; 2]; settings.len()];
            for (n, (settings, block)) in settings.chunks(50).zip(block.chunks_mut(50)).enumerate()
            {
                if n == 300 {
                    e[0].note_off(0, 57);
                }
                e[0].render_moving(settings, block);
            }
            for (t, (s, x)) in settings.iter().zip(&block).enumerate() {
                if t == 15_000 {
                    e[1].note_off(0, 57);
                }
                let y = e[1].sample(s);
                assert_eq!(
                    x.map(f32::to_bits),
                    y.map(f32::to_bits),
                    "{mode:?} {amount} {t}"
                );
            }
        }
    }
}
