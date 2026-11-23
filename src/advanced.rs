//! Advanced editor pages, independent pitch envelope, and stochastic parameters.
use crate::{acoustic::set, percent, Probability};
use gendy_dsp::{PitchEnvelopeSettings, SynthesisSettings};
use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use std::sync::Arc;

#[derive(Params, Default)]
pub struct AdvancedParams {
    #[nested(group = "Pitch envelope")]
    pub pitch: PitchParams,
    #[nested(group = "Stochastic")]
    pub synthesis: SynthesisParams,
}

#[derive(Params)]
pub struct PitchParams {
    #[id = "pe-on"]
    pub enabled: BoolParam,
    #[id = "pe-amt"]
    pub amount: FloatParam,
    #[id = "pe-att"]
    pub attack: FloatParam,
    #[id = "pe-dec"]
    pub decay: FloatParam,
    #[id = "pe-sus"]
    pub sustain: FloatParam,
    #[id = "pe-rel"]
    pub release: FloatParam,
    #[id = "pe-curve"]
    pub curve: FloatParam,
    #[id = "pe-vel"]
    pub velocity: FloatParam,
    #[id = "pe-leg"]
    pub retrigger_legato: BoolParam,
}
impl Default for PitchParams {
    fn default() -> Self {
        Self {
            enabled: BoolParam::new("Pitch envelope", false),
            amount: FloatParam::new(
                "Depth",
                12.0,
                FloatRange::Linear {
                    min: -48.0,
                    max: 48.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.))
            .with_unit(" st"),
            attack: FloatParam::new(
                "Attack",
                0.0,
                FloatRange::Skewed {
                    min: 0.0,
                    max: 3.0,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.))
            .with_value_to_string(Arc::new(|v| format!("{:.0} ms", v * 1000.))),
            decay: FloatParam::new(
                "Decay",
                0.15,
                FloatRange::Skewed {
                    min: 0.001,
                    max: 5.0,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.))
            .with_value_to_string(Arc::new(|v| format!("{:.0} ms", v * 1000.))),
            sustain: percent("Sustain", 0.0),
            release: FloatParam::new(
                "Release",
                0.1,
                FloatRange::Skewed {
                    min: 0.001,
                    max: 5.0,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.))
            .with_value_to_string(Arc::new(|v| format!("{:.0} ms", v * 1000.))),
            curve: percent("Decay curve", 0.6),
            velocity: percent("Velocity depth", 0.0),
            retrigger_legato: BoolParam::new("Retrigger on legato", false),
        }
    }
}
impl PitchParams {
    pub fn settings(&self) -> PitchEnvelopeSettings {
        PitchEnvelopeSettings {
            enabled: self.enabled.value(),
            amount: self.amount.smoothed.next(),
            attack: self.attack.smoothed.next(),
            decay: self.decay.smoothed.next(),
            sustain: self.sustain.smoothed.next(),
            release: self.release.smoothed.next(),
            curve: self.curve.smoothed.next(),
            velocity: self.velocity.smoothed.next(),
            retrigger_legato: self.retrigger_legato.value(),
        }
    }
    pub(crate) fn reset(&self, setter: &ParamSetter) {
        set(setter, &self.enabled, self.enabled.default_plain_value());
        set(setter, &self.amount, self.amount.default_plain_value());
        set(setter, &self.attack, self.attack.default_plain_value());
        set(setter, &self.decay, self.decay.default_plain_value());
        set(setter, &self.sustain, self.sustain.default_plain_value());
        set(setter, &self.release, self.release.default_plain_value());
        set(setter, &self.curve, self.curve.default_plain_value());
        set(setter, &self.velocity, self.velocity.default_plain_value());
        set(
            setter,
            &self.retrigger_legato,
            self.retrigger_legato.default_plain_value(),
        );
    }
}

