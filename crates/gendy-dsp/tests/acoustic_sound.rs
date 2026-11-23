use gendy_dsp::{AcousticSettings, Distribution, Engine, Settings};

fn extreme() -> AcousticSettings {
    AcousticSettings {
        enabled: true,
        envelope: true,
        decay: 0.005,
        sustain: 0.4,
        strike: 1.,
        body: 1.,
        size: 1.,
        body_damping: 0.,
        key_tone: -1.,
        key_level: -1.,
        key_decay: 1.,
        velocity_tone: 1.,
        velocity_strike: 1.,
        velocity_mutation: 1.,
        noise: 1.,
        noise_color: 1.,
        noise_timing: -0.02,
        noise_variation: 1.,
        drift_pitch: 20.,
        drift_tone: 1.,
        drift_curve: 1.,
        drift_rate: 3.,
        key_timbre: 1.,
        key_detune: 10.,
        damping: 1.,
        articulation: 1.,
        color: 1.,
        drive: 1.,
        time_evolution: true,
    }
}

fn render(a: AcousticSettings, sr: f32) -> Vec<[f32; 2]> {
    let mut e = Engine::new(sr);
    let s = Settings {
        acoustic: a,
        space: 0.,
        attack: 0.002,
        release: 0.02,
        ..Settings::default()
    };
    e.configure_voices(true, 0.015);
    let mut out = Vec::new();
    for i in 0..16000 {
        match i {
            0 => e.note_on_tuned(0, 48, 0.6, Some(177.3)),
            4500 => e.note_on_tuned(0, 64, 0.9, Some(391.2)),
            8000 => e.note_off(0, 64),
            10000 => e.note_off(0, 48),
            _ => (),
        }
        out.push(e.sample(&s));
    }
    out
}

#[test]
fn bypass_ignores_every_new_control_and_neutral_enable_is_transparent() {
    let legacy = render(AcousticSettings::default(), 48000.);
    let mut off = extreme();
    off.enabled = false;
    assert_eq!(legacy, render(off, 48000.));
    assert_eq!(
        legacy,
        render(
            AcousticSettings {
                enabled: true,
                ..Default::default()
            },
            48000.
        )
    );
}

#[test]
fn every_independent_layer_changes_audio_and_is_reproducible() {
    let neutral = AcousticSettings {
        enabled: true,
        ..Default::default()
    };
    let baseline = render(neutral, 48000.);
    type Layer = (&'static str, fn(&mut AcousticSettings));
    let layers: [Layer; 21] = [
        ("envelope", |a| {
            a.envelope = true;
            a.decay = 0.02;
            a.sustain = 0.1;
        }),
        ("strike", |a| a.strike = 0.6),
        ("body", |a| a.body = 0.8),
        ("key tone", |a| a.key_tone = 0.8),
        ("key level", |a| a.key_level = 0.8),
        ("key decay", |a| a.key_decay = 0.8),
        ("velocity tone", |a| a.velocity_tone = 0.8),
        ("velocity strike", |a| a.velocity_strike = 0.8),
        ("velocity mutation", |a| a.velocity_mutation = 0.8),
        ("noise", |a| a.noise = 0.8),
        ("pre-attack noise", |a| {
            a.noise = 0.8;
            a.noise_timing = -0.02;
        }),
        ("pitch drift", |a| a.drift_pitch = 20.),
        ("tone drift", |a| a.drift_tone = 0.8),
        ("curve drift", |a| a.drift_curve = 0.8),
        ("key timbre", |a| a.key_timbre = 0.8),
        ("key detune", |a| a.key_detune = 8.),
        ("damping", |a| a.damping = 0.8),
        ("articulation", |a| a.articulation = 0.8),
        ("color", |a| a.color = 0.8),
        ("drive", |a| a.drive = 0.8),
        ("time evolution", |a| a.time_evolution = true),
    ];
    for (name, setup) in layers {
        let mut a = neutral;
        setup(&mut a);
        let output = render(a, 48000.);
        let difference: f64 = output
            .iter()
            .zip(&baseline)
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)) as f64)
            .sum();
        assert!(difference > 1e-8, "{name} has no audible-path effect");
        assert_eq!(output, render(a, 48000.), "{name} is not deterministic");
    }
}

#[test]
fn all_layers_remain_finite_during_extreme_automation_and_reset_clears_tails() {
    for sr in [22050., 44100., 48000., 96000.] {
        let mut e = Engine::new(sr);
        let mut s = Settings {
            acoustic: extreme(),
            amplitude: 1.,
            time: 1.,
            rate: 1.,
            points: 24,
            gain: 1.,
            space: 1.,
            distribution: Distribution::Cauchy,
            ..Settings::default()
        };
        for n in [0, 12, 24, 48, 72, 96, 115, 127] {
            e.note_on(0, n, 1.);
        }
        e.drone(true, 60);
        for i in 0..32000 {
            if i % 500 == 0 {
                let t = (i as f32 / 32000.).clamp(0., 1.);
                s.acoustic.size = t;
                s.acoustic.body_damping = 1. - t;
                s.acoustic.noise_timing = t * 0.06 - 0.02;
                s.acoustic.key_tone = t * 2. - 1.;
                s.acoustic.key_level = t * 2. - 1.;
                s.acoustic.enabled = i % 1500 != 0;
                e.configure_voices(i % 1000 == 0, 0.01);
                e.note_on_tuned(1, 60, 1., Some(200. + t * 1500.));
            }
            for x in e.sample(&s) {
                assert!(x.is_finite() && x.abs() <= 1., "sr {sr}, sample {i}: {x}");
            }
        }
        e.reset();
        for _ in 0..1000 {
            assert_eq!(e.sample(&s), [0., 0.]);
        }
    }
}

#[test]
fn percussive_envelope_decays_while_key_is_held() {
    let mut e = Engine::new(48000.);
    let s = Settings {
        attack: 0.002,
        space: 0.,
        acoustic: AcousticSettings {
            enabled: true,
            envelope: true,
            decay: 0.025,
            sustain: 0.,
            ..Default::default()
        },
        ..Default::default()
    };
    e.note_on(0, 60, 1.);
    let mut early = 0f64;
    let mut late = 0f64;
    for i in 0..24000 {
        let x = e.sample(&s)[0] as f64;
        if (100..1100).contains(&i) {
            early += x * x;
        }
        if i >= 23000 {
            late += x * x;
        }
    }
    assert!(early > 1e-8 && late < early * 0.0001);
}
