//! The MOD page: what moves what, as a grid of dots, and the chosen source below it. Layout 2
//! of the 2026-12-22 NAPKIN round "GENDY · modulation".
use crate::{
    detail::{SQUEEZE, VELOCITY, WHEEL},
    editor::{
        colored_card, dotted_divider, drag_value, surface, tinted_button, Page, BARRIERS, BG, BLUE,
        CORAL, INK, LILAC, MINT, MUTED, PANEL, PINK, YELLOW,
    },
    modulation::{signed, PaceParams, SOURCE_NAMES, TARGET_FX, TARGET_NAMES},
    play::picture,
    sound::set,
    visuals::{area, graph_lines, ENVELOPE_FILL},
    StartShape,
};
use gendy_dsp::{lfo_wave, Source, SourcePicture, SOURCES, TARGETS};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;
use std::collections::VecDeque;

/// Every source has a colour, also where its dots are.
const COLOURS: [Color32; SOURCES] = [PINK, YELLOW, BLUE, LILAC, CORAL, MINT, PANEL];
const COLUMNS: [&str; TARGETS] = [
    "Time", "Amp", "Points", "Round", "Evol", "Smooth", "Range", "Interact", "Tone", "Width",
    "Output", "Phaser", "Delay", "Reverb",
];
/// The panel a target's knob is in, its colour, and how many targets there are in a row.
const GROUPS: [(&str, Color32, usize); 6] = [
    ("MUTATION", PINK, 2),
    ("WAVE", MINT, 3),
    ("WALK", YELLOW, 2),
    ("INTERACT", LILAC, 1),
    ("SOUND", BLUE, 3),
    ("FX", CORAL, 3),
];
/// What a click puts into an empty place.
const CLICK: f32 = 0.5;
/// Seconds of the past in the pictures of the walk, the wheel and the pressure.
const PAST: f64 = 8.;

#[derive(Default)]
pub(crate) struct State {
    source: usize,
    /// The place touched last.
    touched: Option<(usize, usize)>,
    past: VecDeque<(f64, [f32; SOURCES])>,
}

fn label(ui: &Ui, at: Pos2, align: Align2, text: &str, size: f32) -> Rect {
    ui.painter()
        .text(at, align, text, FontId::monospace(size), INK)
}
fn dot(ui: &Ui, at: Pos2, radius: f32, fill: Color32) {
    ui.painter().circle(at, radius, fill, Stroke::new(1.5, INK));
}
fn line(ui: &Ui, points: Vec<Pos2>, width: f32) {
    ui.painter()
        .add(Shape::line(points, Stroke::new(width, INK)));
}

pub(crate) fn show(ui: &mut Ui, page: &Page, state: &mut State) {
    let now = page.shared.sources.load();
    let time = ui.input(|i| i.time);
    state.past.push_back((time, now.now));
    while state.past.front().is_some_and(|(t, _)| time - t > PAST) {
        state.past.pop_front();
    }
    matrix(ui, page, state, &now);
    source(ui, page, state, &now);
}

/// Where the grid of dots starts, and how far apart they are.
const ORIGIN: (f32, f32) = (196., 204.);
const CELL: (f32, f32) = (54.6, 40.);

