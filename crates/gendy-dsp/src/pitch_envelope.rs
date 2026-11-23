//! Per-note pitch envelope, independent of the amplitude/acoustic envelopes.
#[derive(Clone, Copy, Debug)]
pub struct PitchEnvelopeSettings {
    pub enabled: bool,
    pub amount: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub curve: f32,
    pub velocity: f32,
    pub retrigger_legato: bool,
}
impl Default for PitchEnvelopeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 12.,
            attack: 0.,
            decay: 0.15,
            sustain: 0.,
            release: 0.1,
            curve: 0.6,
            velocity: 0.,
            retrigger_legato: false,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}
pub(crate) struct PitchEnvelope {
    stage: Stage,
    elapsed: f64,
    value: f32,
    release_start: f32,
    gate: bool,
    trigger: Option<bool>,
}
impl Default for PitchEnvelope {
    fn default() -> Self {
        Self {
            stage: Stage::Idle,
            elapsed: 0.,
            value: 0.,
            release_start: 0.,
            gate: false,
            trigger: None,
        }
    }
}
impl PitchEnvelope {
    pub fn trigger(&mut self, legato: bool) {
        self.trigger = Some(legato);
    }
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.elapsed = 0.;
    }
    pub fn next(&mut self, sr: f32, gate: bool, velocity: f32, s: &PitchEnvelopeSettings) -> f32 {
        if let Some(legato) = self.trigger.take() {
            if !legato || s.retrigger_legato {
                self.value = 0.;
                self.enter(Stage::Attack);
            }
        }
        if self.gate && !gate {
            self.release_start = self.value;
            self.enter(Stage::Release);
        }
        self.gate = gate;
        self.elapsed += 1. / sr as f64;
        let progress = |seconds: f32| {
            if seconds <= 0. {
                1.
            } else {
                (self.elapsed / seconds as f64).min(1.) as f32
            }
        };
        match self.stage {
            Stage::Idle => self.value = 0.,
            Stage::Attack => {
                self.value = progress(s.attack);
                if self.value >= 1. {
                    self.enter(Stage::Decay);
                }
            }
            Stage::Decay => {
                let t = progress(s.decay);
                let shaped = t + ((1. - (-5. * t).exp()) / (1. - (-5f32).exp()) - t) * s.curve;
                self.value = (1. - shaped) * (1. - s.sustain) + s.sustain;
                if t >= 1. {
                    self.value = s.sustain;
                    self.enter(Stage::Sustain);
                }
            }
            Stage::Sustain => self.value = s.sustain,
            Stage::Release => {
                let t = progress(s.release);
                self.value = self.release_start * (1. - t);
                if t >= 1. {
                    self.value = 0.;
                    self.enter(Stage::Idle);
                }
            }
        }
        if !s.enabled || s.amount == 0. || self.value == 0. {
            return 1.;
        }
        let depth = s.amount * (1. - s.velocity * (1. - velocity.clamp(0., 1.)));
        2f32.powf(depth * self.value / 12.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.002, "{a} != {b}");
    }
    #[test]
    fn pitch_envelope_has_correct_attack_decay_sustain_and_release() {
        let mut e = PitchEnvelope::default();
        let s = PitchEnvelopeSettings {
            enabled: true,
            amount: 12.,
            attack: 0.01,
            decay: 0.02,
            sustain: 0.25,
            release: 0.01,
            curve: 0.,
            ..Default::default()
        };
        e.trigger(false);
        for _ in 0..10 {
            e.next(1000., true, 1., &s);
        }
        near(e.value, 1.);
        for _ in 0..10 {
            e.next(1000., true, 1., &s);
        }
        near(e.value, 0.625);
        for _ in 0..11 {
            e.next(1000., true, 1., &s);
        }
        near(e.value, 0.25);
        near(e.next(1000., true, 1., &s), 2f32.powf(0.25));
        for _ in 0..11 {
            e.next(1000., false, 1., &s);
        }
        assert_eq!(e.next(1000., false, 1., &s), 1.);
    }
    #[test]
    fn pitch_depth_sign_velocity_and_legato_retrigger_are_independent() {
        let mut e = PitchEnvelope::default();
        let mut s = PitchEnvelopeSettings {
            enabled: true,
            amount: -12.,
            attack: 0.,
            decay: 0.02,
            velocity: 1.,
            ..Default::default()
        };
        e.trigger(false);
        near(e.next(1000., true, 0.5, &s), 2f32.powf(-0.5));
        for _ in 0..30 {
            e.next(1000., true, 1., &s);
        }
        assert_eq!(e.next(1000., true, 1., &s), 1.);
        e.trigger(true);
        assert_eq!(e.next(1000., true, 1., &s), 1.);
        s.retrigger_legato = true;
        e.trigger(true);
        assert_eq!(e.next(1000., true, 1., &s), 0.5);
        s.enabled = false;
        assert_eq!(e.next(1000., true, 1., &s), 1.);
    }
}
