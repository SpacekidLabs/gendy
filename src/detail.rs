//! The second page: both walks, the second oscillator, and what the keyboard does.
use crate::{
    editor::{
        colored_card, mono, surface, text, Page, BG, CHAOTIC, CORAL, GRID, INK, LILAC, MINT, PANEL,
        PINK, RANDOM, YELLOW,
    },
    interact::Mode,
};
use gendy_dsp::{preview, Walk};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

const SMOOTHNESS: &str = "How much a point keeps moving the way it went. At 0% every step is new.";
const RANGE: &str =
    "How far a point may go from where its starting shape put it. At 100% it may go anywhere.";

pub(crate) fn show(ui: &mut Ui, page: &Page) {
    one(ui, page);
    two(ui, page);
    playing(ui, page);
    repeatability(ui, page);
}
fn one(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(20., 122., 960., 180.), MINT);
    page.title(ui, 38., 134., "01 / OSCILLATOR ONE");
    for (i, line) in [
        "How its points walk.",
        "Drift, evolution, points,",
        "roundness and drive are on Play.",
    ]
    .into_iter()
    .enumerate()
    {
        text(ui, g.at(38., 162. + i as f32 * 18.), line, 12., INK);
    }
    page.knob(
        ui,
        &p.smoothness,
        (282., 194.),
        "Smoothness",
        MINT,
        SMOOTHNESS,
    );
    page.knob(ui, &p.range, (394., 194.), "Range", MINT, RANGE);
    mono(ui, g.at(468., 136.), "HOW A POINT WALKS", 10., INK);
    surface(ui, g.rect(466., 154., 496., 132.), 12, BG);
    let plot = g.rect(482., 166., 464., 108.);
    let y = |height: f32| plot.center().y - height * plot.height() * 0.46;
    ui.painter()
        .hline(plot.x_range(), y(0.), Stroke::new(0.7, GRID));
    let walk = Walk {
        smoothness: p.smoothness.value(),
        range: p.range.value(),
    };
    let reach = walk.reach().min(1.);
    for limit in [-reach, reach] {
        let mut x = plot.left();
        while x < plot.right() {
            ui.painter()
                .hline(x..=(x + 4.), y(limit), Stroke::new(1., INK));
            x += 8.;
        }
    }
    let path: Vec<Pos2> = preview(walk, p.barriers.value().dsp())
        .enumerate()
        .map(|(i, height)| pos2(plot.left() + i as f32 / 179. * plot.width(), y(height)))
        .collect();
    ui.painter()
        .add(Shape::line(path.clone(), Stroke::new(6., MINT)));
    ui.painter().add(Shape::line(path, Stroke::new(1.6, INK)));
}
fn two(ui: &mut Ui, page: &Page) {
    let (g, d) = (page.grid, &page.p.interact);
    colored_card(ui, g.rect(20., 312., 960., 188.), PINK);
    page.title(ui, 38., 324., "02 / OSCILLATOR TWO");
    let status = if d.amount.value() > 0. {
        let mode = Mode::variants()[d.mode.value().to_index()].to_uppercase();
        format!("INTERACT {:.0}% · {mode}", d.amount.value() * 100.)
    } else {
        "OFF: INTERACT IS AT 0%".to_owned()
    };
    mono(ui, g.at(206., 326.), status, 10., INK);
    // Both groups set the same parameter, at the same width per button.
    page.choices(ui, g.rect(448., 322., 250., 30.), &d.distribution, &RANDOM);
    page.choices(ui, g.rect(703., 322., 165., 30.), &d.distribution, &CHAOTIC);
    page.switch(
        ui,
        g.rect(878., 322., 84., 30.),
        &d.freeze,
        "FREEZE 2",
        BG,
        "Hold oscillator 2's current shape.",
    );
    let x = |i: usize| (92. + i as f32 * 136., 409.);
    let hint = "Oscillator 2 evolves on its own.";
    page.knob(ui, &d.amplitude, x(0), "Amplitude", CORAL, hint);
    page.knob(ui, &d.time, x(1), "Time", CORAL, hint);
    page.knob(ui, &d.rate, x(2), "Evolution", CORAL, hint);
    page.knob(ui, &d.points, x(3), "Points", CORAL, hint);
    page.knob(ui, &d.curve, x(4), "Roundness", CORAL, hint);
    page.knob(ui, &d.smoothness, x(5), "Smoothness", MINT, SMOOTHNESS);
    page.knob(ui, &d.range, x(6), "Range", MINT, RANGE);
}
/// What the keyboard's wheels and velocity do.
fn playing(ui: &mut Ui, page: &Page) {
    let p = page.p;
    colored_card(ui, page.grid.rect(20., 510., 460., 150.), YELLOW);
    page.title(ui, 38., 522., "03 / PLAYING");
    page.knob(
        ui,
        &p.wheel_mutation,
        (77., 579.),
        "Wheel mutation",
        MINT,
        "How far the mod wheel takes amplitude and time drift towards their maximum.",
    );
    page.knob(
        ui,
        &p.velocity_mutation,
        (192., 579.),
        "Velocity mutation",
        MINT,
        "Harder notes walk further, soft ones less. At 0%, velocity only sets the level.",
    );
    page.knob(
        ui,
        &p.velocity_squeeze,
        (308., 579.),
        "Velocity squeeze",
        MINT,
        "Softer notes are squeezed into a narrower band: another tone at about the same level. Full velocity never is.",
    );
    page.knob(
        ui,
        &p.bend_range,
        (423., 579.),
        "Bend range",
        CORAL,
        "Pitch bend range in semitones, up and down.",
    );
}
fn repeatability(ui: &mut Ui, page: &Page) {
    let (g, p) = (page.grid, page.p);
    colored_card(ui, g.rect(490., 510., 490., 150.), LILAC);
    page.title(ui, 508., 522., "04 / REPEATABILITY");
    page.knob(
        ui,
        &p.seed,
        (563., 579.),
        "Seed",
        MINT,
        "What the walks start from, applied at the next cycle.",
    );
    page.switch(
        ui,
        g.rect(638., 548., 324., 34.),
        &p.retrigger,
        "RESTART SHAPE ON EACH NOTE",
        PANEL,
        "Every note starts over from the shape and repeats the same walk. Legato notes go on.",
    );
    page.switch(
        ui,
        g.rect(638., 592., 324., 34.),
        &p.even,
        "EVEN EVOLUTION ACROSS PITCH",
        PANEL,
        "Low notes change as fast as high ones, instead of once per cycle.",
    );
    text(ui, g.at(640., 636.), "For both oscillators.", 11., INK);
}
