//! The parameters that make up a sound, and how to set them all through the host.
//! Output, transpose, the drone and the playing settings (Mono, Glide, MTS-ESP, mod
//! wheel, velocity, bend range) are not part of a sound.
use crate::{
    advanced::SynthesisParams, interact::Mode, GendyParams, Limits, Probability, StartShape,
};
use gendy_dsp::{Settings, SynthesisSettings};
use nih_plug::prelude::*;

/// A parameter and a normalized value for it.
pub type Value = (ParamPtr, f32);

fn of<P: Param>(p: &P, plain: P::Plain) -> Value {
    (p.as_ptr(), p.preview_normalized(plain))
}
fn synthesis(p: &SynthesisParams, s: &SynthesisSettings) -> Vec<Value> {
    vec![
        of(&p.enabled, s.enabled),
        of(&p.separate_distributions, s.separate_distributions),
        of(
            &p.amplitude_distribution,
            Probability::from_dsp(s.amplitude_distribution),
        ),
        of(
            &p.time_distribution,
            Probability::from_dsp(s.time_distribution),
        ),
        of(&p.amplitude_step, s.amplitude_step),
        of(&p.time_step, s.time_step),
        of(&p.amplitude_limit, s.amplitude_limit),
        of(&p.duration_min, s.duration_min),
        of(&p.duration_max, s.duration_max),
        of(&p.amplitude_bias, s.amplitude_bias),
        of(&p.time_bias, s.time_bias),
        of(&p.amplitude_inertia, s.amplitude_inertia),
        of(&p.time_inertia, s.time_inertia),
        of(&p.coupling, s.coupling),
        of(&p.sine_pull, s.sine_pull),
        of(&p.update_probability, s.update_probability),
        of(&p.freeze_amplitude, s.freeze_amplitude),
        of(&p.freeze_time, s.freeze_time),
        of(&p.time_evolution, s.time_evolution),
        of(&p.seed, s.seed as i32),
        of(&p.retrigger, s.retrigger),
    ]
}
impl GendyParams {
    /// Every parameter of the sound, with its value in `s`.
    pub fn sound(&self, s: &Settings) -> Vec<Value> {
        let second = &s.interact.second;
        let mut values = vec![
            of(&self.amplitude, s.amplitude),
            of(&self.time, s.time),
            of(&self.rate, s.rate),
            of(&self.points, s.points as i32),
            of(&self.curve, s.curve),
            of(&self.tone, s.tone),
            of(&self.width, s.width),
            of(&self.attack, s.attack),
            of(&self.release, s.release),
            of(&self.freeze, s.freeze),
            of(&self.distribution, Probability::from_dsp(s.distribution)),
            of(&self.barriers, Limits::from_dsp(s.barrier)),
            of(&self.shape, StartShape::from_dsp(s.shape)),
            of(&self.interact.amount, s.interact.amount),
            of(&self.interact.mode, Mode::from_dsp(s.interact.mode)),
            of(&self.interact.freeze, second.freeze),
            of(&self.interact.amplitude, second.amplitude),
            of(&self.interact.time, second.time),
            of(&self.interact.rate, second.rate),
            of(&self.interact.points, second.points as i32),
            of(&self.interact.curve, second.curve),
            of(
                &self.interact.distribution,
                Probability::from_dsp(second.distribution),
            ),
        ];
        values.extend(synthesis(&self.synthesis, &s.synthesis));
        values.extend(synthesis(&self.interact.synthesis, &second.synthesis));
        values
    }
}
/// Set them all, each as one gesture the host can record.
pub fn apply(setter: &ParamSetter, values: &[Value]) {
    for &(param, value) in values {
        // The pointers come from the live parameters the setter belongs to.
        unsafe {
            setter.raw_context.raw_begin_set_parameter(param);
            setter
                .raw_context
                .raw_set_parameter_normalized(param, value);
            setter.raw_context.raw_end_set_parameter(param);
        }
    }
}
/// Whether the parameters have these values now.
pub fn matches(values: &[Value]) -> bool {
    values.iter().all(|&(param, value)| {
        let now = unsafe { param.unmodulated_normalized_value() };
        (now - value).abs() < 1e-5
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Records what the editor asks the host to do.
    #[derive(Default)]
    pub struct Host {
        pub calls: Mutex<Vec<(&'static str, usize, f32)>>,
    }
    // A pointer only serves as the parameter's identity here.
    pub fn id(param: ParamPtr) -> usize {
        match param {
            ParamPtr::FloatParam(p) => p as usize,
            ParamPtr::IntParam(p) => p as usize,
            ParamPtr::BoolParam(p) => p as usize,
            ParamPtr::EnumParam(p) => p as usize,
        }
    }
    impl GuiContext for Host {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Clap
        }
        fn request_resize(&self) -> bool {
            false
        }
        unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) {
            self.calls.lock().unwrap().push(("begin", id(param), 0.));
        }
        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            self.calls
                .lock()
                .unwrap()
                .push(("set", id(param), normalized));
        }
        unsafe fn raw_end_set_parameter(&self, param: ParamPtr) {
            self.calls.lock().unwrap().push(("end", id(param), 0.));
        }
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {
            unimplemented!()
        }
    }
    /// Every change is one complete gesture.
    pub fn assert_gestures(calls: &[(&'static str, usize, f32)]) {
        assert_eq!(calls.len() % 3, 0);
        for c in calls.chunks(3) {
            assert_eq!((c[0].0, c[1].0, c[2].0), ("begin", "set", "end"));
            assert!(c[0].1 == c[1].1 && c[1].1 == c[2].1);
            assert!((0. ..=1.).contains(&c[1].2));
        }
    }

    #[test]
    fn a_sound_is_every_parameter_but_the_playing_settings() {
        let p = GendyParams::default();
        let sound: Vec<usize> = p
            .sound(&Settings::default())
            .iter()
            .map(|(p, _)| id(*p))
            .collect();
        let others: Vec<String> = p
            .param_map()
            .into_iter()
            .filter(|(_, ptr, _)| !sound.contains(&id(*ptr)))
            .map(|(id, _, _)| id)
            .collect();
        let mut expected = [
            "mono",
            "glide",
            "mts-esp",
            "gain",
            "transpose",
            "drone",
            "wheel-mut",
            "vel-mut",
            "bend-range",
            "reset-shape",
        ];
        expected.sort();
        let mut others = others;
        others.sort();
        assert_eq!(others, expected);
        assert_eq!(sound.len() + others.len(), p.param_map().len());
    }
    #[test]
    fn the_default_parameters_are_the_first_factory_sound() {
        let p = GendyParams::default();
        for i in 0..gendy_dsp::FACTORY_NAMES.len() {
            let values = p.sound(&gendy_dsp::factory_preset(i));
            assert_eq!(matches(&values), i == 0);
        }
    }
    #[test]
    fn applying_a_sound_is_one_gesture_per_parameter() {
        let p = GendyParams::default();
        let host = Host::default();
        let values = p.sound(&gendy_dsp::factory_preset(7));
        apply(&ParamSetter::new(&host), &values);
        let calls = host.calls.into_inner().unwrap();
        assert_gestures(&calls);
        assert_eq!(calls.len(), 3 * values.len());
        // Plain values survive: the amount of Chaotic Metallic is 0.9.
        let amount = id(p.interact.amount.as_ptr());
        assert!(calls
            .iter()
            .any(|c| c.0 == "set" && c.1 == amount && (c.2 - 0.9).abs() < 1e-6));
    }
}
