use crate::update_check::{BannerStyle, UpdateCheck};
use crate::{
    browser::Browser,
    detail, fx_page, mod_page, play,
    sound::set as change,
    theme::{self, t, THEMES},
    window_size, GendyParams, Limits, Probability, Shared,
};
use gendy_dsp::VOICES;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui::*, EguiState};
use std::{
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
pub(crate) fn surface(ui: &Ui, rect: Rect, radius: u8, fill: Color32) {
    let radius = t().round(radius);
    ui.painter().rect_filled(rect, radius, fill);
    theme::shine(ui.painter(), rect, radius);
    theme::outline(ui.painter(), rect, radius, 2.);
}
/// A surface to press.
pub(crate) fn raised(ui: &Ui, rect: Rect, radius: u8, fill: Color32) {
    theme::shadow(ui.painter(), rect, t().round(radius), 0.5);
    surface(ui, rect, radius, fill);
}
pub(crate) fn colored_card(ui: &Ui, rect: Rect, fill: Color32) {
    theme::shadow(ui.painter(), rect, t().round(14), 1.);
    surface(ui, rect, 14, fill);
}
pub(crate) fn dotted_divider(ui: &Ui, x: f32, top: f32, bottom: f32, colour: Color32) {
    let mut y = top;
    while y < bottom {
        ui.painter().circle_filled(pos2(x, y), 0.65, colour);
        y += 5.;
    }
}
pub(crate) fn text(ui: &Ui, pos: Pos2, label: impl ToString, size: f32, color: Color32) {
    ui.painter().text(
        pos,
        Align2::LEFT_TOP,
        label,
        FontId::proportional(size),
        color,
    );
}
pub(crate) fn mono(ui: &Ui, pos: Pos2, label: impl ToString, size: f32, color: Color32) {
    ui.painter()
        .text(pos, Align2::LEFT_TOP, label, FontId::monospace(size), color);
}
pub(crate) fn tinted_button(ui: &mut Ui, rect: Rect, label: &str, fill: Color32) -> Response {
    let response = ui.interact(rect, ui.id().with(label), Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        t().chosen
    } else if response.hovered() {
        fill.gamma_multiply(0.95)
    } else {
        fill
    };
    raised(ui, rect, 9, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(
            if label.len() as f32 * 7. > rect.width() - 14. || rect.width() < 56. {
                10.
            } else {
                12.
            },
        ),
        t().on(fill),
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Die,
    Floppy,
    Undo,
}
/// A button drawn as an icon instead of a word: the die, floppy and undo arrow from BIRD.
pub(crate) fn icon_button(ui: &mut Ui, rect: Rect, enabled: bool, icon: Icon) -> Response {
    let id = match icon {
        Icon::Die => "icon-die",
        Icon::Floppy => "icon-floppy",
        Icon::Undo => "icon-undo",
    };
    let response = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    // The icons share one box (see EditorView::header): only a soft fill shows the press.
    let mut fill = t().switch;
    if response.is_pointer_button_down_on() {
        fill = t().chosen;
    } else if response.hovered() && enabled {
        fill = t().hover;
    }
    if fill != t().switch {
        ui.painter()
            .rect_filled(rect.shrink(4.), t().round(6), fill);
    }
    let col = if enabled {
        t().on(fill)
    } else {
        t().on(fill).gamma_multiply(0.3)
    };
    let p = ui.painter();
    let c = rect.center();
    let size = 18.0 * rect.height() / 32.0;
    let h = size / 2.0;
    let st = Stroke::new(1.6, col);
    match icon {
        Icon::Die => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(size, size)),
                4.,
                st,
                StrokeKind::Inside,
            );
            let d = size * 0.26;
            for (dx, dy) in [(-d, -d), (d, -d), (0., 0.), (-d, d), (d, d)] {
                p.circle_filled(c + vec2(dx, dy), size * 0.085, col);
            }
        }
        Icon::Floppy => {
            let pts = [
                (-h, -h),
                (h * 0.45, -h),
                (h, -h * 0.45),
                (h, h),
                (-h, h),
                (-h, -h),
            ]
            .iter()
            .map(|&(x, y)| c + vec2(x, y))
            .collect();
            p.add(Shape::line(pts, st));
            p.rect_filled(
                Rect::from_min_size(c + vec2(-h * 0.5, -h), vec2(h * 0.9, h * 0.6)),
                0.,
                col,
            );
            p.rect_stroke(
                Rect::from_min_size(c + vec2(-h * 0.6, h * 0.15), vec2(h * 1.2, h * 0.85)),
                0.,
                st,
                StrokeKind::Inside,
            );
        }
        Icon::Undo => {
            let r = size * 0.4;
            let arc: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.1 - 1.3 * i as f32 / 20.);
                    c + vec2(r * a.cos(), 2. - r * a.sin())
                })
                .collect();
            let tip = arc[0];
            let st = Stroke::new(1.8, col);
            p.add(Shape::line(arc, st));
            p.add(Shape::line(
                vec![tip + vec2(-4., -5.), tip, tip + vec2(5., -3.)],
                st,
            ));
        }
    }
    response
}
/// Choices joined in one bar. `now` is the chosen one; returns the one just clicked.
fn segments(ui: &mut Ui, bar: Rect, labels: &[&str], now: usize) -> Option<usize> {
    let w = bar.width() / labels.len() as f32;
    let hint = |label| match label {
        "MONO" => "Last-note priority with legato and glide. The drone remains independent.",
        _ => "",
    };
    let cells: Vec<_> = labels
        .iter()
        .map(|label| (*label, hint(label), w))
        .collect();
    joined(ui, bar, &cells, now)
}
/// Joined buttons, each as wide as its word needs.
pub(crate) fn segments_to_fit(
    ui: &mut Ui,
    bar: Rect,
    labels: &[(&str, &str)],
    now: usize,
) -> Option<usize> {
    let font = FontId::proportional(12.);
    let width = |label: &str| {
        let word = ui
            .painter()
            .layout_no_wrap(label.into(), font.clone(), t().ink);
        word.size().x
    };
    let words: Vec<f32> = labels.iter().map(|(label, _)| width(label)).collect();
    let room = (bar.width() - words.iter().sum::<f32>()) / labels.len() as f32;
    let cells: Vec<_> = labels
        .iter()
        .zip(words)
        .map(|((label, hint), word)| (*label, *hint, word + room))
        .collect();
    joined(ui, bar, &cells, now)
}
/// Label, hint and width of every button.
fn joined(ui: &mut Ui, bar: Rect, cells: &[(&str, &str, f32)], now: usize) -> Option<usize> {
    let mut picked = None;
    let last = cells.len() - 1;
    let mut left_edge = bar.left();
    let round = t().round(9);
    theme::shadow(ui.painter(), bar, round, 0.5);
    ui.painter().rect_filled(bar, round, t().switch);
    let mut edges = Vec::with_capacity(last);
    for (i, &(label, hint, w)) in cells.iter().enumerate() {
        let r = Rect::from_min_size(pos2(left_edge, bar.top()), vec2(w, bar.height()));
        left_edge += w;
        if i < last {
            edges.push(left_edge);
        }
        let mut response = ui
            .interact(r, ui.id().with("segment").with(label), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if !hint.is_empty() {
            response = response.on_hover_text(hint);
        }
        let left = if i == 0 { round } else { 0 };
        let right = if i == last { round } else { 0 };
        let corners = CornerRadius {
            nw: left,
            sw: left,
            ne: right,
            se: right,
        };
        let mut fill = t().switch;
        if i == now || response.is_pointer_button_down_on() {
            fill = t().chosen;
            ui.painter().rect_filled(r, corners, fill);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(r, corners, t().switch.gamma_multiply(0.94));
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.),
            t().on(fill),
        );
        if response.clicked() {
            picked = Some(i);
        }
    }
    // Subtle inset highlight + crisp dividers + outer ink border.
    theme::shine(ui.painter(), bar, round);
    for x in edges {
        ui.painter().line_segment(
            [pos2(x, bar.top() + 1.), pos2(x, bar.bottom() - 1.)],
            theme::divider(),
        );
    }
    theme::outline(ui.painter(), bar, round, 2.);
    picked
}
/// A lamp and a word at the right end of a panel's title row.
pub(crate) fn status(ui: &Ui, right: Pos2, label: &str, on: bool) {
    let text = ui.painter().text(
        right,
        Align2::RIGHT_CENTER,
        label,
        FontId::monospace(10.),
        t().ink,
    );
    let at = pos2(text.left() - 9., right.y);
    if on {
        ui.painter().circle_filled(at, 3.6, t().lamp);
    }
    ui.painter()
        .circle_stroke(at, 3.6, Stroke::new(1.2, t().ink));
}
/// Dragging and scrolling a control whose middle is `center`.
pub(crate) fn drag_value<P: Param>(
    ui: &Ui,
    setter: &ParamSetter,
    p: &P,
    response: &Response,
    center: Pos2,
) {
    let drag_id = response.id.with("drag-state");
    if response.drag_started() {
        setter.begin_set_parameter(p);
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(center);
        ui.data_mut(|d| d.insert_temp(drag_id, (p.unmodulated_normalized_value(), origin)));
    }
    if response.dragged() || response.drag_stopped() {
        let sensitivity = if ui.input(|i| i.modifiers.shift) {
            0.0008
        } else {
            0.005
        };
        // Accumulate locally instead of depending on the host echoing each
        // parameter update before the next UI frame. Also consume the final
        // pointer position when the drag ends between two redraws.
        if let (Some((value, previous)), Some(position)) = (
            ui.data(|d| d.get_temp::<(f32, Pos2)>(drag_id)),
            response.interact_pointer_pos(),
        ) {
            let delta = position - previous;
            let value = (value + (delta.x - delta.y) * sensitivity).clamp(0., 1.);
            setter.set_parameter_normalized(p, value);
            ui.data_mut(|d| d.insert_temp(drag_id, (value, position)));
        }
    }
    if response.drag_stopped() {
        setter.end_set_parameter(p);
        ui.data_mut(|d| d.remove::<(f32, Pos2)>(drag_id));
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0. {
            let sensitivity = if ui.input(|i| i.modifiers.shift) {
                0.0001
            } else {
                0.001
            };
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(
                p,
                (p.unmodulated_normalized_value() + scroll * sensitivity).clamp(0., 1.),
            );
            setter.end_set_parameter(p);
        }
    }
}
pub(crate) fn knob<P: Param>(
    ui: &mut Ui,
    setter: &ParamSetter,
    p: &P,
    center: Pos2,
    label: &str,
    color: Color32,
    hint: &str,
) {
    let rect = Rect::from_center_size(center + vec2(0., 12.), vec2(100., 110.));
    let response = ui.interact(rect, ui.id().with(p.name()), Sense::click_and_drag());
    drag_value(ui, setter, p, &response, center);
    if response.double_clicked() {
        change(setter, p, p.default_plain_value());
    }
    let v = p.unmodulated_normalized_value();
    let shape = theme::KnobShape {
        radius: 27.,
        ticks: (34., 30, 0.95),
        arc: (32., 48, 4.5, 2.5),
        edge: 2.,
        pointer: (15., 23., 3.5),
    };
    theme::knob(ui.painter(), center, &shape, v, color, (true, |c| c));
    ui.painter().text(
        center + vec2(0., 41.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.),
        t().ink,
    );
    let value_rect = Rect::from_center_size(center + vec2(0., 61.), vec2(77., 23.));
    theme::value_box(ui.painter(), value_rect, t().value, t().value_line);
    ui.painter().text(
        value_rect.center(),
        Align2::CENTER_CENTER,
        p.normalized_value_to_string(v, true),
        FontId::monospace(11.),
        t().on(t().value),
    );
    response.on_hover_text(format!(
        "{hint}\nDrag or scroll to adjust · Shift for precision · Double-click to reset"
    ));
}
/// Places things on a page whose top left corner is the origin.
#[derive(Clone, Copy)]
pub(crate) struct Grid(pub Pos2);
impl Grid {
    pub fn at(self, x: f32, y: f32) -> Pos2 {
        self.0 + vec2(x, y)
    }
    pub fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h))
    }
}
/// What a page needs to draw itself.
pub(crate) struct Page<'a> {
    pub p: &'a GendyParams,
    pub shared: &'a Shared,
    pub setter: &'a ParamSetter<'a>,
    pub grid: Grid,
}
impl Page<'_> {
    pub fn title(&self, ui: &Ui, x: f32, y: f32, label: &str) {
        mono(ui, self.grid.at(x, y), label, 12., t().ink);
    }
    pub fn knob<P: Param>(
        &self,
        ui: &mut Ui,
        p: &P,
        (x, y): (f32, f32),
        label: &str,
        color: Color32,
        hint: &str,
    ) {
        knob(ui, self.setter, p, self.grid.at(x, y), label, color, hint);
    }
    /// A button that switches a parameter on and off.
    pub fn switch(
        &self,
        ui: &mut Ui,
        r: Rect,
        p: &BoolParam,
        label: &str,
        off: Color32,
        hint: &str,
    ) {
        let fill = if p.value() { t().chosen } else { off };
        if tinted_button(ui, r, label, fill)
            .on_hover_text(hint)
            .clicked()
        {
            change(self.setter, p, !p.value());
        }
    }
    /// One button per choice, side by side in `r`.
    pub fn choices<E: Enum + Copy + PartialEq + 'static>(
        &self,
        ui: &mut Ui,
        r: Rect,
        p: &EnumParam<E>,
        values: &[(E, &str, &str)],
    ) {
        let w = (r.width() - 5. * (values.len() - 1) as f32) / values.len() as f32;
        for (i, (value, label, hint)) in values.iter().enumerate() {
            let r = Rect::from_min_size(r.min + vec2(i as f32 * (w + 5.), 0.), vec2(w, r.height()));
            let fill = if p.value() == *value {
                t().chosen
            } else {
                t().button
            };
            if tinted_button(ui, r, label, fill)
                .on_hover_text(*hint)
                .clicked()
            {
                change(self.setter, p, *value);
            }
        }
    }
}
pub(crate) const RANDOM: [(Probability, &str, &str); 3] = [
    (
        Probability::Uniform,
        "Uniform",
        "Random steps, spread evenly.",
    ),
    (
        Probability::Gaussian,
        "Gaussian",
        "Random steps, mostly small.",
    ),
    (
        Probability::Cauchy,
        "Cauchy",
        "Random steps with occasional large ones.",
    ),
];
pub(crate) const CHAOTIC: [(Probability, &str, &str); 2] = [
    (
        Probability::Logistic,
        "Logistic",
        "Chaotic steps that swing back and forth: the wave leans to two shapes in turn, an octave below.",
    ),
    (
        Probability::Henon,
        "Hénon",
        "Chaotic steps in which the time of a point follows its height.",
    ),
];
pub(crate) const BARRIERS: [(Limits, &str, &str); 3] = [
    (Limits::Reflect, "Reflect", "A walk that steps beyond its limit bounces back."),
    (
        Limits::Wrap,
        "Wrap",
        "A walk that steps beyond its limit comes in at the other end. Leaps and buzzes.",
    ),
    (
        Limits::Fold,
        "Fold",
        "A walk that steps beyond its limit folds back softly. It clings to the limits: brighter, squarer.",
    ),
];
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Play,
    Detail,
    Mod,
    Fx,
}