#[derive(Params)]
pub struct SynthesisParams {
    #[id = "st-on"]
    pub enabled: BoolParam,
    #[id = "st-split"]
    pub separate_distributions: BoolParam,
    #[id = "st-adist"]
    pub amplitude_distribution: EnumParam<Probability>,
    #[id = "st-tdist"]
    pub time_distribution: EnumParam<Probability>,
    #[id = "st-astep"]
    pub amplitude_step: FloatParam,
    #[id = "st-tstep"]
    pub time_step: FloatParam,
    #[id = "st-alim"]
    pub amplitude_limit: FloatParam,
    #[id = "st-tmin"]
    pub duration_min: FloatParam,
    #[id = "st-tmax"]
    pub duration_max: FloatParam,
    #[id = "st-abias"]
    pub amplitude_bias: FloatParam,
    #[id = "st-tbias"]
    pub time_bias: FloatParam,
    #[id = "st-ain"]
    pub amplitude_inertia: FloatParam,
    #[id = "st-tin"]
    pub time_inertia: FloatParam,
    #[id = "st-couple"]
    pub coupling: FloatParam,
    #[id = "st-pull"]
    pub sine_pull: FloatParam,
    #[id = "st-prob"]
    pub update_probability: FloatParam,
    #[id = "st-afrz"]
    pub freeze_amplitude: BoolParam,
    #[id = "st-tfrz"]
    pub freeze_time: BoolParam,
    #[id = "st-clock"]
    pub time_evolution: BoolParam,
    #[id = "st-seed"]
    pub seed: IntParam,
    #[id = "st-retrig"]
    pub retrigger: BoolParam,
}
impl Default for SynthesisParams {
    fn default() -> Self {
        Self {
            enabled: BoolParam::new("Advanced stochastic controls", false),
            separate_distributions: BoolParam::new("Separate distributions", false),
            amplitude_distribution: EnumParam::new("Amplitude probability", Probability::Uniform),
            time_distribution: EnumParam::new("Time probability", Probability::Uniform),
            amplitude_step: FloatParam::new(
                "Amplitude step scale",
                1.0,
                FloatRange::Linear { min: 0.0, max: 2.0 },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            time_step: FloatParam::new(
                "Time step scale",
                1.0,
                FloatRange::Linear { min: 0.0, max: 2.0 },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            amplitude_limit: FloatParam::new(
                "Amplitude boundary",
                1.0,
                FloatRange::Linear { min: 0.1, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            duration_min: FloatParam::new(
                "Minimum duration",
                0.25,
                FloatRange::Linear {
                    min: 0.05,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            duration_max: FloatParam::new(
                "Maximum duration",
                2.0,
                FloatRange::Linear {
                    min: 1.01,
                    max: 4.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            amplitude_bias: FloatParam::new(
                "Amplitude bias",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            time_bias: FloatParam::new(
                "Time bias",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            amplitude_inertia: FloatParam::new(
                "Amplitude inertia",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 0.98,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            time_inertia: FloatParam::new(
                "Time inertia",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 0.98,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            coupling: FloatParam::new(
                "Amplitude / time coupling",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.)),
            sine_pull: percent("Sine attraction", 0.0),
            update_probability: percent("Mutation probability", 1.0),
            freeze_amplitude: BoolParam::new("Freeze amplitudes", false),
            freeze_time: BoolParam::new("Freeze durations", false),
            time_evolution: BoolParam::new("Pitch-independent evolution", false),
            seed: IntParam::new("Random seed", 1, IntRange::Linear { min: 1, max: 65535 }),
            retrigger: BoolParam::new("Repeat shape on each note", false),
        }
    }
}
impl SynthesisParams {
    pub fn settings(&self) -> SynthesisSettings {
        SynthesisSettings {
            enabled: self.enabled.value(),
            separate_distributions: self.separate_distributions.value(),
            amplitude_distribution: self.amplitude_distribution.value().dsp(),
            time_distribution: self.time_distribution.value().dsp(),
            amplitude_step: self.amplitude_step.smoothed.next(),
            time_step: self.time_step.smoothed.next(),
            amplitude_limit: self.amplitude_limit.smoothed.next(),
            duration_min: self.duration_min.smoothed.next(),
            duration_max: self.duration_max.smoothed.next(),
            amplitude_bias: self.amplitude_bias.smoothed.next(),
            time_bias: self.time_bias.smoothed.next(),
            amplitude_inertia: self.amplitude_inertia.smoothed.next(),
            time_inertia: self.time_inertia.smoothed.next(),
            coupling: self.coupling.smoothed.next(),
            sine_pull: self.sine_pull.smoothed.next(),
            update_probability: self.update_probability.smoothed.next(),
            freeze_amplitude: self.freeze_amplitude.value(),
            freeze_time: self.freeze_time.value(),
            time_evolution: self.time_evolution.value(),
            seed: self.seed.value() as u32,
            retrigger: self.retrigger.value(),
        }
    }
    pub fn current(&self) -> SynthesisSettings {
        SynthesisSettings {
            enabled: self.enabled.value(),
            separate_distributions: self.separate_distributions.value(),
            amplitude_distribution: self.amplitude_distribution.value().dsp(),
            time_distribution: self.time_distribution.value().dsp(),
            amplitude_step: self.amplitude_step.value(),
            time_step: self.time_step.value(),
            amplitude_limit: self.amplitude_limit.value(),
            duration_min: self.duration_min.value(),
            duration_max: self.duration_max.value(),
            amplitude_bias: self.amplitude_bias.value(),
            time_bias: self.time_bias.value(),
            amplitude_inertia: self.amplitude_inertia.value(),
            time_inertia: self.time_inertia.value(),
            coupling: self.coupling.value(),
            sine_pull: self.sine_pull.value(),
            update_probability: self.update_probability.value(),
            freeze_amplitude: self.freeze_amplitude.value(),
            freeze_time: self.freeze_time.value(),
            time_evolution: self.time_evolution.value(),
            seed: self.seed.value() as u32,
            retrigger: self.retrigger.value(),
        }
    }
    pub(crate) fn reset(&self, setter: &ParamSetter) {
        set(setter, &self.enabled, self.enabled.default_plain_value());
        set(
            setter,
            &self.separate_distributions,
            self.separate_distributions.default_plain_value(),
        );
        set(
            setter,
            &self.amplitude_distribution,
            self.amplitude_distribution.default_plain_value(),
        );
        set(
            setter,
            &self.time_distribution,
            self.time_distribution.default_plain_value(),
        );
        set(
            setter,
            &self.amplitude_step,
            self.amplitude_step.default_plain_value(),
        );
        set(
            setter,
            &self.time_step,
            self.time_step.default_plain_value(),
        );
        set(
            setter,
            &self.amplitude_limit,
            self.amplitude_limit.default_plain_value(),
        );
        set(
            setter,
            &self.duration_min,
            self.duration_min.default_plain_value(),
        );
        set(
            setter,
            &self.duration_max,
            self.duration_max.default_plain_value(),
        );
        set(
            setter,
            &self.amplitude_bias,
            self.amplitude_bias.default_plain_value(),
        );
        set(
            setter,
            &self.time_bias,
            self.time_bias.default_plain_value(),
        );
        set(
            setter,
            &self.amplitude_inertia,
            self.amplitude_inertia.default_plain_value(),
        );
        set(
            setter,
            &self.time_inertia,
            self.time_inertia.default_plain_value(),
        );
        set(setter, &self.coupling, self.coupling.default_plain_value());
        set(
            setter,
            &self.sine_pull,
            self.sine_pull.default_plain_value(),
        );
        set(
            setter,
            &self.update_probability,
            self.update_probability.default_plain_value(),
        );
        set(
            setter,
            &self.freeze_amplitude,
            self.freeze_amplitude.default_plain_value(),
        );
        set(
            setter,
            &self.freeze_time,
            self.freeze_time.default_plain_value(),
        );
        set(
            setter,
            &self.time_evolution,
            self.time_evolution.default_plain_value(),
        );
        set(setter, &self.seed, self.seed.default_plain_value());
        set(
            setter,
            &self.retrigger,
            self.retrigger.default_plain_value(),
        );
    }
}
impl AdvancedParams {
    pub fn reset(&self, setter: &ParamSetter) {
        self.pitch.reset(setter);
        self.synthesis.reset(setter);
    }
    pub fn migrate(state: &mut PluginState) {
        state
            .params
            .entry("pe-on".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("pe-amt".into())
            .or_insert(ParamValue::F32(12.0));
        state
            .params
            .entry("pe-att".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("pe-dec".into())
            .or_insert(ParamValue::F32(0.15));
        state
            .params
            .entry("pe-sus".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("pe-rel".into())
            .or_insert(ParamValue::F32(0.1));
        state
            .params
            .entry("pe-curve".into())
            .or_insert(ParamValue::F32(0.6));
        state
            .params
            .entry("pe-vel".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("pe-leg".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-on".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-split".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-adist".into())
            .or_insert(ParamValue::String("uniform".into()));
        state
            .params
            .entry("st-tdist".into())
            .or_insert(ParamValue::String("uniform".into()));
        state
            .params
            .entry("st-astep".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("st-tstep".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("st-alim".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("st-tmin".into())
            .or_insert(ParamValue::F32(0.25));
        state
            .params
            .entry("st-tmax".into())
            .or_insert(ParamValue::F32(2.0));
        state
            .params
            .entry("st-abias".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-tbias".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-ain".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-tin".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-couple".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-pull".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("st-prob".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("st-afrz".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-tfrz".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-clock".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("st-seed".into())
            .or_insert(ParamValue::I32(1));
        state
            .params
            .entry("st-retrig".into())
            .or_insert(ParamValue::Bool(false));
    }
}
