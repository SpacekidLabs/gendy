//! Host parameters of Interact and of the second oscillator.
use crate::{percent, Probability};
use gendy_dsp::{InteractSettings, Interaction, SecondOscillator, Walk};
use nih_plug::prelude::*;

/// The order matters: until 1.2.2 there were only FM, PM and Phase distortion, and a VST3 host
/// keeps automation as 0, 1/2 and 1. So these stay first, middle and last. CLAP and AU hosts keep
/// the numbers 0, 1 and 2: `vendor/nih_plug/src/wrapper/clap/order.rs` puts them right.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    #[id = "fm"]
    #[name = "FM"]
    Fm,
    #[id = "ring"]
    #[name = "Ring"]
    Ring,
    #[id = "sync"]
    #[name = "Sync"]
    Sync,
    #[id = "pm"]
    #[name = "PM"]
    Pm,
    #[id = "cross"]
    #[name = "Cross"]
    Cross,
    #[id = "shared"]
    #[name = "Shared points"]
    Shared,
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
            Interaction::Ring => Self::Ring,
            Interaction::Sync => Self::Sync,
            Interaction::Cross => Self::Cross,
            Interaction::Shared => Self::Shared,
        }
    }
    fn dsp(self) -> Interaction {
        match self {
            Self::Fm => Interaction::Fm,
            Self::Pm => Interaction::Pm,
            Self::PhaseDistortion => Interaction::PhaseDistortion,
            Self::Ring => Interaction::Ring,
            Self::Sync => Interaction::Sync,
            Self::Cross => Interaction::Cross,
            Self::Shared => Interaction::Shared,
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automation_of_the_mode_from_1_2_2_still_means_the_same() {
        let p = InteractParams::default();
        for (at, mode) in [(0., Mode::Fm), (0.5, Mode::Pm), (1., Mode::PhaseDistortion)] {
            assert_eq!(p.mode.preview_plain(at), mode);
        }
        assert_eq!(p.mode.name(), "Interact mode");
        assert_eq!(p.mode.step_count(), Some(6));
    }
}
