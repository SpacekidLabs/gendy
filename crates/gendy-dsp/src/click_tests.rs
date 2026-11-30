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
    s.synthesis.enabled = true;
    s.synthesis.retrigger = true;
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
    for n in 0..8 {
        e.note_on(0, 40 + n, 0.5);
        e.sample(&s);
    }
    // 40 (the oldest) stays down; the rest hang on the pedal.
    for n in 1..8 {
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
