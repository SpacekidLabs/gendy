use super::*;
use analysis::inharmonic;

fn extreme(points: usize) -> Settings {
    Settings {
        amplitude: 1.,
        time: 1.,
        rate: 1.,
        points,
        curve: 0.,
        tone: 18000.,
        ..Settings::default()
    }
}
/// An extreme shape with straight segments, frozen after half a second.
fn off_the_harmonics(mut s: Settings, hz: f32) -> f64 {
    let mut e = Engine::new(48000.);
    e.note_on_tuned(0, 60, 0.5, Some(hz));
    for _ in 0..24000 {
        e.sample(&s);
    }
    s.freeze = true;
    for _ in 0..24000 {
        e.sample(&s);
    }
    let x: Vec<f32> = (0..1 << 15).map(|_| e.sample(&s)[0]).collect();
    inharmonic(&x, hz as f64, 48000.)
}

#[test]
fn high_notes_stay_on_their_harmonics() {
    // It was -39 and -26 dB (12 points) and -27 and -20 dB (24 points) before.
    for hz in [1046.502, 2093.005] {
        for points in [12, 24] {
            let level = off_the_harmonics(extreme(points), hz);
            assert!(level < -70., "{hz} Hz, {points} points: {level}");
        }
    }
}

#[test]
fn modulated_oscillators_are_cleaner_than_at_eight_times_without_band_limiting() {
    // Dual in 0.5.1 at this depth: -32 and -41 dB. Phase distortion reaches further now.
    for (mode, limit) in [([0., 1., 0.], -40.), ([0., 0., 1.], -45.)] {
        let mut s = extreme(12);
        let mut first = Oscillator::new(11);
        let mut second = SecondVoice::new(12);
        // A unison, so that only aliases are off the harmonics.
        let link = Link {
            depth: 0.6,
            mix: 0.1,
            ratio: 1.,
            coefficient: 0.37,
            mode,
            kind: crate::Interaction::Fm,
            amount: 1.,
            gain: 1.,
        };
        let mut decimator = Decimator::new();
        let mut next = |s: &Settings| {
            let x = second.sample(&mut first, 1046.502, 48000., s, s, &link);
            decimator.process(&[x, x])[0]
        };
        for _ in 0..24000 {
            next(&s);
        }
        s.freeze = true;
        for _ in 0..24000 {
            next(&s);
        }
        let x: Vec<f32> = (0..1 << 15).map(|_| next(&s)).collect();
        let level = inharmonic(&x, 1046.502, 48000.);
        assert!(level < limit, "{mode:?}: {level}");
    }
}

#[test]
fn the_morph_between_cycles_stays_smooth() {
    for curve in [0., 0.55, 1.] {
        let s = Settings {
            curve,
            ..extreme(12)
        };
        let mut o = Oscillator::new(5);
        let dt = 100. / 192000.;
        let (mut at_wrap, mut elsewhere) = (0f32, 0f32);
        let mut last = 0.;
        for i in 0..400_000 {
            let x = o.sample(100., 192000., &s);
            let step = (x - last).abs();
            last = x;
            // The output is two steps late.
            if i > 10 && o.phase < 6. * dt {
                at_wrap = at_wrap.max(step);
            } else if i > 10 {
                elsewhere = elsewhere.max(step);
            }
        }
        assert!(at_wrap <= elsewhere, "{curve}: {at_wrap} {elsewhere}");
        assert!(elsewhere < 0.2, "{curve}: {elsewhere}");
    }
}

#[test]
fn band_limiting_changes_neither_pitch_nor_waveform_at_low_notes() {
    let s = Settings {
        freeze: true,
        curve: 0.,
        ..Settings::default()
    };
    let mut o = Oscillator::new(3);
    let mut plain = o.clone();
    let dt = 50. / 192000.;
    let mut phase = 0f32;
    let mut late = [0f32; 3];
    for i in 0..40_000 {
        let x = o.sample(50., 192000., &s);
        phase = (phase + dt).fract();
        late = [late[1], late[2], plain.shapes(phase, 0.).1];
        if i > 4 {
            assert!((x - late[0]).abs() < 0.003, "{i}: {x} {}", late[0]);
        }
    }
}
