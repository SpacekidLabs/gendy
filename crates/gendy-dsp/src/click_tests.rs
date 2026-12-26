use super::*;

/// Largest sample step over the next `n` samples, starting from `last`.
fn steps(e: &mut Engine, s: &Settings, n: usize, last: &mut f32) -> f32 {
    let mut step = 0f32;
    for _ in 0..n {
        let x = e.sample(s)[0];
        step = step.max((x - *last).abs());
        *last = x;
    }
    step
}
fn loud_sine() -> Settings {
    Settings {
        freeze: true,
        tone: 18000.,
        gain: 1.,
        ..Settings::default()
    }
}
/// The step at an event may not stand out from the waveform's own steps, at any phase.
fn assert_smooth(
    name: &str,
    s: &Settings,
    mono: bool,
    prepare: impl Fn(&mut Engine),
    release: usize,
    event: impl Fn(&mut Engine),
) {
    let (mut normal, mut at) = (0f32, 0f32);
    for phase in 0..60 {
        let mut e = Engine::new(48000.);
        e.configure_voices(mono, 0.);
        prepare(&mut e);
        let mut last = 0.;
        steps(&mut e, s, 24000 + phase * 13, &mut last);
        normal = normal.max(steps(&mut e, s, 2000, &mut last));
        if release > 0 {
            e.note_off(0, 36);
            steps(&mut e, s, release, &mut last);
        }
        event(&mut e);
        at = at.max(steps(&mut e, s, 2000, &mut last));
    }
    assert!(at < normal * 2., "{name}: normal {normal}, event {at}");
}
fn seven_quiet(e: &mut Engine) {
    e.note_on(0, 36, 1.);
    for n in 0..7 {
        e.note_on(0, 37 + n, 0.01);
    }
}

#[test]
fn restrike_legato_steal_and_mode_switch_do_not_click() {
    let s = loud_sine();
    let low = |e: &mut Engine| e.note_on(0, 36, 1.);
    assert_smooth("restrike", &s, true, low, 1000, low);
    let soft = |e: &mut Engine| e.note_on(0, 38, 0.1);
    assert_smooth("legato", &s, true, low, 0, soft);
    let steal = |e: &mut Engine| e.note_on(0, 60, 0.1);
    assert_smooth("steal", &s, false, seven_quiet, 0, steal);
    let poly = |e: &mut Engine| e.configure_voices(false, 0.);
    assert_smooth("mono to poly", &s, true, low, 0, poly);
    let chord = |e: &mut Engine| {
        e.note_on(0, 36, 1.);
        e.note_on(0, 43, 1.);
    };
    let mono = |e: &mut Engine| e.configure_voices(true, 0.);
    assert_smooth("poly to mono", &s, false, chord, 0, mono);
}

#[test]
fn retrigger_does_not_click_either() {
    let mut s = loud_sine();
    s.retrigger = true;
    let low = |e: &mut Engine| e.note_on(0, 36, 1.);
    assert_smooth("restrike", &s, true, low, 1000, low);
    let steal = |e: &mut Engine| e.note_on(0, 60, 0.1);
    assert_smooth("steal", &s, false, seven_quiet, 0, steal);
}

#[test]
fn attacks_are_as_fast_on_a_stolen_or_restruck_voice_as_from_silence() {
    let s = Settings {
        attack: 0.002,
        ..loud_sine()
    };
    let full = |e: &Engine, age: u64| {
        let v = e.voices.iter().find(|v| v.age == age).unwrap();
        v.envelope * v.level
    };
    let mut e = Engine::new(48000.);
    for n in 0..9 {
        e.note_on(0, 40 + n, 0.8);
        for _ in 0..100 {
            e.sample(&s);
        }
        assert_eq!(full(&e, n as u64 + 1), 0.8, "note {n}");
    }
    let mut e = Engine::new(48000.);
    e.configure_voices(true, 0.);
    e.note_on(0, 40, 0.2);
    for _ in 0..4000 {
        e.sample(&s);
    }
    e.note_off(0, 40);
    for _ in 0..4000 {
        e.sample(&s);
    }
    e.note_on(0, 40, 1.);
    for _ in 0..100 {
        e.sample(&s);
    }
    assert_eq!(full(&e, 2), 1.);
}

