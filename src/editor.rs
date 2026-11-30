use crate::{
    browser::Browser, detail, play, sound::set as change, GendyParams, Limits, Probability, Shared,
};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui::*};
use std::{
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
// Pastel instrument surfaces, with a single dark ink for outlines and labels.
pub(crate) const BG: Color32 = Color32::from_rgb(251, 247, 229);
pub(crate) const PANEL: Color32 = Color32::from_rgb(230, 229, 235);
pub(crate) const LINE: Color32 = Color32::from_rgb(24, 35, 42);
pub(crate) const INK: Color32 = LINE;
pub(crate) const MUTED: Color32 = Color32::from_rgb(65, 79, 85);
pub(crate) const MINT: Color32 = Color32::from_rgb(166, 244, 183);
pub(crate) const CORAL: Color32 = Color32::from_rgb(255, 165, 132);
pub(crate) const BLUE: Color32 = Color32::from_rgb(125, 215, 247);
pub(crate) const PINK: Color32 = Color32::from_rgb(247, 176, 216);
pub(crate) const LILAC: Color32 = Color32::from_rgb(190, 175, 249);
pub(crate) const YELLOW: Color32 = Color32::from_rgb(255, 231, 128);
pub(crate) const GRID: Color32 = Color32::from_rgb(227, 225, 208);
const GREEN: Color32 = Color32::from_rgb(70, 171, 104);

pub(crate) fn surface(ui: &Ui, rect: Rect, radius: u8, fill: Color32) {
    ui.painter().rect_filled(rect, radius, fill);
    // A fine inset highlight gives the flat color a little enamel depth.
    ui.painter().rect_stroke(
        rect.shrink(2.),
        radius.saturating_sub(2),
        Stroke::new(1., Color32::from_white_alpha(90)),
        StrokeKind::Inside,
    );
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(2., LINE), StrokeKind::Inside);
}
pub(crate) fn colored_card(ui: &Ui, rect: Rect, fill: Color32) {
    surface(ui, rect, 14, fill);
}
pub(crate) fn dotted_divider(ui: &Ui, x: f32, top: f32, bottom: f32) {
    let mut y = top;
    while y < bottom {
        ui.painter().circle_filled(pos2(x, y), 0.65, MUTED);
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
        MINT
    } else if response.hovered() {
        fill.gamma_multiply(0.95)
    } else {
        fill
    };
    surface(ui, rect, 9, fill);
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
        INK,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}