fn matrix(ui: &mut Ui, page: &Page, state: &mut State, now: &SourcePicture) {
    let (g, (x0, y0), (w, h)) = (page.grid, ORIGIN, CELL);
    colored_card(ui, g.rect(20., 122., 960., 376.), BLUE);
    page.title(ui, 36., 132., "01 / WHAT MOVES WHAT");
    // Not on the dots: it would hide the ones below.
    ui.interact(g.rect(34., 128., 300., 22.), ui.id().with("how"), Sense::hover())
        .on_hover_text("Click a place to add 50% · Drag or scroll it for any amount, below 0 for the other way\nShift for precision · Double-click to remove");
    surface(ui, g.rect(x0, y0 - 4., 770., 288.), 12, BG);
    let mut first = 0;
    for (name, colour, count) in GROUPS {
        let r = g.rect(x0 + 4. + first as f32 * w, 154., count as f32 * w - 6., 20.);
        ui.painter()
            .rect(r, 6, colour, Stroke::new(1.5, INK), StrokeKind::Inside);
        let size = if count == 1 { 8. } else { 9. };
        label(ui, r.center(), Align2::CENTER_CENTER, name, size);
        if first > 0 {
            let x = g.at(x0 + 1. + first as f32 * w, 0.).x;
            dotted_divider(ui, x, g.at(0., y0 + 4.).y, g.at(0., y0 + 276.).y);
        }
        first += count;
    }
    for (target, name) in COLUMNS.iter().enumerate() {
        let at = g.at(x0 + 1. + (target as f32 + 0.5) * w, 187.);
        let off = off(page, target);
        ui.painter().text(
            at,
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(12.),
            if off { INK.gamma_multiply(0.45) } else { INK },
        );
        let hint = if off {
            format!(
                "{}. This effect is off: switch it on on the FX page.",
                TARGET_NAMES[target]
            )
        } else {
            TARGET_NAMES[target].to_owned()
        };
        let area = Rect::from_center_size(at, vec2(w - 4., 18.));
        ui.interact(area, ui.id().with(("column", target)), Sense::hover())
            .on_hover_text(hint);
    }
    let mut hovered = None;
    for (source, name) in SOURCE_NAMES.iter().enumerate() {
        let y = y0 + source as f32 * h;
        let r = g.rect(34., y, 154., 36.);
        let row = ui
            .interact(r, ui.id().with(("source", source)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if row.clicked() {
            state.source = source;
        }
        let fill = if state.source == source || row.is_pointer_button_down_on() {
            MINT
        } else if row.hovered() {
            PANEL
        } else {
            BG
        };
        surface(ui, r, 9, fill);
        dot(ui, pos2(r.left() + 14., r.center().y), 5., COLOURS[source]);
        let at = pos2(r.left() + 26., r.center().y);
        label(ui, at, Align2::LEFT_CENTER, &name.to_uppercase(), 10.);
        let small = Rect::from_min_max(
            pos2(r.right() - 64., r.top() + 7.),
            pos2(r.right() - 10., r.bottom() - 7.),
        );
        mini(ui, page, small, source, now);
        for target in 0..TARGETS {
            let r = g.rect(x0 + 1. + target as f32 * w, y, w, h - 4.);
            if place(ui, page, state, r, source, target) {
                hovered = Some((source, target));
            }
        }
    }
    // The place under the pointer, or else the one touched last, in words.
    if let Some((source, target)) = hovered.or(state.touched) {
        let amount = page.p.modulation.routes[source].all()[target].value();
        let text = format!(
            "{} → {}  {}",
            SOURCE_NAMES[source].to_uppercase(),
            TARGET_NAMES[target].to_uppercase(),
            signed(amount)
        );
        label(ui, g.at(964., 139.), Align2::RIGHT_CENTER, &text, 10.);
    }
}
/// Whether a target is a knob of an effect that is off.
fn off(page: &Page, target: usize) -> bool {
    target
        .checked_sub(TARGETS - TARGET_FX.len())
        .is_some_and(|i| !page.p.fx[TARGET_FX[i]].on.value())
}
/// One pair of a source and a target. Returns whether the pointer is there.
fn place(
    ui: &mut Ui,
    page: &Page,
    state: &mut State,
    r: Rect,
    source: usize,
    target: usize,
) -> bool {
    let p = page.p.modulation.routes[source].all()[target];
    let id = ui.id().with(("place", source, target));
    let response = ui
        .interact(r, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let before = p.unmodulated_plain_value();
    if response.double_clicked() {
        set(page.setter, p, 0.);
    } else if response.clicked() && before == 0. {
        set(page.setter, p, CLICK);
    }
    drag_value(ui, page.setter, p, &response, r.center());
    if response.clicked() || response.dragged() {
        state.source = source;
        state.touched = Some((source, target));
    }
    let here = response.hovered() || response.dragged();
    let (at, amount) = (r.center(), p.unmodulated_plain_value());
    let radius = 5. + amount.abs() * 12.;
    if amount == 0. {
        if here {
            ui.painter().circle_stroke(at, 6., Stroke::new(1.2, INK));
        } else {
            ui.painter().circle_filled(at, 1.1, MUTED);
        }
    } else {
        if state.touched == Some((source, target)) || here {
            ui.painter()
                .circle_stroke(at, radius + 3., Stroke::new(1.2, INK));
        }
        if amount > 0. {
            dot(ui, at, radius, COLOURS[source]);
        } else {
            // The other way round: a ring around a smaller dot.
            dot(ui, at, radius, BG);
            dot(ui, at, radius * 0.45, COLOURS[source]);
        }
    }
    here
}
/// A source in one line: its shape, or how far it is now.
fn mini(ui: &Ui, page: &Page, r: Rect, source: usize, now: &SourcePicture) {
    let m = &page.p.modulation;
    if source == Source::Lfo as usize {
        let shape = picture(m.lfo_shape.value()).into_iter();
        let points = shape.map(|(x, y)| r.lerp_inside(vec2(x, y))).collect();
        line(ui, points, 1.6);
    } else if source == Source::Envelope as usize {
        line(ui, envelope(page, r).0, 1.6);
    } else {
        let value = now.now[source].clamp(-1., 1.);
        let bar = Rect::from_center_size(r.center(), vec2(r.width(), 9.));
        ui.painter().rect_filled(bar, 4, BG);
        // The walk and Key go both ways from the middle.
        let both = source == Source::Walk as usize || source == Source::Key as usize;
        let (from, to): (f32, f32) = if both {
            (0.5, 0.5 + value / 2.)
        } else {
            (0., value.max(0.))
        };
        let x = |v: f32| bar.left() + v * bar.width();
        let filled = Rect::from_x_y_ranges(x(from.min(to))..=x(from.max(to)), bar.y_range());
        if filled.width() > 0.5 {
            ui.painter().rect_filled(filled, 3, COLOURS[source]);
            ui.painter()
                .vline(x(to), filled.y_range(), Stroke::new(1.5, INK));
        }
        ui.painter()
            .rect_stroke(bar, 4, Stroke::new(1.4, INK), StrokeKind::Inside);
    }
}

/// The chosen source: a live picture, and its knobs if it has any.
fn source(ui: &mut Ui, page: &Page, state: &State, now: &SourcePicture) {
    let (g, p, m) = (page.grid, page.p, &page.p.modulation);
    let at = state.source;
    colored_card(ui, g.rect(20., 508., 960., 152.), COLOURS[at]);
    let title = format!("02 / {}", SOURCE_NAMES[at].to_uppercase());
    page.title(ui, 36., 518., &title);
    let screen = |ui: &Ui, w: f32| {
        let r = g.rect(34., 540., w, 106.);
        surface(ui, r, 10, BG);
        r.shrink2(vec2(16., 13.))
    };
    // From the right: the last knob is always at the same place.
    let knob = |from_right: usize| (928. - from_right as f32 * 100., 571.);
    match at {
        0 => {
            let r = screen(ui, 330.);
            lfo_picture(ui, page, r, now);
            shapes(ui, page, g.rect(380., 540., 272., 32.));
            pace(
                ui,
                page,
                &m.lfo_pace,
                knob(2),
                "Rate",
                MINT,
                "How fast the LFO goes round.",
            );
            page.knob(
                ui,
                &m.lfo_phase,
                knob(1),
                "Phase",
                MINT,
                "Where in its cycle the LFO starts with every note.",
            );
            page.knob(
                ui,
                &m.lfo_fade,
                knob(0),
                "Fade in",
                MINT,
                "How long the LFO takes to come in after a note starts.",
            );
        }
        1 => {
            let r = screen(ui, 520.);
            graph_lines(ui, r, 12, 2);
            let (points, x) = envelope(page, r);
            area(ui, &points, r.bottom(), ENVELOPE_FILL);
            line(ui, points, 2.);
            let level = now.now[at].clamp(0., 1.);
            dot(ui, r.lerp_inside(vec2(x(now), 1. - level)), 5., COLOURS[at]);
            let hint = "Every note has its own envelope.";
            for (i, (q, name)) in [
                (&m.attack, "Attack"),
                (&m.decay, "Decay"),
                (&m.sustain, "Sustain"),
                (&m.release, "Release"),
            ]
            .into_iter()
            .enumerate()
            {
                page.knob(ui, q, knob(3 - i), name, CORAL, hint);
            }
        }
        2 => {
            let r = screen(ui, 330.);
            let reach = m.walk_range.value();
            past(ui, state, r, at, Some(reach));
            page.choices(
                ui,
                g.rect(380., 540., 272., 32.),
                &m.walk_barriers,
                &BARRIERS,
            );
            pace(
                ui,
                page,
                &m.walk_pace,
                knob(2),
                "Speed",
                CORAL,
                "How often the walk takes a step. Every note has its own walk.",
            );
            page.knob(
                ui,
                &m.walk_smoothness,
                knob(1),
                "Smoothness",
                CORAL,
                "How much the walk keeps moving the way it went.",
            );
            page.knob(
                ui,
                &m.walk_range,
                knob(0),
                "Range",
                CORAL,
                "How far the walk may go to either side.",
            );
        }
        3 => {
            let r = screen(ui, 730.);
            velocities(ui, page, r);
            page.knob(ui, &p.velocity_mutation, knob(1), "Drift", MINT, VELOCITY);
            page.knob(ui, &p.velocity_squeeze, knob(0), "Squeeze", MINT, SQUEEZE);
        }
        4 => {
            let r = screen(ui, 830.);
            past(ui, state, r, at, None);
            page.knob(ui, &p.wheel_mutation, knob(0), "Drift", MINT, WHEEL);
        }
        5 => {
            let r = screen(ui, 932.);
            keyboard(ui, page, r.expand2(vec2(6., 3.)));
        }
        _ => {
            let r = screen(ui, 932.);
            past(ui, state, r, at, None);
        }
    }
}
/// The rate's knob, in Hz or in note values, and the switch between them.
fn pace(
    ui: &mut Ui,
    page: &Page,
    q: &PaceParams,
    at: (f32, f32),
    name: &str,
    colour: Color32,
    hint: &str,
) {
    if q.sync.value() {
        page.knob(ui, &q.note, at, name, colour, hint);
    } else {
        page.knob(ui, &q.hz, at, name, colour, hint);
    }
    let r = page.grid.rect(380., 582., 84., 32.);
    let hint = "Follow the tempo and the place in the song. Off: a speed in Hz.";
    page.switch(ui, r, &q.sync, "SYNC", BG, hint);
}
fn shapes(ui: &mut Ui, page: &Page, r: Rect) {
    let p = &page.p.modulation.lfo_shape;
    let w = (r.width() - 5. * 6.) / 6.;
    for (i, shape) in StartShape::ALL.into_iter().enumerate() {
        let r = Rect::from_min_size(r.min + vec2(i as f32 * (w + 6.), 0.), vec2(w, r.height()));
        let fill = if p.value() == shape { MINT } else { BG };
        let clicked = ui
            .push_id(("lfo shape", i), |ui| tinted_button(ui, r, "", fill))
            .inner
            .on_hover_text(StartShape::variants()[shape.to_index()])
            .clicked();
        if clicked {
            set(page.setter, p, shape);
        }
        let inner = r.shrink2(vec2(w * 0.23, 8.5));
        let points = picture(shape).into_iter();
        line(
            ui,
            points.map(|(x, y)| inner.lerp_inside(vec2(x, y))).collect(),
            1.6,
        );
    }
}
/// The two cycles the newest note's LFO is in, and where it is in them.
fn lfo_picture(ui: &Ui, page: &Page, r: Rect, now: &SourcePicture) {
    let m = &page.p.modulation;
    graph_lines(ui, r, 8, 2);
    let shape = m.lfo_shape.value();
    let cycles = now.cycles + m.lfo_phase.value() as f64;
    let first = (cycles / 2.).floor() * 2.;
    let y = |v: f32| 0.5 - v * 0.46;
    let steps = 240;
    let points: Vec<Pos2> = (0..=steps)
        .flat_map(|i| {
            let x = i as f64 / steps as f64;
            // Just before and just after, so an edge is upright.
            let near = if i % (steps / 4) == 0 { 1e-6 } else { 0. };
            [x - near, x + near]
                .into_iter()
                .map(move |x| (x, first + 2. * x))
        })
        .filter(|(x, _)| (0. ..=1.).contains(x))
        .map(|(x, c)| r.lerp_inside(vec2(x as f32, y(lfo_wave(shape.dsp(), c, now.seed)))))
        .collect();
    line(ui, points, 2.);
    let x = ((cycles - first) / 2.) as f32;
    dot(ui, r.lerp_inside(vec2(x, y(now.now[0]))), 5., COLOURS[0]);
}
/// The envelope, each part as long as its knob is far, and where on it (0..1) a note is.
fn envelope(page: &Page, r: Rect) -> (Vec<Pos2>, impl Fn(&SourcePicture) -> f32) {
    let m = &page.p.modulation;
    let sustain = m.sustain.value();
    let long = |p: &FloatParam| p.unmodulated_normalized_value();
    // Together they always fill the picture.
    let parts = [
        0.02 + 0.2 * long(&m.attack),
        0.05 + 0.25 * long(&m.decay),
        0.13,
        0.05 + 0.3 * long(&m.release),
    ];
    let whole: f32 = parts.iter().sum();
    let [attack, decay, hold, release] = parts.map(|part| part / whole);
    let let_go = attack + decay + hold;
    let mut points = vec![vec2(0., 1.), vec2(attack, 0.)];
    let fall = |from: f32, to: f32, x: f32| to + (from - to) * (-5. * x).exp();
    let steps = || (1..=30).map(|i| i as f32 / 30.);
    points.extend(steps().map(|x| vec2(attack + x * decay, 1. - fall(1., sustain, x))));
    let held = 1. - fall(1., sustain, 1.);
    points.push(vec2(let_go, held));
    points.extend(steps().map(|x| vec2(let_go + x * release, 1. - fall(1. - held, 0., x))));
    let seconds = [m.attack.value(), m.decay.value(), m.release.value()];
    let x = move |now: &SourcePicture| {
        let stage = now.stage.min(2) as usize;
        let part = (now.stage_time / seconds[stage].max(0.001)).min(1.);
        match stage {
            0 => part * attack,
            1 => attack + part * decay,
            _ => let_go + part * release,
        }
    };
    (points.into_iter().map(|p| r.lerp_inside(p)).collect(), x)
}
/// The last seconds of a source. `reach`: it goes both ways, up to these limits.
fn past(ui: &Ui, state: &State, r: Rect, source: usize, reach: Option<f32>) {
    graph_lines(ui, r, (r.width() / 37.) as usize, 2);
    let y = |v: f32| match reach {
        Some(_) => 0.5 - v * 0.46,
        None => 1. - v,
    };
    if let Some(reach) = reach {
        for side in [-reach, reach] {
            let y = r.top() + y(side) * r.height();
            ui.painter().extend(Shape::dashed_line(
                &[pos2(r.left(), y), pos2(r.right(), y)],
                Stroke::new(1.2, INK),
                5.,
                4.,
            ));
        }
    }
    let Some((time, _)) = state.past.back() else {
        return;
    };
    // As fast as the pictures are wide.
    let seconds = PAST.min(r.width() as f64 / 60.);
    let points: Vec<Pos2> = state
        .past
        .iter()
        .map(|(t, now)| (1. - (time - t) / seconds, now[source]))
        .filter(|(x, _)| *x >= 0.)
        .map(|(x, v)| r.lerp_inside(vec2(x as f32, y(v))))
        .collect();
    let now = *points.last().unwrap_or(&r.right_center());
    line(ui, points, 2.);
    dot(ui, now, 5., COLOURS[source]);
}
/// Every sounding note, as high as it was hit, from low to high notes.
fn velocities(ui: &Ui, page: &Page, r: Rect) {
    graph_lines(ui, r, (r.width() / 37.) as usize, 2);
    ui.painter()
        .hline(r.x_range(), r.bottom(), Stroke::new(1.4, INK));
    for (note, velocity, held) in page.shared.sources.notes() {
        let x = ((note as f32 - LOWEST as f32) / (HIGHEST - LOWEST) as f32).clamp(0., 1.);
        let top = r.lerp_inside(vec2(x, 1. - velocity));
        ui.painter()
            .vline(top.x, top.y..=r.bottom(), Stroke::new(1.6, INK));
        dot(ui, top, 5., if held { COLOURS[3] } else { BG });
    }
}
/// C1 to B7.
const LOWEST: u32 = 24;
const HIGHEST: u32 = 107;
fn keyboard(ui: &Ui, page: &Page, r: Rect) {
    let black = |note: u32| matches!(note % 12, 1 | 3 | 6 | 8 | 10);
    let whites = (LOWEST..=HIGHEST).filter(|n| !black(*n)).count();
    let w = r.width() / whites as f32;
    let held: Vec<u32> = page
        .shared
        .sources
        .notes()
        .filter(|(_, _, held)| *held)
        .map(|(n, ..)| n)
        .collect();
    // The black keys lie on the white ones.
    for layer in [false, true] {
        let mut x = r.left();
        for note in LOWEST..=HIGHEST {
            let key = if black(note) {
                Rect::from_min_size(
                    pos2(x - w * 0.29, r.top()),
                    vec2(w * 0.58, r.height() * 0.6),
                )
            } else {
                x += w;
                Rect::from_min_size(pos2(x - w, r.top()), vec2(w, r.height()))
            };
            if black(note) != layer {
                continue;
            }
            let fill = match (held.contains(&note), layer) {
                (true, _) => COLOURS[5],
                (_, true) => INK,
                _ => BG,
            };
            ui.painter()
                .rect(key, 1, fill, Stroke::new(1.3, INK), StrokeKind::Middle);
            if note == 60 && !held.contains(&note) {
                // Here Key is 0.
                dot(ui, key.center_bottom() - vec2(0., 10.), 3.2, COLOURS[5]);
            }
        }
    }
}
