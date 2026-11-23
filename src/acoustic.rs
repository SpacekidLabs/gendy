//! Host-automatable acoustic options and their secondary editor panel.
use crate::percent;
use gendy_dsp::AcousticSettings;
use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use std::sync::Arc;

#[derive(Params)]
pub struct AcousticParams {
    #[id = "ac-on"]
    pub enabled: BoolParam,
    #[id = "ac-env"]
    pub envelope: BoolParam,
    #[id = "ac-time"]
    pub time_evolution: BoolParam,
    #[id = "ac-decay"]
    pub decay: FloatParam,
    #[id = "ac-sustain"]
    pub sustain: FloatParam,
    #[id = "ac-strike"]
    pub strike: FloatParam,
    #[id = "ac-body"]
    pub body: FloatParam,
    #[id = "ac-size"]
    pub size: FloatParam,
    #[id = "ac-body-damping"]
    pub body_damping: FloatParam,
    #[id = "ac-damping"]
    pub damping: FloatParam,
    #[id = "ac-key-tone"]
    pub key_tone: FloatParam,
    #[id = "ac-key-level"]
    pub key_level: FloatParam,
    #[id = "ac-key-decay"]
    pub key_decay: FloatParam,
    #[id = "ac-velocity-tone"]
    pub velocity_tone: FloatParam,
    #[id = "ac-velocity-strike"]
    pub velocity_strike: FloatParam,
    #[id = "ac-velocity-mutation"]
    pub velocity_mutation: FloatParam,
    #[id = "ac-noise"]
    pub noise: FloatParam,
    #[id = "ac-noise-color"]
    pub noise_color: FloatParam,
    #[id = "ac-noise-timing"]
    pub noise_timing: FloatParam,
    #[id = "ac-noise-variation"]
    pub noise_variation: FloatParam,
    #[id = "ac-drift-pitch"]
    pub drift_pitch: FloatParam,
    #[id = "ac-drift-tone"]
    pub drift_tone: FloatParam,
    #[id = "ac-drift-curve"]
    pub drift_curve: FloatParam,
    #[id = "ac-drift-rate"]
    pub drift_rate: FloatParam,
    #[id = "ac-key-timbre"]
    pub key_timbre: FloatParam,
    #[id = "ac-key-detune"]
    pub key_detune: FloatParam,
    #[id = "ac-articulation"]
    pub articulation: FloatParam,
    #[id = "ac-color"]
    pub color: FloatParam,
    #[id = "ac-drive"]
    pub drive: FloatParam,
}
impl Default for AcousticParams {
    fn default() -> Self {
        Self {
            enabled: BoolParam::new("Acoustic enabled", false),
            envelope: BoolParam::new("Decay / sustain envelope", false),
            time_evolution: BoolParam::new("Pitch-independent evolution", false),
            decay: FloatParam::new(
                "Decay",
                0.4,
                FloatRange::Linear {
                    min: 0.005,
                    max: 4.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" s"),
            sustain: percent("Sustain", 1.0),
            strike: percent("Strike", 0.0),
            body: percent("Body mix", 0.0),
            size: percent("Body size", 0.5),
            body_damping: percent("Body damping", 0.5),
            damping: percent("Spectral damping", 0.0),
            key_tone: FloatParam::new(
                "Key brightness",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_value_to_string(Arc::new(|v| format!("{:+.0}%", v * 100.))),
            key_level: FloatParam::new(
                "Key level",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_value_to_string(Arc::new(|v| format!("{:+.0}%", v * 100.))),
            key_decay: percent("Key decay", 0.0),
            velocity_tone: percent("Velocity brightness", 0.0),
            velocity_strike: percent("Velocity strike", 0.0),
            velocity_mutation: percent("Velocity mutation", 0.0),
            noise: percent("Transient noise", 0.0),
            noise_color: percent("Noise brightness", 0.5),
            noise_timing: FloatParam::new(
                "Noise timing",
                0.0,
                FloatRange::Linear {
                    min: -0.02,
                    max: 0.04,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_value_to_string(Arc::new(|v| format!("{:.1} ms", v * 1000.))),
            noise_variation: percent("Noise variation", 0.3),
            drift_pitch: FloatParam::new(
                "Pitch drift",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 20.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" ct"),
            drift_tone: percent("Tone drift", 0.0),
            drift_curve: percent("Roundness drift", 0.0),
            drift_rate: FloatParam::new(
                "Drift rate",
                0.3,
                FloatRange::Linear {
                    min: 0.02,
                    max: 3.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" Hz"),
            key_timbre: percent("Key character", 0.0),
            key_detune: FloatParam::new(
                "Key detuning",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 10.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(25.))
            .with_unit(" ct"),
            articulation: percent("Legato texture", 0.0),
            color: percent("Box tone", 0.0),
            drive: percent("Transient drive", 0.0),
        }
    }
}
impl AcousticParams {
    pub fn settings(&self) -> AcousticSettings {
        AcousticSettings {
            enabled: self.enabled.value(),
            envelope: self.envelope.value(),
            time_evolution: self.time_evolution.value(),
            decay: self.decay.smoothed.next(),
            sustain: self.sustain.smoothed.next(),
            strike: self.strike.smoothed.next(),
            body: self.body.smoothed.next(),
            size: self.size.smoothed.next(),
            body_damping: self.body_damping.smoothed.next(),
            damping: self.damping.smoothed.next(),
            key_tone: self.key_tone.smoothed.next(),
            key_level: self.key_level.smoothed.next(),
            key_decay: self.key_decay.smoothed.next(),
            velocity_tone: self.velocity_tone.smoothed.next(),
            velocity_strike: self.velocity_strike.smoothed.next(),
            velocity_mutation: self.velocity_mutation.smoothed.next(),
            noise: self.noise.smoothed.next(),
            noise_color: self.noise_color.smoothed.next(),
            noise_timing: self.noise_timing.smoothed.next(),
            noise_variation: self.noise_variation.smoothed.next(),
            drift_pitch: self.drift_pitch.smoothed.next(),
            drift_tone: self.drift_tone.smoothed.next(),
            drift_curve: self.drift_curve.smoothed.next(),
            drift_rate: self.drift_rate.smoothed.next(),
            key_timbre: self.key_timbre.smoothed.next(),
            key_detune: self.key_detune.smoothed.next(),
            articulation: self.articulation.smoothed.next(),
            color: self.color.smoothed.next(),
            drive: self.drive.smoothed.next(),
        }
    }
    pub fn current(&self) -> AcousticSettings {
        AcousticSettings {
            enabled: self.enabled.value(),
            envelope: self.envelope.value(),
            time_evolution: self.time_evolution.value(),
            decay: self.decay.value(),
            sustain: self.sustain.value(),
            strike: self.strike.value(),
            body: self.body.value(),
            size: self.size.value(),
            body_damping: self.body_damping.value(),
            damping: self.damping.value(),
            key_tone: self.key_tone.value(),
            key_level: self.key_level.value(),
            key_decay: self.key_decay.value(),
            velocity_tone: self.velocity_tone.value(),
            velocity_strike: self.velocity_strike.value(),
            velocity_mutation: self.velocity_mutation.value(),
            noise: self.noise.value(),
            noise_color: self.noise_color.value(),
            noise_timing: self.noise_timing.value(),
            noise_variation: self.noise_variation.value(),
            drift_pitch: self.drift_pitch.value(),
            drift_tone: self.drift_tone.value(),
            drift_curve: self.drift_curve.value(),
            drift_rate: self.drift_rate.value(),
            key_timbre: self.key_timbre.value(),
            key_detune: self.key_detune.value(),
            articulation: self.articulation.value(),
            color: self.color.value(),
            drive: self.drive.value(),
        }
    }
    pub fn toggle_enabled(&self, setter: &ParamSetter) {
        if self.enabled.value() {
            set(setter, &self.enabled, false);
        } else {
            let mut current = self.current();
            current.enabled = true;
            if !current.active() {
                self.subtle_blend(setter);
            }
            set(setter, &self.enabled, true);
        }
    }
    pub fn subtle_blend(&self, setter: &ParamSetter) {
        let s = AcousticSettings::subtle();
        set(setter, &self.envelope, s.envelope);
        set(setter, &self.time_evolution, s.time_evolution);
        set(setter, &self.decay, s.decay);
        set(setter, &self.sustain, s.sustain);
        set(setter, &self.strike, s.strike);
        set(setter, &self.body, s.body);
        set(setter, &self.size, s.size);
        set(setter, &self.body_damping, s.body_damping);
        set(setter, &self.damping, s.damping);
        set(setter, &self.key_tone, s.key_tone);
        set(setter, &self.key_level, s.key_level);
        set(setter, &self.key_decay, s.key_decay);
        set(setter, &self.velocity_tone, s.velocity_tone);
        set(setter, &self.velocity_strike, s.velocity_strike);
        set(setter, &self.velocity_mutation, s.velocity_mutation);
        set(setter, &self.noise, s.noise);
        set(setter, &self.noise_color, s.noise_color);
        set(setter, &self.noise_timing, s.noise_timing);
        set(setter, &self.noise_variation, s.noise_variation);
        set(setter, &self.drift_pitch, s.drift_pitch);
        set(setter, &self.drift_tone, s.drift_tone);
        set(setter, &self.drift_curve, s.drift_curve);
        set(setter, &self.drift_rate, s.drift_rate);
        set(setter, &self.key_timbre, s.key_timbre);
        set(setter, &self.key_detune, s.key_detune);
        set(setter, &self.articulation, s.articulation);
        set(setter, &self.color, s.color);
        set(setter, &self.drive, s.drive);
        set(setter, &self.enabled, true);
    }
    pub fn reset(&self, setter: &ParamSetter) {
        set(setter, &self.enabled, false);
        set(setter, &self.envelope, false);
        set(setter, &self.time_evolution, false);
        set(setter, &self.decay, self.decay.default_plain_value());
        set(setter, &self.sustain, self.sustain.default_plain_value());
        set(setter, &self.strike, self.strike.default_plain_value());
        set(setter, &self.body, self.body.default_plain_value());
        set(setter, &self.size, self.size.default_plain_value());
        set(
            setter,
            &self.body_damping,
            self.body_damping.default_plain_value(),
        );
        set(setter, &self.damping, self.damping.default_plain_value());
        set(setter, &self.key_tone, self.key_tone.default_plain_value());
        set(
            setter,
            &self.key_level,
            self.key_level.default_plain_value(),
        );
        set(
            setter,
            &self.key_decay,
            self.key_decay.default_plain_value(),
        );
        set(
            setter,
            &self.velocity_tone,
            self.velocity_tone.default_plain_value(),
        );
        set(
            setter,
            &self.velocity_strike,
            self.velocity_strike.default_plain_value(),
        );
        set(
            setter,
            &self.velocity_mutation,
            self.velocity_mutation.default_plain_value(),
        );
        set(setter, &self.noise, self.noise.default_plain_value());
        set(
            setter,
            &self.noise_color,
            self.noise_color.default_plain_value(),
        );
        set(
            setter,
            &self.noise_timing,
            self.noise_timing.default_plain_value(),
        );
        set(
            setter,
            &self.noise_variation,
            self.noise_variation.default_plain_value(),
        );
        set(
            setter,
            &self.drift_pitch,
            self.drift_pitch.default_plain_value(),
        );
        set(
            setter,
            &self.drift_tone,
            self.drift_tone.default_plain_value(),
        );
        set(
            setter,
            &self.drift_curve,
            self.drift_curve.default_plain_value(),
        );
        set(
            setter,
            &self.drift_rate,
            self.drift_rate.default_plain_value(),
        );
        set(
            setter,
            &self.key_timbre,
            self.key_timbre.default_plain_value(),
        );
        set(
            setter,
            &self.key_detune,
            self.key_detune.default_plain_value(),
        );
        set(
            setter,
            &self.articulation,
            self.articulation.default_plain_value(),
        );
        set(setter, &self.color, self.color.default_plain_value());
        set(setter, &self.drive, self.drive.default_plain_value());
    }
    // NIH-plug leaves absent parameters untouched. Fill defaults explicitly so
    // loading an old session into an already edited instance also restores bypass.
    pub fn migrate(state: &mut PluginState) {
        state
            .params
            .entry("ac-on".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("ac-env".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("ac-time".into())
            .or_insert(ParamValue::Bool(false));
        state
            .params
            .entry("ac-decay".into())
            .or_insert(ParamValue::F32(0.4));
        state
            .params
            .entry("ac-sustain".into())
            .or_insert(ParamValue::F32(1.0));
        state
            .params
            .entry("ac-strike".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-body".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-size".into())
            .or_insert(ParamValue::F32(0.5));
        state
            .params
            .entry("ac-body-damping".into())
            .or_insert(ParamValue::F32(0.5));
        state
            .params
            .entry("ac-damping".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-key-tone".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-key-level".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-key-decay".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-velocity-tone".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-velocity-strike".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-velocity-mutation".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-noise".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-noise-color".into())
            .or_insert(ParamValue::F32(0.5));
        state
            .params
            .entry("ac-noise-timing".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-noise-variation".into())
            .or_insert(ParamValue::F32(0.3));
        state
            .params
            .entry("ac-drift-pitch".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-drift-tone".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-drift-curve".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-drift-rate".into())
            .or_insert(ParamValue::F32(0.3));
        state
            .params
            .entry("ac-key-timbre".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-key-detune".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-articulation".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-color".into())
            .or_insert(ParamValue::F32(0.0));
        state
            .params
            .entry("ac-drive".into())
            .or_insert(ParamValue::F32(0.0));
    }
}
pub(crate) fn set<P: Param>(setter: &ParamSetter, p: &P, value: P::Plain) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, value);
    setter.end_set_parameter(p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gendy, GendyParams};
    use std::collections::{BTreeMap, HashSet};

    #[test]
    fn legacy_states_get_neutral_defaults_without_overwriting_saved_options() {
        let mut state = PluginState {
            version: "0.2.0".into(),
            params: BTreeMap::from([("tone".into(), ParamValue::F32(4217.))]),
            fields: BTreeMap::new(),
        };
        Gendy::filter_state(&mut state);
        assert!(matches!(state.params["tone"], ParamValue::F32(4217.)));
        assert!(matches!(state.params["ac-on"], ParamValue::Bool(false)));
        assert!(matches!(state.params["ac-env"], ParamValue::Bool(false)));
        assert!(matches!(state.params["ac-key-detune"], ParamValue::F32(0.)));
        let params = AcousticParams::default();
        for (id, ptr, _) in params.param_map() {
            // Compare migration values to real host defaults, including helper knobs.
            // All pointers belong to the live params instance in this test.
            unsafe {
                match (ptr, &state.params[&id]) {
                    (ParamPtr::FloatParam(p), ParamValue::F32(v)) => {
                        assert_eq!(*v, (*p).default_plain_value(), "{id}")
                    }
                    (ParamPtr::BoolParam(p), ParamValue::Bool(v)) => {
                        assert_eq!(*v, (*p).default_plain_value(), "{id}")
                    }
                    _ => panic!("Invalid state value for {id}"),
                }
            }
        }
        state.params.insert("ac-on".into(), ParamValue::Bool(true));
        state.params.insert("ac-body".into(), ParamValue::F32(0.72));
        Gendy::filter_state(&mut state);
        assert!(matches!(state.params["ac-on"], ParamValue::Bool(true)));
        assert!(matches!(state.params["ac-body"], ParamValue::F32(0.72)));
    }

    #[test]
    fn legacy_parameter_ids_and_order_are_preserved_and_all_ids_are_unique() {
        let p = GendyParams::default();
        let ids: Vec<_> = p.param_map().into_iter().map(|(id, _, _)| id).collect();
        let legacy = [
            "mono",
            "glide",
            "mts-esp",
            "amplitude",
            "time",
            "rate",
            "points",
            "curve",
            "tone",
            "space",
            "width",
            "attack",
            "release",
            "gain",
            "transpose",
            "freeze",
            "drone",
            "drone-note",
            "distribution",
        ];
        assert_eq!(&ids[..legacy.len()], &legacy);
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        assert_eq!(
            ids.len(),
            legacy.len()
                + 29
                + crate::advanced::AdvancedParams::default().param_map().len()
                + crate::dual::DualParams::default().param_map().len()
        );
        assert!(!p.acoustic.enabled.value());
    }
}
