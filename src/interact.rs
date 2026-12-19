//! Host parameters of Interact and of the second oscillator.
use crate::{percent, Probability};
use gendy_dsp::{InteractSettings, Interaction, SecondOscillator, Walk};
use nih_plug::prelude::*;

#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    #[id = "fm"]
    #[name = "FM"]
    Fm,
    #[id = "pm"]
    #[name = "PM"]
    Pm,
    #[id = "pd"]
    #[name = "Phase distortion"]
    PhaseDistortion,
}
impl Mode {
    pub fn from_dsp(mode: Interaction) -> Self {
        match mode {
            Interaction::Fm => Self::Fm,
            Interaction::Pm => Self::Pm,
            Interaction::PhaseDistortion => Self::PhaseDistortion,
        }
    }
    fn dsp(self) -> Interaction {
        match self {
            Self::Fm => Interaction::Fm,
            Self::Pm => Interaction::Pm,
            Self::PhaseDistortion => Interaction::PhaseDistortion,
        }
    }
}
#[derive(Params)]
pub struct InteractParams {
    #[id = "int-amount"]
    pub amount: FloatParam,
    #[id = "int-mode"]
    pub mode: EnumParam<Mode>,
    #[id = "o2-freeze"]
    pub freeze: BoolParam,
    #[id = "o2-amp"]
    pub amplitude: FloatParam,
    #[id = "o2-time"]
    pub time: FloatParam,
    #[id = "o2-rate"]
    pub rate: FloatParam,
    #[id = "o2-points"]
    pub points: IntParam,
    #[id = "o2-curve"]
    pub curve: FloatParam,
    #[id = "o2-drive"]
    pub distribution: EnumParam<Probability>,
    #[id = "o2-smooth"]
    pub smoothness: FloatParam,
    #[id = "o2-range"]
    pub range: FloatParam,
}
impl Default for InteractParams {
    fn default() -> Self {
        Self {
            amount: percent("Interact", 0.),
            mode: EnumParam::new("Interact mode", Mode::Fm),
            freeze: BoolParam::new("Freeze oscillator 2", false),
            amplitude: percent("Amplitude drift 2", 0.24),
            time: percent("Time drift 2", 0.18),
            rate: percent("Evolution 2", 0.35),
            points: IntParam::new("Points 2", 12, IntRange::Linear { min: 3, max: 24 }),
            curve: percent("Roundness 2", 0.55),
            distribution: EnumParam::new("Drive 2", Probability::Uniform),
            smoothness: percent("Smoothness 2", 0.),
            range: percent("Range 2", 1.),
        }
    }
}
impl InteractParams {
    #[inline]
    pub fn is_smoothing(&self) -> bool {
        self.amount.smoothed.is_smoothing()
            || self.amplitude.smoothed.is_smoothing()
            || self.time.smoothed.is_smoothing()
            || self.rate.smoothed.is_smoothing()
            || self.curve.smoothed.is_smoothing()
            || self.smoothness.smoothed.is_smoothing()
            || self.range.smoothed.is_smoothing()
    }
    pub fn settings(&self) -> InteractSettings {
        InteractSettings {
            amount: self.amount.smoothed.next(),
            mode: self.mode.value().dsp(),
            second: SecondOscillator {
                freeze: self.freeze.value(),
                amplitude: self.amplitude.smoothed.next(),
                time: self.time.smoothed.next(),
                rate: self.rate.smoothed.next(),
                points: self.points.value() as usize,
                curve: self.curve.smoothed.next(),
                distribution: self.distribution.value().dsp(),
                walk: Walk {
                    smoothness: self.smoothness.smoothed.next(),
                    range: self.range.smoothed.next(),
                },
            },
        }
    }
    pub fn settings_step(&self, steps: u32) -> InteractSettings {
        InteractSettings {
            amount: self.amount.smoothed.next_step(steps),
            mode: self.mode.value().dsp(),
            second: SecondOscillator {
                freeze: self.freeze.value(),
                amplitude: self.amplitude.smoothed.next_step(steps),
                time: self.time.smoothed.next_step(steps),
                rate: self.rate.smoothed.next_step(steps),
                points: self.points.value() as usize,
                curve: self.curve.smoothed.next_step(steps),
                distribution: self.distribution.value().dsp(),
                walk: Walk {
                    smoothness: self.smoothness.smoothed.next_step(steps),
                    range: self.range.smoothed.next_step(steps),
                },
            },
        }
    }
}
