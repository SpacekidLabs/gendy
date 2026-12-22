//! The front page: the wave, its mutation, and the sound.
use crate::{
    editor::{
        colored_card, dotted_divider, mono, status, surface, tinted_button, Page, BARRIERS, BG,
        BLUE, CHAOTIC, CORAL, GREEN, GRID, INK, LILAC, MINT, MUTED, PANEL, PINK, RANDOM, YELLOW,
    },
    interact::Mode,
    sound::set,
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
fn picture(shape: StartShape) -> Vec<(f32, f32)> {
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
    colored_card(ui, g.rect(20., 122., 608., 234.), BLUE);
    page.title(ui, 36., 132., "01 / WAVEFORM");
    let count = shared.count.load(Ordering::Relaxed).clamp(3, 24) as usize;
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
        INK,
    );
    surface(ui, g.rect(34., 154., 580., 152.), 12, BG);
    let graph = g.rect(52., 166., 544., 128.);
    for i in 0..=8 {
        let x = graph.left() + i as f32 / 8. * graph.width();
        ui.painter()
            .vline(x, graph.y_range(), Stroke::new(0.7, GRID));
    }
    for i in 0..=4 {
        let y = graph.top() + i as f32 / 4. * graph.height();
        ui.painter()
            .hline(graph.x_range(), y, Stroke::new(0.7, GRID));
    }
    let nodes: Vec<Pos2> = (0..=count)
        .map(|i| {
            let x = shared.edges[i].load(Ordering::Relaxed).clamp(0., 1.);
            let y = shared.amplitudes[i % count].load(Ordering::Relaxed);
            pos2(
                graph.left() + x * graph.width(),
                graph.center().y - y * graph.height() * 0.46,
            )
        })
        .collect();
    let mut path = Vec::new();
    for segment in nodes.windows(2) {
        for j in 0..12 {
            let t = j as f32 / 12.;
            let blend = t + (t * t * (3. - 2. * t) - t) * p.curve.value();
            path.push(pos2(
                segment[0].x + (segment[1].x - segment[0].x) * t,
                segment[0].y + (segment[1].y - segment[0].y) * blend,
            ));
        }
    }
    path.push(nodes[count]);
    for stroke in [
        Stroke::new(15., Color32::from_rgb(221, 247, 212)),
        Stroke::new(6., MINT),
        Stroke::new(1.7, INK),
    ] {
        ui.painter().add(Shape::line(path.clone(), stroke));
    }
    for point in nodes {
        ui.painter().circle_filled(point, 4.5, BG);
        ui.painter().circle_stroke(point, 4.5, Stroke::new(2., INK));
    }
    mono(ui, g.at(37., 325.), "SHAPE", 10., INK);
    for (i, shape) in StartShape::ALL.into_iter().enumerate() {
        let r = g.rect(78. + i as f32 * 56., 315., 50., 32.);
        let name = StartShape::variants()[shape.to_index()];
        let fill = if p.shape.value() == shape { MINT } else { BG };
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
        ui.painter().add(Shape::line(line, Stroke::new(1.7, INK)));
    }
    let fill = if p.reset_shape.value() { MINT } else { CORAL };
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
        BG,
        "Hold the waveform's current shape. Notes and envelopes keep playing.",
    );
}
fn mutation(ui: &mut Ui, page: &Page) {
    let (g, p, setter) = (page.grid, page.p, page.setter);
    colored_card(ui, g.rect(638., 122., 342., 234.), PINK);
    page.title(ui, 654., 132., "02 / MUTATION FIELD");
    surface(
        ui,
        g.rect(652., 154., 232., 190.),
        12,
        Color32::from_rgb(254, 224, 230),
    );
    let field = g.rect(667., 171., 202., 155.);
    for x in 0..=11 {
        for y in 0..=8 {
            let at = vec2(x as f32 / 11., y as f32 / 8.) * field.size();
            ui.painter().circle_filled(field.min + at, 0.65, MUTED);
        }
    }
    let dot = pos2(
        field.left() + p.time.value() * field.width(),
        field.bottom() - p.amplitude.value() * field.height(),
    );
    ui.painter()
        .vline(dot.x, field.y_range(), Stroke::new(0.7, MUTED));
    ui.painter()
        .hline(field.x_range(), dot.y, Stroke::new(0.7, MUTED));
    ui.painter()
        .circle_filled(dot, 22., CORAL.gamma_multiply(0.38));
    ui.painter()
        .circle_stroke(dot, 13., Stroke::new(1.2, MUTED));
    ui.painter().circle_filled(dot, 6.5, CORAL);
    ui.painter().circle_stroke(dot, 6.5, Stroke::new(1.7, INK));
    let response = ui.interact(field, ui.id().with("field"), Sense::click_and_drag());
    if response.drag_started() {
        setter.begin_set_parameter(&p.time);
        setter.begin_set_parameter(&p.amplitude);
    }
    if response.dragged() || response.drag_stopped() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - field.left()) / field.width()).clamp(0., 1.);
            let a = ((field.bottom() - pos.y) / field.height()).clamp(0., 1.);
            if response.clicked() {
                set(setter, &p.time, t);
                set(setter, &p.amplitude, a);
            } else {
                setter.set_parameter(&p.time, t);
                setter.set_parameter(&p.amplitude, a);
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
        INK,
    );
    ui.painter().text(
        g.at(870., 334.5),
        Align2::RIGHT_CENTER,
        "TIME →",
        small,
        INK,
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
            INK,
        );
        // The same box as under the knobs.
        let r = g.rect(896., y + 11., 70., 25.);
        ui.painter()
            .rect_filled(r, 7, Color32::from_rgb(229, 255, 225));
        ui.painter()
            .rect_stroke(r, 7, Stroke::new(1.2, GREEN), StrokeKind::Inside);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{:.0}%", value * 100.),
            FontId::monospace(11.),
            INK,
        );
    }
}
fn wave(ui: &mut Ui, page: &Page) {
    let p = page.p;
    colored_card(ui, page.grid.rect(20., 366., 322., 146.), MINT);
    page.title(ui, 36., 376., "03 / WAVE");
    page.knob(
        ui,
        &p.points,
        (80., 431.),
        "Points",
        CORAL,
        "Number of breakpoints in each waveform cycle.",
    );
    page.knob(
        ui,
        &p.curve,
        (181., 431.),
        "Roundness",
        CORAL,
        "Blend straight segments into smooth curves.",
    );
    page.knob(
        ui,
        &p.rate,
        (282., 431.),
        "Evolution",
        CORAL,
        "Speed of the random walk per oscillator cycle.",
    );
}
fn interact(ui: &mut Ui, page: &Page) {
    let (g, d) = (page.grid, &page.p.interact);
    colored_card(ui, g.rect(352., 366., 276., 146.), LILAC);
    page.title(ui, 368., 376., "04 / INTERACT");
    page.knob(
        ui,
        &d.amount,
        (412., 431.),
        "Interact",
        CORAL,
        "How much a second oscillator bends this one, from a hint to extreme. At 0% it doesn't run.",
    );
    for (i, (mode, label)) in [
        (Mode::Fm, "FM"),
        (Mode::Pm, "PM"),
        (Mode::PhaseDistortion, "Phase distortion"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = g.rect(472., 397. + i as f32 * 37., 142., 31.);
        let fill = if d.mode.value() == mode { MINT } else { BG };
        if tinted_button(ui, r, label, fill).clicked() {
            set(page.setter, &d.mode, mode);
        }
    }
    let on = d.amount.value() > 0.;
    let label = if on { "OSC 2 ON" } else { "OSC 2 OFF" };
    status(ui, g.at(612., 383.), label, on);
}
fn walk(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(638., 366., 342., 146.), YELLOW);
    page.title(ui, 654., 376., "05 / WALK");
    for (label, y) in [("RANDOM", 412.5), ("CHAOTIC", 449.5), ("BARRIER", 486.5)] {
        ui.painter().text(
            g.at(654., y),
            Align2::LEFT_CENTER,
            label,
            FontId::monospace(10.),
            INK,
        );
    }
    page.choices(ui, g.rect(714., 397., 252., 31.), &p.distribution, &RANDOM);
    page.choices(ui, g.rect(714., 434., 252., 31.), &p.distribution, &CHAOTIC);
    page.choices(ui, g.rect(714., 471., 252., 31.), &p.barriers, &BARRIERS);
}
fn sound(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(20., 522., 960., 138.), BLUE);
    page.title(ui, 36., 532., "06 / SOUND");
    let x = |i: usize| (194. + i as f32 * 140., 574.);
    // Between the envelope, the tone and the output.
    for x in [544., 824.] {
        dotted_divider(ui, g.at(x, 0.).x, g.at(0., 542.).y, g.at(0., 644.).y);
    }
    let glide = if p.mono.value() { CORAL } else { PANEL };
    page.knob(
        ui,
        &p.attack,
        x(0),
        "Attack",
        CORAL,
        "Time for a note to bloom.",
    );
    page.knob(
        ui,
        &p.release,
        x(1),
        "Release",
        CORAL,
        "Time for a note to fade by 60 dB.",
    );
    page.knob(ui, &p.glide, x(2), "Glide", glide, "Mono portamento: 0–2000 ms, linear in pitch. Also glides drone pitch changes in Mono mode.");
    page.knob(
        ui,
        &p.tone,
        x(3),
        "Tone",
        MINT,
        "Two-pole low-pass filter cutoff.",
    );
    page.knob(
        ui,
        &p.width,
        x(4),
        "Width",
        MINT,
        "Stereo spread of the voices. The dry drone stays centered.",
    );
    page.knob(
        ui,
        &p.gain,
        x(5),
        "Output",
        YELLOW,
        "Final level, before a soft saturation stage.",
    );
}
