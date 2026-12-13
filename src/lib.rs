use gendy_dsp::{Barrier, Distribution, Engine, Settings, Shape, Walk, MAX_POINTS};
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
mod browser;
mod detail;
mod drone;
mod editor;
mod interact;
mod play;
mod presets;
mod sound;
mod tuning;
mod update_check;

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
}
fn percent(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0., max: 1. })
        .with_smoother(SmoothingStyle::Linear(25.))
        .with_value_to_string(Arc::new(|v| format!("{:.0}%", v * 100.)))
}
impl Default for GendyParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(1000, 700),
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
        }
    }
}
impl GendyParams {
    fn settings(&self) -> Settings {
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
            release: self.release.value(),
            // The bottom of the Output knob (-36 dB) is silence.
            gain: match self.gain.smoothed.next() {
                db if db <= -35.95 => 0.,
                db => util::db_to_gain(db),
            },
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
}
pub struct Shared {
    pub amplitudes: [AtomicF32; MAX_POINTS],
    pub edges: [AtomicF32; MAX_POINTS + 1],
    pub count: AtomicU32,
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
            amplitudes: std::array::from_fn(|i| {
                AtomicF32::new((i as f32 / 12. * std::f32::consts::TAU).sin() * 0.75)
            }),
            edges: std::array::from_fn(|i| AtomicF32::new(i as f32 / 12.)),
            count: AtomicU32::new(12),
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
    tuning: tuning::MtsClient,
    restarts: Restarts,
}
impl Default for Gendy {
    fn default() -> Self {
        Self {
            params: Arc::new(GendyParams::default()),
            shared: Arc::new(Shared::default()),
            engine: Engine::new(44100.),
            tuning: tuning::MtsClient::new(),
            restarts: Restarts::default(),
        }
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
        _: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine = Engine::new(config.sample_rate);
        self.restarts = Restarts::default();
        true
    }
    fn reset(&mut self) {
        self.engine.reset();
    }
    fn process(
        &mut self,
        buffer: &mut Buffer,
        _: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if self.shared.panic.swap(false, Ordering::Relaxed) {
            self.engine.reset();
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
        let mut event = context.next_event();
        for (index, frame) in buffer.iter_samples().enumerate() {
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
                            }
                        }
                    }
                    NoteEvent::NoteOff { channel, note, .. } => self.engine.note_off(channel, note),
                    NoteEvent::MidiCC {
                        channel, cc, value, ..
                    } => self.engine.cc(channel, cc, value),
                    NoteEvent::MidiPitchBend { channel, value, .. } => {
                        self.engine.pitch_bend(channel, value)
                    }
                    _ => (),
                }
                event = context.next_event();
            }
            let settings = self.params.settings();
            self.engine
                .drone_tuned(drone, drone_channel, drone_note, drone_frequency);
            let output = self.engine.sample(&settings);
            for (channel, sample) in frame.into_iter().enumerate() {
                *sample = output[channel];
            }
        }
        if self.params.editor_state.is_open() {
            let osc = self.engine.display_oscillator();
            for i in 0..MAX_POINTS {
                self.shared.amplitudes[i].store(osc.amplitudes[i], Ordering::Relaxed);
            }
            for i in 0..=MAX_POINTS {
                self.shared.edges[i].store(osc.edges[i], Ordering::Relaxed);
            }
            self.shared
                .count
                .store(osc.count() as u32, Ordering::Relaxed);
            self.shared
                .voices
                .store(self.engine.active_voices() as u32, Ordering::Relaxed);
            self.shared.peak.store(self.engine.peak, Ordering::Relaxed);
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
}
nih_export_clap!(Gendy);
nih_export_vst3!(Gendy);
// The AU: scripts/make-pkg.sh puts this same library in GENDY-1.component.
#[cfg(target_os = "macos")]
clap_wrapper::export_auv2!();
