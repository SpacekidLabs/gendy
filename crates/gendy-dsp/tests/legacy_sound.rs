use gendy_dsp::{Distribution, Engine, Settings};

// Captured from the pre-Acoustic engine. Exercise all five factory sound settings,
// voice stealing, sustain, bend, freeze, mono glide, tuning, drone and effect tails.
fn render(sr: f32, preset: usize) -> Vec<u8> {
    let mut e = Engine::new(sr);
    let mut s = Settings::default();
    match preset {
        1 => {
            s.amplitude = 0.14;
            s.time = 0.12;
            s.rate = 0.22;
            s.points = 16;
            s.curve = 0.85;
            s.tone = 10500.;
            s.space = 0.48;
            s.attack = 0.008;
            s.release = 1.8;
            s.distribution = Distribution::Gaussian;
        }
        2 => {
            s.amplitude = 0.88;
            s.time = 0.76;
            s.rate = 0.82;
            s.points = 7;
            s.curve = 0.08;
            s.tone = 4200.;
            s.space = 0.18;
            s.attack = 0.004;
            s.release = 0.35;
            s.distribution = Distribution::Cauchy;
        }
        3 => {
            s.amplitude = 0.32;
            s.time = 0.4;
            s.rate = 0.12;
            s.points = 18;
            s.curve = 0.92;
            s.tone = 2400.;
            s.space = 0.72;
            s.attack = 1.2;
            s.release = 3.8;
            s.distribution = Distribution::Gaussian;
        }
        4 => {
            s.amplitude = 0.52;
            s.time = 0.28;
            s.rate = 0.54;
            s.points = 5;
            s.curve = 0.2;
            s.tone = 8200.;
            s.space = 0.3;
            s.attack = 0.006;
            s.release = 0.65;
        }
        _ => (),
    }
    let mut bytes = Vec::new();
    for i in 0..24000 {
        match i {
            0 => {
                for n in 48..58 {
                    e.note_on(0, n, 0.3 + (n - 48) as f32 * 0.07);
                }
            }
            2000 => e.cc(0, 64, 1.),
            3000 => e.note_off(0, 55),
            4000 => e.pitch_bend(0, 0.8),
            5000 => s.freeze = true,
            6000 => e.drone_tuned(true, 60, Some(301.25)),
            7000 => {
                s.freeze = false;
                s.points = 19;
            }
            8000 => e.configure_voices(true, 0.08),
            9000 => e.note_on_tuned(1, 72, 0.8, Some(577.25)),
            10000 => e.note_off(1, 72),
            11000 => e.cc(0, 64, 0.),
            12000 => e.configure_voices(false, 0.),
            14000 => {
                e.cc(0, 123, 0.);
                e.drone(false, 60);
            }
            _ => (),
        }
        for x in e.sample(&s) {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    bytes
}

#[test]
fn original_factory_sounds_are_sample_identical() {
    for sr in [44100, 48000, 96000] {
        for preset in 0..5 {
            let actual = render(sr as f32, preset);
            let path = format!(
                "{}/tests/fixtures/legacy-{sr}-{preset}.f32",
                env!("CARGO_MANIFEST_DIR")
            );
            let expected = std::fs::read(&path).unwrap();
            assert_eq!(actual.len(), expected.len());
            for (i, (a, b)) in actual
                .chunks_exact(4)
                .zip(expected.chunks_exact(4))
                .enumerate()
            {
                assert_eq!(
                    a, b,
                    "Legacy sound changed: {sr} Hz, preset {preset}, sample {i}"
                );
            }
        }
    }
}
