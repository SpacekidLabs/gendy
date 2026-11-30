//! Secondary pages share the Play view's controls and visual language.
use crate::{
    advanced::{set, SynthesisParams},
    editor::{button, card, knob, mono, text, CORAL, INK, MINT, MUTED},
    interact::Mode,
    GendyParams, Probability,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

#[derive(Default)]
pub struct EditorView {
    pub advanced: bool,
    pub interact: bool,
    pub resetting: bool,
    pub browser: crate::browser::Browser,
    section: usize,
    stochastic_page: [usize; 2],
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
            (Probability::Logistic, "Logistic"),
            (Probability::Henon, "Hénon"),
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
/// What the keyboard's wheels and velocity do.
fn playing(ui: &mut Ui, p: &GendyParams, setter: &ParamSetter, o: Pos2, w: f32) {
    surface(
        ui,
        rect(o, 0., 76., w, 164.),
        "playing",
        "01 / WHEELS & VELOCITY",
        |ui, r| {
            dial(
                ui,
                r,
                setter,
                &p.wheel_mutation,
                0,
                3,
                "Mod wheel",
                MINT,
                "How far the mod wheel takes amplitude and time drift towards their maximum.",
            );
            dial(
                ui,
                r,
                setter,
                &p.velocity_mutation,
                1,
                3,
                "Velocity",
                MINT,
                "Harder notes walk further, soft ones less. At 0%, velocity only sets the level.",
            );
            dial(
                ui,
                r,
                setter,
                &p.bend_range,
                2,
                3,
                "Bend range",
                CORAL,
                "Pitch bend range in semitones, up and down.",
            );
        },
    );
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
        if self.interact {
            interact(ui, p, setter, o, width);
        } else {
            tabs(
                ui,
                o,
                &mut self.section,
                &[
                    ("OSC 1 / STOCHASTIC", 178.),
                    ("OSC 2 / STOCHASTIC", 178.),
                    ("PLAYING", 98.),
                ],
            );
            if self.section == 2 {
                playing(ui, p, setter, o, width);
                return;
            }
            let index = self.section.min(1);
            let s = if index == 0 {
                &p.synthesis
            } else {
                &p.interact.synthesis
            };
            ui.push_id(index, |ui| {
                stochastic(
                    ui,
                    s,
                    setter,
                    o,
                    width,
                    &mut self.stochastic_page[index],
                    index == 1 && p.interact.amount.value() == 0.,
                )
            });
        }
    }
}
/// The amount and mode of the second oscillator, and its own walk.
fn interact(ui: &mut Ui, p: &GendyParams, setter: &ParamSetter, o: Pos2, w: f32) {
    let d = &p.interact;
    let a = rect(o, 0., 76., w, 164.);
    let b = rect(o, 0., 252., w, 164.);
    surface(ui, a, "interact", "01 / INTERACT", |ui, r| {
        choices(
            ui,
            rect(r.min, 330., 66., 430., 34.),
            setter,
            &d.mode,
            &[
                (Mode::Fm, "FM"),
                (Mode::Pm, "PM"),
                (Mode::PhaseDistortion, "PHASE DISTORTION"),
            ],
        );
        dial(ui,r,setter,&d.amount,0,3,"Interact",MINT,"How much a second oscillator bends this one, from a hint to extreme. At 0% it doesn't run.");
        text(
            ui,
            r.min + vec2(332., 116.),
            "Depth, speed, pitch and level of the second oscillator follow the amount.",
            11.,
            MUTED,
        );
    });
    surface(ui, b, "osc2", "02 / OSCILLATOR TWO", |ui, r| {
        probability(
            ui,
            rect(r.min, 280., 10., 400., 25.),
            setter,
            &d.distribution,
        );
        switch(
            ui,
            rect(r.min, w - 122., 10., 104., 25.),
            setter,
            &d.freeze,
            "FREEZE 2",
            "Hold oscillator 2's current shape.",
        );
        let hint = "Oscillator 2 evolves on its own.";
        dial(ui, r, setter, &d.amplitude, 0, 5, "Amplitude", CORAL, hint);
        dial(ui, r, setter, &d.time, 1, 5, "Time", CORAL, hint);
        dial(ui, r, setter, &d.rate, 2, 5, "Evolution", CORAL, hint);
        dial(ui, r, setter, &d.points, 3, 5, "Points", CORAL, hint);
        dial(ui, r, setter, &d.curve, 4, 5, "Roundness", CORAL, hint);
    });
}
fn stochastic(
    ui: &mut Ui,
    p: &SynthesisParams,
    setter: &ParamSetter,
    o: Pos2,
    w: f32,
    page: &mut usize,
    interact_off: bool,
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
    if interact_off {
        mono(ui, o + vec2(690., 44.), "INTERACT IS AT 0", 9., CORAL);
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
                "Barrier for breakpoint amplitude, at ± this value.",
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
                switch(ui,rect(r.min,678.,54.,w-700.,28.),setter,&p.retrigger,"RETRIGGER EACH NOTE","Restart from the starting shape and a repeatable note-seeded sequence on non-legato notes.");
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
