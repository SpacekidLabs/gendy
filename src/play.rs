//! The front page: the wave, its mutation, and the sound.
use crate::{
    editor::{
        colored_card, dotted_divider, mono, segments_to_fit, status, surface, tinted_button, Page,
        BARRIERS, CHAOTIC, RANDOM,
    },
    interact::Mode,
    sound::set,
    theme::{self, t},
    visuals::{self, graph_lines},
    StartShape,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;
use std::sync::atomic::Ordering;

pub(crate) fn show(ui: &mut Ui, page: &Page, resetting: &mut bool) {
    waveform(ui, page, resetting);
    mutation(ui, page);
    wave(ui, page);
    interact(ui, page);
    walk(ui, page);
    sound(ui, page);
}
/// A picture of a shape, as points in a unit square.
pub(crate) fn picture(shape: StartShape) -> Vec<(f32, f32)> {
    match shape {
        StartShape::Sine => (0..=16)
            .map(|i| i as f32 / 16.)
            .map(|x| (x, 0.5 - 0.5 * (x * std::f32::consts::TAU).sin()))
            .collect(),
        StartShape::Triangle => vec![(0., 0.5), (0.25, 0.), (0.75, 1.), (1., 0.5)],
        StartShape::Saw => vec![(0., 1.), (0.5, 0.), (0.5, 1.), (1., 0.)],
        StartShape::Pulse => vec![
            (0., 1.),
            (0.25, 1.),
            (0.25, 0.),
            (0.65, 0.),
            (0.65, 1.),
            (1., 1.),
        ],
        StartShape::Random => [0.6, 0.15, 0.8, 0.35, 0.95, 0., 0.5]
            .iter()
            .enumerate()
            .map(|(i, y)| (i as f32 / 6., *y))
            .collect(),
        StartShape::Noise => [
            0.5, 0.1, 0.9, 0.25, 0.8, 0., 1., 0.35, 0.85, 0.15, 0.95, 0.05, 0.7, 0.2, 0.5,
        ]
        .iter()
        .enumerate()
        .map(|(i, y)| (i as f32 / 14., *y))
        .collect(),
    }
}
/// The graph remains a live snapshot of the oscillator, not a decorative waveform.
fn waveform(ui: &mut Ui, page: &Page, resetting: &mut bool) {
    let (g, p, shared) = (page.grid, page.p, page.shared);
    colored_card(ui, g.rect(20., 122., 608., 234.), t().panels.wave);
    page.title(ui, 36., 132., "01 / WAVEFORM");
    let count = shared.wave.count();
    let state = if p.freeze.value() {
        "FROZEN"
    } else if shared.voices.load(Ordering::Relaxed) > 0 {
        "EVOLVING"
    } else {
        "READY TO EVOLVE"
    };
    ui.painter().text(
        g.at(612., 139.),
        Align2::RIGHT_CENTER,
        format!("{count:02} POINTS · {state}"),
        FontId::monospace(10.),
        t().ink,
    );
    surface(ui, g.rect(34., 154., 580., 152.), 12, t().screen);
    let graph = g.rect(52., 166., 544., 128.);
    graph_lines(ui, graph, 8, 4);
    shared.wave.draw(ui, graph, p.curve.value(), t().points[0]);
    mono(ui, g.at(37., 325.), "SHAPE", 10., t().ink);
    for (i, shape) in StartShape::ALL.into_iter().enumerate() {
        let r = g.rect(78. + i as f32 * 56., 315., 50., 32.);
        let name = StartShape::variants()[shape.to_index()];
        let fill = if p.shape.value() == shape {
            t().chosen
        } else {
            t().button
        };
        let clicked = ui
            .push_id(name, |ui| {
                tinted_button(ui, r, "", fill).on_hover_text(name).clicked()
            })
            .inner;
        if clicked {
            set(page.setter, &p.shape, shape);
        }
        let inner = r.shrink2(vec2(11., 9.));
        let line = picture(shape)
            .into_iter()
            .map(|(x, y)| inner.min + vec2(x, y) * inner.size())
            .collect();
        ui.painter()
            .add(Shape::line(line, Stroke::new(1.7, t().on(fill))));
    }
    let fill = if p.reset_shape.value() {
        t().chosen
    } else {
        t().reset
    };
    let reset = tinted_button(ui, g.rect(450., 315., 79., 32.), "RESET", fill)
        .on_hover_text("Start all voices over from the shape. They evolve from there.");
    // A momentary parameter, so hosts can record it; the flag makes sure that a
    // press shorter than an audio block isn't missed.
    let down = reset.is_pointer_button_down_on();
    if down != *resetting {
        *resetting = down;
        set(page.setter, &p.reset_shape, down);
        if down {
            shared.restart.store(true, Ordering::Relaxed);
        }
    }
    page.switch(
        ui,
        g.rect(535., 315., 79., 32.),
        &p.freeze,
        "FREEZE",
        t().button,
        "Hold the waveform's current shape. Notes and envelopes keep playing.",
    );
}
fn mutation(ui: &mut Ui, page: &Page) {
    let (g, p, setter) = (page.grid, page.p, page.setter);
    colored_card(ui, g.rect(638., 122., 342., 234.), t().panels.mutation);
    page.title(ui, 654., 132., "02 / MUTATION FIELD");
    surface(ui, g.rect(652., 154., 232., 190.), 12, t().field);
    let (ink, muted) = (t().on(t().field), t().muted_on(t().field));
    let field = g.rect(667., 171., 202., 155.);
    for x in 0..=11 {
        for y in 0..=8 {
            let at = vec2(x as f32 / 11., y as f32 / 8.) * field.size();
            ui.painter().circle_filled(field.min + at, 0.65, muted);
        }
    }
    let dot = pos2(
        field.left() + p.time.value() * field.width(),
        field.bottom() - p.amplitude.value() * field.height(),
    );
    ui.painter()
        .vline(dot.x, field.y_range(), Stroke::new(0.7, muted));
    ui.painter()
        .hline(field.x_range(), dot.y, Stroke::new(0.7, muted));
    ui.painter()
        .circle_stroke(dot, 13., Stroke::new(1.2, muted));
    ui.painter().circle_filled(dot, 6.5, t().points[1]);
    ui.painter()
        .circle_stroke(dot, 6.5, Stroke::new(1.7, t().ring()));
    let response = ui.interact(field, ui.id().with("field"), Sense::click_and_drag());
    if response.drag_started() {
        setter.begin_set_parameter(&p.time);
        setter.begin_set_parameter(&p.amplitude);
    }
    if response.dragged() || response.drag_stopped() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let time = ((pos.x - field.left()) / field.width()).clamp(0., 1.);
            let amplitude = ((field.bottom() - pos.y) / field.height()).clamp(0., 1.);
            if response.clicked() {
                set(setter, &p.time, time);
                set(setter, &p.amplitude, amplitude);
            } else {
                setter.set_parameter(&p.time, time);
                setter.set_parameter(&p.amplitude, amplitude);
            }
        }
    }
    if response.drag_stopped() {
        setter.end_set_parameter(&p.time);
        setter.end_set_parameter(&p.amplitude);
    }
    response.on_hover_cursor(CursorIcon::Crosshair).on_hover_text(
        "Horizontal: time drift. Vertical: amplitude drift.\nLower left is stable; upper right is volatile.",
    );
    // Which way each axis goes, on the field itself.
    let small = FontId::monospace(8.);
    ui.painter().text(
        g.at(666., 163.),
        Align2::LEFT_CENTER,
        "↑ AMP",
        small.clone(),
        ink,
    );
    ui.painter().text(
        g.at(870., 334.5),
        Align2::RIGHT_CENTER,
        "TIME →",
        small,
        ink,
    );
    for (label, value, y) in [
        ("TIME", p.time.value(), 200.),
        ("AMPLITUDE", p.amplitude.value(), 262.),
    ] {
        ui.painter().text(
            g.at(931., y),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.),
            t().ink,
        );
        // The same box as under the knobs.
        let r = g.rect(896., y + 11., 70., 25.);
        theme::value_box(ui.painter(), r, t().value, t().value_line);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{:.0}%", value * 100.),
            FontId::monospace(11.),
            t().on(t().value),
        );
    }
}
fn wave(ui: &mut Ui, page: &Page) {
    let p = page.p;
    colored_card(ui, page.grid.rect(20., 366., 290., 146.), t().panels.points);
    page.title(ui, 36., 376., "03 / WAVE");
    page.knob(
        ui,
        &p.points,
        (71., 431.),
        "Points",
        t().arcs[0],
        "Number of breakpoints in each waveform cycle.",
    );
    page.knob(
        ui,
        &p.curve,
        (165., 431.),
        "Roundness",
        t().arcs[0],
        "Blend straight segments into smooth curves.",
    );
    page.knob(
        ui,
        &p.rate,
        (259., 431.),
        "Evolution",
        t().arcs[0],
        "Speed of the random walk per oscillator cycle.",
    );
}
/// Mode, name on the button, and what it does.
const MODES: [(Mode, &str, &str); 7] = [
    (
        Mode::Fm,
        "FM",
        "Frequency modulation: oscillator 2 moves the pitch.",
    ),
    (
        Mode::Pm,
        "PM",
        "Phase modulation: oscillator 2 moves the place in the wave.",
    ),
    (
        Mode::PhaseDistortion,
        "PD",
        "Phase distortion: oscillator 2 bends the cycle.",
    ),
    (
        Mode::Ring,
        "Ring",
        "Ring modulation: the two waves multiplied.",
    ),
    (
        Mode::Sync,
        "Sync",
        "Hard sync: oscillator 2 holds the note and restarts oscillator 1, which runs faster.",
    ),
    (
        Mode::Cross,
        "Cross",
        "Cross modulation: both oscillators move each other.",
    ),
    (
        Mode::Shared,
        "Shared",
        "Shared points: oscillator 2 pushes the points of the wave around, once per cycle.",
    ),
];
fn interact(ui: &mut Ui, page: &Page) {
    let (g, d) = (page.grid, &page.p.interact);
    colored_card(ui, g.rect(320., 366., 402., 146.), t().panels.interact);
    page.title(ui, 336., 376., "04 / INTERACT");
    page.knob(
        ui,
        &d.amount,
        (376., 431.),
        "Interact",
        t().arcs[0],
        "How much a second oscillator bends this one, from a hint to extreme. At 0% it doesn't run.",
    );
    let on = d.amount.value() > 0.;
    let label = if on { "OSC 2 ON" } else { "OSC 2 OFF" };
    status(ui, g.at(706., 383.), label, on);
    // Oscillator 2's live wave, in grey while it doesn't run.
    let graph = screen(ui, g.rect(428., 397., 280., 66.));
    graph_lines(ui, graph, 8, 2);
    let colour = if on { t().points[1] } else { t().idle };
    let curve = d.curve.value();
    page.shared.wave_two.draw(ui, graph, curve, colour);
    let now = d.mode.value();
    let now = MODES.iter().position(|m| m.0 == now).unwrap_or(0);
    let names = MODES.map(|(_, name, hint)| (name, hint));
    if let Some(i) = segments_to_fit(ui, g.rect(428., 469., 280., 31.), &names, now) {
        set(page.setter, &d.mode, MODES[i].0);
    }
}
fn walk(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(732., 366., 248., 146.), t().panels.walk);
    page.title(ui, 748., 376., "05 / WALK");
    page.choices(ui, g.rect(742., 397., 228., 31.), &p.distribution, &RANDOM);
    page.choices(ui, g.rect(742., 434., 228., 31.), &p.distribution, &CHAOTIC);
    page.choices(ui, g.rect(742., 471., 228., 31.), &p.barriers, &BARRIERS);
}
/// A small screen, and the part of it to draw on.
fn screen(ui: &Ui, r: Rect) -> Rect {
    surface(ui, r, 10, t().screen);
    r.shrink2(vec2(12., 10.))
}
/// The envelope, the tone and the output, each with a picture of what its knobs do.
fn sound(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(20., 522., 960., 138.), t().panels.sound);
    page.title(ui, 36., 532., "06 / SOUND");
    for x in [429., 657.] {
        let (top, bottom) = (g.at(0., 542.).y, g.at(0., 644.).y);
        dotted_divider(ui, g.at(x, 0.).x, top, bottom, t().muted);
    }
    let [note, filter, stage] = [34., 443., 671.].map(|x| screen(ui, g.rect(x, 554., 116., 92.)));
    graph_lines(ui, note, 4, 2);
    visuals::envelope(ui, note, p);
    graph_lines(ui, filter, 4, 2);
    visuals::tone(ui, filter, p.tone.value());
    page.shared.stage.draw(ui, stage, p.width.value());

    let glide = if p.mono.value() {
        t().arcs[0]
    } else {
        t().idle
    };
    let y = 574.;
    page.knob(
        ui,
        &p.attack,
        (199., y),
        "Attack",
        t().arcs[0],
        "Time for a note to bloom.",
    );
    page.knob(
        ui,
        &p.release,
        (287., y),
        "Release",
        t().arcs[0],
        "Time for a note to fade by 60 dB.",
    );
    page.knob(ui, &p.glide, (375., y), "Glide", glide, "Mono portamento: 0–2000 ms, linear in pitch. Also glides drone pitch changes in Mono mode.");
    page.knob(
        ui,
        &p.tone,
        (607., y),
        "Tone",
        t().arcs[1],
        "Two-pole low-pass filter cutoff.",
    );
    page.knob(
        ui,
        &p.width,
        (835., y),
        "Width",
        t().arcs[1],
        "Stereo spread of the voices. The dry drone stays centered.",
    );
    page.knob(
        ui,
        &p.gain,
        (925., y),
        "Output",
        t().arcs[2],
        "Final level, before a soft saturation stage.",
    );
}
