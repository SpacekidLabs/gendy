//! The parameters that make up a sound, and how to set them all through the host.
//! Output, transpose, the drone and the playing settings (Mono, Glide, MTS-ESP, mod
//! wheel, velocity, bend range) are not part of a sound.
use crate::{interact::Mode, GendyParams, Limits, Probability, StartShape};
use gendy_dsp::{Settings, SOURCES};
use nih_plug::prelude::*;
use serde_json::{json, Value as Json};
use std::time::{Duration, Instant};

/// A parameter and a normalized value for it.
#[derive(Clone, Copy)]
pub struct Value {
    pub param: ParamPtr,
    pub normalized: f32,
    /// Stable names of an enum's choices.
    choices: Option<&'static [&'static str]>,
}
// The pointers are only followed on the editor's thread, which keeps the parameters alive.
unsafe impl Send for Value {}
unsafe impl Sync for Value {}
impl Value {
    /// The value as it is written to a preset.
    pub fn plain(&self) -> Json {
        let plain = unsafe { self.param.preview_plain(self.normalized) };
        match (self.param, self.choices) {
            (ParamPtr::BoolParam(_), _) => json!(plain >= 0.5),
            (ParamPtr::IntParam(_), _) => json!(plain.round() as i32),
            (_, Some(choices)) => json!(choices[(plain.round() as usize).min(choices.len() - 1)]),
            _ => json!(plain),
        }
    }
    /// The normalized value for one from a preset, if it makes sense for this parameter.
    pub fn parse(&self, plain: &Json) -> Option<f32> {
        let plain = match (self.param, self.choices) {
            (ParamPtr::BoolParam(_), _) => f32::from(u8::from(plain.as_bool()?)),
            (_, Some(choices)) => {
                let id = plain.as_str()?;
                choices.iter().position(|choice| *choice == id)? as f32
            }
            _ => plain.as_f64()? as f32,
        };
        let normalized = unsafe { self.param.preview_normalized(plain) };
        normalized.is_finite().then(|| normalized.clamp(0., 1.))
    }
}

