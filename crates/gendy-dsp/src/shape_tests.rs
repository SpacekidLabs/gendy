use super::*;

/// Levels of the first harmonics, normalized to the same total.
fn harmonics(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    let mut levels: Vec<f32> = (1..=16)
        .map(|h| {
            let (mut re, mut im) = (0., 0.);
            for (i, x) in x.iter().enumerate() {
                let (s, c) = (TAU * ((h * i) % n) as f32 / n as f32).sin_cos();
                re += x * c;
                im += x * s;
            }
            (re * re + im * im).sqrt()
        })
        .collect();
    let total = levels.iter().map(|l| l * l).sum::<f32>().sqrt();
    levels.iter_mut().for_each(|l| *l /= total);
    levels
}
fn difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        .sqrt()
}
fn one_cycle(o: &mut Oscillator, curve: f32) -> Vec<f32> {
    (0..1024)
        .map(|i| o.shapes(i as f32 / 1024., curve).1)
        .collect()
}

#[test]
fn every_shape_works_from_3_to_24_points() {
    for shape in Shape::ALL {
        for n in 3..=MAX_POINTS {
            for seed in 1..30 {
                let mut o = Oscillator::new(1);
                o.initialize(n, shape, seed);
                assert!(o.amplitudes[..n].iter().all(|a| a.abs() <= 1.));
                assert!(o.durations[..n].iter().all(|d| (0.25..=2.).contains(d)));
                assert!(o.edges[..=n].windows(2).all(|w| w[1] > w[0]));
                assert_eq!(o.edges[n], 1.);
                assert!(o.mean.abs() < 0.03, "{shape:?} {n}: {}", o.mean);
                let cycle = one_cycle(&mut o, 0.55);
                let rms = (cycle.iter().map(|x| x * x).sum::<f32>() / 1024.).sqrt();
                assert!((0.1..0.95).contains(&rms), "{shape:?} {n} {seed}: {rms}");
            }
        }
    }
}

#[test]
fn the_shapes_are_clearly_different() {
    for n in 3..=MAX_POINTS {
        let spectra: Vec<Vec<f32>> = Shape::ALL
            .iter()
            .map(|&shape| {
                // Random shapes: an average over several resets.
                let mut sum = vec![0.; 16];
                for seed in 1..=20 {
                    let mut o = Oscillator::new(1);
                    o.initialize(n, shape, seed);
                    for (s, h) in sum.iter_mut().zip(harmonics(&one_cycle(&mut o, 0.))) {
                        *s += h / 20.;
                    }
                }
                sum
            })
            .collect();
        for i in 0..6 {
            for j in 0..i {
                let d = difference(&spectra[i], &spectra[j]);
                // Three points leave little room; from six on, even the close pairs
                // (sine and triangle) differ plainly.
                let least = if n < 6 { 0.015 } else { 0.06 };
                assert!(
                    d > least,
                    "{n} points, {:?} and {:?}: {d}",
                    Shape::ALL[i],
                    Shape::ALL[j]
                );
            }
        }
    }
}

#[test]
fn at_low_mutation_a_note_keeps_its_starting_shape() {
    let s = Settings {
        amplitude: 0.03,
        time: 0.03,
        rate: 0.2,
        ..Settings::default()
    };
    let spectra = Shape::ALL.map(|shape| {
        let mut e = Engine::new(48000.);
        e.restart_shapes(shape, s.points);
        e.note_on(0, 48, 1.);
        for _ in 0..24000 {
            e.sample(&s);
        }
        harmonics(&one_cycle(&mut e.voices[0].oscillator, s.curve))
    });
    for i in 0..6 {
        for j in 0..i {
            let d = difference(&spectra[i], &spectra[j]);
            assert!(d > 0.06, "{:?} {:?} {d}", Shape::ALL[i], Shape::ALL[j]);
        }
    }
}

#[test]
fn reset_restarts_every_voice_and_notes_keep_evolving_after_it() {
    let s = Settings {
        shape: Shape::Saw,
        ..Settings::default()
    };
    let mut e = Engine::new(48000.);
    for n in [40, 50, 60] {
        e.note_on(0, n, 1.);
    }
    e.drone(true, 48);
    for _ in 0..48000 {
        e.sample(&s);
    }
    e.restart_shapes(Shape::Saw, s.points);
    let mut saw = Oscillator::new(1);
    saw.initialize(s.points, Shape::Saw, 1);
    // Silent voices at once; sounding ones within a cycle.
    assert_eq!(e.voices[5].oscillator.amplitudes, saw.amplitudes);
    for _ in 0..1000 {
        e.sample(&Settings { rate: 0., ..s });
    }
    for v in e.voices[..3].iter().chain([&e.drone]) {
        assert_eq!(v.oscillator.amplitudes[..12], saw.amplitudes[..12]);
        assert!(v.oscillator.pending.is_none());
    }
    // The next note goes on from where the voice is.
    for _ in 0..24000 {
        e.sample(&s);
    }
    let evolved = e.voices[0].oscillator.amplitudes;
    assert_ne!(evolved, saw.amplitudes);
    e.cc(0, 123, 0.);
    for _ in 0..96000 {
        e.sample(&s);
    }
    let rested = e.voices[0].oscillator.amplitudes;
    e.note_on(0, 70, 1.);
    e.sample(&s);
    assert_eq!(e.voices[0].oscillator.amplitudes, rested);
}

#[test]
fn reset_and_changing_shape_do_not_click() {
    // Also while frozen. Smooth shapes, so a click would stand out.
    for freeze in [false, true] {
        let mut s = Settings {
            amplitude: 0.1,
            time: 0.1,
            rate: 0.3,
            curve: 1.,
            tone: 18000.,
            gain: 1.,
            freeze,
            ..Settings::default()
        };
        for note in [36, 60] {
            let (mut still, mut changing) = (0f32, 0f32);
            for shape in Shape::ALL {
                for next in Shape::ALL {
                    s.shape = shape;
                    let mut e = Engine::new(48000.);
                    e.restart_shapes(shape, s.points);
                    e.note_on(0, note, 1.);
                    let mut last = 0.;
                    for i in 0..24000 {
                        if i == 12000 || i == 12003 {
                            s.shape = next;
                            e.restart_shapes(next, s.points);
                        }
                        let x = e.sample(&s)[0];
                        let step = (x - last).abs();
                        last = x;
                        if (12000..14000).contains(&i) {
                            changing = changing.max(step);
                        } else {
                            still = still.max(step);
                        }
                    }
                }
            }
            assert!(changing < still * 1.5, "{note}: {still} {changing}");
        }
    }
}

#[test]
fn random_shapes_are_new_at_every_reset_and_shared_by_the_voices() {
    let mut e = Engine::new(48000.);
    e.restart_shapes(Shape::Random, 12);
    let first = e.voices[0].oscillator.amplitudes;
    assert_eq!(first, e.voices[7].oscillator.amplitudes);
    assert_ne!(first, e.voices[0].second.oscillator.amplitudes);
    e.restart_shapes(Shape::Random, 12);
    assert_ne!(first, e.voices[0].oscillator.amplitudes);
}