pub(crate) fn button(ui: &mut Ui, rect: Rect, label: &str, active: bool) -> Response {
    tinted_button(ui, rect, label, if active { MINT } else { PANEL })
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
    if response.double_clicked() {
        change(setter, p, p.default_plain_value());
    }
    let v = p.unmodulated_normalized_value();
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    let arc = |amount: f32, radius: f32| -> Vec<Pos2> {
        (0..=48)
            .map(|i| {
                let a = start + sweep * amount * i as f32 / 48.;
                center + vec2(a.cos(), a.sin()) * radius
            })
            .collect()
    };
    for i in 0..=30 {
        let a = start + sweep * i as f32 / 30.;
        ui.painter()
            .circle_filled(center + vec2(a.cos(), a.sin()) * 34., 0.95, INK);
    }
    ui.painter()
        .add(Shape::line(arc(v.max(0.001), 32.), Stroke::new(4.5, INK)));
    ui.painter()
        .add(Shape::line(arc(v.max(0.001), 32.), Stroke::new(2.5, color)));
    ui.painter()
        .circle_filled(center + vec2(1., 2.), 27., Color32::from_black_alpha(28));
    ui.painter().circle_filled(center, 27., PANEL);
    ui.painter().circle_stroke(
        center - vec2(0.5, 0.5),
        25.,
        Stroke::new(1., Color32::from_white_alpha(150)),
    );
    ui.painter()
        .circle_stroke(center, 27., Stroke::new(2., INK));
    let a = start + sweep * v;
    let direction = vec2(a.cos(), a.sin());
    ui.painter().line_segment(
        [center + direction * 15., center + direction * 23.],
        Stroke::new(3.5, INK),
    );
    ui.painter().text(
        center + vec2(0., 41.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.),
        INK,
    );
    let value_rect = Rect::from_center_size(center + vec2(0., 61.), vec2(77., 23.));
    ui.painter()
        .rect_filled(value_rect, 7, Color32::from_rgb(229, 255, 225));
    ui.painter()
        .rect_stroke(value_rect, 7, Stroke::new(1.2, GREEN), StrokeKind::Inside);
    ui.painter().text(
        value_rect.center(),
        Align2::CENTER_CENTER,
        p.normalized_value_to_string(v, true),
        FontId::monospace(11.),
        INK,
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
        mono(ui, self.grid.at(x, y), label, 12., INK);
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
        let fill = if p.value() { MINT } else { off };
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
            let fill = if p.value() == *value { MINT } else { BG };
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
#[derive(Default)]
pub struct EditorView {
    pub detail: bool,
    pub resetting: bool,
    browser: Browser,
}
impl EditorView {
    fn header(&mut self, ui: &mut Ui, page: &Page) {
        let g = page.grid;
        colored_card(ui, g.rect(10., 10., 980., 60.), BLUE);
        for (x, y, r) in [
            (34., 41., 5.),
            (46., 27., 4.),
            (53., 53., 4.5),
            (64., 36., 3.5),
        ] {
            ui.painter().circle_filled(g.at(x, y), r, INK);
        }
        // Offset ink lettering echoes the reference's dimensional wordmark.
        let word = g.at(80., 12.);
        for offset in [vec2(3., 5.), vec2(-1., 0.), vec2(1., 0.), vec2(0., -1.)] {
            text(ui, word + offset, "GENDY", 41., INK);
        }
        for offset in [
            Vec2::ZERO,
            vec2(-0.6, 0.),
            vec2(0.6, 0.),
            vec2(0., -0.6),
            vec2(0., 0.6),
        ] {
            text(ui, word + offset, "GENDY", 41., BG);
        }
        mono(ui, g.at(250., 27.), "A LIVING WAVEFORM", 10., INK);
        mono(ui, g.at(250., 43.), "DYNAMIC STOCHASTIC SYNTHESIS", 8., INK);
        self.browser.menu(
            ui,
            page.p,
            page.setter,
            page.shared,
            [
                g.rect(490., 24., 30., 32.),
                g.rect(528., 24., 188., 32.),
                g.rect(724., 24., 30., 32.),
            ],
        );
        self.browser.chance(
            ui,
            page.p,
            page.setter,
            page.shared,
            [g.rect(770., 24., 78., 32.), g.rect(856., 24., 58., 32.)],
        );
        tinted_button(ui, g.rect(940., 24., 32., 32.), "?", BG).on_hover_text(
            "GENDY · A living waveform\nPlay MIDI, or press Drone: it holds the last note you played.\nDrag the mutation field to change time and amplitude drift.\nDrag or scroll knobs; Shift gives fine control. Double-click resets.\nDetail has the walk macros, the second oscillator and the playing settings.",
        );
    }
    fn toolbar(&mut self, ui: &mut Ui, page: &Page) {
        let (g, p, setter) = (page.grid, page.p, page.setter);
        if button(ui, g.rect(20., 80., 100., 32.), "PLAY", !self.detail).clicked() {
            self.detail = false;
        }
        if button(ui, g.rect(128., 80., 100., 32.), "DETAIL", self.detail).clicked() {
            self.detail = true;
        }
        dotted_divider(ui, g.at(245., 0.).x, g.at(0., 80.).y, g.at(0., 112.).y);
        if button(ui, g.rect(262., 80., 88., 32.), "POLY / 8", !p.mono.value()).clicked() {
            change(setter, &p.mono, false);
        }
        if button(ui, g.rect(358., 80., 88., 32.), "MONO", p.mono.value())
            .on_hover_text(
                "Last-note priority with legato and glide. The drone remains independent.",
            )
            .clicked()
        {
            change(setter, &p.mono, true);
        }
        page.switch(
            ui,
            g.rect(454., 80., 88., 32.),
            &p.mts_esp,
            "MTS-ESP",
            PANEL,
            "Follow the MTS-ESP tuning master. Turn off for standard 12-tone equal temperament.",
        );
        let on = p.mts_esp.value();
        let connected = on && page.shared.mts_connected.load(Ordering::Relaxed);
        let status = match (connected, on) {
            (true, _) => "LINKED",
            (_, true) => "WAITING",
            _ => "12-TET",
        };
        ui.painter()
            .circle_filled(g.at(556., 96.), 4., if connected { MINT } else { PANEL });
        ui.painter()
            .circle_stroke(g.at(556., 96.), 4., Stroke::new(1.2, INK));
        mono(ui, g.at(566., 90.), status, 10., INK);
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
                YELLOW,
                "Hold the last note played (C3 if none). Play over it freely: it keeps its pitch until you switch it off.",
            );
        });
        if tinted_button(ui, g.rect(904., 80., 76., 32.), "PANIC", PINK).clicked() {
            change(setter, &p.drone, false);
            page.shared.panic.store(true, Ordering::Relaxed);
        }
    }
}
fn footer(ui: &Ui, page: &Page) {
    let g = page.grid;
    let voices = page.shared.voices.load(Ordering::Relaxed);
    for i in 0..8 {
        let fill = if i < voices { GREEN } else { INK };
        ui.painter()
            .circle_filled(g.at(30. + i as f32 * 12., 675.), 3., fill);
    }
    mono(
        ui,
        g.at(128., 669.),
        format!("{voices} OF 8 VOICES"),
        9.,
        MUTED,
    );
    mono(
        ui,
        g.at(330., 669.),
        "PLAY MIDI OR PRESS DRONE  ·  SHIFT + DRAG FOR FINE CONTROL",
        9.,
        MUTED,
    );
    let peak = page.shared.peak.load(Ordering::Relaxed);
    let level = (20. * peak.max(0.000001).log10() + 60.) / 60.;
    for i in 0..24 {
        let fill = match i as f32 / 24. < level {
            true if i > 20 => CORAL,
            true => GREEN,
            false => MUTED,
        };
        ui.painter()
            .rect_filled(g.rect(816. + i as f32 * 4., 670., 2., 9.), 1, fill);
    }
    mono(
        ui,
        g.at(928., 669.),
        concat!("v", env!("CARGO_PKG_VERSION")),
        9.,
        MUTED,
    );
}
fn style(ctx: &Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::light();
    style.visuals.override_text_color = Some(INK);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG;
    style.visuals.window_stroke = Stroke::new(2., LINE);
    style.visuals.widgets.inactive.bg_fill = BG;
    style.visuals.widgets.hovered.bg_fill = BG;
    style.visuals.widgets.active.bg_fill = MINT;
    style.visuals.widgets.noninteractive.bg_fill = PANEL;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
    style.spacing.button_padding = vec2(10., 7.);
    style.visuals.widgets.inactive.weak_bg_fill = BG;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.corner_radius = CornerRadius::same(8);
        widget.bg_stroke = Stroke::new(1.5, LINE);
    }
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.5, LINE);
    style.visuals.widgets.hovered.weak_bg_fill = BG;
    style.visuals.widgets.active.weak_bg_fill = MINT;
    style.visuals.selection.bg_fill = MINT;
    style.spacing.item_spacing = vec2(8., 8.);
    ctx.set_style(style);
}
impl EditorView {
    fn show(&mut self, ctx: &Context, setter: &ParamSetter, p: &GendyParams, shared: &Shared) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let grid = Grid(ui.max_rect().min);
                let page = Page {
                    p,
                    shared,
                    setter,
                    grid,
                };
                // Cream graph paper ties the separate instrument panels together.
                let line = Stroke::new(0.5, GRID);
                for x in (12..990).step_by(18) {
                    ui.painter()
                        .line_segment([grid.at(x as f32, 12.), grid.at(x as f32, 688.)], line);
                }
                for y in (12..690).step_by(18) {
                    ui.painter()
                        .line_segment([grid.at(12., y as f32), grid.at(988., y as f32)], line);
                }
                ui.painter().rect_stroke(
                    grid.rect(10., 10., 980., 680.),
                    14,
                    Stroke::new(1., LINE),
                    StrokeKind::Inside,
                );
                self.header(ui, &page);
                self.toolbar(ui, &page);
                if self.detail {
                    detail::show(ui, &page);
                } else {
                    play::show(ui, &page, &mut self.resetting);
                }
                footer(ui, &page);
            });
    }
}
pub fn create(p: Arc<GendyParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        p.editor_state.clone(),
        EditorView::default(),
        |ctx, _| style(ctx),
        move |ctx, setter, view| {
            ctx.request_repaint_after(Duration::from_millis(33));
            view.show(ctx, setter, &p, &shared);
        },
    )
}
fn note_name(n: i32) -> String {
    let names = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    format!("{}{}", names[n as usize % 12], n / 12 - 1)
}