#[derive(Default)]
pub struct EditorView {
    pub tab: Tab,
    pub resetting: bool,
    /// The theme the window's menus and dialogs have now.
    dressed: usize,
    /// The menu of themes is open.
    themes: bool,
    browser: Browser,
    modulation: mod_page::State,
    fx: fx_page::State,
    /// The size the corner asked the host for in the last picture.
    asked: Option<(u32, u32)>,
}
impl EditorView {
    fn header(&mut self, ui: &mut Ui, page: &Page) {
        let g = page.grid;
        colored_card(ui, g.rect(10., 10., 980., 60.), t().panels.header);
        // Offset ink lettering echoes the reference's dimensional wordmark.
        let word = g.at(28., 12.);
        for offset in [vec2(3., 5.), vec2(-1., 0.), vec2(1., 0.), vec2(0., -1.)] {
            text(ui, word + offset, "GENDY", 41., t().word_shadow);
        }
        for offset in [
            Vec2::ZERO,
            vec2(-0.6, 0.),
            vec2(0.6, 0.),
            vec2(0., -0.6),
            vec2(0., 0.6),
        ] {
            text(ui, word + offset, "GENDY", 41., t().word);
        }
        // A hairline, then the SpaceKidLabs logo in ink (logo round pick A).
        let word_end = 28.
            + ui.painter()
                .layout_no_wrap("GENDY".into(), FontId::proportional(41.), t().ink)
                .size()
                .x
            + 3.;
        let (cy, rule_x) = (40., word_end + 14.);
        ui.painter().line_segment(
            [g.at(rule_x, cy - 16.), g.at(rule_x, cy + 16.)],
            Stroke::new(1., t().ink.gamma_multiply(0.45)),
        );
        spacekidlabs(ui, g.at(rule_x + 11., cy), 0.38, t().ink);
        // A click on the name: the themes.
        let name = g.rect(24., 14., word_end - 20., 52.);
        let response = ui
            .interact(name, ui.id().with("themes"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Themes");
        if response.clicked() {
            self.themes = !self.themes;
        }
        // ◀ preset ▶ in one box, then Save / Random / Back in one box (top bar round A).
        self.browser.menu(
            ui,
            page.p,
            page.setter,
            page.shared,
            g.rect(490., 24., 334., 32.),
        );
        let icons = g.rect(840., 24., 132., 32.);
        raised(ui, icons, 9, t().switch);
        for x in [884., 928.] {
            ui.painter().line_segment(
                [g.at(x, 30.), g.at(x, 50.)],
                Stroke::new(1.2, t().on(t().switch).gamma_multiply(0.35)),
            );
        }
        self.browser
            .save_button(ui, page.p, g.rect(840., 24., 44., 32.));
        self.browser.chance(
            ui,
            page.p,
            page.setter,
            page.shared,
            [g.rect(884., 24., 44., 32.), g.rect(928., 24., 44., 32.)],
        );
    }
    fn toolbar(&mut self, ui: &mut Ui, page: &Page) {
        let (g, p, setter) = (page.grid, page.p, page.setter);
        // Joined PLAY | DETAIL | MOD | FX tab bar (NAPKIN "GENDY · FX tab" round 1 pick T2).
        let tabs = [Tab::Play, Tab::Detail, Tab::Mod, Tab::Fx];
        let now = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
        let bar = g.rect(20., 80., 332., 32.);
        if let Some(i) = segments(ui, bar, &["PLAY", "DETAIL", "MOD", "FX"], now) {
            if self.tab != tabs[i] {
                self.fx.close();
            }
            self.tab = tabs[i];
        }

        dotted_divider(
            ui,
            g.at(364., 0.).x,
            g.at(0., 80.).y,
            g.at(0., 112.).y,
            t().muted,
        );
        let voices = g.rect(378., 80., 164., 32.);
        if let Some(i) = segments(ui, voices, &["POLY / 16", "MONO"], p.mono.value() as usize) {
            change(setter, &p.mono, i == 1);
        }
        page.switch(
            ui,
            g.rect(552., 80., 84., 32.),
            &p.mts_esp,
            "MTS-ESP",
            t().switch,
            "Follow the MTS-ESP tuning master. Turn off for standard 12-tone equal temperament.",
        );
        let on = p.mts_esp.value();
        let connected = on && page.shared.mts_connected.load(Ordering::Relaxed);
        let status = match (connected, on) {
            (true, _) => "LINKED",
            (_, true) => "WAITING",
            _ => "12-TET",
        };
        let lamp = if connected { t().chosen } else { t().switch };
        ui.painter().circle_filled(g.at(650., 96.), 4., lamp);
        ui.painter()
            .circle_stroke(g.at(650., 96.), 4., Stroke::new(1.2, t().ink));
        mono(ui, g.at(660., 90.), status, 10., t().ink);
        let drone = p.drone.value();
        let label = if drone {
            format!("DRONE  {}", note_name(p.drone_pitch.get().1 as i32))
        } else {
            "DRONE".to_owned()
        };
        // The id mustn't follow the note in the label.
        ui.push_id("drone", |ui| {
            page.switch(
                ui,
                g.rect(766., 80., 130., 32.),
                &p.drone,
                &label,
                t().switch,
                "Hold the last note played (C3 if none). Play over it freely: it keeps its pitch until you switch it off.",
            );
        });
        if tinted_button(ui, g.rect(904., 80., 76., 32.), "PANIC", t().panic).clicked() {
            change(setter, &p.drone, false);
            page.shared.panic.store(true, Ordering::Relaxed);
        }
    }
}
fn footer(ui: &Ui, page: &Page) {
    let g = page.grid;
    let voices = page.shared.voices.load(Ordering::Relaxed);
    for i in 0..VOICES {
        let at = g.at(30. + i as f32 * 12., 675.);
        if i < voices as usize {
            ui.painter().circle_filled(at, 3., t().lamp);
        } else {
            ui.painter()
                .circle_stroke(at, 3., Stroke::new(1.2, t().muted.gamma_multiply(0.7)));
        }
    }
    mono(
        ui,
        g.at(224., 669.),
        format!("{voices} OF {VOICES} VOICES"),
        9.,
        t().muted,
    );
    let peak = page.shared.peak.load(Ordering::Relaxed);
    let level = (20. * peak.max(0.000001).log10() + 60.) / 60.;
    for i in 0..24 {
        let fill = match i as f32 / 24. < level {
            true if i > 20 => t().reset,
            true => t().lamp,
            false => t().unlit,
        };
        ui.painter()
            .rect_filled(g.rect(830. + i as f32 * 4., 670., 2., 9.), 1, fill);
    }
    mono(
        ui,
        g.at(938., 669.),
        concat!("v", env!("CARGO_PKG_VERSION")),
        9.,
        t().muted,
    );
}
/// The SpaceKidLabs logo as in brand/logo.svg (as in ALIAS): the 3:2 Lissajous mark,
/// SPACEKID over a spaced-out LABS in Space Mono. `at` is the mark's left edge and vertical
/// centre; logo units (mark 48 high) times `s`. Returns its right edge.
fn spacekidlabs(ui: &Ui, at: Pos2, s: f32, ink: Color32) -> f32 {
    let p = |x: f32, y: f32| pos2(at.x + (x - 16.) * s, at.y + (y - 40.) * s);
    let mark: Vec<Pos2> = (0..=240)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / 240.;
            p(40. + 24. * (3. * t).cos(), 40. + 24. * (2. * t).sin())
        })
        .collect();
    ui.painter().add(Shape::line(mark, Stroke::new(1.25, ink)));
    let mut right = at.x;
    // (text, size, pitch per letter, baseline), in logo units; Space Mono's advance is 0.612 em.
    for (word, size, track, base) in [("SPACEKID", 32., 0.1, 41.92), ("LABS", 16., 1.15, 61.12)] {
        let pitch = size * (0.612 + track);
        for (i, c) in word.chars().enumerate() {
            let g = ui.painter().layout_no_wrap(
                c.to_string(),
                FontId::new(size * s, FontFamily::Name("mono".into())),
                ink,
            );
            let baseline = g
                .rows
                .first()
                .and_then(|r| r.glyphs.first())
                .map_or(0., |gl| gl.pos.y);
            let pos = p(91.2 + pitch * i as f32, base) - vec2(0., baseline);
            right = right.max(pos.x + g.size().x);
            ui.painter().galley(pos, g, ink);
        }
    }
    right
}
/// What became of an open menu.
pub(crate) enum Choice {
    Open,
    Picked(usize),
    Closed,
}
/// How a row of a menu shows its state.
#[derive(Clone, Copy)]
pub(crate) enum Mark {
    /// One of several: filled if it's the one.
    Chosen(bool),
    /// On its own: a box with or without a tick.
    Tick(bool),
}
/// A menu under `anchor`: names, each with a hint or "" (never a framework default popup).
pub(crate) fn choose_from(
    ui: &Ui,
    id: &str,
    anchor: Rect,
    names: &[(&str, &str)],
    now: usize,
) -> Choice {
    let rows = names.iter().enumerate();
    let rows: Vec<_> = rows
        .map(|(i, (name, hint))| (*name, *hint, Mark::Chosen(i == now)))
        .collect();
    menu(ui, id, anchor, anchor.width(), &rows)
}
/// The same with rows of both kinds, as wide as `width`.
pub(crate) fn menu(
    ui: &Ui,
    id: &str,
    anchor: Rect,
    width: f32,
    rows: &[(&str, &str, Mark)],
) -> Choice {
    let (row, pad) = (26., 6.);
    let size = vec2(width, pad * 2. + row * rows.len() as f32);
    let screen = ui.ctx().screen_rect().shrink(12.);
    let x = anchor
        .left()
        .min(screen.right() - size.x)
        .max(screen.left());
    let y = (anchor.bottom() + 4.)
        .min(screen.bottom() - size.y)
        .max(screen.top());
    let r = Rect::from_min_size(pos2(x, y), size);

    let mut picked = None;
    Area::new(Id::new(id))
        .order(Order::Foreground)
        .fixed_pos(r.min)
        .show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(r.size(), Sense::click());
            let (painter, round) = (ui.painter(), t().round(10));
            let shade = Color32::from_black_alpha(48);
            painter.rect_filled(r.translate(vec2(3., 3.)), round, shade);
            painter.rect_filled(r, round, t().button);
            theme::outline(painter, r, round, 2.);

            for (i, (name, hint, mark)) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    r.min + vec2(pad, pad + row * i as f32),
                    vec2(size.x - pad * 2., row),
                );
                let mut response = ui
                    .interact(rr, Id::new(id).with(i), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if !hint.is_empty() {
                    response = response.on_hover_text(*hint);
                }
                let (painter, round) = (ui.painter(), t().round(7));
                let mut fill = t().button;
                if matches!(mark, Mark::Chosen(true)) {
                    fill = t().chosen;
                    painter.rect_filled(rr, round, fill);
                    theme::outline(painter, rr, round, 1.4);
                } else if response.hovered() {
                    fill = t().hover;
                    painter.rect_filled(rr, round, fill);
                }
                let mut x = rr.left() + 10.;
                if let Mark::Tick(on) = mark {
                    let (h, st) = (5.5, Stroke::new(1.4, t().on(fill)));
                    let c = pos2(x + h, rr.center().y);
                    let square = Rect::from_center_size(c, vec2(h, h) * 2.);
                    painter.rect_stroke(square, t().round(2), st, StrokeKind::Inside);
                    if *on {
                        let tick = [vec2(-2.8, 0.2), vec2(-0.7, 2.4), vec2(3., -2.4)];
                        let tick = tick.iter().map(|d| c + *d).collect();
                        painter.add(Shape::line(tick, Stroke::new(1.6, t().on(fill))));
                    }
                    x += 2. * h + 8.;
                }
                painter.text(
                    pos2(x, rr.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::monospace(11.),
                    t().on(fill),
                );
                if response.clicked() {
                    picked = Some(i);
                }
            }
        });
    let outside = ui.input(|i| {
        i.pointer.any_click()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !r.contains(p) && !anchor.contains(p))
    });
    match picked {
        Some(i) => Choice::Picked(i),
        None if outside => Choice::Closed,
        None => Choice::Open,
    }
}
fn style(ctx: &Context) {
    // Space Mono, only for the SpaceKidLabs logo.
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "mono".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/space-mono-latin-400-normal.ttf"
        ))),
    );
    fonts
        .families
        .insert(FontFamily::Name("mono".into()), vec!["mono".into()]);
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = vec2(10., 7.);
    style.spacing.item_spacing = vec2(8., 8.);
    // Room for the whole preset menu: a popup is never higher than this.
    style.spacing.default_area_size = vec2(600., 640.);
    ctx.set_style(style);
    // The zoom follows the window size; Cmd +/- must not change it on its own.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}
