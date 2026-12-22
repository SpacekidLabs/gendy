//! The FX tab (NAPKIN "GENDY · FX tab" round 1 picks: 5 tall strips, all 5 free effects on screen
//! and bypassed by default, MULTI signature colours, drag to reorder, no numbers on the strips;
//! "GENDY · polish" round 2, FX 1: a picture in every strip, ON/OFF at the top).
//! The five free SpaceKidLabs signature effects are DIODE, PHASER, CHORUS, DELAY, and REVERB.
use crate::{
    clean_fx_order,
    editor::{colored_card, surface, Page, BG, BLUE, CORAL, GREEN, GRID, INK, MINT, MUTED, PANEL},
    fx::{rgb, Setting, N, SPECS},
    fx_pictures, mark_edit,
    sound::set as change,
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

/// MULTI signature colour for effect `fx`.
pub(crate) fn multi_fill(fx: usize) -> Color32 {
    let [r, g, b] = rgb(SPECS[fx].colour[0]);
    Color32::from_rgb(r, g, b)
}

/// Contrasting knob arc colour for effect `fx` (or Mix).
fn arc_color(fx: usize, is_mix: bool) -> Color32 {
    if is_mix {
        return MINT;
    }
    match fx {
        1 => BLUE,  // CHORUS (teal) -> blue arc
        4 => CORAL, // PHASER (lime-yellow) -> coral arc
        _ => MINT,  // DIODE, DELAY, REVERB -> mint arc
    }
}

/// Softly desaturates/dims a colour toward the neutral card surface when a strip is bypassed.
pub(crate) fn dim(c: Color32, on: bool) -> Color32 {
    if on {
        c
    } else {
        let blend = |a: u8, b: u8| ((a as f32 * 0.45) + (b as f32 * 0.55)).round() as u8;
        Color32::from_rgb(
            blend(c.r(), PANEL.r()),
            blend(c.g(), PANEL.g()),
            blend(c.b(), PANEL.b()),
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
                MUTED,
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
                    ui.painter().rect_filled(
                        target,
                        14,
                        Color32::from_rgba_unmultiplied(166, 244, 183, 55),
                    );
                    ui.painter()
                        .rect_stroke(target, 14, Stroke::new(3., INK), StrokeKind::Inside);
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
                painter.rect_filled(
                    tag.translate(vec2(3., 3.)),
                    9,
                    Color32::from_black_alpha(48),
                );
                painter.rect_filled(tag, 9, multi_fill(order[from]));
                painter.rect_stroke(tag, 9, Stroke::new(2., INK), StrokeKind::Inside);
                painter.text(
                    tag.center(),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::monospace(12.),
                    INK,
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

    let card_fill = if on { multi_fill(fx) } else { PANEL };
    colored_card(ui, r, card_fill);
    if st.drag == Some(slot) {
        ui.painter().rect_stroke(
            r.shrink(2.),
            12,
            Stroke::new(2., INK.gamma_multiply(0.45)),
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
        INK
    } else {
        INK.gamma_multiply(0.55)
    };
    grip(ui, r.min + vec2(13., 24.), grip_col);
    ui.painter().text(
        r.min + vec2(27., 24.),
        Align2::LEFT_CENTER,
        spec.name,
        FontId::monospace(12.),
        if on { INK } else { MUTED },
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
        MINT
    } else if mode_resp.hovered() {
        GRID
    } else if on {
        BG
    } else {
        dim(BG, false)
    };
    let mode_stroke = if on || open || mode_resp.hovered() {
        INK
    } else {
        dim(INK, false)
    };
    ui.painter().rect_filled(mode_rect, 8, mode_fill);
    ui.painter().rect_stroke(
        mode_rect,
        8,
        Stroke::new(1.7, mode_stroke),
        StrokeKind::Inside,
    );
    ui.painter().text(
        pos2(mode_rect.left() + 10., mode_rect.center().y),
        Align2::LEFT_CENTER,
        mode_label,
        FontId::monospace(10.5),
        mode_stroke,
    );
    caret(
        ui,
        pos2(mode_rect.right() - 12., mode_rect.center().y),
        mode_stroke,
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
        INK.gamma_multiply(if on { 0.4 } else { 0.25 }),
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
    let fill = if resp.is_pointer_button_down_on() {
        MINT
    } else if resp.hovered() {
        (if on { MINT } else { BG }).gamma_multiply(0.95)
    } else if on {
        MINT
    } else {
        BG
    };
    surface(ui, btn_rect, 8, fill);
    let label = if on { "ON" } else { "OFF" };
    let dot_at = btn_rect.center() - vec2(12., 0.);
    if on {
        ui.painter().circle_filled(dot_at, 3.4, GREEN);
    }
    ui.painter()
        .circle_stroke(dot_at, 3.4, Stroke::new(1.2, INK));
    ui.painter().text(
        btn_rect.center() + vec2(6., 0.),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.),
        INK,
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
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    let dot_r = radius + if big { 7. } else { 5.5 };
    let arc_r = radius + if big { 5. } else { 4. };
    let ink = dim(INK, on);
    let arc_col = dim(color, on);

    let arc = |amount: f32, r: f32| -> Vec<Pos2> {
        let segs = if big { 28 } else { 20 };
        (0..=segs)
            .map(|i| {
                let a = start + sweep * amount * i as f32 / segs as f32;
                center + vec2(a.cos(), a.sin()) * r
            })
            .collect()
    };
    let n_dots = if big { 24 } else { 18 };
    for i in 0..=n_dots {
        let a = start + sweep * i as f32 / n_dots as f32;
        ui.painter().circle_filled(
            center + vec2(a.cos(), a.sin()) * dot_r,
            if big { 0.95 } else { 0.8 },
            ink,
        );
    }
    ui.painter().add(Shape::line(
        arc(v.max(0.001), arc_r),
        Stroke::new(if big { 4.4 } else { 3.6 }, ink),
    ));
    ui.painter().add(Shape::line(
        arc(v.max(0.001), arc_r),
        Stroke::new(if big { 2.4 } else { 2.0 }, arc_col),
    ));
    ui.painter().circle_filled(
        center + vec2(1., 2.),
        radius,
        Color32::from_black_alpha(if on { 28 } else { 14 }),
    );
    ui.painter().circle_filled(center, radius, PANEL);
    ui.painter().circle_stroke(
        center - vec2(0.5, 0.5),
        radius - 2.,
        Stroke::new(1., Color32::from_white_alpha(if on { 150 } else { 90 })),
    );
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(if big { 2. } else { 1.7 }, ink));
    let a = start + sweep * v;
    let dir = vec2(a.cos(), a.sin());
    ui.painter().line_segment(
        [
            center + dir * (radius * 0.54),
            center + dir * (radius * 0.86),
        ],
        Stroke::new(if big { 3.3 } else { 2.6 }, ink),
    );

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
    let pill_fill = dim(Color32::from_rgb(229, 255, 225), on);
    let pill_border = dim(GREEN, on);
    ui.painter().rect_filled(value_rect, 7, pill_fill);
    ui.painter().rect_stroke(
        value_rect,
        7,
        Stroke::new(1.2, pill_border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        value_rect.center(),
        Align2::CENTER_CENTER,
        p.normalized_value_to_string(v, true),
        FontId::monospace(if big { 10.8 } else { 9.8 }),
        ink,
    );

    response.on_hover_text(format!(
        "{hint}\nDrag or scroll to adjust · Shift for precision · Double-click to reset"
    ));
}

/// Custom GENDY-styled mode dropdown menu (never a system/framework default popup).
fn mode_menu(ui: &Ui, page: &Page, st: &mut State, strip_rect: Rect, fx: usize) {
    let spec = &SPECS[fx];
    let f = &page.p.fx[fx];
    let now = (f.mode.value().max(0) as usize).min(spec.modes.len() - 1);

    let row_h = 26.;
    let pad = 6.;
    let w = strip_rect.width() - 24.;
    let h = pad * 2. + row_h * spec.modes.len() as f32;
    let anchor = mode_rect(strip_rect);
    let screen = ui.ctx().screen_rect();
    let x = anchor
        .left()
        .min(screen.right() - 12. - w)
        .max(screen.left() + 12.);
    let y = (anchor.bottom() + 4.)
        .min(screen.bottom() - 12. - h)
        .max(screen.top() + 12.);
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));

    let mut picked = None;
    Area::new(Id::new("gendy-fx-mode-menu"))
        .order(Order::Foreground)
        .fixed_pos(r.min)
        .show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(r.size(), Sense::click());
            let painter = ui.painter();
            painter.rect_filled(r.translate(vec2(3., 3.)), 10, Color32::from_black_alpha(48));
            painter.rect_filled(r, 10, BG);
            painter.rect_stroke(r, 10, Stroke::new(2., INK), StrokeKind::Inside);

            for (i, &name) in spec.modes.iter().enumerate() {
                let rr = Rect::from_min_size(
                    r.min + vec2(pad, pad + row_h * i as f32),
                    vec2(w - pad * 2., row_h),
                );
                let resp = ui
                    .interact(rr, Id::new("gendy-fx-mode-item").with(i), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(spec.mode_hints[i]);
                let sel = i == now;
                if sel {
                    ui.painter().rect_filled(rr, 7, MINT);
                    ui.painter()
                        .rect_stroke(rr, 7, Stroke::new(1.4, INK), StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_filled(rr, 7, GRID);
                }
                ui.painter().text(
                    pos2(rr.left() + 10., rr.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::monospace(11.),
                    INK,
                );
                if resp.clicked() {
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
    if let Some(i) = picked {
        change(page.setter, &f.mode, i as i32);
        st.mode_menu = None;
    } else if outside {
        st.mode_menu = None;
    }
}
