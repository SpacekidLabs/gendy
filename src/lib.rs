use gendy_dsp::{Distribution, Engine, Settings, MAX_POINTS};
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc,
};
mod acoustic;
mod advanced;
mod dual;
mod editor;
mod panels;
mod tuning;

#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum Probability {
    #[id = "uniform"]
    Uniform,
    #[id = "gaussian"]
    Gaussian,
    #[id = "cauchy"]
    Cauchy,
}
impl Probability {
    fn dsp(self) -> Distribution {
        match self {
            Self::Uniform => Distribution::Uniform,
            Self::Gaussian => Distribution::Gaussian,
            Self::Cauchy => Distribution::Cauchy,
        }
    }
}
#[derive(Params)]
pub struct GendyParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,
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
    #[id = "space"]
    pub space: FloatParam,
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
    #[id = "drone-note"]
    pub drone_note: IntParam,
    #[id = "distribution"]
    pub distribution: EnumParam<Probability>,
    #[nested(group = "Acoustic")]
    pub acoustic: acoustic::AcousticParams,
    #[nested(group = "Advanced")]
    pub advanced: advanced::AdvancedParams,
    #[nested(group = "Dual oscillators")]
    pub dual: dual::DualParams,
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
            space: percent("Space", 0.25),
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
                .with_step_size(0.1),
            transpose: IntParam::new("Transpose", 0, IntRange::Linear { min: -24, max: 24 })
                .with_unit(" st"),
            freeze: BoolParam::new("Freeze", false),
            drone: BoolParam::new("Drone", false),
            drone_note: IntParam::new("Drone note", 48, IntRange::Linear { min: 24, max: 84 }),
            distribution: EnumParam::new("Probability", Probability::Uniform),
            acoustic: acoustic::AcousticParams::default(),
            advanced: advanced::AdvancedParams::default(),
            dual: dual::DualParams::default(),
        }
    }
}
impl GendyParams {
    fn settings(&self) -> Settings {
        Settings {
            acoustic: self.acoustic.settings(),
            dual: self.dual.settings(),
            pitch_envelope: self.advanced.pitch.settings(),
            synthesis: self.advanced.synthesis.settings(),
            amplitude: self.amplitude.smoothed.next(),
            time: self.time.smoothed.next(),
            rate: self.rate.smoothed.next(),
            points: self.points.value() as usize,
            curve: self.curve.smoothed.next(),
            tone: self.tone.smoothed.next(),
            space: self.space.smoothed.next(),
            width: self.width.smoothed.next(),
            attack: self.attack.value(),
            release: self.release.value(),
            gain: util::db_to_gain(self.gain.smoothed.next()),
            transpose: self.transpose.value() as f32,
            freeze: self.freeze.value(),
            distribution: match self.distribution.value() {
                Probability::Uniform => Distribution::Uniform,
                Probability::Gaussian => Distribution::Gaussian,
                Probability::Cauchy => Distribution::Cauchy,
            },
        }
    }
}
pub struct Shared {
    pub amplitudes: [AtomicF32; MAX_POINTS],
    pub edges: [AtomicF32; MAX_POINTS + 1],
    pub count: AtomicU32,
    pub voices: AtomicU32,
    pub peak: AtomicF32,
    pub audition: AtomicBool,
    pub panic: AtomicBool,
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
            audition: AtomicBool::new(false),
            panic: AtomicBool::new(false),
            mts_connected: AtomicBool::new(false),
        }
    }
}
pub struct Gendy {
    params: Arc<GendyParams>,
    shared: Arc<Shared>,
    engine: Engine,
    tuning: tuning::MtsClient,
}
impl Default for Gendy {
    fn default() -> Self {
        Self {
            params: Arc::new(GendyParams::default()),
            shared: Arc::new(Shared::default()),
            engine: Engine::new(44100.),
            tuning: tuning::MtsClient::new(),
        }
    }
}
impl Plugin for Gendy {
    const NAME: &'static str = "GENDY";
    const VENDOR: &'static str = "Gendy Instruments";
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
    fn filter_state(state: &mut PluginState) {
        acoustic::AcousticParams::migrate(state);
        advanced::AdvancedParams::migrate(state);
        dual::DualParams::migrate(state);
    }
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
        true
    }
    fn reset(&mut self) {
        self.engine.reset();
        self.shared.audition.store(false, Ordering::Relaxed);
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
        self.engine
            .configure_voices(self.params.mono.value(), self.params.glide.value());
        let mts_enabled = self.params.mts_esp.value();
        self.shared
            .mts_connected
            .store(mts_enabled && self.tuning.connected(), Ordering::Relaxed);
        self.engine
            .refresh_tuning(|note, channel| self.tuning.frequency(note, channel, mts_enabled));
        let drone_note = self.params.drone_note.value() as u8;
        let drone_frequency = self.tuning.frequency(drone_note, 0, mts_enabled);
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
            // Audition is momentary and never serialized with the session.
            let audition =
                self.params.editor_state.is_open() && self.shared.audition.load(Ordering::Relaxed);
            self.engine.drone_tuned(
                self.params.drone.value() || audition,
                drone_note,
                drone_frequency,
            );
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
    const CLAP_ID: &'static str = "audio.gendy.instrument";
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
    const VST3_CLASS_ID: [u8; 16] = *b"GendyLivingWave1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}
nih_export_clap!(Gendy);
nih_export_vst3!(Gendy);
