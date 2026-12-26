//! The FX tab (NAPKIN "GENDY · FX tab" round 1 picks: 5 tall strips, all 5 free effects on screen
//! and bypassed by default, MULTI signature colours, drag to reorder, no numbers on the strips;
//! "GENDY · polish" round 2, FX 1: a picture in every strip, ON/OFF at the top).
//! The five free SpaceKidLabs signature effects are DIODE, PHASER, CHORUS, DELAY, and REVERB.
use crate::{
    clean_fx_order,
    editor::{choose_from, colored_card, raised, Choice, Page},
    fx::{Setting, N, SPECS},
    fx_pictures, mark_edit,
    sound::set as change,
    theme::{self, t},
    GendyParams,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

#[derive(Default)]
pub struct State {
    /// The slot (0..N) whose mode menu is open.
    mode_menu: Option<usize>,
    /// The slot (0..N) currently being dragged to reorder.
    drag: Option<usize>,
}

impl State {
    pub fn close(&mut self) {
        self.mode_menu = None;
        self.drag = None;
    }
}

/// A knob's label: its name in the effect, in full where that shortens it.
fn knob_label(s: &str) -> String {
    match s {
        "FEEDBK" => return "Feedback".into(),
        "PRE" => return "Pre-delay".into(),
        _ => {}
    }
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_string() + &c.as_str().to_lowercase())
        .unwrap_or_default()
}

fn read_order(p: &GendyParams) -> [usize; N] {
    p.fx_order
        .read()
        .map(|o| clean_fx_order(*o))
        .unwrap_or(crate::fx::DEFAULT_ORDER)
}

fn write_order(setter: &ParamSetter, p: &GendyParams, order: [usize; N]) {
    if let Ok(mut o) = p.fx_order.write() {
        *o = order.map(|i| i as u8);
    }
    mark_edit(setter, p);
}

/// Contrasting knob arc colour for effect `fx` (or Mix).
fn arc_color(fx: usize, is_mix: bool) -> Color32 {
    if is_mix {
        return t().arcs[1];
    }
    match fx {
        1 => t().chorus_arc,
        4 => t().arcs[0], // PHASER
        _ => t().arcs[1], // DIODE, DELAY, REVERB
    }
}

/// Softly desaturates/dims a colour toward the neutral card surface when a strip is bypassed.
pub(crate) fn dim(c: Color32, on: bool) -> Color32 {
    if on {
        c
    } else {
        let off = t().strip_off;
        let blend = |a: u8, b: u8| ((a as f32 * 0.45) + (b as f32 * 0.55)).round() as u8;
        Color32::from_rgb(
            blend(c.r(), off.r()),
            blend(c.g(), off.g()),
            blend(c.b(), off.b()),
        )
    }
}

/// Six dots: the strip's drag handle.
fn grip(ui: &Ui, at: Pos2, color: Color32) {
    for dx in [0., 4.] {
        for dy in [-4., 0., 4.] {
            ui.painter().circle_filled(at + vec2(dx, dy), 1.1, color);
        }
    }
}

/// Horizontal dotted divider inside a strip.
fn h_dots(ui: &Ui, x1: f32, x2: f32, y: f32, color: Color32) {
    let mut x = x1;
    while x <= x2 {
        ui.painter().circle_filled(pos2(x, y), 0.7, color);
        x += 6.;
    }
}

/// Small downward triangle caret.
fn caret(ui: &Ui, at: Pos2, color: Color32) {
    ui.painter().add(Shape::convex_polygon(
        vec![
            at + vec2(-3.8, -2.),
            at + vec2(3.8, -2.),
            at + vec2(0., 3.2),
        ],
        color,
        Stroke::NONE,
    ));
}

