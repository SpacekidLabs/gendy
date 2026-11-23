//! Secondary pages share the Play view's controls and visual language.
use crate::{
    acoustic::{set, AcousticParams},
    advanced::{PitchParams, SynthesisParams},
    dual::{Mode, Routing},
    editor::{button, card, knob, mono, text, CORAL, INK, LINE, MINT, MUTED},
    GendyParams, Probability,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

#[derive(Default)]
pub struct EditorView {
    pub advanced: bool,
    pub dual: bool,
    section: usize,
    acoustic_page: usize,
    stochastic_page: [usize; 2],
    dual_page: usize,
}
fn rect(origin: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(origin + vec2(x, y), vec2(w, h))
}
fn chip(ui: &mut Ui, r: Rect, label: &str, active: bool) -> bool {
    button(ui, r, label, active).clicked()
}
fn switch(ui: &mut Ui, r: Rect, setter: &ParamSetter, p: &BoolParam, label: &str, hint: &str) {
    ui.push_id(p.name(), |ui| {
        if button(ui, r, label, p.value())
            .on_hover_text(hint)
            .clicked()
        {
            set(setter, p, !p.value());
        }
    });
}
fn choices<E: Enum + Copy + PartialEq + 'static>(
    ui: &mut Ui,
    r: Rect,
    setter: &ParamSetter,
    p: &EnumParam<E>,
    values: &[(E, &str)],
) {
    ui.push_id(p.name(), |ui| {
        let w = (r.width() - 6. * (values.len() - 1) as f32) / values.len() as f32;
        for (i, (value, label)) in values.iter().enumerate() {
            if chip(
                ui,
                rect(r.min, i as f32 * (w + 6.), 0., w, r.height()),
                label,
                p.value() == *value,
            ) {
                set(setter, p, *value);
            }
        }
    });
}
fn probability(ui: &mut Ui, r: Rect, setter: &ParamSetter, p: &EnumParam<Probability>) {
    choices(
        ui,
        r,
        setter,
        p,
        &[
            (Probability::Uniform, "Uniform"),
            (Probability::Gaussian, "Gaussian"),
            (Probability::Cauchy, "Cauchy"),
        ],
    );
}
fn surface(ui: &mut Ui, r: Rect, id: &str, title: &str, f: impl FnOnce(&mut Ui, Rect)) {
    card(ui, r);
    mono(ui, r.min + vec2(18., 16.), title, 10., MUTED);
    ui.push_id(id, |ui| {
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| f(ui, r));
    });
}
#[allow(clippy::too_many_arguments)]
fn dial<P: Param>(
    ui: &mut Ui,
    r: Rect,
    setter: &ParamSetter,
    p: &P,
    i: usize,
    count: usize,
    label: &str,
    color: Color32,
    hint: &str,
) {
    let center = r.min + vec2(r.width() * (i as f32 + 0.5) / count as f32, 89.);
    knob(ui, setter, p, center, label, color, hint);
}
fn tabs(ui: &mut Ui, origin: Pos2, selected: &mut usize, entries: &[(&str, f32)]) {
    let mut x = 0.;
    for (i, (label, w)) in entries.iter().enumerate() {
        if chip(ui, rect(origin, x, 0., *w, 26.), label, *selected == i) {
            *selected = i;
        }
        x += w + 8.;
    }
}
impl EditorView {
    pub fn show(&mut self, ui: &mut Ui, p: &GendyParams, setter: &ParamSetter) {
        let o = ui.max_rect().min;
        let width = ui.max_rect().width();
        if self.dual {
            tabs(
                ui,
                o,
                &mut self.dual_page,
                &[("CROSS-MODULATION", 166.), ("OSCILLATORS", 132.)],
            );
            switch(ui,rect(o,width-166.,0.,166.,26.),setter,&p.dual.enabled,"DUAL OSCILLATORS","Enable both oscillators and the cross-modulation path. Off preserves the original engine.");
            self.dual_page(ui, p, setter, o, width);
        } else {
            tabs(
                ui,
                o,
                &mut self.section,
                &[
                    ("ACOUSTIC", 112.),
                    ("PITCH ENVELOPE", 148.),
                    ("OSC 1 / STOCHASTIC", 178.),
                    ("OSC 2 / STOCHASTIC", 178.),
                ],
            );
            match self.section {
                0 => self.acoustic(ui, &p.acoustic, setter, o, width),
                1 => pitch(ui, &p.advanced.pitch, setter, o, width),
                n => {
                    let index = usize::from(n != 2);
                    let s = if index == 0 {
                        &p.advanced.synthesis
                    } else {
                        &p.dual.second_synthesis
                    };
                    ui.push_id(index, |ui| {
                        stochastic(
                            ui,
                            s,
                            setter,
                            o,
                            width,
                            &mut self.stochastic_page[index],
                            index == 1 && !p.dual.enabled.value(),
                        )
                    });
                }
            }
        }
    }
    fn acoustic(&mut self, ui: &mut Ui, p: &AcousticParams, setter: &ParamSetter, o: Pos2, w: f32) {
        tabs(
            ui,
            o + vec2(0., 36.),
            &mut self.acoustic_page,
            &[
                ("BODY / IMPACT", 132.),
                ("TOUCH / TEXTURE", 152.),
                ("MOTION / KEYS", 136.),
            ],
        );
        if chip(
            ui,
            rect(o, w - 358., 36., 134., 26.),
            if p.enabled.value() {
                "ACOUSTIC ON"
            } else {
                "ACOUSTIC OFF"
            },
            p.enabled.value(),
        ) {
            p.toggle_enabled(setter);
        }
        if button(ui, rect(o, w - 216., 36., 128., 26.), "SUBTLE BLEND", false)
            .on_hover_text("Apply a little of every acoustic layer.")
            .clicked()
        {
            p.subtle_blend(setter);
        }
        if chip(ui, rect(o, w - 80., 36., 80., 26.), "RESET", false) {
            p.reset(setter);
        }
        let a = rect(o, 0., 76., w, 164.);
        let b = rect(o, 0., 252., w, 164.);
        match self.acoustic_page {
            0 => {
                surface(ui, a, "body", "01 / INSTRUMENT BODY", |ui, r| {
                    dial(
                        ui,
                        r,
                        setter,
                        &p.body,
                        0,
                        5,
                        "Body mix",
                        MINT,
                        "Six resonances add an acoustic body. Zero bypasses.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.size,
                        1,
                        5,
                        "Body size",
                        MINT,
                        "Larger bodies place resonances lower.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.body_damping,
                        2,
                        5,
                        "Body damping",
                        MINT,
                        "Shorten resonance tails.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.damping,
                        3,
                        5,
                        "Spectral decay",
                        MINT,
                        "Darken the source over each note.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.color,
                        4,
                        5,
                        "Box tone",
                        MINT,
                        "Gentle irregular EQ adds coloration.",
                    );
                });
                surface(ui, b, "impact", "02 / ENVELOPE & IMPACT", |ui, r| {
                    switch(ui,rect(r.min,w-186.,10.,168.,25.),setter,&p.envelope,"DECAY / SUSTAIN","Enable decay after the original Attack. Off retains the original amplitude envelope.");
                    dial(
                        ui,
                        r,
                        setter,
                        &p.decay,
                        0,
                        4,
                        "Decay",
                        CORAL,
                        "Time to settle from the peak to Sustain.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.sustain,
                        1,
                        4,
                        "Sustain",
                        CORAL,
                        "Held note level; zero makes notes percussive.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.strike,
                        2,
                        4,
                        "Strike",
                        CORAL,
                        "Short pitched impact at note onset.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.drive,
                        3,
                        4,
                        "Transient drive",
                        CORAL,
                        "Saturation confined to the initial transient.",
                    );
                });
            }
            1 => {
                surface(ui, a, "touch", "01 / PLAYING DYNAMICS", |ui, r| {
                    dial(
                        ui,
                        r,
                        setter,
                        &p.velocity_tone,
                        0,
                        4,
                        "Brightness",
                        MINT,
                        "How strongly velocity controls brightness.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.velocity_strike,
                        1,
                        4,
                        "Strike response",
                        MINT,
                        "Harder playing adds a stronger pitched impact.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.velocity_mutation,
                        2,
                        4,
                        "Mutation",
                        MINT,
                        "Harder playing increases amplitude and time variation.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.articulation,
                        3,
                        4,
                        "Legato texture",
                        MINT,
                        "Short noise puff on overlapping mono notes.",
                    );
                });
                surface(ui, b, "texture", "02 / TRANSIENT TEXTURE", |ui, r| {
                    dial(
                        ui,
                        r,
                        setter,
                        &p.noise,
                        0,
                        4,
                        "Noise",
                        CORAL,
                        "Three filtered puffs at each note onset.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.noise_color,
                        1,
                        4,
                        "Brightness",
                        CORAL,
                        "From a soft puff to a bright scrape.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.noise_timing,
                        2,
                        4,
                        "Timing",
                        CORAL,
                        "Negative: noise before the pitched onset. Positive: noise after it.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.noise_variation,
                        3,
                        4,
                        "Variation",
                        CORAL,
                        "Per-hit differences in level, spacing and decay.",
                    );
                });
            }
            _ => {
                surface(ui, a, "motion", "01 / SLOW MOVEMENT", |ui, r| {
                    dial(
                        ui,
                        r,
                        setter,
                        &p.drift_pitch,
                        0,
                        4,
                        "Pitch drift",
                        MINT,
                        "Smooth per-voice pitch movement in cents.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.drift_tone,
                        1,
                        4,
                        "Tone drift",
                        MINT,
                        "Slow brightness movement.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.drift_curve,
                        2,
                        4,
                        "Roundness drift",
                        MINT,
                        "Slow movement of waveform interpolation.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.drift_rate,
                        3,
                        4,
                        "Drift rate",
                        MINT,
                        "Speed of smooth random movement.",
                    );
                });
                surface(ui, b, "keys", "02 / KEY IDENTITY & TRACKING", |ui, r| {
                    switch(ui,rect(r.min,w-220.,10.,202.,25.),setter,&p.time_evolution,"PITCH-INDEPENDENT WALK","Compensate random-walk step size for pitch, keeping variation per second comparable across registers.");
                    dial(
                        ui,
                        r,
                        setter,
                        &p.key_tone,
                        0,
                        5,
                        "Brightness",
                        CORAL,
                        "Brightness follows actual tuned frequency.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.key_level,
                        1,
                        5,
                        "Level",
                        CORAL,
                        "Positive softens high notes; negative softens low notes.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.key_decay,
                        2,
                        5,
                        "Decay",
                        CORAL,
                        "Shorten decay and release at higher frequencies.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.key_timbre,
                        3,
                        5,
                        "Timbre",
                        CORAL,
                        "A stable note-seeded brightness and Roundness identity.",
                    );
                    dial(
                        ui,
                        r,
                        setter,
                        &p.key_detune,
                        4,
                        5,
                        "Detune",
                        CORAL,
                        "Optional stable cents offsets; zero preserves tuning targets.",
                    );
                });
            }
        }
    }
    fn dual_page(&self, ui: &mut Ui, p: &GendyParams, setter: &ParamSetter, o: Pos2, w: f32) {
        let d = &p.dual;
        mono(
            ui,
            o + vec2(2., 44.),
            if self.dual_page == 0 {
                "TWO LIVING WAVEFORMS / ONE-WAY INTERACTION"
            } else {
                "INDEPENDENT VOICES / SHARED MICROTUNING & GLIDE"
            },
            10.,
            MUTED,
        );
        if chip(ui, rect(o, w - 104., 36., 104., 26.), "RESET DUAL", false) {
            d.reset(setter);
        }
        let a = rect(o, 0., 76., w, 164.);
        let b = rect(o, 0., 252., w, 164.);
        if self.dual_page == 0 {
            surface(ui, a, "modulation", "01 / CROSS-MODULATION", |ui, r| {
                choices(
                    ui,
                    rect(r.min, w - 355., 10., 337., 25.),
                    setter,
                    &d.mode,
                    &[
                        (Mode::Fm, "FM"),
                        (Mode::Pm, "PM"),
                        (Mode::PhaseDistortion, "PHASE DISTORTION"),
                    ],
                );
                dial(ui,r,setter,&d.depth,0,4,"Depth",MINT,"FM: frequency deviation. PM: phase offset. Phase distortion: smooth phase warping.");
                dial(
                    ui,
                    r,
                    setter,
                    &d.bandwidth,
                    1,
                    4,
                    "Bandwidth",
                    MINT,
                    "Smoothed modulation low-pass, logarithmic from 0.1 Hz to 18 kHz.",
                );
                dial(ui,r,setter,&d.correlation_amplitude,2,4,"Amplitude link",CORAL,"Share stochastic amplitude drives: 0% independent, 100% common driving values.");
                dial(
                    ui,
                    r,
                    setter,
                    &d.correlation_time,
                    3,
                    4,
                    "Time link",
                    CORAL,
                    "Share stochastic duration drives without blending audio.",
                );
            });
            surface(ui, b, "routing", "02 / ROUTING & MIX", |ui, r| {
                let route = rect(r.min, 18., 54., 260., 30.);
                choices(
                    ui,
                    route,
                    setter,
                    &d.direction,
                    &[(Routing::OneToTwo, "1 > 2"), (Routing::TwoToOne, "2 > 1")],
                );
                let label = if d.direction.value() == Routing::TwoToOne {
                    "OSC 2  →  FILTER  →  OSC 1"
                } else {
                    "OSC 1  →  FILTER  →  OSC 2"
                };
                mono(ui, r.min + vec2(24., 103.), label, 10., MINT);
                text(
                    ui,
                    r.min + vec2(24., 124.),
                    "Mixer levels leave modulation active.",
                    11.,
                    MUTED,
                );
                let bank = rect(r.min, 300., 0., w - 300., 164.);
                dial(
                    ui,
                    bank,
                    setter,
                    &d.mix,
                    0,
                    4,
                    "Osc 2 mix",
                    MINT,
                    "0% hears oscillator 1 only. 100% hears oscillator 2 only.",
                );
                dial(
                    ui,
                    bank,
                    setter,
                    &d.ratio2,
                    1,
                    4,
                    "Ratio 2",
                    MINT,
                    "Oscillator 2 frequency relative to the tuned note.",
                );
                dial(
                    ui,
                    bank,
                    setter,
                    &d.level1,
                    2,
                    4,
                    "Level 1",
                    CORAL,
                    "Audible oscillator 1 level; does not mute its modulation.",
                );
                dial(
                    ui,
                    bank,
                    setter,
                    &d.level2,
                    3,
                    4,
                    "Level 2",
                    CORAL,
                    "Audible oscillator 2 level; does not mute its modulation.",
                );
            });
        } else {
            surface(ui, a, "osc1", "01 / OSCILLATOR ONE", |ui, r| {
                probability(
                    ui,
                    rect(r.min, 280., 10., 330., 25.),
                    setter,
                    &p.distribution,
                );
                switch(
                    ui,
                    rect(r.min, w - 122., 10., 104., 25.),
                    setter,
                    &d.freeze1,
                    "FREEZE 1",
                    "Hold oscillator 1's current shape.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.ratio1,
                    0,
                    8,
                    "Ratio",
                    MINT,
                    "Frequency relative to the microtuned note.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.fine1,
                    1,
                    8,
                    "Fine tune",
                    MINT,
                    "Cents offset after microtuning and glide.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.level1,
                    2,
                    8,
                    "Level",
                    MINT,
                    "Audible level only.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &p.amplitude,
                    3,
                    8,
                    "Amplitude",
                    MINT,
                    "Amplitude random-walk amount.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &p.time,
                    4,
                    8,
                    "Time",
                    MINT,
                    "Segment duration random-walk amount.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &p.rate,
                    5,
                    8,
                    "Evolution",
                    MINT,
                    "Random-walk strength per cycle.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &p.points,
                    6,
                    8,
                    "Points",
                    MINT,
                    "Number of breakpoints.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &p.curve,
                    7,
                    8,
                    "Roundness",
                    MINT,
                    "Interpolation between breakpoints.",
                );
            });
            surface(ui, b, "osc2", "02 / OSCILLATOR TWO", |ui, r| {
                probability(
                    ui,
                    rect(r.min, 280., 10., 330., 25.),
                    setter,
                    &d.distribution2,
                );
                switch(
                    ui,
                    rect(r.min, w - 122., 10., 104., 25.),
                    setter,
                    &d.freeze2,
                    "FREEZE 2",
                    "Hold oscillator 2's current shape.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.ratio2,
                    0,
                    8,
                    "Ratio",
                    CORAL,
                    "Frequency relative to the microtuned note.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.fine2,
                    1,
                    8,
                    "Fine tune",
                    CORAL,
                    "Cents offset after microtuning and glide.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.level2,
                    2,
                    8,
                    "Level",
                    CORAL,
                    "Audible level only; zero still allows modulation.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.amplitude2,
                    3,
                    8,
                    "Amplitude",
                    CORAL,
                    "Independent amplitude random-walk amount.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.time2,
                    4,
                    8,
                    "Time",
                    CORAL,
                    "Independent duration random-walk amount.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.rate2,
                    5,
                    8,
                    "Evolution",
                    CORAL,
                    "Independent random-walk strength.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.points2,
                    6,
                    8,
                    "Points",
                    CORAL,
                    "Independent breakpoint count.",
                );
                dial(
                    ui,
                    r,
                    setter,
                    &d.curve2,
                    7,
                    8,
                    "Roundness",
                    CORAL,
                    "Independent interpolation.",
                );
            });
        }
    }
}
fn pitch(ui: &mut Ui, p: &PitchParams, setter: &ParamSetter, o: Pos2, w: f32) {
    switch(
        ui,
        rect(o, 0., 36., 166., 26.),
        setter,
        &p.enabled,
        "PITCH ENVELOPE",
        "Independent pitch envelope, relative to the tuned note.",
    );
    switch(
        ui,
        rect(o, 174., 36., 186., 26.),
        setter,
        &p.retrigger_legato,
        "RETRIGGER ON LEGATO",
        "Restart on overlapping mono notes; off continues the current envelope.",
    );
    mono(
        ui,
        o + vec2(382., 44.),
        "ZERO SUSTAIN RETURNS TO THE TUNED NOTE",
        9.,
        MUTED,
    );
    if chip(ui, rect(o, w - 80., 36., 80., 26.), "RESET", false) {
        p.reset(setter);
    }
    surface(
        ui,
        rect(o, 0., 76., w, 164.),
        "pitch-shape",
        "01 / PITCH CONTOUR",
        |ui, r| {
            let graph = rect(r.min, 20., 48., 430., 82.);
            let bottom = if p.amount.value() < 0. {
                graph.top()
            } else {
                graph.bottom()
            };
            let sign = if p.amount.value() < 0. { 1. } else { -1. };
            let height = graph.height() * (p.amount.value().abs() / 48.).sqrt();
            for i in 0..=4 {
                let x = graph.left() + graph.width() * i as f32 / 4.;
                ui.painter().line_segment(
                    [pos2(x, graph.top()), pos2(x, graph.bottom())],
                    Stroke::new(0.5, LINE),
                );
            }
            ui.painter().line_segment(
                [pos2(graph.left(), bottom), pos2(graph.right(), bottom)],
                Stroke::new(1., LINE),
            );
            let a = p.attack.value();
            let d = p.decay.value();
            let release = p.release.value();
            let total = a + d + 1. + release;
            let mut points = Vec::new();
            for i in 0..=160 {
                let t = i as f32 / 160. * total;
                let value = if t < a {
                    t / a.max(0.0001)
                } else if t < a + d {
                    let t = (t - a) / d.max(0.001);
                    let shaped =
                        t + ((1. - (-5. * t).exp()) / (1. - (-5f32).exp()) - t) * p.curve.value();
                    (1. - shaped) * (1. - p.sustain.value()) + p.sustain.value()
                } else if t < a + d + 1. {
                    p.sustain.value()
                } else {
                    p.sustain.value() * (1. - (t - a - d - 1.) / release.max(0.001))
                };
                points.push(pos2(
                    graph.left() + graph.width() * t / total,
                    bottom + sign * height * value,
                ));
            }
            ui.painter().add(Shape::line(
                points.clone(),
                Stroke::new(7., Color32::from_rgba_unmultiplied(178, 244, 193, 13)),
            ));
            ui.painter()
                .add(Shape::line(points, Stroke::new(1.8, MINT)));
            let off = graph.left() + graph.width() * (a + d + 1.) / total;
            ui.painter().line_segment(
                [pos2(off, graph.top()), pos2(off, graph.bottom())],
                Stroke::new(1., CORAL),
            );
            mono(
                ui,
                r.min + vec2(20., 143.),
                "SHAPE PREVIEW · 1 s HOLD · CORAL = NOTE OFF",
                8.,
                MUTED,
            );
            let bank = rect(r.min, 474., 0., w - 474., 164.);
            dial(
                ui,
                bank,
                setter,
                &p.amount,
                0,
                3,
                "Depth",
                MINT,
                "Peak semitone offset; negative values rise back to the tuned note.",
            );
            dial(
                ui,
                bank,
                setter,
                &p.curve,
                1,
                3,
                "Decay curve",
                MINT,
                "Linear at zero, increasingly exponential toward full.",
            );
            dial(
                ui,
                bank,
                setter,
                &p.velocity,
                2,
                3,
                "Velocity",
                CORAL,
                "How strongly note velocity scales depth.",
            );
        },
    );
    surface(
        ui,
        rect(o, 0., 252., w, 164.),
        "pitch-times",
        "02 / ENVELOPE STAGES",
        |ui, r| {
            dial(
                ui,
                r,
                setter,
                &p.attack,
                0,
                4,
                "Attack",
                MINT,
                "Time to reach the peak pitch offset; zero starts at the peak.",
            );
            dial(
                ui,
                r,
                setter,
                &p.decay,
                1,
                4,
                "Decay",
                MINT,
                "Time to fall from peak to sustain.",
            );
            dial(
                ui,
                r,
                setter,
                &p.sustain,
                2,
                4,
                "Sustain",
                CORAL,
                "Fraction of depth held while the key is down. Zero returns to exact tuning.",
            );
            dial(
                ui,
                r,
                setter,
                &p.release,
                3,
                4,
                "Release",
                CORAL,
                "Time to return to tuning after note-off; amplitude release controls audibility.",
            );
        },
    );
}
fn stochastic(
    ui: &mut Ui,
    p: &SynthesisParams,
    setter: &ParamSetter,
    o: Pos2,
    w: f32,
    page: &mut usize,
    dual_off: bool,
) {
    tabs(
        ui,
        o + vec2(0., 36.),
        page,
        &[("RANDOM WALKS", 140.), ("LIMITS / BEHAVIOR", 158.)],
    );
    switch(
        ui,
        rect(o, 318., 36., 152., 26.),
        setter,
        &p.enabled,
        "STOCHASTIC ON",
        "Enable these advanced controls. Off uses the original random-walk behavior.",
    );
    switch(
        ui,
        rect(o, 478., 36., 198., 26.),
        setter,
        &p.separate_distributions,
        "SEPARATE PROBABILITY",
        "Use separate amplitude/time distributions instead of the oscillator's main Probability.",
    );
    if dual_off {
        mono(ui, o + vec2(690., 44.), "DUAL IS OFF", 9., CORAL);
    }
    if chip(ui, rect(o, w - 80., 36., 80., 26.), "RESET", false) {
        p.reset(setter);
    }
    let a = rect(o, 0., 76., w, 164.);
    let b = rect(o, 0., 252., w, 164.);
    if *page == 0 {
        for (index, r) in [a, b].into_iter().enumerate() {
            let amp = index == 0;
            let color = if amp { MINT } else { CORAL };
            surface(
                ui,
                r,
                if amp { "amp-walk" } else { "time-walk" },
                if amp {
                    "01 / AMPLITUDE WALK"
                } else {
                    "02 / TIME WALK"
                },
                |ui, r| {
                    let freeze = if amp {
                        &p.freeze_amplitude
                    } else {
                        &p.freeze_time
                    };
                    switch(
                        ui,
                        rect(r.min, w - 122., 10., 104., 25.),
                        setter,
                        freeze,
                        "HOLD WALK",
                        "Hold only this random walk; the other can keep evolving.",
                    );
                    mono(ui, r.min + vec2(22., 61.), "STEP DISTRIBUTION", 9., MUTED);
                    ui.add_enabled_ui(p.separate_distributions.value(), |ui| {
                        probability(
                            ui,
                            rect(r.min, 22., 82., 280., 27.),
                            setter,
                            if amp {
                                &p.amplitude_distribution
                            } else {
                                &p.time_distribution
                            },
                        );
                    });
                    text(
                        ui,
                        r.min + vec2(22., 124.),
                        if p.separate_distributions.value() {
                            "Independent probability for this walk."
                        } else {
                            "Following the oscillator’s Probability."
                        },
                        11.,
                        MUTED,
                    );
                    let bank = rect(r.min, 330., 0., w - 330., 164.);
                    dial(
                        ui,
                        bank,
                        setter,
                        if amp { &p.amplitude_step } else { &p.time_step },
                        0,
                        3,
                        "Step size",
                        color,
                        "Multiply the main random-walk amount.",
                    );
                    dial(
                        ui,
                        bank,
                        setter,
                        if amp { &p.amplitude_bias } else { &p.time_bias },
                        1,
                        3,
                        "Bias",
                        color,
                        "Directional preference in the random walk.",
                    );
                    dial(ui,bank,setter,if amp {&p.amplitude_inertia} else {&p.time_inertia},2,3,"Inertia",color,"Retain previous step direction; higher values make smoother, smaller movement.");
                },
            );
        }
    } else {
        surface(ui, a, "limits", "01 / BARRIERS & COUPLING", |ui, r| {
            dial(
                ui,
                r,
                setter,
                &p.amplitude_limit,
                0,
                5,
                "Amplitude limit",
                MINT,
                "Reflect breakpoint amplitude at ± this value.",
            );
            dial(
                ui,
                r,
                setter,
                &p.duration_min,
                1,
                5,
                "Time minimum",
                MINT,
                "Lower duration barrier before normalization.",
            );
            dial(
                ui,
                r,
                setter,
                &p.duration_max,
                2,
                5,
                "Time maximum",
                MINT,
                "Upper duration barrier; full cycle stays pitch-normalized.",
            );
            dial(
                ui,
                r,
                setter,
                &p.coupling,
                3,
                5,
                "A / T coupling",
                CORAL,
                "Positive: time follows amplitude steps. Negative: opposite motion.",
            );
            dial(
                ui,
                r,
                setter,
                &p.sine_pull,
                4,
                5,
                "Sine attraction",
                CORAL,
                "Pull breakpoint heights toward a sine-shaped pattern.",
            );
        });
        surface(
            ui,
            b,
            "behavior",
            "02 / EVOLUTION & REPEATABILITY",
            |ui, r| {
                let bank = rect(r.min, 0., 0., 400., 164.);
                dial(
                    ui,
                    bank,
                    setter,
                    &p.update_probability,
                    0,
                    2,
                    "Update chance",
                    MINT,
                    "Probability of mutation each cycle; zero holds the current shape.",
                );
                dial(
                    ui,
                    bank,
                    setter,
                    &p.seed,
                    1,
                    2,
                    "Random seed",
                    MINT,
                    "Deterministic seed for subsequent evolution, applied at a cycle boundary.",
                );
                switch(
                    ui,
                    rect(r.min, 434., 54., 228., 28.),
                    setter,
                    &p.time_evolution,
                    "PITCH-INDEPENDENT WALK",
                    "Keep expected random-walk variation per second comparable across registers.",
                );
                switch(ui,rect(r.min,678.,54.,w-700.,28.),setter,&p.retrigger,"RETRIGGER EACH NOTE","Restart from a sine shape and a repeatable note-seeded sequence on non-legato notes.");
                text(
                    ui,
                    r.min + vec2(434., 103.),
                    "Choose how the waveform changes over time.",
                    12.,
                    INK,
                );
                text(
                    ui,
                    r.min + vec2(434., 125.),
                    "Global Freeze holds both amplitude and time walks.",
                    11.,
                    MUTED,
                );
            },
        );
    }
}
