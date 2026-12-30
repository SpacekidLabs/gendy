use gendy_dsp::{Barrier, Distribution, Engine, Settings, Shape, Target, Walk};
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
    Arc, Mutex, RwLock,
};
mod browser;
mod detail;
mod dice;
mod drone;
mod editor;
mod folders;
#[allow(dead_code)]
pub mod fx;
mod fx_page;
mod fx_pictures;
mod interact;
mod mod_page;
mod modulation;
mod play;
mod presets;
mod sound;
mod theme;
mod tuning;
mod update_check;
mod visuals;
mod window_size;

/// Into the FX chain 12 dB down, and back up after it. Keeps GENDY's chords and hot output
/// levels in MULTI's calibrated sweet spot (−18 dBFS RMS) so DIODE, PHASER, CHORUS and DELAY
/// never overdrive unexpectedly; 0.25 is an exact power of 2 in IEEE-754 float.
const FX_PAD: f32 = 0.25;
/// Samples per FX control block (matches MULTI / ALIAS).
const FX_BLOCK: usize = 32;

/// Default strip order on the FX tab: DIODE, PHASER, CHORUS, DELAY, REVERB.
pub fn default_fx_order() -> [u8; fx::N] {
    fx::DEFAULT_ORDER.map(|i| i as u8)
}

/// Cleans a persisted strip order so every effect index `0..fx::N` appears exactly once.
pub fn clean_fx_order(v: [u8; fx::N]) -> [usize; fx::N] {
    let mut seen = [false; fx::N];
    let mut out = [0usize; fx::N];
    let mut n = 0;
    for s in v {
        let i = s as usize;
        if i < fx::N && !seen[i] {
            seen[i] = true;
            out[n] = i;
            n += 1;
        }
    }
    for i in fx::DEFAULT_ORDER {
        if !seen[i] {
            seen[i] = true;
            out[n] = i;
            n += 1;
        }
    }
    out
}

/// A knob's range from its FX spec.
pub fn fx_range(k: &fx::Knob) -> FloatRange {
    if k.skew == 0. {
        FloatRange::Linear {
            min: k.min,
            max: k.max,
        }
    } else {
        FloatRange::Skewed {
            min: k.min,
            max: k.max,
            factor: FloatRange::skew_factor(k.skew),
        }
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_string() + &c.as_str().to_lowercase())
        .unwrap_or_default()
}

/// One effect on the FX tab (the five free SpaceKidLabs signature effects).
#[derive(Params)]
pub struct FxParams {
    #[id = "on"]
    pub on: BoolParam,
    #[id = "mode"]
    pub mode: IntParam,
    #[id = "k1"]
    pub k1: FloatParam,
    #[id = "k2"]
    pub k2: FloatParam,
    #[id = "k3"]
    pub k3: FloatParam,
    #[id = "k4"]
    pub k4: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
}

impl FxParams {
    fn new(i: usize) -> Self {
        let s = &fx::SPECS[i];
        let knob = |j: usize| {
            let k = s.knobs[j];
            let fmt = k.fmt;
            let mut p = FloatParam::new(
                format!("{} {}", s.name, title_case(k.name)),
                k.def,
                fx_range(&k),
            )
            .with_smoother(SmoothingStyle::Linear(30.))
            .with_value_to_string(Arc::new(move |v| fx::text(fmt, v)));
            if k.step > 0. {
                p = p.with_step_size(k.step);
            }
            p
        };
        let modes = s.modes;
        Self {
            // All five start bypassed on screen; click ON to engage.
            on: BoolParam::new(format!("{} on", s.name), false),
            mode: IntParam::new(
                format!("{} mode", s.name),
                s.def_mode as i32,
                IntRange::Linear {
                    min: 0,
                    max: s.modes.len() as i32 - 1,
                },
            )
            .with_value_to_string(Arc::new(move |v| {
                modes[(v.max(0) as usize).min(modes.len() - 1)].to_string()
            })),
            k1: knob(0),
            k2: knob(1),
            k3: knob(2),
            k4: knob(3),
            mix: FloatParam::new(
                format!("{} mix", s.name),
                s.mix,
                FloatRange::Linear { min: 0., max: 100. },
            )
            .with_smoother(SmoothingStyle::Linear(30.))
            .with_step_size(0.1)
            .with_value_to_string(Arc::new(|v| format!("{v:.0}%"))),
        }
    }

    pub fn knob(&self, j: usize) -> &FloatParam {
        [&self.k1, &self.k2, &self.k3, &self.k4][j]
    }
}