#[test]
fn pedal_notes_count_as_held_when_a_voice_is_stolen() {
    let s = loud_sine();
    let mut e = Engine::new(48000.);
    e.cc(0, 64, 1.);
    for n in 0..VOICES as u8 {
        e.note_on(0, 40 + n, 0.5);
        e.sample(&s);
    }
    // 40 (the oldest) stays down; the rest hang on the pedal.
    for n in 1..VOICES as u8 {
        e.note_off(0, 40 + n);
    }
    e.note_on(0, 60, 0.5);
    let notes: Vec<u8> = e.voices.iter().map(|v| v.note).collect();
    assert!(!notes.contains(&40) && notes.contains(&41));
    // Released notes still go first.
    e.cc(0, 64, 0.);
    e.note_on(0, 61, 0.5);
    assert!(e.voices.iter().any(|v| v.note == 60 && v.held));
}

#[test]
fn a_burst_of_steals_stays_finite_and_fades_away() {
    let s = loud_sine();
    let mut e = Engine::new(48000.);
    for n in 0..100 {
        e.note_on(0, n, 1.);
        assert!(e.sample(&s)[0].is_finite());
    }
    assert_eq!(e.active_voices(), VOICES);
    for _ in 0..480 {
        e.sample(&s);
    }
    assert!(e.ghosts.iter().all(|v| !v.active));
}

#[test]
fn the_drone_fades_in_and_out_without_a_click() {
    let s = Settings {
        attack: 0.002,
        release: 0.02,
        ..loud_sine()
    };
    for phase in 0..60 {
        let mut e = Engine::new(48000.);
        let mut last = 0.;
        e.drone(true, 36);
        steps(&mut e, &s, 12000 + phase * 13, &mut last);
        let normal = steps(&mut e, &s, 2000, &mut last);
        e.drone(false, 36);
        let off = steps(&mut e, &s, 500, &mut last);
        // Back on at another pitch while it still fades.
        e.drone(true, 43);
        let on = steps(&mut e, &s, 500, &mut last);
        e.drone(false, 43);
        steps(&mut e, &s, 48000, &mut last);
        assert_eq!(e.active_voices(), 0);
        e.drone(true, 36);
        let first = steps(&mut e, &s, 500, &mut last);
        // The shortest attack itself is steeper than a low sine.
        for step in [off, on, first] {
            assert!(step < normal * 3., "{phase}: {normal} {step}");
        }
    }
}

#[test]
fn sixteen_notes_sound_at_once_and_the_seventeenth_takes_the_oldest() {
    let s = loud_sine();
    let mut e = Engine::new(48000.);
    for n in 0..16 {
        e.note_on(0, 40 + n, 0.5);
    }
    let mut out = [[0f32; 2]; 256];
    e.render_block(&s, &mut out);
    assert_eq!(e.active_voices(), 16);
    assert!(e.ghosts.iter().all(|v| !v.active));
    e.note_on(0, 70, 0.5);
    let notes: Vec<u8> = e.voices.iter().map(|v| v.note).collect();
    assert!(!notes.contains(&40) && notes.contains(&41) && notes.contains(&70));
    // The engine is built on whatever thread the host loads on.
    assert!(std::mem::size_of::<Engine>() < 100_000);
}

/// The envelope of a held middle C after so many seconds.
fn held_for(s: &Settings, seconds: f32) -> (Engine, f32) {
    let mut e = Engine::new(48000.);
    e.note_on(0, 60, 1.);
    let mut out = vec![[0f32; 2]; (seconds * 48000.) as usize];
    for block in out.chunks_mut(64) {
        e.render_block(s, block);
    }
    let envelope = e.voices[0].envelope;
    (e, envelope)
}
fn plucked(sustain: f32) -> Settings {
    Settings {
        attack: 0.01,
        decay: 0.4,
        sustain,
        ..loud_sine()
    }
}

