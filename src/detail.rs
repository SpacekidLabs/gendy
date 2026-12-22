//! The second page: both walks, the second oscillator, and what the keyboard does.
//! Layout D from the 2026-12-14 NAPKIN round "GENDY · detail", tidied in "GENDY · polish".
use crate::editor::{
    colored_card, dotted_divider, status, surface, Page, BG, BLUE, CHAOTIC, CORAL, GRID, INK,
    LILAC, MINT, PANEL, PINK, RANDOM, YELLOW,
};
use gendy_dsp::{preview, Walk};
use nih_plug_egui::egui::*;

const SMOOTHNESS: &str = "How much a point keeps moving the way it went. At 0% every step is new.";
const RANGE: &str =
    "How far a point may go from where its starting shape put it. At 100% it may go anywhere.";

pub(crate) fn show(ui: &mut Ui, page: &Page) {
    walk(ui, page);
    two(ui, page);
    bottom(ui, page);
}
/// Column centres of one grid shared by the panels.
fn col(i: usize) -> f32 {
    80. + i as f32 * 120.
}
/// How both oscillators' points move: their two walk knobs and both walks in one picture.
fn walk(ui: &mut Ui, page: &Page) {
    let (g, p, d) = (page.grid, page.p, &page.p.interact);
    colored_card(ui, g.rect(20., 122., 960., 182.), BLUE);
    page.title(ui, 38., 134., "01 / WALK");
    dotted_divider(ui, g.at(260., 0.).x, g.at(0., 160.).y, g.at(0., 290.).y);
    // Each oscillator's colour, as on its knobs and in the picture.
    for (label, x, colour) in [("OSC 1", 147., MINT), ("OSC 2", 387., CORAL)] {
        let text = ui.painter().text(
            g.at(x, 165.),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.),
            INK,
        );
        let at = pos2(text.left() - 10., text.center().y);
        ui.painter().circle_filled(at, 4.2, colour);
        ui.painter().circle_stroke(at, 4.2, Stroke::new(1.2, INK));
    }
    page.knob(
        ui,
        &p.smoothness,
        (col(0), 215.),
        "Smoothness",
        MINT,
        SMOOTHNESS,
    );
    page.knob(ui, &p.range, (col(1), 215.), "Range", MINT, RANGE);
    page.knob(
        ui,
        &d.smoothness,
        (col(2), 215.),
        "Smoothness",
        CORAL,
        SMOOTHNESS,
    );
    page.knob(ui, &d.range, (col(3), 215.), "Range", CORAL, RANGE);
    let r = g.rect(508., 136., 458., 154.);
    surface(ui, r, 12, BG);
    let plot = r.shrink2(vec2(16., 12.));
    let y = |height: f32| plot.center().y - height * plot.height() * 0.46;
    ui.painter()
        .hline(plot.x_range(), y(0.), Stroke::new(0.7, GRID));
    // Oscillator 2 under oscillator 1.
    for (smoothness, range, colour) in [
        (d.smoothness.value(), d.range.value(), CORAL),
        (p.smoothness.value(), p.range.value(), MINT),
    ] {
        let path: Vec<Pos2> = preview(Walk { smoothness, range }, p.barriers.value().dsp())
            .enumerate()
            .map(|(i, height)| pos2(plot.left() + i as f32 / 179. * plot.width(), y(height)))
            .collect();
        ui.painter()
            .add(Shape::line(path.clone(), Stroke::new(6., colour)));
        ui.painter().add(Shape::line(path, Stroke::new(1.6, INK)));
    }
}
fn two(ui: &mut Ui, page: &Page) {
    let (g, d) = (page.grid, &page.p.interact);
    colored_card(ui, g.rect(20., 314., 960., 166.), PINK);
    page.title(ui, 38., 326., "02 / OSCILLATOR TWO");
    let on = d.amount.value() > 0.;
    let label = if on { "OSC 2 ON" } else { "OSC 2 OFF" };
    status(ui, g.at(964., 333.), label, on);
    let hint = "Oscillator 2 evolves on its own. It sounds when Interact is above 0%.";
    let k = |i: usize| (col(i), 393.);
    page.knob(ui, &d.amplitude, k(0), "Amplitude", CORAL, hint);
    page.knob(ui, &d.time, k(1), "Time", CORAL, hint);
    page.knob(ui, &d.rate, k(2), "Evolution", CORAL, hint);
    page.knob(ui, &d.points, k(3), "Points", CORAL, hint);
    page.knob(ui, &d.curve, k(4), "Roundness", CORAL, hint);
    // Both groups set the same parameter. Three columns, 5 apart, as `choices` puts them.
    let w = (338. - 2. * 5.) / 3.;
    page.choices(ui, g.rect(628., 363., 338., 34.), &d.distribution, &RANDOM);
    page.choices(
        ui,
        g.rect(628., 405., 2. * w + 5., 34.),
        &d.distribution,
        &CHAOTIC,
    );
    page.switch(
        ui,
        g.rect(966. - w, 405., w, 34.),
        &d.freeze,
        "FREEZE",
        BG,
        "Hold oscillator 2's current shape.",
    );
}
/// What the keyboard does, and what repeats from note to note.
fn bottom(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    let (y, h) = (490., 170.);
    let ky = y + 79.;
    colored_card(ui, g.rect(20., y, 475., h), YELLOW);
    page.title(ui, 38., y + 12., "03 / PLAYING");
    let c = |i: usize| (80. + i as f32 * 112., ky);
    page.knob(
        ui,
        &p.wheel_mutation,
        c(0),
        "Wheel",
        MINT,
        "How far the mod wheel takes amplitude and time drift towards their maximum.",
    );
    page.knob(
        ui,
        &p.velocity_mutation,
        c(1),
        "Velocity",
        MINT,
        "Harder notes walk further, soft ones less. At 0%, velocity only sets the level.",
    );
    page.knob(
        ui,
        &p.velocity_squeeze,
        c(2),
        "Squeeze",
        MINT,
        "Softer notes are squeezed into a narrower band: another tone at about the same level. Full velocity never is.",
    );
    page.knob(
        ui,
        &p.bend_range,
        c(3),
        "Bend",
        CORAL,
        "Pitch bend range in semitones, up and down.",
    );
    colored_card(ui, g.rect(505., y, 475., h), LILAC);
    page.title(ui, 523., y + 12., "04 / REPEATABILITY");
    page.knob(
        ui,
        &p.seed,
        (575., ky),
        "Seed",
        MINT,
        "What the walks start from, applied at the next cycle. For both oscillators.",
    );
    page.switch(
        ui,
        g.rect(652., ky - 38., 314., 34.),
        &p.retrigger,
        "RESTART ON EACH NOTE",
        PANEL,
        "Every note starts over from the shape and repeats the same walk. Legato notes go on. For both oscillators.",
    );
    page.switch(
        ui,
        g.rect(652., ky + 4., 314., 34.),
        &p.even,
        "EVEN ACROSS PITCH",
        PANEL,
        "Low notes change as fast as high ones, instead of once per cycle. For both oscillators.",
    );
}
