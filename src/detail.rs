//! The second page: both walks, the second oscillator, and what the keyboard does.
//! Four panels, each with a picture of what its knobs do: layout 3 of the 2026-12-22 NAPKIN
//! round "GENDY · detail".
use crate::{
    editor::{
        colored_card, dotted_divider, status, surface, Page, BG, BLUE, CHAOTIC, CORAL, INK, LILAC,
        MINT, PANEL, PINK, RANDOM, YELLOW,
    },
    visuals::{graph_lines, WalkPicture},
    Probability,
};
use gendy_dsp::{preview, Walk};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

const SMOOTHNESS: &str = "How much a point keeps moving the way it went. At 0% every step is new.";
const RANGE: &str =
    "How far a point may go from where its starting shape put it. At 100% it may go anywhere.";
const TWO: &str = "Oscillator 2 evolves on its own. It sounds when Interact is above 0%.";
pub(crate) const WHEEL: &str =
    "How far the mod wheel takes amplitude and time drift towards their maximum.";
pub(crate) const VELOCITY: &str =
    "Harder notes walk further, soft ones less. At 0%, velocity only sets the level.";
pub(crate) const SQUEEZE: &str = "Softer notes are squeezed into a narrower band: another tone at about the same level. Full velocity never is.";
const BEND: &str = "Pitch bend range in semitones, up and down.";

/// Both walks: oscillator 1's and oscillator 2's, each in its colour.
fn walks<'a>(page: &Page<'a>) -> [WalkPicture<'a>; 2] {
    let (p, d) = (page.p, &page.p.interact);
    [
        (&p.smoothness, &p.range, MINT),
        (&d.smoothness, &d.range, CORAL),
    ]
    .map(|(smoothness, range, colour)| WalkPicture {
        smoothness,
        range,
        colour,
    })
}
/// The random and the chaotic steps in one list.
fn steps() -> Vec<(Probability, &'static str, &'static str)> {
    RANDOM.into_iter().chain(CHAOTIC).collect()
}
fn label(ui: &Ui, at: Pos2, align: Align2, label: &str, size: f32) -> Rect {
    ui.painter()
        .text(at, align, label, FontId::monospace(size), INK)
}
/// An oscillator's colour before its name, which ends at `right`.
fn name(ui: &Ui, right: Pos2, text: &str, colour: Color32) {
    let text = label(ui, right, Align2::RIGHT_CENTER, text, 10.);
    let at = pos2(text.left() - 10., right.y);
    ui.painter().circle_filled(at, 4.2, colour);
    ui.painter().circle_stroke(at, 4.2, Stroke::new(1.2, INK));
}
fn two_is_on(page: &Page) -> bool {
    page.p.interact.amount.value() > 0.
}
fn lamp(ui: &Ui, page: &Page, right: Pos2) {
    let on = two_is_on(page);
    status(ui, right, if on { "OSC 2 ON" } else { "OSC 2 OFF" }, on);
}
/// Oscillator 2's live wave, in grey while it doesn't run.
fn wave_two(ui: &Ui, page: &Page, r: Rect) {
    surface(ui, r, 12, BG);
    let graph = r.shrink2(vec2(18., 12.));
    graph_lines(ui, graph, 8, 4);
    let colour = if two_is_on(page) { CORAL } else { PANEL };
    let curve = page.p.interact.curve.value();
    page.shared.wave_two.draw(ui, graph, curve, colour);
}
fn freeze(ui: &mut Ui, page: &Page, r: Rect) {
    let hint = "Hold oscillator 2's current shape.";
    page.switch(ui, r, &page.p.interact.freeze, "FREEZE", BG, hint);
}
/// Wheel, Velocity, Squeeze and Bend, from `x` on.
fn playing_knobs(ui: &mut Ui, page: &Page, (x, y): (f32, f32), step: f32, squeeze: Color32) {
    let p = page.p;
    let at = |i: usize| (x + i as f32 * step, y);
    page.knob(ui, &p.wheel_mutation, at(0), "Wheel", MINT, WHEEL);
    page.knob(ui, &p.velocity_mutation, at(1), "Velocity", MINT, VELOCITY);
    page.knob(ui, &p.velocity_squeeze, at(2), "Squeeze", squeeze, SQUEEZE);
    page.knob(ui, &p.bend_range, at(3), "Bend", CORAL, BEND);
}
fn repeat_controls(ui: &mut Ui, page: &Page, seed: (f32, f32), switches: [Rect; 2]) {
    let p = page.p;
    page.knob(
        ui,
        &p.seed,
        seed,
        "Seed",
        MINT,
        "What the walks start from, applied at the next cycle. For both oscillators.",
    );
    page.switch(
        ui,
        switches[0],
        &p.retrigger,
        "RESTART ON EACH NOTE",
        PANEL,
        "Every note starts over from the shape and repeats the same walk. Legato notes go on. For both oscillators.",
    );
    page.switch(
        ui,
        switches[1],
        &p.even,
        "EVEN ACROSS PITCH",
        PANEL,
        "Low notes change as fast as high ones, instead of once per cycle. For both oscillators.",
    );
}

