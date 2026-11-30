use crate::{advanced::set as change, GendyParams, Limits, Probability, Shared, StartShape};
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
const BLUE: Color32 = Color32::from_rgb(125, 215, 247);
const PINK: Color32 = Color32::from_rgb(247, 176, 216);
const LILAC: Color32 = Color32::from_rgb(190, 175, 249);
const YELLOW: Color32 = Color32::from_rgb(255, 231, 128);
const GRID: Color32 = Color32::from_rgb(227, 225, 208);
const GREEN: Color32 = Color32::from_rgb(70, 171, 104);

fn surface(ui: &Ui, rect: Rect, radius: u8, fill: Color32) {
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
fn colored_card(ui: &Ui, rect: Rect, fill: Color32) {
    surface(ui, rect, 14, fill);
}
fn dotted_divider(ui: &Ui, x: f32, top: f32, bottom: f32) {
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
pub(crate) fn card(ui: &Ui, rect: Rect) {
    colored_card(ui, rect, MINT);
}
fn tinted_button(ui: &mut Ui, rect: Rect, label: &str, fill: Color32) -> Response {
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
        FontId::proportional(if label.len() > 10 || rect.width() < 56. {
            10.
        } else {
            12.
        }),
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
const PRESETS: [&str; 11] = [
    "01   First light",
    "02   Glass garden",
    "03   Fault lines",
    "04   Slow weather",
    "05   Copper wire",
    "06   Coupled Reeds",
    "07   Stochastic Brass",
    "08   Chaotic Metallic",
    "09   Organic Drift",
    "10   Broken Digital",
    "11   Living Oscillators",
];
type Sound = (f32, f32, f32, i32, f32, f32, f32, f32, Probability);
fn preset_values(index: usize) -> Sound {
    if index >= 5 {
        let s = gendy_dsp::experimental_preset(index - 5);
        return (
            s.amplitude,
            s.time,
            s.rate,
            s.points as i32,
            s.curve,
            s.tone,
            s.attack,
            s.release,
            Probability::from_dsp(s.distribution),
        );
    }
    match index {
        1 => (
            0.14,
            0.12,
            0.22,
            16,
            0.85,
            10500.,
            0.008,
            1.8,
            Probability::Gaussian,
        ),
        2 => (
            0.88,
            0.76,
            0.82,
            7,
            0.08,
            4200.,
            0.004,
            0.35,
            Probability::Cauchy,
        ),
        3 => (
            0.32,
            0.4,
            0.12,
            18,
            0.92,
            2400.,
            1.2,
            3.8,
            Probability::Gaussian,
        ),
        4 => (
            0.52,
            0.28,
            0.54,
            5,
            0.2,
            8200.,
            0.006,
            0.65,
            Probability::Uniform,
        ),
        _ => (
            0.24,
            0.18,
            0.35,
            12,
            0.55,
            6500.,
            0.025,
            0.8,
            Probability::Uniform,
        ),
    }
}
fn matching_preset(p: &GendyParams) -> Option<usize> {
    if p.synthesis.enabled.value() {
        return None;
    }
    (0..PRESETS.len()).find(|&i| {
        if p.freeze.value()
            || p.barriers.value() != Limits::Reflect
            || p.shape.value() != StartShape::Sine
            || p.dual.enabled.value() != (i >= 5)
        {
            return false;
        }
        if i >= 5 && !p.dual.matches(&gendy_dsp::experimental_preset(i - 5).dual) {
            return false;
        }
        let (a, t, r, n, c, tone, attack, release, dist) = preset_values(i);
        let expected = [a, t, r, c, tone, attack, release, 0.7];
        let actual = [
            p.amplitude.value(),
            p.time.value(),
            p.rate.value(),
            p.curve.value(),
            p.tone.value(),
            p.attack.value(),
            p.release.value(),
            p.width.value(),
        ];
        n == p.points.value()
            && dist == p.distribution.value()
            && expected
                .iter()
                .zip(actual)
                .all(|(x, y)| (x - y).abs() < 0.00001 * x.abs().max(1.))
    })
}
fn preset(index: usize, p: &GendyParams, setter: &ParamSetter, shared: &Shared) {
    let (a, t, r, n, c, tone, attack, release, dist) = preset_values(index);
    change(setter, &p.amplitude, a);
    change(setter, &p.time, t);
    change(setter, &p.rate, r);
    change(setter, &p.points, n);
    change(setter, &p.curve, c);
    change(setter, &p.tone, tone);
    change(setter, &p.attack, attack);
    change(setter, &p.release, release);
    change(setter, &p.distribution, dist);
    change(setter, &p.barriers, Limits::Reflect);
    change(setter, &p.shape, StartShape::Sine);
    shared.restart.store(true, Ordering::Relaxed);
    change(setter, &p.freeze, false);
    change(setter, &p.width, 0.7);
    p.synthesis.reset(setter);
    p.dual.reset(setter);
    if index >= 5 {
        p.dual
            .apply(setter, &gendy_dsp::experimental_preset(index - 5).dual);
    }
}
pub fn create(p: Arc<GendyParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        p.editor_state.clone(),
        crate::panels::EditorView::default(),
        |ctx, _| {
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
        },
        move |ctx, setter, view| {
            ctx.request_repaint_after(Duration::from_millis(33));
            CentralPanel::default().frame(Frame::NONE.fill(BG)).show(ctx, |ui| {
            let origin = ui.max_rect().min;
            let pt = |x, y| origin + vec2(x,y);
            let rect = |x,y,w,h| Rect::from_min_size(pt(x,y),vec2(w,h));
            // Cream graph paper ties the separate instrument panels together.
            for x in (12..990).step_by(18) {
                ui.painter().line_segment([pt(x as f32, 12.), pt(x as f32, 688.)], Stroke::new(0.5, GRID));
            }
            for y in (12..690).step_by(18) {
                ui.painter().line_segment([pt(12., y as f32), pt(988., y as f32)], Stroke::new(0.5, GRID));
            }
            ui.painter().rect_stroke(rect(10.,10.,980.,680.),14,Stroke::new(1.,LINE),StrokeKind::Inside);
            colored_card(ui,rect(10.,10.,980.,66.),BLUE);
            for (x,y,r) in [(36.,44.,5.),(48.,30.,4.),(55.,56.,4.5),(66.,39.,3.5)] {
                ui.painter().circle_filled(pt(x,y),r,INK);
            }
            // Offset ink lettering echoes the reference's dimensional wordmark.
            for (offset,color) in [(vec2(3.,5.),INK),(vec2(-1.,0.),INK),(vec2(1.,0.),INK),(vec2(0.,-1.),INK),(Vec2::ZERO,BG)] {
                text(ui,pt(82.,14.)+offset,"GENDY",43.,color);
                if color == BG {
                    for offset in [vec2(-0.6,0.),vec2(0.6,0.),vec2(0.,-0.6),vec2(0.,0.6)] {
                        text(ui,pt(82.,14.)+offset,"GENDY",43.,color);
                    }
                }
            }
            mono(ui,pt(255.,30.),"A LIVING WAVEFORM",10.,INK);
            mono(ui,pt(255.,46.),"DYNAMIC STOCHASTIC SYNTHESIS",8.,INK);
            let selected = matching_preset(&p);
            if tinted_button(ui,rect(455.,28.,30.,32.),"◀",BG).on_hover_text("Previous factory preset").clicked() {
                preset(selected.map(|i| (i + PRESETS.len() - 1) % PRESETS.len()).unwrap_or(0),&p,setter,&shared);
            }
            ui.scope_builder(UiBuilder::new().max_rect(rect(493.,28.,188.,32.)), |ui| {
                ComboBox::from_id_salt("presets").width(188.).height(320.)
                    .selected_text(RichText::new(selected.map(|i| PRESETS[i]).unwrap_or("Custom waveform")).strong())
                    .show_ui(ui, |ui| {
                        for (i, name) in PRESETS.iter().enumerate() {
                            if ui.selectable_label(selected == Some(i), *name).clicked() { preset(i, &p, setter, &shared); }
                        }
                    });
            });
            if tinted_button(ui,rect(689.,28.,30.,32.),"▶",BG).on_hover_text("Next factory preset").clicked() {
                preset(selected.map(|i| (i + 1) % PRESETS.len()).unwrap_or(0),&p,setter,&shared);
            }
            if tinted_button(ui,rect(733.,28.,74.,32.),"FREEZE",if p.freeze.value() { MINT } else { PINK })
                .on_hover_text("Hold the waveform's current shape. Notes and envelopes keep playing.").clicked() {
                change(setter,&p.freeze,!p.freeze.value());
            }
            tinted_button(ui,rect(941.,28.,32.,32.),"?",BG).on_hover_text(
                "GENDY · A living waveform\nPlay MIDI, or press Drone: it holds the last note you played.\nDrag the mutation field to change time and amplitude drift.\nDrag or scroll knobs; Shift gives fine control. Double-click resets.\nAdvanced and Dual open the extended synthesis controls.");

            if button(ui,rect(20.,88.,98.,34.),"PLAY",!view.advanced && !view.dual).clicked() { view.advanced=false; view.dual=false; }
            if button(ui,rect(126.,88.,108.,34.),"ADVANCED",view.advanced).clicked() { view.advanced=true; view.dual=false; }
            if button(ui,rect(242.,88.,94.,34.),"DUAL",view.dual).clicked() { view.dual=true; view.advanced=false; }
            dotted_divider(ui,pt(355.,0.).x,pt(0.,88.).y,pt(0.,122.).y);
            for (i,(label,limits,hint)) in [
                ("REFLECT",Limits::Reflect,"A walk that steps beyond its limit bounces back."),
                ("WRAP",Limits::Wrap,"A walk that steps beyond its limit comes in at the other end. Leaps and buzzes."),
                ("FOLD",Limits::Fold,"A walk that steps beyond its limit folds back softly. It clings to the limits: brighter, squarer."),
            ].into_iter().enumerate() {
                if tinted_button(ui,rect(369.+i as f32*52.,88.,48.,34.),label,if p.barriers.value()==limits { MINT } else { PANEL })
                    .on_hover_text(hint).clicked() { change(setter,&p.barriers,limits); }
            }
            if button(ui,rect(529.,88.,91.,34.),"POLY / 8",!p.mono.value()).clicked() { change(setter,&p.mono,false); }
            if button(ui,rect(628.,88.,88.,34.),"MONO",p.mono.value()).on_hover_text("Last-note priority with legato and glide. The drone remains independent.").clicked() { change(setter,&p.mono,true); }
            if button(ui,rect(724.,88.,101.,34.),"MTS-ESP",p.mts_esp.value()).on_hover_text("Follow the MTS-ESP tuning master. Turn off for standard 12-tone equal temperament.").clicked() { change(setter,&p.mts_esp,!p.mts_esp.value()); }
            dotted_divider(ui,pt(842.,0.).x,pt(0.,88.).y,pt(0.,122.).y);
            let connected = p.mts_esp.value() && shared.mts_connected.load(Ordering::Relaxed);
            mono(ui,pt(859.,100.),if connected { "LINKED" } else if p.mts_esp.value() { "WAITING" } else { "12-TET" },10.,INK);
            for i in 0..4 {
                ui.painter().circle_filled(pt(926.+i as f32*12.,105.),if i==0 {4.} else {2.6},if connected || i>0 {MINT} else {INK});
                ui.painter().circle_stroke(pt(926.+i as f32*12.,105.),if i==0 {4.} else {2.6},Stroke::new(0.8,INK));
            }
            if view.dual || view.advanced {
                ui.scope_builder(UiBuilder::new().max_rect(rect(24.,132.,952.,424.)), |ui| { view.show(ui, &p, setter); });
            } else {
                // The graph remains a live snapshot of the oscillator, not a decorative waveform.
                colored_card(ui,rect(20.,134.,608.,246.),BLUE);
                mono(ui,pt(39.,150.),"01 / WAVEFORM",12.,INK);
                let count=shared.count.load(Ordering::Relaxed).clamp(3,24) as usize;
                mono(ui,pt(448.,151.),format!("{:02} BREAKPOINTS",count),11.,INK);
                surface(ui,rect(33.,173.,582.,161.),12,BG);
                let graph=rect(46.,183.,556.,141.);
                for i in 0..=8 {
                    let x=graph.left()+i as f32/8.*graph.width();
                    ui.painter().line_segment([pos2(x,graph.top()),pos2(x,graph.bottom())],Stroke::new(0.7,GRID));
                }
                for i in 0..=4 {
                    let y=graph.top()+i as f32/4.*graph.height();
                    ui.painter().line_segment([pos2(graph.left(),y),pos2(graph.right(),y)],Stroke::new(0.7,GRID));
                }
                let nodes: Vec<Pos2>=(0..=count).map(|i| {
                    let x=shared.edges[i].load(Ordering::Relaxed).clamp(0.,1.);
                    let y=shared.amplitudes[i%count].load(Ordering::Relaxed);
                    pos2(graph.left()+x*graph.width(),graph.center().y-y*graph.height()*0.43)
                }).collect();
                let mut path=Vec::new();
                for segment in nodes.windows(2) { for j in 0..12 {
                    let t=j as f32/12.; let blend=t+(t*t*(3.-2.*t)-t)*p.curve.value();
                    path.push(pos2(segment[0].x+(segment[1].x-segment[0].x)*t,segment[0].y+(segment[1].y-segment[0].y)*blend));
                } }
                path.push(nodes[count]);
                ui.painter().add(Shape::line(path.clone(),Stroke::new(16.,Color32::from_rgba_unmultiplied(132,243,162,75))));
                ui.painter().add(Shape::line(path.clone(),Stroke::new(6.,MINT)));
                ui.painter().add(Shape::line(path,Stroke::new(1.7,INK)));
                for point in nodes {
                    ui.painter().circle_filled(point,4.5,BG);
                    ui.painter().circle_stroke(point,4.5,Stroke::new(2.,INK));
                }
                ui.painter().circle_filled(pt(45.,357.),5.5,if p.freeze.value() { CORAL } else { MINT });
                ui.painter().circle_stroke(pt(45.,357.),5.5,Stroke::new(1.5,INK));
                mono(ui,pt(62.,351.),if p.freeze.value() { "FROZEN" } else if shared.voices.load(Ordering::Relaxed)>0 { "EVOLVING" } else { "READY TO EVOLVE" },10.,INK);
                mono(ui,pt(354.,352.),"AMPLITUDE × SEGMENT DURATION",9.,INK);

                colored_card(ui,rect(638.,134.,342.,246.),PINK);
                mono(ui,pt(658.,150.),"02 / MUTATION FIELD",12.,INK);
                surface(ui,rect(653.,173.,225.,192.),12,Color32::from_rgb(254,224,230));
                let field=rect(668.,188.,195.,162.);
                for x in 0..=11 { for y in 0..=8 {
                    ui.painter().circle_filled(pos2(field.left()+x as f32*field.width()/11.,field.top()+y as f32*field.height()/8.),0.65,MUTED);
                } }
                let dot=pos2(field.left()+p.time.value()*field.width(),field.bottom()-p.amplitude.value()*field.height());
                ui.painter().line_segment([pos2(dot.x,field.top()),pos2(dot.x,field.bottom())],Stroke::new(0.7,MUTED));
                ui.painter().line_segment([pos2(field.left(),dot.y),pos2(field.right(),dot.y)],Stroke::new(0.7,MUTED));
                ui.painter().circle_filled(dot,22.,Color32::from_rgba_unmultiplied(246,135,101,65));
                ui.painter().circle_stroke(dot,13.,Stroke::new(1.2,MUTED));
                ui.painter().circle_filled(dot,6.5,CORAL);
                ui.painter().circle_stroke(dot,6.5,Stroke::new(1.7,INK));
                let response=ui.interact(field,ui.id().with("field"),Sense::click_and_drag());
                if response.drag_started() { setter.begin_set_parameter(&p.time); setter.begin_set_parameter(&p.amplitude); }
                if response.dragged() || response.drag_stopped() || response.clicked() { if let Some(pos)=response.interact_pointer_pos() {
                    let t=((pos.x-field.left())/field.width()).clamp(0.,1.);
                    let a=((field.bottom()-pos.y)/field.height()).clamp(0.,1.);
                    if response.clicked() { change(setter,&p.time,t); change(setter,&p.amplitude,a); }
                    else { setter.set_parameter(&p.time,t); setter.set_parameter(&p.amplitude,a); }
                } }
                if response.drag_stopped() { setter.end_set_parameter(&p.time); setter.end_set_parameter(&p.amplitude); }
                response.on_hover_cursor(CursorIcon::Crosshair).on_hover_text("Horizontal: time drift. Vertical: amplitude drift.\nLower left is stable; upper right is volatile.");
                for (label,value,y) in [("TIME",p.time.value(),180.),("AMP",p.amplitude.value(),238.)] {
                    mono(ui,pt(893.,y),label,11.,INK);
                    surface(ui,rect(892.,y+17.,73.,28.),9,Color32::from_rgb(255,232,235));
                    ui.painter().text(pt(928.5,y+31.),Align2::CENTER_CENTER,format!("{:02.0}",value*100.),FontId::monospace(15.),Color32::from_rgb(192,67,23));
                }
                mono(ui,pt(891.,313.),"CLICK + DRAG",8.,INK);
                mono(ui,pt(891.,326.),"TO MUTATE",8.,INK);
                mono(ui,pt(891.,348.),"X TIME / Y AMP",7.,MUTED);

                colored_card(ui,rect(20.,392.,960.,160.),MINT);
                mono(ui,pt(39.,405.),"03 / CHARACTER",12.,INK);
                for i in 1..8 { dotted_divider(ui,pt(20.+i as f32*120.,0.).x,pt(0.,427.).y,pt(0.,539.).y); }
                knob(ui,setter,&p.rate,pt(80.,467.),"Evolution",MINT,"Speed of the random walk per oscillator cycle.");
                knob(ui,setter,&p.points,pt(200.,467.),"Points",MINT,"Number of breakpoints in each waveform cycle.");
                knob(ui,setter,&p.curve,pt(320.,467.),"Roundness",MINT,"Blend straight segments into smooth curves.");
                knob(ui,setter,&p.tone,pt(440.,467.),"Tone",MINT,"Two-pole low-pass filter cutoff.");
                mono(ui,pt(512.,434.),"SHAPE",10.,INK);
                ui.scope_builder(UiBuilder::new().max_rect(rect(510.,450.,100.,30.)), |ui| {
                    ComboBox::from_id_salt("shape").width(100.).selected_text(StartShape::variants()[p.shape.value().to_index()]).show_ui(ui, |ui| {
                        for shape in StartShape::ALL {
                            if ui.selectable_label(p.shape.value()==shape,StartShape::variants()[shape.to_index()]).clicked() { change(setter,&p.shape,shape); }
                        }
                    });
                });
                let reset=tinted_button(ui,rect(510.,492.,100.,34.),"RESET",if p.reset_shape.value() { MINT } else { CORAL })
                    .on_hover_text("Start all voices over from the shape. They evolve from there.");
                // A momentary parameter, so hosts can record it; the flag makes sure that a
                // press shorter than an audio block isn't missed.
                let down=reset.is_pointer_button_down_on();
                if down != view.resetting {
                    view.resetting=down;
                    change(setter,&p.reset_shape,down);
                    if down { shared.restart.store(true,Ordering::Relaxed); }
                }
                knob(ui,setter,&p.attack,pt(680.,467.),"Attack",CORAL,"Time for a note to bloom.");
                knob(ui,setter,&p.release,pt(800.,467.),"Release",CORAL,"Time for a note to fade by 60 dB.");
                knob(ui,setter,&p.glide,pt(920.,467.),"Glide",if p.mono.value() { CORAL } else { PANEL },"Mono portamento: 0–2000 ms, linear in pitch. Also glides drone pitch changes in Mono mode.");
            }
            colored_card(ui,rect(20.,564.,288.,100.),LILAC);
            colored_card(ui,rect(318.,564.,306.,100.),YELLOW);
            colored_card(ui,rect(634.,564.,346.,100.),BLUE);
            mono(ui,pt(38.,576.),"DRIVE: RANDOM / CHAOTIC",12.,INK);
            for (i,(label,dist,hint)) in [
                ("Uniform",Probability::Uniform,"Random steps, spread evenly."),
                ("Gaussian",Probability::Gaussian,"Random steps, mostly small."),
                ("Cauchy",Probability::Cauchy,"Random steps with occasional large ones."),
                ("Logistic map",Probability::Logistic,"Chaotic steps that swing back and forth: the wave leans to two shapes in turn, an octave below."),
                ("Hénon map",Probability::Henon,"Chaotic steps in which the time of a point follows its height."),
            ].into_iter().enumerate() {
                let r=if i<3 { rect(36.+i as f32*87.,594.,81.,22.) } else { rect(36.+(i-3) as f32*130.5,619.,124.5,22.) };
                if tinted_button(ui,r,label,if p.distribution.value()==dist { MINT } else { BG }).on_hover_text(hint).clicked() { change(setter,&p.distribution,dist); }
            }
            let voices=shared.voices.load(Ordering::Relaxed);
            for i in 0..8 {
                ui.painter().circle_filled(pt(41.+i as f32*12.,652.),2.6,if i<voices { MINT } else { MUTED });
            }
            mono(ui,pt(151.,647.),format!("{voices} ACTIVE"),9.,INK);
            mono(ui,pt(335.,578.),"PERFORMANCE",12.,INK);
            let drone=p.drone.value();
            let label=if drone { format!("DRONE  {}",note_name(p.drone_pitch.get().1 as i32)) } else { "DRONE".to_owned() };
            if tinted_button(ui,rect(333.,606.,182.,30.),&label,if drone { MINT } else { BG })
                .on_hover_text("Hold the last note played (C3 if none). Play over it freely: it keeps its pitch until you switch it off.").clicked() {
                change(setter,&p.drone,!drone);
            }
            if tinted_button(ui,rect(533.,606.,76.,30.),"PANIC",PINK).clicked() { change(setter,&p.drone,false); shared.panic.store(true,Ordering::Relaxed); }
            dotted_divider(ui,pt(809.,0.).x,pt(0.,582.).y,pt(0.,649.).y);
            ui.scope_builder(UiBuilder::new().max_rect(rect(650.,594.,145.,47.)),|ui| {
                ui.label(RichText::new("STEREO WIDTH").monospace().size(11.).color(INK));

                ui.add(nih_plug_egui::widgets::ParamSlider::for_param(&p.width,setter).with_width(80.));
            });
            ui.scope_builder(UiBuilder::new().max_rect(rect(826.,594.,140.,47.)),|ui| {
                ui.label(RichText::new("OUTPUT").monospace().size(11.).color(INK));

                ui.add(nih_plug_egui::widgets::ParamSlider::for_param(&p.gain,setter).with_width(62.));
            });
            for i in 0..8 { ui.painter().circle_filled(pt(36.+i as f32*14.,678.),3.2,if i<voices { GREEN } else { INK }); }
            mono(ui,pt(283.,674.),"PLAY MIDI OR PRESS DRONE  ·  SHIFT + DRAG FOR FINE CONTROL",9.,MUTED);
            let peak=shared.peak.load(Ordering::Relaxed);
            for i in 0..24 {
                let level=(20.*peak.max(0.000001).log10()+60.)/60.;
                ui.painter().rect_filled(rect(824.+i as f32*4.,675.,2.,9.),1,if i as f32/24.<level { if i>20 { CORAL } else { GREEN } } else { MUTED });
            }
            mono(ui,pt(936.,674.),concat!("v",env!("CARGO_PKG_VERSION")),9.,MUTED);
        });
        },
    )
}
fn note_name(n: i32) -> String {
    let names = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    format!("{}{}", names[n as usize % 12], n / 12 - 1)
}