fn of<P: Param>(p: &P, plain: P::Plain) -> Value {
    Value {
        param: p.as_ptr(),
        normalized: p.preview_normalized(plain),
        choices: None,
    }
}
/// A parameter at its default.
fn initial<P: Param>(p: &P) -> Value {
    of(p, p.default_plain_value())
}
fn choice<E: Enum + PartialEq + 'static>(p: &EnumParam<E>, plain: E) -> Value {
    Value {
        choices: E::ids(),
        ..of(p, plain)
    }
}
/// Set a parameter in one gesture the host can record.
pub fn set<P: Param>(setter: &ParamSetter, p: &P, value: P::Plain) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, value);
    setter.end_set_parameter(p);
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
            of(&self.decay, s.decay),
            of(&self.sustain, s.sustain),
            of(&self.release, s.release),
            of(&self.freeze, s.freeze),
            choice(&self.distribution, Probability::from_dsp(s.distribution)),
            choice(&self.barriers, Limits::from_dsp(s.barrier)),
            choice(&self.shape, StartShape::from_dsp(s.shape)),
            of(&self.interact.amount, s.interact.amount),
            choice(&self.interact.mode, Mode::from_dsp(s.interact.mode)),
            of(&self.interact.freeze, second.freeze),
            of(&self.interact.amplitude, second.amplitude),
            of(&self.interact.time, second.time),
            of(&self.interact.rate, second.rate),
            of(&self.interact.points, second.points as i32),
            of(&self.interact.curve, second.curve),
            choice(
                &self.interact.distribution,
                Probability::from_dsp(second.distribution),
            ),
            of(&self.smoothness, s.walk.smoothness),
            of(&self.range, s.walk.range),
            of(&self.interact.smoothness, second.walk.smoothness),
            of(&self.interact.range, second.walk.range),
            of(&self.seed, s.seed as i32),
            of(&self.retrigger, s.retrigger),
            of(&self.even, s.even),
        ];
        for (i, f) in self.fx.iter().enumerate() {
            let spec = &crate::fx::SPECS[i];
            values.push(of(&f.on, false));
            values.push(of(&f.mode, spec.def_mode as i32));
            for j in 0..crate::fx::KNOBS {
                values.push(of(f.knob(j), spec.knobs[j].def));
            }
            values.push(of(&f.mix, spec.mix));
        }
        // `s` knows no routes: see `presets::MOD_SOUNDS`.
        let m = &self.modulation;
        values.extend([
            choice(&m.lfo_shape, m.lfo_shape.default_plain_value()),
            initial(&m.lfo_phase),
            initial(&m.lfo_fade),
            initial(&m.attack),
            initial(&m.decay),
            initial(&m.sustain),
            initial(&m.release),
            initial(&m.walk_smoothness),
            initial(&m.walk_range),
            choice(&m.walk_barriers, m.walk_barriers.default_plain_value()),
        ]);
        for pace in [&m.lfo_pace, &m.walk_pace] {
            values.extend([initial(&pace.hz), initial(&pace.note), initial(&pace.sync)]);
        }
        for source in 0..SOURCES {
            values.extend(m.amounts(source).map(initial));
        }
        values
    }
}
/// Two normalized values that sound the same.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}
/// What was sent to the host a moment ago. The parameters only take it over with the next
/// block of audio.
#[derive(Default)]
pub struct Sent(Vec<(Value, Instant)>);
impl Sent {
    const PENDING: Duration = Duration::from_secs(2);
    /// Set the parameters that change, each as one gesture the host can record. A host takes
    /// its time over every gesture, and most sounds leave nine in ten parameters alone.
    pub fn apply(&mut self, setter: &ParamSetter, values: &[Value]) {
        self.0.retain(|(_, at)| at.elapsed() < Self::PENDING);
        for value in values {
            let Value {
                param, normalized, ..
            } = *value;
            // The pointers come from the live parameters the setter belongs to.
            let now = unsafe { param.unmodulated_normalized_value() };
            let earlier = self.0.iter().position(|(sent, _)| sent.param == param);
            let coming = earlier.map_or(now, |i| self.0[i].0.normalized);
            if same(now, normalized) && same(coming, normalized) {
                continue;
            }
            unsafe {
                setter.raw_context.raw_begin_set_parameter(param);
                setter
                    .raw_context
                    .raw_set_parameter_normalized(param, normalized);
                setter.raw_context.raw_end_set_parameter(param);
            }
            if let Some(i) = earlier {
                self.0.swap_remove(i);
            }
            self.0.push((*value, Instant::now()));
        }
    }
}
/// The way back from Randomise: earlier sounds, with whatever label belongs to each.
pub struct History<T>(Vec<(Vec<Value>, T)>);
impl<T> Default for History<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T> History<T> {
    const STEPS: usize = 100;
    pub fn push(&mut self, values: Vec<Value>, label: T) {
        if self.0.len() == Self::STEPS {
            self.0.remove(0);
        }
        self.0.push((values, label));
    }
    pub fn pop(&mut self) -> Option<(Vec<Value>, T)> {
        self.0.pop()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
/// Whether the parameters have these values now.
pub fn matches(values: &[Value]) -> bool {
    values.iter().all(|v| {
        let now = unsafe { v.param.unmodulated_normalized_value() };
        (now - v.normalized).abs() < 1e-5
    })
}
/// The sound as it is now.
pub fn current(p: &GendyParams) -> Vec<Value> {
    let mut values = p.sound(&Settings::default());
    for v in &mut values {
        v.normalized = unsafe { v.param.unmodulated_normalized_value() };
    }
    values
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
            .map(|v| id(v.param))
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
            "vel-squeeze",
            "bend-range",
            "reset-shape",
            "edits",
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
    fn back_returns_exactly_to_earlier_sounds_several_steps() {
        let p = GendyParams::default();
        let mut history = History::default();
        let mut sounds = vec![current(&p)];
        for seed in 0..5 {
            sounds.push(p.sound(&gendy_dsp::random_sound(seed)));
        }
        for (i, sound) in sounds.iter().enumerate() {
            history.push(sound.clone(), i);
        }
        for (i, sound) in sounds.iter().enumerate().rev() {
            let (values, label) = history.pop().unwrap();
            assert_eq!(label, i);
            // Bit for bit what the parameters held.
            assert_eq!(values.len(), sound.len());
            for (a, b) in values.iter().zip(sound) {
                assert_eq!((id(a.param), a.normalized), (id(b.param), b.normalized));
            }
        }
        assert!(history.pop().is_none() && history.is_empty());
        // Setting a parameter to the normalized value it holds doesn't move it.
        for v in sounds.iter().flatten() {
            let plain = unsafe { v.param.preview_plain(v.normalized) };
            let again = unsafe { v.param.preview_plain(v.param.preview_normalized(plain)) };
            assert!((plain - again).abs() <= 2e-6 * plain.abs().max(1.));
        }
        for i in 0..500 {
            history.push(Vec::new(), i);
        }
        assert_eq!(history.pop().unwrap().1, 499);
        assert_eq!((0..).take_while(|_| history.pop().is_some()).count(), 99);
    }
    /// The parameter and the value of every gesture, once they are complete.
    fn told(values: &[Value], sent: &mut Sent) -> Vec<(usize, f32)> {
        let host = Host::default();
        sent.apply(&ParamSetter::new(&host), values);
        let calls = host.calls.into_inner().unwrap();
        assert_gestures(&calls);
        calls.chunks(3).map(|c| (c[1].1, c[1].2)).collect()
    }
    #[test]
    fn only_what_changes_is_sent_as_one_gesture_per_parameter() {
        let p = GendyParams::default();
        let now = current(&p);
        for seed in 0..50 {
            let values = p.sound(&gendy_dsp::random_sound(seed));
            let told = told(&values, &mut Sent::default());
            let expected: Vec<_> = values
                .iter()
                .zip(&now)
                .filter(|(new, now)| !same(new.normalized, now.normalized))
                .map(|(new, _)| (id(new.param), new.normalized))
                .collect();
            assert_eq!(told, expected);
            assert!((8..=24).contains(&told.len()), "{}", told.len());
        }
        // Plain values survive: the amount of Chaotic Metallic is 0.9.
        let told = told(
            &p.sound(&gendy_dsp::factory_preset(7)),
            &mut Sent::default(),
        );
        let amount = id(p.interact.amount.as_ptr());
        assert!(told
            .iter()
            .any(|t| t.0 == amount && (t.1 - 0.9).abs() < 1e-6));
    }
    #[test]
    fn a_second_roll_replaces_a_first_one_that_has_not_arrived_yet() {
        // The parameters here never change: as in a host that hasn't played a block yet.
        let p = GendyParams::default();
        let mut sent = Sent::default();
        let first = told(&p.sound(&gendy_dsp::random_sound(1)), &mut sent);
        let back = told(&current(&p), &mut sent);
        let ids = |t: &[(usize, f32)]| t.iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(ids(&back), ids(&first));
        assert_ne!(back, first);
        // The way back is what arrives last.
        assert!(told(&current(&p), &mut sent).is_empty());
    }
}