impl EditorView {
    /// The theme for menus, dialogs and tooltips. The rest asks for it as it draws.
    fn dress(&mut self, ctx: &Context) {
        self.dressed = theme::index();
        ctx.style_mut(|style| style.visuals = theme::visuals());
    }
    fn show(&mut self, ctx: &Context, setter: &ParamSetter, p: &GendyParams, shared: &Shared) {
        // Chosen here or in another window.
        if self.dressed != theme::index() {
            self.dress(ctx);
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(t().ground))
            .show(ctx, |ui| {
                let grid = Grid(ui.max_rect().min);
                let page = Page {
                    p,
                    shared,
                    setter,
                    grid,
                };
                // Graph paper ties the separate instrument panels together.
                let line = Stroke::new(0.5, t().paper);
                for x in (12..990).step_by(t().paper_step) {
                    ui.painter()
                        .line_segment([grid.at(x as f32, 12.), grid.at(x as f32, 688.)], line);
                }
                for y in (12..690).step_by(t().paper_step) {
                    ui.painter()
                        .line_segment([grid.at(12., y as f32), grid.at(988., y as f32)], line);
                }
                ui.painter().rect_stroke(
                    grid.rect(10., 10., 980., 680.),
                    t().round(14),
                    Stroke::new(1., t().frame),
                    StrokeKind::Inside,
                );
                self.header(ui, &page);
                self.toolbar(ui, &page);
                match self.tab {
                    Tab::Play => play::show(ui, &page, &mut self.resetting),
                    Tab::Detail => detail::show(ui, &page),
                    Tab::Mod => mod_page::show(ui, &page, &mut self.modulation),
                    Tab::Fx => fx_page::show(ui, &page, &mut self.fx),
                }
                footer(ui, &page);
                if self.themes {
                    let names = THEMES.each_ref().map(|t| (t.name, ""));
                    let anchor = grid.rect(24., 14., 120., 48.);
                    match choose_from(ui, "gendy-themes", anchor, &names, theme::index()) {
                        Choice::Open => {}
                        Choice::Closed => self.themes = false,
                        Choice::Picked(i) => {
                            theme::choose(i);
                            self.themes = false;
                        }
                    }
                }
            });
    }
}
/// The editor is laid out at this size and zoomed to fit the window.
pub const WIDTH: f32 = 1000.;
pub const HEIGHT: f32 = 700.;
const MIN_WIDTH: f32 = 700.;
const MAX_WIDTH: f32 = 2000.;
/// How much the editor is zoomed in a window this wide.
pub fn zoom_for(window_width: u32) -> f32 {
    (window_width as f32).clamp(MIN_WIDTH, MAX_WIDTH) / WIDTH
}
/// The window size for a wanted width, in the 10:7 shape and within the limits.
pub fn window_size_for(width: f32) -> (u32, u32) {
    let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
    (
        width.round() as u32,
        (width * HEIGHT / WIDTH).round() as u32,
    )
}
/// A grip in the bottom-right corner. Dragging it shows the new size; letting go asks the
/// host for it, and the zoom follows. The window doesn't change while the pointer is down,
/// because hosts answer a resize at different times and some (Live) keep the bottom edge
/// rather than the top, so the pointer's place in the view would jump with every step.
/// Only the horizontal drag counts; the 10:7 shape gives the height.
/// Returns the size that was asked for.
fn resize_corner(ctx: &Context, state: &EguiState) -> Option<(u32, u32)> {
    let size = 18.;
    let screen = ctx.screen_rect();
    let corner = Rect::from_min_size(screen.max - vec2(size, size), vec2(size, size));
    // This frame's zoom (`zoom_factor()` may already hold the next frame's).
    let zoom = ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.);
    let mut asked = None;
    Area::new(Id::new("resize_corner"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let response = ui.interact(corner, Id::new("resize_grip"), Sense::drag());
            let grab = Id::new("resize_grab");
            let mut wanted = None;
            if let Some(pointer) = response.interact_pointer_pos() {
                // Points times the zoom are window pixels; the window starts at 0, 0.
                let pixels = pointer.x * zoom;
                if response.drag_started() {
                    // Where on the grip the drag began, so the size follows the pointer.
                    let offset = state.size().0 as f32 - pixels;
                    ctx.data_mut(|d| d.insert_temp(grab, offset));
                }
                let offset = ctx.data(|d| d.get_temp::<f32>(grab)).unwrap_or_default();
                wanted = Some(window_size_for(pixels + offset));
            }
            let painter = ui.painter();
            if let Some((w, h)) = wanted.filter(|_| response.dragged()) {
                // The new size, as an outline (it may reach past the window) and in numbers.
                let outline = Rect::from_min_size(screen.min, vec2(w as f32, h as f32) / zoom);
                painter.rect_stroke(
                    outline.shrink(1.),
                    6,
                    Stroke::new(2., t().ink),
                    StrokeKind::Inside,
                );
                let label = format!("{w} × {h}  ·  {:.0}%", zoom_for(w) * 100.);
                let at = outline.max.min(screen.max) - vec2(28., 28.);
                let ink = t().on(t().button);
                let text = painter.layout_no_wrap(label, FontId::monospace(13.), ink);
                let back = Rect::from_min_size(at - text.size(), text.size()).expand(6.);
                painter.rect_filled(back, 6, t().button);
                painter.rect_stroke(back, 6, Stroke::new(1., ink), StrokeKind::Inside);
                painter.galley(back.min + vec2(6., 6.), text, ink);
            }
            if response.drag_stopped() {
                if let Some(wanted) = wanted.filter(|&w| w != state.size()) {
                    state.set_requested_size(wanted);
                    asked = Some(wanted);
                }
            }
            if response.hovered() || response.dragged() {
                ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
            }
            let color = if response.hovered() || response.dragged() {
                t().ink
            } else {
                t().muted
            };
            for i in 1..=3 {
                let d = i as f32 * 4.;
                painter.line_segment(
                    [corner.max - vec2(d + 3., 3.), corner.max - vec2(3., d + 3.)],
                    Stroke::new(1.5, color),
                );
            }
        });
    asked
}
pub fn create(p: Arc<GendyParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    let window = p.editor_state.clone();
    create_egui_editor(
        p.editor_state.clone(),
        (
            EditorView::default(),
            UpdateCheck::new("gendy", "GENDY", env!("CARGO_PKG_VERSION")),
        ),
        |ctx, (view, _)| {
            theme::use_last_choice();
            style(ctx);
            view.dress(ctx);
        },
        move |ctx, setter, (view, update)| {
            ctx.request_repaint_after(Duration::from_millis(33));
            let zoom = zoom_for(window.size().0);
            if (ctx.zoom_factor() - zoom).abs() > f32::EPSILON {
                ctx.set_zoom_factor(zoom);
            }
            view.show(ctx, setter, &p, &shared);
            // Once the host has agreed, new instances open like this too.
            if view.asked.take().is_some_and(|size| size == window.size()) {
                window_size::chosen(window.size().0);
            }
            view.asked = resize_corner(ctx, &window);
            // "Update available" banner (website#110).
            update.show(
                ctx,
                BannerStyle {
                    fill: t().button,
                    ink: t().on(t().button),
                    accent: t().on(t().button),
                    line: t().line,
                },
            );
        },
    )
}
fn note_name(n: i32) -> String {
    let names = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    format!("{}{}", names[n as usize % 12], n / 12 - 1)
}

#[cfg(test)]
mod resize_tests {
    use super::*;

    #[test]
    fn the_corner_keeps_the_shape_and_limits() {
        assert_eq!(window_size_for(1000.), (1000, 700));
        assert_eq!(window_size_for(1400.), (1400, 980));
        assert_eq!(window_size_for(10.), (700, 490));
        assert_eq!(window_size_for(9000.), (2000, 1400));
    }

    #[test]
    fn the_zoom_follows_the_window_width() {
        assert_eq!(zoom_for(1000), 1.);
        assert_eq!(zoom_for(1500), 1.5);
        assert_eq!(zoom_for(100), 0.7);
        assert_eq!(zoom_for(5000), 2.);
    }
}
