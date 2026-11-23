//! Dual oscillator host parameters and the compact Dual editor page.
use crate::{acoustic::set, advanced::SynthesisParams, percent, Probability};
use gendy_dsp::{Direction, DualSettings, Interaction, SecondOscillator};
use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use std::sync::Arc;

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
    fn dsp(self) -> Interaction {
        match self {
            Self::Fm => Interaction::Fm,
            Self::Pm => Interaction::Pm,
            Self::PhaseDistortion => Interaction::PhaseDistortion,
        }
    }
}
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    #[id = "1to2"]
    #[name = "1 > 2"]
    OneToTwo,
    #[id = "2to1"]
    #[name = "2 > 1"]
    TwoToOne,
}
impl Routing {
    fn dsp(self) -> Direction {
        match self {
            Self::OneToTwo => Direction::OneToTwo,
            Self::TwoToOne => Direction::TwoToOne,
        }
    }
}
#[derive(Params)]
pub struct DualParams {
    #[id = "du-on"]
    pub enabled: BoolParam,
    #[id = "du-mode"]
    pub mode: EnumParam<Mode>,
    #[id = "du-dir"]
    pub direction: EnumParam<Routing>,
    #[id = "du-depth"]
    pub depth: FloatParam,
    #[id = "du-ca"]
    pub correlation_amplitude: FloatParam,
    #[id = "du-ct"]
    pub correlation_time: FloatParam,
    #[id = "du-bw"]
    pub bandwidth: FloatParam,
    #[id = "du-r1"]
    pub ratio1: FloatParam,
    #[id = "du-r2"]
    pub ratio2: FloatParam,
    #[id = "du-f1"]
    pub fine1: FloatParam,
    #[id = "du-f2"]
    pub fine2: FloatParam,
    #[id = "du-l1"]
    pub level1: FloatParam,
    #[id = "du-l2"]
    pub level2: FloatParam,
    #[id = "du-mix"]
    pub mix: FloatParam,
    #[id = "du-fr1"]
    pub freeze1: BoolParam,
    #[id = "du-fr2"]
    pub freeze2: BoolParam,
    #[id = "du-a2"]
    pub amplitude2: FloatParam,
    #[id = "du-t2"]
    pub time2: FloatParam,
    #[id = "du-e2"]
    pub rate2: FloatParam,
    #[id = "du-p2"]
    pub points2: IntParam,
    #[id = "du-c2"]
    pub curve2: FloatParam,
    #[id = "du-d2"]
    pub distribution2: EnumParam<Probability>,
    #[nested(id_prefix = "o2", group = "Oscillator 2 stochastic")]
    pub second_synthesis: SynthesisParams,
}
impl Default for DualParams {
    fn default() -> Self {
        Self {
            enabled: BoolParam::new("Dual oscillators", false),
            mode: EnumParam::new("Mode", Mode::Fm),
            direction: EnumParam::new("Direction", Routing::TwoToOne),
            depth: percent("Depth", 0.0),
            correlation_amplitude: percent("Amplitude correlation", 0.0),
            correlation_time: percent("Time correlation", 0.0),
            // Store log2 Hz so the entire host/UI range is genuinely logarithmic.
            bandwidth: FloatParam::new(
                "Modulation bandwidth",
                4000f32.log2(),
                FloatRange::Linear {
                    min: 0.1f32.log2(),
                    max: 18000f32.log2(),
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_value_to_string(Arc::new(|v| {
                let hz = v.exp2();
                if hz >= 1000. {
                    format!("{:.2} kHz", hz / 1000.)
                } else {
                    format!("{hz:.2} Hz")
                }
            }))
            .with_string_to_value(Arc::new(|s| {
                let s = s.trim().to_lowercase();
                let scale = if s.contains('k') { 1000. } else { 1. };
                s.trim_end_matches("hz")
                    .trim()
                    .trim_end_matches('k')
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .map(|v| (v * scale).log2())
            })),
            ratio1: FloatParam::new(
                "Ratio 1",
                1.0,
                FloatRange::Skewed {
                    min: 0.125,
                    max: 8.0,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(25.))
            .with_value_to_string(Arc::new(|v| format!("{v:.3} : 1"))),
            ratio2: FloatParam::new(
                "Ratio 2",
                1.0,
                FloatRange::Skewed {
                    min: 0.125,
                    max: 8.0,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(25.))
            .with_value_to_string(Arc::new(|v| format!("{v:.3} : 1"))),
            fine1: FloatParam::new(
                "Fine 1",
                0.0,
                FloatRange::Linear {
                    min: -100.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" ct"),
            fine2: FloatParam::new(
                "Fine 2",
                0.0,
                FloatRange::Linear {
                    min: -100.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" ct"),
            level1: percent("Level 1", 1.0),
            level2: percent("Level 2", 1.0),
            mix: percent("Mix to oscillator 2", 0.5),
            freeze1: BoolParam::new("Freeze oscillator 1", false),
            freeze2: BoolParam::new("Freeze oscillator 2", false),
            amplitude2: percent("Amplitude drift 2", 0.24),
            time2: percent("Time drift 2", 0.18),
            rate2: percent("Evolution 2", 0.35),
            points2: IntParam::new("Points 2", 12, IntRange::Linear { min: 3, max: 24 }),
            curve2: percent("Roundness 2", 0.55),
            distribution2: EnumParam::new("Probability 2", Probability::Uniform),
            second_synthesis: SynthesisParams::default(),
        }
    }
}
impl DualParams {
    pub fn settings(&self) -> DualSettings {
        DualSettings {
            enabled: self.enabled.value(),
            mode: self.mode.value().dsp(),
            direction: self.direction.value().dsp(),
            depth: self.depth.smoothed.next(),
            correlation_amplitude: self.correlation_amplitude.smoothed.next(),
            correlation_time: self.correlation_time.smoothed.next(),
            bandwidth: self.bandwidth.smoothed.next().exp2(),
            ratio1: self.ratio1.smoothed.next(),
            ratio2: self.ratio2.smoothed.next(),
            fine1: self.fine1.smoothed.next(),
            fine2: self.fine2.smoothed.next(),
            level1: self.level1.smoothed.next(),
            level2: self.level2.smoothed.next(),
            mix: self.mix.smoothed.next(),
            freeze1: self.freeze1.value(),
            second: SecondOscillator {
                freeze: self.freeze2.value(),
                amplitude: self.amplitude2.smoothed.next(),
                time: self.time2.smoothed.next(),
                rate: self.rate2.smoothed.next(),
                points: self.points2.value() as usize,
                curve: self.curve2.smoothed.next(),
                distribution: self.distribution2.value().dsp(),
                synthesis: self.second_synthesis.settings(),
            },
        }
    }
    pub fn current(&self) -> DualSettings {
        DualSettings {
            enabled: self.enabled.value(),
            mode: self.mode.value().dsp(),
            direction: self.direction.value().dsp(),
            depth: self.depth.value(),
            correlation_amplitude: self.correlation_amplitude.value(),
            correlation_time: self.correlation_time.value(),
            bandwidth: self.bandwidth.value().exp2(),
            ratio1: self.ratio1.value(),
            ratio2: self.ratio2.value(),
            fine1: self.fine1.value(),
            fine2: self.fine2.value(),
            level1: self.level1.value(),
            level2: self.level2.value(),
            mix: self.mix.value(),
            freeze1: self.freeze1.value(),
            second: SecondOscillator {
                freeze: self.freeze2.value(),
                amplitude: self.amplitude2.value(),
                time: self.time2.value(),
                rate: self.rate2.value(),
                points: self.points2.value() as usize,
                curve: self.curve2.value(),
                distribution: self.distribution2.value().dsp(),
                synthesis: self.second_synthesis.current(),
            },
        }
    }
    pub fn reset(&self, setter: &ParamSetter) {
        set(setter, &self.enabled, self.enabled.default_plain_value());
        set(setter, &self.mode, self.mode.default_plain_value());
        set(
            setter,
            &self.direction,
            self.direction.default_plain_value(),
        );
        set(setter, &self.depth, self.depth.default_plain_value());
        set(
            setter,
            &self.correlation_amplitude,
            self.correlation_amplitude.default_plain_value(),
        );
        set(
            setter,
            &self.correlation_time,
            self.correlation_time.default_plain_value(),
        );
        set(
            setter,
            &self.bandwidth,
            self.bandwidth.default_plain_value(),
        );
        set(setter, &self.ratio1, self.ratio1.default_plain_value());
        set(setter, &self.ratio2, self.ratio2.default_plain_value());
        set(setter, &self.fine1, self.fine1.default_plain_value());
        set(setter, &self.fine2, self.fine2.default_plain_value());
        set(setter, &self.level1, self.level1.default_plain_value());
        set(setter, &self.level2, self.level2.default_plain_value());
        set(setter, &self.mix, self.mix.default_plain_value());
        set(setter, &self.freeze1, self.freeze1.default_plain_value());
        set(setter, &self.freeze2, self.freeze2.default_plain_value());
        set(
            setter,
            &self.amplitude2,
            self.amplitude2.default_plain_value(),
        );
        set(setter, &self.time2, self.time2.default_plain_value());
        set(setter, &self.rate2, self.rate2.default_plain_value());
        set(setter, &self.points2, self.points2.default_plain_value());
        set(setter, &self.curve2, self.curve2.default_plain_value());
        set(
            setter,
            &self.distribution2,
            self.distribution2.default_plain_value(),
        );
        self.second_synthesis.reset(setter);
    }
    pub fn apply(&self, setter: &ParamSetter, d: &DualSettings) {
        self.second_synthesis.reset(setter);
        set(setter, &self.enabled, d.enabled);
        set(
            setter,
            &self.mode,
            match d.mode {
                Interaction::Fm => Mode::Fm,
                Interaction::Pm => Mode::Pm,
                Interaction::PhaseDistortion => Mode::PhaseDistortion,
            },
        );
        set(
            setter,
            &self.direction,
            match d.direction {
                Direction::OneToTwo => Routing::OneToTwo,
                Direction::TwoToOne => Routing::TwoToOne,
            },
        );
        set(setter, &self.depth, d.depth);
        set(setter, &self.correlation_amplitude, d.correlation_amplitude);
        set(setter, &self.correlation_time, d.correlation_time);
        set(setter, &self.bandwidth, d.bandwidth.log2());
        set(setter, &self.ratio1, d.ratio1);
        set(setter, &self.ratio2, d.ratio2);
        set(setter, &self.fine1, d.fine1);
        set(setter, &self.fine2, d.fine2);
        set(setter, &self.level1, d.level1);
        set(setter, &self.level2, d.level2);
        set(setter, &self.mix, d.mix);
        set(setter, &self.freeze1, d.freeze1);
        set(setter, &self.freeze2, d.second.freeze);
        set(setter, &self.amplitude2, d.second.amplitude);
        set(setter, &self.time2, d.second.time);
        set(setter, &self.rate2, d.second.rate);
        set(setter, &self.points2, d.second.points as i32);
        set(setter, &self.curve2, d.second.curve);
        set(
            setter,
            &self.distribution2,
            match d.second.distribution {
                gendy_dsp::Distribution::Uniform => Probability::Uniform,
                gendy_dsp::Distribution::Gaussian => Probability::Gaussian,
                gendy_dsp::Distribution::Cauchy => Probability::Cauchy,
            },
        );
    }
    pub fn matches(&self, d: &DualSettings) -> bool {
        let a = self.current();
        let floats = [
            (a.depth, d.depth),
            (a.correlation_amplitude, d.correlation_amplitude),
            (a.correlation_time, d.correlation_time),
            (a.bandwidth, d.bandwidth),
            (a.ratio1, d.ratio1),
            (a.ratio2, d.ratio2),
            (a.fine1, d.fine1),
            (a.fine2, d.fine2),
            (a.level1, d.level1),
            (a.level2, d.level2),
            (a.mix, d.mix),
            (a.second.amplitude, d.second.amplitude),
            (a.second.time, d.second.time),
            (a.second.rate, d.second.rate),
            (a.second.curve, d.second.curve),
        ];
        floats
            .iter()
            .all(|(a, b)| (a - b).abs() < 1e-5 * b.abs().max(1.))
            && a.enabled == d.enabled
            && a.mode == d.mode
            && a.direction == d.direction
            && a.freeze1 == d.freeze1
            && a.second.freeze == d.second.freeze
            && a.second.points == d.second.points
            && a.second.distribution == d.second.distribution
            && a.second.synthesis == d.second.synthesis
    }
    pub fn migrate(state: &mut PluginState) {
        state
            .params
            .entry("du-on".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("du-mode".into())
            .or_insert(ParamValue::String("fm".into()));
        state
            .params
            .entry("du-dir".into())
            .or_insert(ParamValue::String("2to1".into()));
        state
            .params
            .entry("du-depth".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("du-ca".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("du-ct".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("du-bw".into())
            .or_insert(ParamValue::F32(4000f32.log2()));
        state
            .params
            .entry("du-r1".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("du-r2".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("du-f1".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("du-f2".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("du-l1".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("du-l2".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("du-mix".into())
            .or_insert(ParamValue::F32(0.5));
        state
            .params
            .entry("du-fr1".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("du-fr2".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("du-a2".into())
            .or_insert(ParamValue::F32(0.24));
        state
            .params
            .entry("du-t2".into())
            .or_insert(ParamValue::F32(0.18));
        state
            .params
            .entry("du-e2".into())
            .or_insert(ParamValue::F32(0.35));
        state
            .params
            .entry("du-p2".into())
            .or_insert(ParamValue::I32(12));
        state
            .params
            .entry("du-c2".into())
            .or_insert(ParamValue::F32(0.55));
        state
            .params
            .entry("du-d2".into())
            .or_insert(ParamValue::String("uniform".into()));
        let defaults = Self::default();
        for (id, ptr, _) in defaults
            .param_map()
            .into_iter()
            .filter(|(id, _, _)| id.starts_with("o2_"))
        {
            // Pointers refer to the live local defaults object for this entire loop.
            let value = unsafe {
                match ptr {
                    ParamPtr::FloatParam(p) => ParamValue::F32((*p).default_plain_value()),
                    ParamPtr::IntParam(p) => ParamValue::I32((*p).default_plain_value()),
                    ParamPtr::BoolParam(p) => ParamValue::Bool((*p).default_plain_value()),
                    ParamPtr::EnumParam(p) => ParamValue::I32((*p).default_plain_value()),
                }
            };
            state.params.entry(id).or_insert(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn old_states_get_all_dual_defaults_and_saved_dual_state_survives() {
        let p = DualParams::default();
        let mut state = PluginState {
            version: "0.4.0".into(),
            params: BTreeMap::new(),
            fields: BTreeMap::new(),
        };
        DualParams::migrate(&mut state);
        for (id, ptr, _) in p.param_map() {
            let value = state
                .params
                .get(&id)
                .unwrap_or_else(|| panic!("Missing {id}"));
            // The pointers refer to p, which remains alive throughout this loop.
            unsafe {
                match (ptr, value) {
                    (ParamPtr::FloatParam(p), ParamValue::F32(v)) => {
                        assert_eq!(*v, (*p).default_plain_value(), "{id}")
                    }
                    (ParamPtr::IntParam(p), ParamValue::I32(v)) => {
                        assert_eq!(*v, (*p).default_plain_value(), "{id}")
                    }
                    (ParamPtr::BoolParam(p), ParamValue::Bool(v)) => {
                        assert_eq!(*v, (*p).default_plain_value(), "{id}")
                    }
                    (ParamPtr::EnumParam(_), ParamValue::I32(_) | ParamValue::String(_)) => (),
                    _ => panic!("Wrong type for {id}"),
                }
            }
        }
        state.params.insert("du-on".into(), ParamValue::Bool(true));
        state
            .params
            .insert("du-bw".into(), ParamValue::F32(0.5f32.log2()));
        DualParams::migrate(&mut state);
        assert!(matches!(state.params["du-on"], ParamValue::Bool(true)));
        assert!(matches!(state.params["du-bw"], ParamValue::F32(-1.)));
    }
    #[test]
    fn bandwidth_control_is_logarithmic_and_formats_as_hertz() {
        let p = DualParams::default();
        let at = |x| p.bandwidth.preview_plain(x).exp2();
        assert!((at(0.) - 0.1).abs() < 0.00001);
        assert!((at(1.) - 18000.).abs() < 0.1);
        assert!((at(0.5) - (0.1f32 * 18000.).sqrt()).abs() < 0.001);
        assert!(p
            .bandwidth
            .normalized_value_to_string(0., true)
            .contains("0.10 Hz"));
    }
}