pub(crate) fn show(ui: &mut Ui, page: &Page) {
    let (g, d) = (page.grid, &page.p.interact);
    let (left, right, top, bottom) = (20., 505., 122., 396.);
    // The pictures and the knobs sit at the same heights in all four panels.
    let (screen, knobs) = (32., 182.);
    for (x, y, card, title) in [
        (left, top, BLUE, "01 / WALK"),
        (right, top, PINK, "02 / OSCILLATOR TWO"),
        (left, bottom, YELLOW, "03 / PLAYING"),
        (right, bottom, LILAC, "04 / REPEATABILITY"),
    ] {
        colored_card(ui, g.rect(x, y, 475., 264.), card);
        page.title(ui, x + 16., y + 10., title);
    }
    for (i, walk) in walks(page).into_iter().enumerate() {
        let x = left + 14. + i as f32 * 227.5;
        name(
            ui,
            g.at(x + 214., top + 17.),
            ["OSC 1", "OSC 2"][i],
            walk.colour,
        );
        let r = g.rect(x, top + screen, 219.5, 108.);
        surface(ui, r, 12, BG);
        walk.show(ui, page, r.shrink2(vec2(12., 9.)));
        let c = walk.colour;
        let at = |k: usize| (left + 70. + (2 * i + k) as f32 * 111.7, top + knobs);
        page.knob(ui, walk.smoothness, at(0), "Smoothness", c, SMOOTHNESS);
        page.knob(ui, walk.range, at(1), "Range", c, RANGE);
    }
    let x = g.at(left + 237.5, 0.).x;
    dotted_divider(ui, x, g.at(0., top + 150.).y, g.at(0., top + 254.).y);

    lamp(ui, page, g.at(right + 459., top + 17.));
    wave_two(ui, page, g.rect(right + 14., top + screen, 262., 108.));
    // The five kinds of steps and FREEZE, two in a row.
    let cell = |i: usize| {
        g.rect(
            right + 284. + (i % 2) as f32 * 91.,
            top + screen + (i / 2) as f32 * 37.5,
            86.,
            33.,
        )
    };
    for (i, step) in steps().into_iter().enumerate() {
        page.choices(ui, cell(i), &d.distribution, &[step]);
    }
    freeze(ui, page, cell(5));
    let at = |i: usize| (right + 57. + i as f32 * 90.2, top + knobs);
    page.knob(ui, &d.amplitude, at(0), "Amplitude", CORAL, TWO);
    page.knob(ui, &d.time, at(1), "Time", CORAL, TWO);
    page.knob(ui, &d.rate, at(2), "Evolution", CORAL, TWO);
    page.knob(ui, &d.points, at(3), "Points", CORAL, TWO);
    page.knob(ui, &d.curve, at(4), "Roundness", CORAL, TWO);

    playing_picture(ui, page, g.rect(left + 14., bottom + screen, 447., 108.));
    playing_knobs(ui, page, (left + 70., bottom + knobs), 111.7, LILAC);
    notes_picture(ui, page, g.rect(right + 14., bottom + screen, 447., 108.));
    let switches = [160., 206.].map(|y| g.rect(right + 143., bottom + y, 318., 38.));
    repeat_controls(ui, page, (right + 70., bottom + knobs), switches);
}
/// From soft to hard notes: the amplitude drift and what the mod wheel adds to it, and the
/// band that Squeeze leaves. The formulas are the engine's (`Voice::mutate` and its ceiling).
fn playing_picture(ui: &Ui, page: &Page, r: Rect) {
    let p = page.p;
    surface(ui, r, 12, BG);
    let plot = Rect::from_min_max(
        r.min + vec2(16., 12.),
        pos2(r.right() - 74., r.bottom() - 22.),
    );
    graph_lines(ui, plot, 8, 2);
    let drift =
        |v: f32| p.amplitude.value() * 4f32.powf(p.velocity_mutation.value() * (2. * v - 1.));
    let lifted = |v: f32| drift(v) + (1. - drift(v)).max(0.) * p.wheel_mutation.value();
    let ceiling = |v: f32| 1. - 0.7 * p.velocity_squeeze.value() * (1. - v);
    let line = |f: &dyn Fn(f32) -> f32| -> Vec<Pos2> {
        (0..=60)
            .map(|i| i as f32 / 60.)
            .map(|v| plot.lerp_inside(vec2(v, 1. - f(v).clamp(0., 1.))))
            .collect()
    };
    let (low, high) = (line(&drift), line(&lifted));
    for (low, high) in low.windows(2).zip(high.windows(2)) {
        ui.painter().add(Shape::convex_polygon(
            vec![low[0], low[1], high[1], high[0]],
            MINT.gamma_multiply(0.35),
            Stroke::NONE,
        ));
    }
    ui.painter().add(Shape::line(low, Stroke::new(1.8, INK)));
    // Dashed, as in the legend, to tell it from the drift.
    ui.painter().extend(Shape::dashed_line(
        &line(&ceiling),
        Stroke::new(1.8, INK),
        6.,
        4.,
    ));
    let foot = |x: f32| pos2(x, r.bottom() - 11.);
    label(ui, foot(plot.left()), Align2::LEFT_CENTER, "SOFT", 8.);
    label(ui, foot(plot.right()), Align2::RIGHT_CENTER, "HARD", 8.);
    let legend = foot(plot.center().x - 66.);
    ui.painter().circle_filled(legend, 3.4, MINT);
    ui.painter()
        .circle_stroke(legend, 3.4, Stroke::new(1.1, INK));
    label(ui, legend + vec2(8., 0.), Align2::LEFT_CENTER, "DRIFT", 8.);
    let legend = foot(plot.center().x + 18.);
    ui.painter().extend(Shape::dashed_line(
        &[legend - vec2(12., 0.), legend + vec2(4., 0.)],
        Stroke::new(1.8, INK),
        6.,
        4.,
    ));
    label(
        ui,
        legend + vec2(8., 0.),
        Align2::LEFT_CENTER,
        "SQUEEZE",
        8.,
    );
    // How much of the largest bend the wheel reaches, up and down.
    let bar = Rect::from_center_size(
        pos2(r.right() - 36., plot.center().y),
        vec2(20., plot.height()),
    );
    let reach = p.bend_range.unmodulated_normalized_value() * (bar.height() - 6.);
    ui.painter().rect_filled(bar, 6, PANEL);
    ui.painter().rect_filled(
        Rect::from_center_size(bar.center(), vec2(16., reach)),
        3,
        CORAL,
    );
    ui.painter()
        .hline(bar.x_range(), bar.center().y, Stroke::new(1.5, INK));
    ui.painter()
        .rect_stroke(bar, 6, Stroke::new(1.5, INK), StrokeKind::Inside);
    label(ui, foot(bar.center().x), Align2::CENTER_CENTER, "BEND", 8.);
}
/// Three notes of the same length and the walk in each, from the seed: the same walk again or
/// on from where the last note left it, with a step per cycle or as many at every pitch.
fn notes_picture(ui: &Ui, page: &Page, r: Rect) {
    let p = page.p;
    surface(ui, r, 12, BG);
    let (again, even) = (p.retrigger.value(), p.even.value());
    let walk = Walk {
        smoothness: p.smoothness.value(),
        range: p.range.value() * 0.5,
    };
    let notes = [("C2", 14, MINT), ("C3", 28, YELLOW), ("C4", 56, CORAL)];
    let heights: Vec<f32> = preview(p.seed.value() as u32, walk, p.barriers.value().dsp())
        .take(100)
        .collect();
    let w = (r.width() - 24. - 16.) / 3.;
    let mut start = 0;
    for (i, (note, steps, colour)) in notes.into_iter().enumerate() {
        let steps = if even { 28 } else { steps };
        let colour = if again { MINT } else { colour };
        let cell = Rect::from_min_size(
            r.min + vec2(12. + i as f32 * (w + 8.), 10.),
            vec2(w, r.height() - 32.),
        );
        ui.painter().rect_filled(cell, 7, LILAC.gamma_multiply(0.3));
        ui.painter()
            .rect_stroke(cell, 7, Stroke::new(1.3, INK), StrokeKind::Inside);
        let plot = cell.shrink2(vec2(8., 8.));
        let path: Vec<Pos2> = heights[start..=start + steps]
            .iter()
            .enumerate()
            .map(|(k, height)| plot.lerp_inside(vec2(k as f32 / steps as f32, 0.5 - height * 0.46)))
            .collect();
        if !again {
            start += steps;
        }
        let first = path[0];
        ui.painter().add(Shape::line(path, Stroke::new(1.6, INK)));
        ui.painter().circle_filled(first, 3.6, colour);
        ui.painter()
            .circle_stroke(first, 3.6, Stroke::new(1.5, INK));
        let foot = pos2(cell.center().x, r.bottom() - 11.);
        label(ui, foot, Align2::CENTER_CENTER, note, 8.);
    }
}