#[test]
fn a_held_note_falls_to_sustain_in_the_decay_time() {
    assert_eq!(held_for(&plucked(1.), 1.).1, 1.);
    assert_eq!(held_for(&plucked(0.5), 2.).1, 0.5);
    assert_eq!(held_for(&plucked(0.), 2.).1, 0.);
    // Also when it takes long.
    let slow = Settings {
        decay: 8.,
        ..plucked(0.7)
    };
    assert_eq!(held_for(&slow, 14.).1, 0.7);
    // Half of the time is 30 dB.
    let half = held_for(&plucked(0.), 0.21).1;
    assert!((20. * half.log10() + 30.).abs() < 0.5, "{half}");
    // A longer decay is higher after the same time.
    let long = Settings {
        decay: 4.,
        ..plucked(0.)
    };
    assert!(held_for(&long, 0.21).1 > 0.6);
}

#[test]
fn decay_does_nothing_at_full_sustain() {
    let render = |decay| {
        let s = Settings {
            decay,
            freeze: false,
            ..plucked(1.)
        };
        let mut e = Engine::new(48000.);
        let mut out = vec![[0f32; 2]; 24000];
        for (i, block) in out.chunks_mut(64).enumerate() {
            match i {
                0 => e.note_on(0, 50, 0.8),
                100 => e.cc(0, 64, 1.),
                150 => e.note_off(0, 50),
                200 => e.note_on(0, 50, 0.3),
                300 => e.cc(0, 64, 0.),
                _ => (),
            }
            e.render_block(&s, block);
        }
        out
    };
    assert_eq!(render(0.02), render(8.));
}

#[test]
fn a_decayed_note_restarts_on_a_new_note_and_goes_on_in_a_legato_one() {
    let s = plucked(0.3);
    for legato in [false, true] {
        let (mut e, _) = held_for(&s, 1.);
        e.configure_voices(true, 0.);
        if !legato {
            e.note_off(0, 60);
        }
        e.note_on(0, 64, 1.);
        let mut top = 0f32;
        for _ in 0..2000 {
            e.sample(&s);
            top = top.max(e.voices[0].envelope);
        }
        assert_eq!(top, if legato { 0.3 } else { 1. });
    }
}

#[test]
fn sustain_moves_a_held_note_and_never_the_drone() {
    let (mut e, _) = held_for(&plucked(0.2), 1.);
    e.drone(true, 36);
    for sustain in [0.8, 0.1] {
        for _ in 0..48000 {
            e.sample(&plucked(sustain));
        }
        assert_eq!(e.voices[0].envelope, sustain);
        assert_eq!(e.drone.envelope, 1.);
    }
}

#[test]
fn decay_is_the_same_sample_by_sample_in_blocks_and_with_modulation() {
    let s = plucked(0.35);
    let m = Modulation::default();
    let clock = Clock {
        tempo: 120.,
        beat: None,
    };
    let [mut a, mut b, mut c] = [0; 3].map(|_| {
        let mut e = Engine::new(48000.);
        e.note_on(0, 55, 0.9);
        e
    });
    for block in 0..600 {
        if block == 450 {
            for e in [&mut a, &mut b, &mut c] {
                e.note_off(0, 55);
            }
        }
        let one: Vec<_> = (0..64).map(|_| a.sample(&s)).collect();
        let [mut two, mut three] = [[[0f32; 2]; 64]; 2];
        b.render_block(&s, &mut two);
        c.render_modulated(&s, &m, &clock, &mut three);
        for i in 0..64 {
            assert!((one[i][0] - two[i][0]).abs() < 1e-3, "{block} {i}");
            assert!((one[i][0] - three[i][0]).abs() < 1e-3, "{block} {i}");
        }
    }
}
