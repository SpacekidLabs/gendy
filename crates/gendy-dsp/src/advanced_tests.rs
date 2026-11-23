use super::*;

#[test]
fn neutral_stochastic_controls_are_sample_identical_to_original_engine() {
    for distribution in [
        Distribution::Uniform,
        Distribution::Gaussian,
        Distribution::Cauchy,
    ] {
        let original = Settings {
            distribution,
            ..Default::default()
        };
        let mut advanced = original;
        advanced.synthesis.enabled = true;
        let mut a = Engine::new(48000.);
        let mut b = Engine::new(48000.);
        for note in [36, 60, 72, 91] {
            a.note_on(0, note, 0.8);
            b.note_on(0, note, 0.8);
        }
        for i in 0..24000 {
            assert_eq!(
                a.sample(&original),
                b.sample(&advanced),
                "sample {i}: {distribution:?}"
            );
        }
    }
}

#[test]
fn independent_freezes_and_zero_probability_hold_the_requested_walks() {
    for mode in 0..3 {
        let mut o = Oscillator::new(33);
        let amplitudes = o.amplitudes;
        let durations = o.durations;
        let mut s = Settings::default();
        s.synthesis.enabled = true;
        match mode {
            0 => s.synthesis.freeze_amplitude = true,
            1 => s.synthesis.freeze_time = true,
            _ => s.synthesis.update_probability = 0.,
        }
        for _ in 0..10000 {
            o.sample(330., 48000., &s);
        }
        match mode {
            0 => {
                assert_eq!(o.amplitudes, amplitudes);
                assert_ne!(o.durations, durations);
            }
            1 => {
                assert_eq!(o.durations, durations);
                assert_ne!(o.amplitudes, amplitudes);
            }
            _ => {
                assert_eq!(o.amplitudes, amplitudes);
                assert_eq!(o.durations, durations);
            }
        }
    }
}

#[test]
fn stochastic_boundaries_and_extreme_pitch_envelopes_remain_finite() {
    for sr in [22050., 44100., 48000., 96000.] {
        let mut e = Engine::new(sr);
        let mut s = Settings {
            acoustic: AcousticSettings::subtle(),
            ..Default::default()
        };
        s.synthesis = SynthesisSettings {
            enabled: true,
            separate_distributions: true,
            amplitude_distribution: Distribution::Cauchy,
            time_distribution: Distribution::Gaussian,
            amplitude_limit: 0.2,
            duration_min: 0.05,
            duration_max: 4.,
            amplitude_step: 2.,
            time_step: 2.,
            amplitude_bias: 1.,
            time_bias: -1.,
            coupling: -1.,
            amplitude_inertia: 0.98,
            time_inertia: 0.98,
            sine_pull: 1.,
            time_evolution: true,
            ..Default::default()
        };
        s.pitch_envelope = PitchEnvelopeSettings {
            enabled: true,
            amount: 48.,
            attack: 0.,
            decay: 0.1,
            sustain: 0.5,
            ..Default::default()
        };
        for note in [0, 12, 24, 48, 72, 96, 115, 127] {
            e.note_on(0, note, 1.);
        }
        for i in 0..24000 {
            if i == 8000 {
                s.pitch_envelope.amount = -48.;
                s.synthesis.amplitude_bias = -1.;
            }
            if i == 16000 {
                e.cc(0, 123, 0.);
            }
            for x in e.sample(&s) {
                assert!(x.is_finite() && x.abs() <= 1.);
            }
        }
        for voice in &e.voices {
            assert!(voice.oscillator.amplitudes[..voice.oscillator.count]
                .iter()
                .all(|x| x.abs() <= 0.20001));
            assert!(voice.oscillator.edges[..=voice.oscillator.count]
                .windows(2)
                .all(|p| p[1] > p[0]));
        }
    }
}

#[test]
fn note_retrigger_repeats_stochastic_history_across_voice_allocations() {
    let s = Settings {
        synthesis: SynthesisSettings {
            enabled: true,
            seed: 42,
            retrigger: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut a = Voice::new(12);
    let mut b = Voice::new(97);
    a.start(0, 60, 0.8, 1, false);
    b.start(0, 60, 0.8, 1, false);
    a.tune(301.25, 0., 48000.);
    b.tune(301.25, 0., 48000.);
    for _ in 0..12000 {
        assert_eq!(a.sample(48000., &s, 1.), b.sample(48000., &s, 1.));
    }
    b.start(0, 60, 0.8, 2, false);
    let mut fresh = Voice::new(778);
    fresh.start(0, 60, 0.8, 1, false);
    fresh.tune(301.25, 0., 48000.);
    // Compare oscillator histories; the legacy amplitude envelope may continue on a reused voice.
    for _ in 0..12000 {
        b.sample(48000., &s, 1.);
        fresh.sample(48000., &s, 1.);
    }
    assert_eq!(b.oscillator.amplitudes, fresh.oscillator.amplitudes);
    assert_eq!(b.oscillator.edges, fresh.oscillator.edges);
}

#[test]
fn subtle_acoustic_blend_is_active_and_master_bypass_remains_exact() {
    let mut a = Engine::new(48000.);
    let mut b = Engine::new(48000.);
    a.note_on(0, 60, 0.8);
    b.note_on(0, 60, 0.8);
    let original = Settings::default();
    let mut s = Settings {
        acoustic: AcousticSettings::subtle(),
        ..Default::default()
    };
    assert!(s.acoustic.active());
    s.acoustic.enabled = false;
    for _ in 0..10000 {
        assert_eq!(a.sample(&original), b.sample(&s));
    }
}