pub(crate) fn show(ui: &mut Ui, page: &Page, st: &mut State) {
    let g = page.grid;
    let gap = 12.5;
    let w = 182.;
    let h = 538.;
    let y = 122.;
    let slot_rect = |i: usize| g.rect(20. + i as f32 * (w + gap), y, w, h);

    let mut order = read_order(page.p);

    for (slot, &fx) in order.iter().enumerate() {
        let r = slot_rect(slot);
        if slot > 0 {
            ui.painter().text(
                pos2(r.left() - gap / 2., r.center().y),
                Align2::CENTER_CENTER,
                "›",
                FontId::monospace(13.),
                t().muted,
            );
        }
        strip(ui, page, st, r, slot, fx);
    }

    // Dragging a strip by its header onto another slot reorders the chain.
    if let Some(from) = st.drag {
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let released = ui.input(|i| i.pointer.any_released());
        if let Some(pos) = pointer {
            if let Some(to) = (0..N).find(|&j| slot_rect(j).contains(pos)) {
                if to != from {
                    let target = slot_rect(to);
                    let (c, round) = (t().chosen, t().round(14));
                    let tint = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 55);
                    ui.painter().rect_filled(target, round, tint);
                    let edge = Stroke::new(3., t().ink);
                    ui.painter()
                        .rect_stroke(target, round, edge, StrokeKind::Inside);
                }
                if released && to != from {
                    let fx = order[from];
                    if from < to {
                        for k in from..to {
                            order[k] = order[k + 1];
                        }
                    } else {
                        for k in (to + 1..=from).rev() {
                            order[k] = order[k - 1];
                        }
                    }
                    order[to] = fx;
                    write_order(page.setter, page.p, order);
                }
            }
            if !released {
                let name = SPECS[order[from]].name;
                let tag = Rect::from_center_size(pos + vec2(0., -18.), vec2(106., 28.));
                let painter = ui
                    .painter()
                    .clone()
                    .with_layer_id(LayerId::new(Order::Tooltip, Id::new("fx-drag-tag")));
                let (round, shade) = (t().round(9), Color32::from_black_alpha(48));
                painter.rect_filled(tag.translate(vec2(3., 3.)), round, shade);
                painter.rect_filled(tag, round, t().solid(t().strip(order[from])));
                theme::outline(&painter, tag, round, 2.);
                painter.text(
                    tag.center(),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::monospace(12.),
                    t().ink,
                );
            }
        }
        if released || pointer.is_none() {
            st.drag = None;
        }
    }

    if let Some(slot) = st.mode_menu {
        if slot < N {
            mode_menu(ui, page, st, slot_rect(slot), order[slot]);
        } else {
            st.mode_menu = None;
        }
    }
}

/// The mode selector of the strip at `strip`.
fn mode_rect(strip: Rect) -> Rect {
    Rect::from_min_size(strip.min + vec2(12., 158.), vec2(strip.width() - 24., 28.))
}