static EDITS: AtomicI32 = AtomicI32::new(0);

/// Tells the host the project changed after a non-parameter edit (e.g. reordering FX strips).
pub fn mark_edit(setter: &ParamSetter, p: &GendyParams) {
    let next = (EDITS.load(Ordering::Relaxed).max(p.edits.value()) + 1) % 1_000_000;
    EDITS.store(next, Ordering::Relaxed);
    sound::set(setter, &p.edits, next);
}

/// Clean up to about −3 dBFS, then a smooth knee to ±1 (matches ALIAS).
fn limit(x: f32) -> f32 {
    let t = 0.7;
    if x.abs() <= t {
        x
    } else {
        let over = (x.abs() - t) / (1.0 - t);
        x.signum() * (t + (1.0 - t) * over.tanh())
    }
}

#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum Probability {
    #[id = "uniform"]
    Uniform,
    #[id = "gaussian"]
    Gaussian,
    #[id = "cauchy"]
    Cauchy,
    #[id = "logistic"]
    #[name = "Logistic map"]
    Logistic,
    #[id = "henon"]
    #[name = "Hénon map"]
    Henon,
}
impl Probability {
    fn from_dsp(distribution: Distribution) -> Self {
        match distribution {
            Distribution::Uniform => Self::Uniform,
            Distribution::Gaussian => Self::Gaussian,
            Distribution::Cauchy => Self::Cauchy,
            Distribution::Logistic => Self::Logistic,
            Distribution::Henon => Self::Henon,
        }
    }
    fn dsp(self) -> Distribution {
        match self {
            Self::Uniform => Distribution::Uniform,
            Self::Gaussian => Distribution::Gaussian,
            Self::Cauchy => Distribution::Cauchy,
            Self::Logistic => Distribution::Logistic,
            Self::Henon => Distribution::Henon,
        }
    }
}
#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum Limits {
    #[id = "reflect"]
    Reflect,
    #[id = "wrap"]
    Wrap,
    #[id = "fold"]
    Fold,
}
impl Limits {
    fn from_dsp(barrier: Barrier) -> Self {
        match barrier {
            Barrier::Reflect => Self::Reflect,
            Barrier::Wrap => Self::Wrap,
            Barrier::Fold => Self::Fold,
        }
    }
    fn dsp(self) -> Barrier {
        match self {
            Self::Reflect => Barrier::Reflect,
            Self::Wrap => Barrier::Wrap,
            Self::Fold => Barrier::Fold,
        }
    }
}
#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum StartShape {
    #[id = "sine"]
    Sine,
    #[id = "triangle"]
    Triangle,
    #[id = "saw"]
    Saw,
    #[id = "pulse"]
    Pulse,
    #[id = "random"]
    Random,
    #[id = "noise"]
    Noise,
}
impl StartShape {
    const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::Saw,
        Self::Pulse,
        Self::Random,
        Self::Noise,
    ];
    fn from_dsp(shape: Shape) -> Self {
        match shape {
            Shape::Sine => Self::Sine,
            Shape::Triangle => Self::Triangle,
            Shape::Saw => Self::Saw,
            Shape::Pulse => Self::Pulse,
            Shape::Random => Self::Random,
            Shape::Noise => Self::Noise,
        }
    }
    fn dsp(self) -> Shape {
        match self {
            Self::Sine => Shape::Sine,
            Self::Triangle => Shape::Triangle,
            Self::Saw => Shape::Saw,
            Self::Pulse => Shape::Pulse,
            Self::Random => Shape::Random,
            Self::Noise => Shape::Noise,
        }
    }
}
/// Finds the moments at which every voice starts over from its shape.
#[derive(Default)]
struct Restarts {
    shape: Option<Shape>,
    reset: bool,
}
impl Restarts {
    /// True when the shape changed, Reset went on, or the editor asks for it.
    fn due(&mut self, shape: Shape, reset: bool, asked: bool) -> bool {
        let due = self.shape != Some(shape) || (reset && !self.reset) || asked;
        self.shape = Some(shape);
        self.reset = reset;
        due
    }
}
#[derive(Params)]
pub struct GendyParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,
    #[persist = "drone-pitch"]
    pub drone_pitch: drone::DronePitch,
    /// The preset chosen last: see `presets::Chosen`. The audio thread never locks it.
    #[persist = "preset"]
    pub preset: Mutex<String>,
    #[id = "mono"]
    pub mono: BoolParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "mts-esp"]
    pub mts_esp: BoolParam,
    #[id = "amplitude"]
    pub amplitude: FloatParam,
    #[id = "time"]
    pub time: FloatParam,
    #[id = "rate"]
    pub rate: FloatParam,
    #[id = "points"]
    pub points: IntParam,
    #[id = "curve"]
    pub curve: FloatParam,
    #[id = "tone"]
    pub tone: FloatParam,
    #[id = "width"]
    pub width: FloatParam,
    #[id = "attack"]
    pub attack: FloatParam,
    #[id = "release"]
    pub release: FloatParam,
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "transpose"]
    pub transpose: IntParam,
    #[id = "freeze"]
    pub freeze: BoolParam,
    #[id = "drone"]
    pub drone: BoolParam,
    #[id = "distribution"]
    pub distribution: EnumParam<Probability>,
    #[id = "wheel-mut"]
    pub wheel_mutation: FloatParam,
    #[id = "vel-mut"]
    pub velocity_mutation: FloatParam,
    #[id = "vel-squeeze"]
    pub velocity_squeeze: FloatParam,
    #[id = "bend-range"]
    pub bend_range: IntParam,
    #[id = "shape"]
    pub shape: EnumParam<StartShape>,
    #[id = "reset-shape"]
    pub reset_shape: BoolParam,
    #[id = "barriers"]
    pub barriers: EnumParam<Limits>,
    #[id = "smooth"]
    pub smoothness: FloatParam,
    #[id = "range"]
    pub range: FloatParam,
    #[id = "seed"]
    pub seed: IntParam,
    #[id = "retrig"]
    pub retrigger: BoolParam,
    #[id = "even"]
    pub even: BoolParam,
    #[nested(group = "Interact")]
    pub interact: interact::InteractParams,
    /// The FX tab's five free signature effects (DIODE, CHORUS, DELAY, REVERB, PHASER).
    #[nested(array, group = "FX")]
    pub fx: [FxParams; fx::N],
    /// Strip order of the five effects (SPECS indices).
    #[persist = "fx-order"]
    pub fx_order: Arc<RwLock<[u8; fx::N]>>,
    /// Hidden, non-automatable counter bumped on non-parameter edits (strip reorder) so the DAW
    /// marks the project dirty and saves it.
    #[id = "edits"]
    pub edits: IntParam,
    // Last, so hosts that go by place find the others where they were.
    #[nested(group = "MOD")]
    pub modulation: modulation::ModParams,
    // The volume's, with Attack and Release. After MOD for the same reason.
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "sustain"]
    pub sustain: FloatParam,
}
fn percent(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0., max: 1. })
        .with_smoother(SmoothingStyle::Linear(25.))
        .with_value_to_string(Arc::new(|v| format!("{:.0}%", v * 100.)))
}
impl Default for GendyParams {
    fn default() -> Self {
        Self {
            editor_state: {
                let (width, height) = window_size::last();
                EguiState::from_size(width, height)
            },
            drone_pitch: drone::DronePitch::default(),
            preset: Mutex::new(presets::Chosen::Factory(0).text()),
            mono: BoolParam::new("Monophonic", false),
            glide: FloatParam::new(
                "Glide",
                0.,
                FloatRange::Skewed {
                    min: 0.,
                    max: 2.,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(Arc::new(|v| {
                if v < 0.0005 {
                    "Off".to_owned()
                } else {
                    format!("{:.0} ms", v * 1000.)
                }
            })),
            mts_esp: BoolParam::new("MTS-ESP tuning", true),
            amplitude: percent("Amplitude drift", 0.24),
            time: percent("Time drift", 0.18),
            rate: percent("Evolution", 0.35),
            points: IntParam::new("Breakpoints", 12, IntRange::Linear { min: 3, max: 24 }),
            curve: percent("Roundness", 0.55),
            tone: FloatParam::new(
                "Tone",
                6500.,
                FloatRange::Skewed {
                    min: 150.,
                    max: 18000.,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.))
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1)),
            width: percent("Width", 0.7),
            attack: FloatParam::new(
                "Attack",
                0.025,
                FloatRange::Skewed {
                    min: 0.002,
                    max: 3.,
                    factor: FloatRange::skew_factor(-2.),
                },
            )
            .with_value_to_string(Arc::new(|v| format!("{:.0} ms", v * 1000.))),
            release: FloatParam::new(
                "Release",
                0.8,
                FloatRange::Skewed {
                    min: 0.02,
                    max: 8.,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(Arc::new(|v| format!("{v:.2} s"))),
            gain: FloatParam::new("Output", -6., FloatRange::Linear { min: -36., max: 6. })
                .with_smoother(SmoothingStyle::Linear(20.))
                .with_unit(" dB")
                .with_value_to_string(Arc::new(|db| {
                    if db <= -35.95 {
                        "-inf".into()
                    } else {
                        format!("{db:.1}")
                    }
                }))
                .with_step_size(0.1),
            transpose: IntParam::new("Transpose", 0, IntRange::Linear { min: -24, max: 24 })
                .with_unit(" st"),
            freeze: BoolParam::new("Freeze", false),
            drone: BoolParam::new("Drone", false),
            distribution: EnumParam::new("Probability", Probability::Uniform),
            wheel_mutation: percent("Mod wheel to mutation", 1.),
            velocity_mutation: percent("Velocity to mutation", 0.),
            velocity_squeeze: percent("Velocity to squeeze", 0.),
            bend_range: IntParam::new("Bend range", 2, IntRange::Linear { min: 0, max: 24 })
                .with_unit(" st"),
            shape: EnumParam::new("Shape", StartShape::Sine),
            reset_shape: BoolParam::new("Reset shape", false),
            barriers: EnumParam::new("Barriers", Limits::Reflect),
            smoothness: percent("Smoothness", 0.),
            range: percent("Range", 1.),
            seed: IntParam::new("Seed", 1, IntRange::Linear { min: 1, max: 65535 }),
            retrigger: BoolParam::new("Restart shape on each note", false),
            even: BoolParam::new("Even evolution across pitch", false),
            interact: interact::InteractParams::default(),
            modulation: modulation::ModParams::default(),
            decay: FloatParam::new(
                "Decay",
                0.6,
                FloatRange::Skewed {
                    min: 0.02,
                    max: 8.,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_value_to_string(Arc::new(|v| format!("{v:.2} s"))),
            sustain: percent("Sustain", 1.),
            fx: std::array::from_fn(FxParams::new),
            fx_order: Arc::new(RwLock::new(default_fx_order())),
            edits: IntParam::new(
                "Edits",
                0,
                IntRange::Linear {
                    min: 0,
                    max: 1_000_000,
                },
            )
            .hide()
            .non_automatable(),
        }
    }
}
impl GendyParams {
    #[inline]
    fn is_smoothing(&self) -> bool {
        self.gain.smoothed.is_smoothing()
            || self.smoothness.smoothed.is_smoothing()
            || self.range.smoothed.is_smoothing()
            || self.amplitude.smoothed.is_smoothing()
            || self.time.smoothed.is_smoothing()
            || self.rate.smoothed.is_smoothing()
            || self.curve.smoothed.is_smoothing()
            || self.tone.smoothed.is_smoothing()
            || self.width.smoothed.is_smoothing()
            || self.wheel_mutation.smoothed.is_smoothing()
            || self.velocity_mutation.smoothed.is_smoothing()
            || self.velocity_squeeze.smoothed.is_smoothing()
            || self.interact.is_smoothing()
    }
    fn settings(&self, last_gain_db: &mut f32, last_gain_lin: &mut f32) -> Settings {
        let db = self.gain.smoothed.next();
        if db != *last_gain_db {
            *last_gain_db = db;
            *last_gain_lin = if db <= -35.95 {
                0.
            } else {
                util::db_to_gain(db)
            };
        }
        Settings {
            interact: self.interact.settings(),
            walk: Walk {
                smoothness: self.smoothness.smoothed.next(),
                range: self.range.smoothed.next(),
            },
            seed: self.seed.value() as u32,
            retrigger: self.retrigger.value(),
            even: self.even.value(),
            amplitude: self.amplitude.smoothed.next(),
            time: self.time.smoothed.next(),
            rate: self.rate.smoothed.next(),
            points: self.points.value() as usize,
            curve: self.curve.smoothed.next(),
            tone: self.tone.smoothed.next(),
            width: self.width.smoothed.next(),
            attack: self.attack.value(),
            decay: self.decay.value(),
            sustain: self.sustain.value(),
            release: self.release.value(),
            // The bottom of the Output knob (-36 dB) is silence.
            gain: *last_gain_lin,
            transpose: self.transpose.value() as f32,
            freeze: self.freeze.value(),
            distribution: self.distribution.value().dsp(),
            barrier: self.barriers.value().dsp(),
            shape: self.shape.value().dsp(),
            wheel_mutation: self.wheel_mutation.smoothed.next(),
            velocity_mutation: self.velocity_mutation.smoothed.next(),
            velocity_squeeze: self.velocity_squeeze.smoothed.next(),
            bend_range: self.bend_range.value() as f32,
        }
    }
    fn settings_step(
        &self,
        steps: u32,
        last_gain_db: &mut f32,
        last_gain_lin: &mut f32,
    ) -> Settings {
        let db = self.gain.smoothed.next_step(steps);
        if db != *last_gain_db {
            *last_gain_db = db;
            *last_gain_lin = if db <= -35.95 {
                0.
            } else {
                util::db_to_gain(db)
            };
        }
        Settings {
            interact: self.interact.settings_step(steps),
            walk: Walk {
                smoothness: self.smoothness.smoothed.next_step(steps),
                range: self.range.smoothed.next_step(steps),
            },
            seed: self.seed.value() as u32,
            retrigger: self.retrigger.value(),
            even: self.even.value(),
            amplitude: self.amplitude.smoothed.next_step(steps),
            time: self.time.smoothed.next_step(steps),
            rate: self.rate.smoothed.next_step(steps),
            points: self.points.value() as usize,
            curve: self.curve.smoothed.next_step(steps),
            tone: self.tone.smoothed.next_step(steps),
            width: self.width.smoothed.next_step(steps),
            attack: self.attack.value(),
            decay: self.decay.value(),
            sustain: self.sustain.value(),
            release: self.release.value(),
            gain: *last_gain_lin,
            transpose: self.transpose.value() as f32,
            freeze: self.freeze.value(),
            distribution: self.distribution.value().dsp(),
            barrier: self.barriers.value().dsp(),
            shape: self.shape.value().dsp(),
            wheel_mutation: self.wheel_mutation.smoothed.next_step(steps),
            velocity_mutation: self.velocity_mutation.smoothed.next_step(steps),
            velocity_squeeze: self.velocity_squeeze.smoothed.next_step(steps),
            bend_range: self.bend_range.value() as f32,
        }
    }
}
pub struct Shared {
    /// Oscillator 1's wave.
    pub wave: visuals::Wave,
    pub wave_two: visuals::Wave,
    pub stage: visuals::Stage,
    pub sweep: visuals::Sweep,
    pub sources: visuals::Sources,
    pub voices: AtomicU32,
    pub peak: AtomicF32,
    pub panic: AtomicBool,
    /// The editor asks for a restart from the shape (Reset, or a preset was chosen).
    pub restart: AtomicBool,
    pub mts_connected: AtomicBool,
}
impl Default for Shared {
    fn default() -> Self {
        Self {
            wave: Default::default(),
            wave_two: Default::default(),
            stage: Default::default(),
            sweep: Default::default(),
            sources: Default::default(),
            voices: AtomicU32::new(0),
            peak: AtomicF32::new(0.),
            panic: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            mts_connected: AtomicBool::new(false),
        }
    }
}
pub struct Gendy {
    params: Arc<GendyParams>,
    shared: Arc<Shared>,
    engine: Engine,
    chain: fx::Chain,
    fx_order: [usize; fx::N],
    fx_latency: u32,
    sample_rate: f32,
    post_peak: f32,
    last_gain_db: f32,
    last_gain_lin: f32,
    tuning: tuning::MtsClient,
    restarts: Restarts,
}
impl Default for Gendy {
    fn default() -> Self {
        Self {
            params: Arc::new(GendyParams::default()),
            shared: Arc::new(Shared::default()),
            engine: Engine::new(44100.),
            chain: fx::Chain::new(44100.),
            fx_order: fx::DEFAULT_ORDER,
            fx_latency: 0,
            sample_rate: 44100.,
            post_peak: 0.,
            last_gain_db: f32::NAN,
            last_gain_lin: 0.5,
            tuning: tuning::MtsClient::new(),
            restarts: Restarts::default(),
        }
    }
}
impl Gendy {
    fn read_fx_order(&mut self) {
        if let Ok(order) = self.params.fx_order.try_read() {
            self.fx_order = clean_fx_order(*order);
        }
    }
    fn fx_settings(&self, steps: u32) -> [fx::Setting; fx::N] {
        std::array::from_fn(|i| {
            let f = &self.params.fx[i];
            let k = std::array::from_fn(|j| f.knob(j).smoothed.next_step(steps));
            let mix = f.mix.smoothed.next_step(steps);
            fx::Setting {
                on: f.on.value(),
                mode: f.mode.value().max(0) as usize,
                k,
                mix,
            }
        })
    }
}
impl Plugin for Gendy {
    const NAME: &'static str = "GENDY";
    const VENDOR: &'static str = "SpaceKidLabs";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;
    type SysExMessage = ();
    type BackgroundTask = ();
    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }
    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.shared.clone())
    }
    fn initialize(
        &mut self,
        _: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = config.sample_rate;
        self.engine = Engine::new(config.sample_rate);
        self.chain = fx::Chain::new(config.sample_rate);
        self.read_fx_order();
        let s = self.fx_settings(1);
        self.chain.settle(
            &s,
            &fx::Clock {
                tempo: 120.,
                beat: None,
            },
        );
        self.fx_latency = self.chain.latency();
        context.set_latency_samples(self.fx_latency);
        self.post_peak = 0.;
        self.restarts = Restarts::default();
        true
    }
    fn reset(&mut self) {
        self.engine.reset();
        self.chain.reset();
        self.post_peak = 0.;
    }
    fn process(
        &mut self,
        buffer: &mut Buffer,
        _: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if self.shared.panic.swap(false, Ordering::Relaxed) {
            self.engine.reset();
            self.chain.reset();
            self.post_peak = 0.;
        }
        let shape = self.params.shape.value().dsp();
        let asked = self.shared.restart.swap(false, Ordering::Relaxed);
        if self
            .restarts
            .due(shape, self.params.reset_shape.value(), asked)
        {
            self.engine
                .restart_shapes(shape, self.params.points.value() as usize);
        }
        self.engine
            .configure_voices(self.params.mono.value(), self.params.glide.value());
        let mts_enabled = self.params.mts_esp.value();
        self.shared
            .mts_connected
            .store(mts_enabled && self.tuning.connected(), Ordering::Relaxed);
        self.engine
            .refresh_tuning(|note, channel| self.tuning.frequency(note, channel, mts_enabled));
        let drone = self.params.drone.value();
        let (mut drone_channel, mut drone_note) = self.params.drone_pitch.get();
        let mut drone_frequency = self
            .tuning
            .frequency(drone_note, drone_channel, mts_enabled);
        self.engine
            .drone_tuned(drone, drone_channel, drone_note, drone_frequency);
        let transport = context.transport();
        let tempo = transport
            .tempo
            .filter(|t| t.is_finite() && *t > 1.0)
            .unwrap_or(120.0);
        let start = if transport.playing {
            transport.pos_beats()
        } else {
            None
        };
        let per_beat = tempo / 60. / self.sample_rate.max(1.) as f64;
        let mut clock = fx::Clock {
            tempo: tempo as f32,
            beat: start,
        };
        self.read_fx_order();
        let len = buffer.samples();
        let channels = buffer.as_slice();
        let mut event = context.next_event();
        let mut dry_buf = [[0f32; 2]; FX_BLOCK];
        let mut modulation = gendy_dsp::Modulation::default();
        let mut index = 0usize;
        while index < len {
            if index.is_multiple_of(FX_BLOCK) {
                let steps = (len - index).min(FX_BLOCK) as u32;
                clock.beat = start.map(|b| b + index as f64 * per_beat);
                let mut s = self.fx_settings(steps);
                modulation = self.params.modulation.dsp(steps);
                for (target, effect) in Target::SHARED.into_iter().zip(modulation::TARGET_FX) {
                    let by = self.engine.shared(&modulation, target);
                    modulation::move_fx(effect, by, &mut s[effect]);
                }
                self.chain.update(&s, &clock);
                let latency = self.chain.latency();
                if latency != self.fx_latency {
                    self.fx_latency = latency;
                    context.set_latency_samples(latency);
                }
            }
            while let Some(e) = event {
                if e.timing() > index as u32 {
                    break;
                }
                match e {
                    NoteEvent::NoteOn {
                        channel,
                        note,
                        velocity,
                        ..
                    } => {
                        let frequency = self.tuning.frequency(note, channel, mts_enabled);
                        self.engine
                            .note_on_tuned(channel, note, velocity, frequency);
                        if velocity > 0. && frequency.is_some() {
                            self.params.drone_pitch.played(channel, note, drone);
                            if !drone {
                                (drone_channel, drone_note) = (channel, note);
                                drone_frequency =
                                    self.tuning
                                        .frequency(drone_note, drone_channel, mts_enabled);
                                self.engine.drone_tuned(
                                    drone,
                                    drone_channel,
                                    drone_note,
                                    drone_frequency,
                                );
                            }
                        }
                    }
                    NoteEvent::NoteOff { channel, note, .. } => self.engine.note_off(channel, note),
                    NoteEvent::MidiCC {
                        channel, cc, value, ..
                    } => self.engine.cc(channel, cc, value),
                    NoteEvent::MidiChannelPressure {
                        channel, pressure, ..
                    } => self.engine.pressure(channel, None, pressure),
                    NoteEvent::PolyPressure {
                        channel,
                        note,
                        pressure,
                        ..
                    } => self.engine.pressure(channel, Some(note), pressure),
                    NoteEvent::MidiPitchBend { channel, value, .. } => {
                        self.engine.pitch_bend(channel, value)
                    }
                    _ => (),
                }
                event = context.next_event();
            }
            let next_fx = (index / FX_BLOCK + 1) * FX_BLOCK;
            let next_event = event.map_or(len, |e| (e.timing() as usize).min(len));
            let end = len.min(next_fx).min(next_event).max(index + 1);
            let chunk = end - index;
            let slice = &mut dry_buf[..chunk];
            let place = gendy_dsp::Clock {
                tempo: clock.tempo,
                beat: start.map(|b| b + index as f64 * per_beat),
            };
            let routed = modulation.active() || self.engine.modulating();
            if !routed {
                self.engine.move_sources(&modulation, &place, chunk);
            }
            if routed {
                // In steps as short as the engine's, so knobs stay smooth under your hand.
                let moving = self.params.is_smoothing();
                let mut place = place;
                for slice in slice.chunks_mut(if moving { 8 } else { FX_BLOCK }) {
                    let settings = self.params.settings_step(
                        slice.len() as u32,
                        &mut self.last_gain_db,
                        &mut self.last_gain_lin,
                    );
                    self.engine
                        .render_modulated(&settings, &modulation, &place, slice);
                    place.beat = place.beat.map(|b| b + slice.len() as f64 * per_beat);
                }
            } else if self.params.is_smoothing() {
                let mut settings = [gendy_dsp::Settings::default(); FX_BLOCK];
                let settings = &mut settings[..chunk];
                for settings in settings.iter_mut() {
                    *settings = self
                        .params
                        .settings(&mut self.last_gain_db, &mut self.last_gain_lin);
                }
                self.engine.render_moving(settings, slice);
            } else {
                let settings = self.params.settings_step(
                    chunk as u32,
                    &mut self.last_gain_db,
                    &mut self.last_gain_lin,
                );
                self.engine.render_block(&settings, slice);
            }
            if self.chain.any_running() {
                for frame in slice.iter_mut() {
                    frame[0] *= FX_PAD;
                    frame[1] *= FX_PAD;
                }
                let chunk_start = start.map(|b| b + index as f64 * per_beat);
                self.chain
                    .process_block(slice, &self.fx_order, clock.tempo, chunk_start, per_beat);
                let inv_pad = 1. / FX_PAD;
                for frame in slice.iter_mut() {
                    frame[0] = limit(frame[0] * inv_pad);
                    frame[1] = limit(frame[1] * inv_pad);
                }
            }
            let mut peak = self.post_peak;
            for &[l, r] in slice.iter() {
                peak = (peak * 0.9995).max(l.abs().max(r.abs()));
            }
            self.post_peak = peak;
            for (c, ch) in channels.iter_mut().enumerate().take(2) {
                let dst = &mut ch[index..end];
                for (d, frame) in dst.iter_mut().zip(slice.iter()) {
                    *d = frame[c];
                }
            }
            index = end;
        }
        if self.params.editor_state.is_open() {
            let [one, two] = self.engine.display_oscillators();
            self.shared.wave.store(one);
            self.shared.wave_two.store(two);
            self.shared.stage.store(&self.engine);
            self.shared.sweep.store(self.chain.sweep());
            self.shared.sources.store(&self.engine);
            self.shared
                .voices
                .store(self.engine.active_voices() as u32, Ordering::Relaxed);
            self.shared.peak.store(self.post_peak, Ordering::Relaxed);
        }
        ProcessStatus::KeepAlive
    }
}
impl ClapPlugin for Gendy {
    // Not 0.5.1's IDs: both plugins can be installed, and old sessions keep loading 0.5.1.
    const CLAP_ID: &'static str = "audio.gendy.gendy-1";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A living waveform instrument. Dynamic stochastic breakpoint synthesis.");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}
impl Vst3Plugin for Gendy {
    const VST3_CLASS_ID: [u8; 16] = *b"GendyLivingWave2";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Installing this plugin must never touch 0.5.1, which old sessions need.
    #[test]
    fn identity_differs_from_0_5_1() {
        assert_ne!(Gendy::CLAP_ID, "audio.gendy.instrument");
        assert_ne!(&Gendy::VST3_CLASS_ID, b"GendyLivingWave1");
        // nih-plug derives the bundle identifier from the package name.
        assert_ne!(env!("CARGO_PKG_NAME"), "gendy");
        let bundler = include_str!("../bundler.toml");
        assert!(bundler.contains("[gendy1]") && bundler.contains("name = \"GENDY-1\""));
        for script in [
            include_str!("../scripts/install-macos.sh"),
            include_str!("../scripts/make-pkg.sh"),
            include_str!("../scripts/pkg/welcome.html"),
            include_str!("../.github/workflows/pluginval.yml"),
        ] {
            for old in [
                "GENDY.vst3",
                "GENDY.clap",
                "GENDY.app",
                "audio.gendy.instrument",
            ] {
                for line in script.lines().filter(|l| l.contains(old)) {
                    assert!(line.contains("0.5.1"), "{line}");
                }
            }
        }
    }
    #[test]
    fn restarts_follow_shape_changes_the_reset_parameter_and_the_editor() {
        let mut r = Restarts::default();
        assert!(r.due(Shape::Saw, false, false));
        assert!(!r.due(Shape::Saw, false, false));
        assert!(r.due(Shape::Pulse, false, false));
        // Automating Reset on restarts once; it has to go off before it can again.
        assert!(r.due(Shape::Pulse, true, false));
        assert!(!r.due(Shape::Pulse, true, false));
        assert!(!r.due(Shape::Pulse, false, false));
        assert!(r.due(Shape::Pulse, true, false));
        assert!(r.due(Shape::Pulse, true, true));
    }
    #[test]
    fn playing_controls_are_saved_parameters() {
        let params = GendyParams::default();
        let ids: Vec<_> = params
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        for id in ["wheel-mut", "vel-mut", "vel-squeeze", "bend-range"] {
            assert!(ids.iter().any(|i| i == id));
        }
        assert_eq!(params.bend_range.value(), 2);
    }
    #[test]
    fn removed_controls_are_gone_and_parameter_ids_are_unique() {
        let params = GendyParams::default();
        let ids: Vec<_> = params
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        for id in &ids {
            assert!(!id.starts_with("ac-") && !id.starts_with("pe-") && id != "space");
        }
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len());
    }
    #[test]
    fn fx_order_is_always_a_valid_permutation() {
        assert_eq!(clean_fx_order(default_fx_order()), fx::DEFAULT_ORDER);
        assert_eq!(clean_fx_order([3, 2, 1, 4, 0]), [3, 2, 1, 4, 0]);
        // Duplicates and out-of-range entries are filled with the remaining effects in default order.
        assert_eq!(clean_fx_order([2, 2, 99, 0, 255]), [2, 0, 4, 1, 3]);
    }
    #[test]
    fn fx_defaults_are_bypassed_and_chain_processes_cleanly() {
        let params = GendyParams::default();
        assert!(params.fx.iter().all(|f| !f.on.value()));
        let mut chain = fx::Chain::new(48_000.);
        let clock = fx::Clock {
            tempo: 120.,
            beat: Some(0.),
        };
        let settings: [fx::Setting; fx::N] = std::array::from_fn(|i| {
            let s = &fx::SPECS[i];
            fx::Setting {
                on: true,
                mode: s.def_mode,
                k: std::array::from_fn(|j| s.knobs[j].def),
                mix: s.mix,
            }
        });
        chain.settle(&settings, &clock);
        assert!(chain.any_running());
        // Silence stays silent.
        let mut max_silence = 0f32;
        for _ in 0..1024 {
            let y = chain.process([0., 0.], &fx::DEFAULT_ORDER, &clock);
            assert!(y[0].is_finite() && y[1].is_finite());
            max_silence = max_silence.max(y[0].abs().max(y[1].abs()));
        }
        assert!(max_silence < 1e-4, "silence leaked: {max_silence}");
        // Tone produces finite, non-zero output.
        let mut max_sig = 0f32;
        for n in 0..2048 {
            let x = (n as f32 * 220. * std::f32::consts::TAU / 48_000.).sin() * 0.25;
            let y = chain.process([x, x], &fx::DEFAULT_ORDER, &clock);
            assert!(y[0].is_finite() && y[1].is_finite());
            max_sig = max_sig.max(y[0].abs().max(y[1].abs()));
        }
        assert!(max_sig > 0.05, "FX chain muted signal: {max_sig}");
    }
}
nih_export_clap!(Gendy);
nih_export_vst3!(Gendy);
// The AU: scripts/make-pkg.sh puts this same library in GENDY-1.component.
#[cfg(target_os = "macos")]
clap_wrapper::export_auv2!();