fn strip(ui: &mut Ui, page: &Page, st: &mut State, r: Rect, slot: usize, fx: usize) {
    let spec = &SPECS[fx];
    let f = &page.p.fx[fx];
    let on = f.on.value();

    let card_fill = if on { t().strip(fx) } else { t().strip_off };
    colored_card(ui, r, card_fill);
    if st.drag == Some(slot) {
        ui.painter().rect_stroke(
            r.shrink(2.),
            t().round(12),
            Stroke::new(2., t().ink.gamma_multiply(0.45)),
            StrokeKind::Inside,
        );
    }

    // Header: grip + effect name (no numbers), draggable to reorder, up to the ON/OFF switch.
    let header_rect = Rect::from_min_size(r.min + vec2(4., 4.), vec2(106., 40.));
    let drag_resp = ui
        .interact(
            header_rect,
            ui.id().with("fx-drag").with(slot),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text("Drag left or right to reorder the effect chain");
    if drag_resp.drag_started() {
        st.drag = Some(slot);
        st.mode_menu = None;
    }
    let grip_col = if drag_resp.hovered() || st.drag == Some(slot) {
        t().ink
    } else {
        t().ink.gamma_multiply(0.55)
    };
    grip(ui, r.min + vec2(13., 24.), grip_col);
    ui.painter().text(
        r.min + vec2(27., 24.),
        Align2::LEFT_CENTER,
        spec.name,
        FontId::monospace(12.),
        if on { t().ink } else { t().muted },
    );

    let mode_idx = (f.mode.value().max(0) as usize).min(spec.modes.len() - 1);
    let setting = Setting {
        on,
        mode: mode_idx,
        k: std::array::from_fn(|j| f.knob(j).value()),
        mix: f.mix.value(),
    };
    fx_pictures::show(
        ui,
        Rect::from_min_size(r.min + vec2(12., 46.), vec2(r.width() - 24., 104.)),
        fx,
        &setting,
        std::array::from_fn(|j| f.knob(j).modulated_normalized_value()),
        &page.shared.sweep,
    );

    // Mode selector pill.
    let mode_label = spec.modes[mode_idx];
    let mode_rect = mode_rect(r);
    let open = st.mode_menu == Some(slot);
    let mode_resp = ui
        .interact(
            mode_rect,
            ui.id().with("fx-mode").with(slot),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(spec.mode_hints[mode_idx]);
    let mode_fill = if open {
        t().chosen
    } else if mode_resp.hovered() {
        t().hover
    } else {
        t().button
    };
    let lit = on || open || mode_resp.hovered();
    let mode_ink = dim(t().on(mode_fill), lit);
    let round = t().round(8);
    ui.painter()
        .rect_filled(mode_rect, round, dim(mode_fill, lit));
    if t().outline > 0. {
        let edge = Stroke::new(1.7 * t().outline / 2., dim(t().line, lit));
        ui.painter()
            .rect_stroke(mode_rect, round, edge, StrokeKind::Inside);
    }
    ui.painter().text(
        pos2(mode_rect.left() + 10., mode_rect.center().y),
        Align2::LEFT_CENTER,
        mode_label,
        FontId::monospace(10.5),
        mode_ink,
    );
    caret(
        ui,
        pos2(mode_rect.right() - 12., mode_rect.center().y),
        mode_ink,
    );
    if mode_resp.clicked() {
        st.mode_menu = if open { None } else { Some(slot) };
    }

    // Hero knob (k1).
    let cx = r.center().x;
    fx_knob(
        ui,
        page.setter,
        f.knob(0),
        pos2(cx, r.top() + 235.),
        29.,
        &knob_label(spec.knobs[0].name),
        arc_color(fx, false),
        spec.knobs[0].hint,
        on,
        vec2(80., 23.),
    );

    h_dots(
        ui,
        r.left() + 14.,
        r.right() - 14.,
        r.top() + 322.,
        t().ink.gamma_multiply(if on { 0.4 } else { 0.25 }),
    );

    // 2x2 grid of medium knobs: k2, k3 on row 1; k4, Mix on row 2.
    let cols = [r.left() + 48., r.right() - 48.];
    let row1_y = r.top() + 361.;
    let row2_y = r.top() + 459.;
    fx_knob(
        ui,
        page.setter,
        f.knob(1),
        pos2(cols[0], row1_y),
        21.,
        &knob_label(spec.knobs[1].name),
        arc_color(fx, false),
        spec.knobs[1].hint,
        on,
        vec2(70., 20.),
    );
    fx_knob(
        ui,
        page.setter,
        f.knob(2),
        pos2(cols[1], row1_y),
        21.,
        &knob_label(spec.knobs[2].name),
        arc_color(fx, false),
        spec.knobs[2].hint,
        on,
        vec2(70., 20.),
    );
    fx_knob(
        ui,
        page.setter,
        f.knob(3),
        pos2(cols[0], row2_y),
        21.,
        &knob_label(spec.knobs[3].name),
        arc_color(fx, false),
        spec.knobs[3].hint,
        on,
        vec2(70., 20.),
    );
    fx_knob(
        ui,
        page.setter,
        &f.mix,
        pos2(cols[1], row2_y),
        21.,
        "Mix",
        arc_color(fx, true),
        "Dry / wet balance",
        on,
        vec2(70., 20.),
    );

    // ON / OFF switch at the top right.
    let btn_rect = Rect::from_min_size(r.min + vec2(114., 11.), vec2(56., 26.));
    let resp = ui
        .interact(btn_rect, ui.id().with("fx-on").with(slot), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if on {
            "Bypass this effect"
        } else {
            "Turn this effect on"
        });
    let now = if on { t().chosen } else { t().button };
    let fill = if resp.is_pointer_button_down_on() {
        t().chosen
    } else if resp.hovered() {
        now.gamma_multiply(0.95)
    } else {
        now
    };
    raised(ui, btn_rect, 8, fill);
    let label = if on { "ON" } else { "OFF" };
    let dot_at = btn_rect.center() - vec2(12., 0.);
    if on {
        ui.painter().circle_filled(dot_at, 3.4, t().lamp);
    }
    ui.painter()
        .circle_stroke(dot_at, 3.4, Stroke::new(1.2, t().on(fill)));
    ui.painter().text(
        btn_rect.center() + vec2(6., 0.),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.),
        t().on(fill),
    );
    if resp.clicked() {
        change(page.setter, &f.on, !on);
    }
}

/// A GENDY-styled knob at radius `radius` (29 for hero, 21 for secondary/Mix), softly dimmed when
/// the strip is bypassed.
#[allow(clippy::too_many_arguments)]
fn fx_knob<P: Param>(
    ui: &mut Ui,
    setter: &ParamSetter,
    p: &P,
    center: Pos2,
    radius: f32,
    label: &str,
    color: Color32,
    hint: &str,
    on: bool,
    pill_size: Vec2,
) {
    let big = radius >= 25.;
    let hit = if big {
        Rect::from_center_size(center + vec2(0., 16.), vec2(96., 112.))
    } else {
        Rect::from_center_size(center + vec2(0., 12.), vec2(78., 86.))
    };
    let response = ui.interact(hit, ui.id().with(p.name()), Sense::click_and_drag());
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
    let shape = if big {
        theme::KnobShape {
            radius,
            ticks: (radius + 7., 24, 0.95),
            arc: (radius + 5., 28, 4.4, 2.4),
            edge: 2.,
            pointer: (radius * 0.54, radius * 0.86, 3.3),
        }
    } else {
        theme::KnobShape {
            radius,
            ticks: (radius + 5.5, 18, 0.8),
            arc: (radius + 4., 20, 3.6, 2.),
            edge: 1.7,
            pointer: (radius * 0.54, radius * 0.86, 2.6),
        }
    };
    let tint = (on, |c| dim(c, on));
    theme::knob(ui.painter(), center, &shape, v, color, tint);
    let ink = dim(t().ink, on);

    let label_y = center.y + radius + if big { 17. } else { 13. };
    ui.painter().text(
        pos2(center.x, label_y),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(if big { 12. } else { 10.5 }),
        ink,
    );
    let pill_y = label_y + if big { 21. } else { 17. };
    let value_rect = Rect::from_center_size(pos2(center.x, pill_y), pill_size);
    let (fill, line) = (dim(t().value, on), dim(t().value_line, on));
    theme::value_box(ui.painter(), value_rect, fill, line);
    ui.painter().text(
        value_rect.center(),
        Align2::CENTER_CENTER,
        p.normalized_value_to_string(v, true),
        FontId::monospace(if big { 10.8 } else { 9.8 }),
        dim(t().on(t().value), on),
    );

    response.on_hover_text(format!(
        "{hint}\nDrag or scroll to adjust · Shift for precision · Double-click to reset"
    ));
}

/// The menu of an effect's modes.
fn mode_menu(ui: &Ui, page: &Page, st: &mut State, strip_rect: Rect, fx: usize) {
    let spec = &SPECS[fx];
    let f = &page.p.fx[fx];
    let now = (f.mode.value().max(0) as usize).min(spec.modes.len() - 1);
    let modes = spec.modes.iter().zip(spec.mode_hints);
    let names: Vec<(&str, &str)> = modes.map(|(name, hint)| (*name, *hint)).collect();
    match choose_from(ui, "gendy-fx-mode-menu", mode_rect(strip_rect), &names, now) {
        Choice::Open => {}
        Choice::Closed => st.mode_menu = None,
        Choice::Picked(i) => {
            change(page.setter, &f.mode, i as i32);
            st.mode_menu = None;
        }
    }
}
