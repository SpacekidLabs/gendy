//! Live pictures: an oscillator's wave, and a walk with limits to drag.
use crate::{
    editor::{Page, BG, GRID, INK, MINT, PANEL},
    sound::set,
};
use gendy_dsp::{Oscillator, MAX_POINTS};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// One oscillator's breakpoints, as the audio thread last left them.
pub struct Wave {
    amplitudes: [AtomicF32; MAX_POINTS],
    edges: [AtomicF32; MAX_POINTS + 1],
    count: AtomicU32,
}
impl Default for Wave {
    fn default() -> Self {
        Self {
            amplitudes: std::array::from_fn(|i| {
                AtomicF32::new((i as f32 / 12. * std::f32::consts::TAU).sin() * 0.75)
            }),
            edges: std::array::from_fn(|i| AtomicF32::new(i as f32 / 12.)),
            count: AtomicU32::new(12),
        }
    }
}
impl Wave {
    pub fn store(&self, osc: &Oscillator) {
        for (to, from) in self.amplitudes.iter().zip(osc.amplitudes) {
            to.store(from, Ordering::Relaxed);
        }
        for (to, from) in self.edges.iter().zip(osc.edges) {
            to.store(from, Ordering::Relaxed);
        }
        self.count.store(osc.count() as u32, Ordering::Relaxed);
    }
    pub fn count(&self) -> usize {
        self.count.load(Ordering::Relaxed).clamp(3, 24) as usize
    }
    /// The wave as it is now: a coloured line and its breakpoints.
    pub(crate) fn draw(&self, ui: &Ui, graph: Rect, curve: f32, colour: Color32) {
        let count = self.count();
        let nodes: Vec<Pos2> = (0..=count)
            .map(|i| {
                let x = self.edges[i].load(Ordering::Relaxed).clamp(0., 1.);
                let y = self.amplitudes[i % count].load(Ordering::Relaxed);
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
                let blend = t + (t * t * (3. - 2. * t) - t) * curve;
                path.push(pos2(
                    segment[0].x + (segment[1].x - segment[0].x) * t,
                    segment[0].y + (segment[1].y - segment[0].y) * blend,
                ));
            }
        }
        path.push(nodes[count]);
        for stroke in [Stroke::new(6., colour), Stroke::new(1.7, INK)] {
            ui.painter().add(Shape::line(path.clone(), stroke));
        }
        let (radius, line) = if graph.height() > 100. {
            (4.5, 2.)
        } else {
            (3.5, 1.6)
        };
        for point in nodes {
            ui.painter().circle_filled(point, radius, BG);
            ui.painter()
                .circle_stroke(point, radius, Stroke::new(line, INK));
        }
    }
}
/// Graph paper: `columns` by `rows`.
pub(crate) fn graph_lines(ui: &Ui, graph: Rect, columns: usize, rows: usize) {
    for i in 0..=columns {
        let x = graph.left() + i as f32 / columns as f32 * graph.width();
        ui.painter()
            .vline(x, graph.y_range(), Stroke::new(0.7, GRID));
    }
    for i in 0..=rows {
        let y = graph.top() + i as f32 / rows as f32 * graph.height();
        ui.painter()
            .hline(graph.x_range(), y, Stroke::new(0.7, GRID));
    }
}
/// One of two walks: how it moves, and the limits that Range sets.
pub(crate) struct WalkPicture<'a> {
    pub smoothness: &'a FloatParam,
    pub range: &'a FloatParam,
    pub colour: Color32,
}
impl WalkPicture<'_> {
    /// The height of the picture is the whole span a point can cross, so the limits are at
    /// Range itself and follow it all the way to 100%.
    fn draw(&self, ui: &Ui, page: &Page, plot: Rect) {
        let walk = gendy_dsp::Walk {
            smoothness: self.smoothness.value(),
            range: self.range.value() * 0.5,
        };
        let y = |height: f32| plot.center().y - height * plot.height() * 0.46;
        let reach = walk.reach();
        let band = Rect::from_x_y_ranges(plot.x_range(), y(reach)..=y(-reach));
        ui.painter()
            .rect_filled(band, 4, self.colour.gamma_multiply(0.28));
        for y in [y(reach), y(-reach)] {
            ui.painter().extend(Shape::dashed_line(
                &[pos2(plot.left(), y), pos2(plot.right(), y)],
                Stroke::new(1.2, INK),
                5.,
                4.,
            ));
        }
        let path: Vec<Pos2> = gendy_dsp::preview(1, walk, page.p.barriers.value().dsp())
            .take(180)
            .enumerate()
            .map(|(i, height)| pos2(plot.left() + i as f32 / 179. * plot.width(), y(height)))
            .collect();
        ui.painter()
            .add(Shape::line(path.clone(), Stroke::new(5., self.colour)));
        ui.painter().add(Shape::line(path, Stroke::new(1.5, INK)));
    }
    /// The picture, with a handle on each limit that drags Range.
    pub fn show(&self, ui: &mut Ui, page: &Page, plot: Rect) {
        self.draw(ui, page, plot);
        let half = plot.height() * 0.46;
        let middle = plot.center().y;
        let mut limits = [-1., 1.].map(|side| {
            // At a small Range each limit keeps its own side of the middle to grab.
            let at = middle + side * self.range.value().max(0.02) * half;
            let grab = if side < 0. {
                (at - 9.)..=(at + 9.).min(middle)
            } else {
                (at - 9.).max(middle)..=(at + 9.)
            };
            let id = ui.id().with(("limit", self.range.name(), side as i32));
            let area = Rect::from_x_y_ranges(plot.x_range(), grab);
            let response = ui
                .interact(area, id, Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::ResizeVertical);
            (side, at, response)
        });
        for (side, at, response) in &mut limits {
            let held = response.id.with("held");
            if response.drag_started() {
                page.setter.begin_set_parameter(self.range);
                // Where on the line it was grabbed, so it doesn't jump to the pointer.
                let origin = ui.input(|i| i.pointer.press_origin()).map_or(*at, |o| o.y);
                ui.data_mut(|d| d.insert_temp(held, origin - *at));
            }
            if response.dragged() || response.drag_stopped() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let offset = ui.data(|d| d.get_temp::<f32>(held)).unwrap_or_default();
                    let range = (pointer.y - offset - middle) * *side / half;
                    page.setter.set_parameter(self.range, range.clamp(0., 1.));
                }
            }
            if response.drag_stopped() {
                page.setter.end_set_parameter(self.range);
                ui.data_mut(|d| d.remove::<f32>(held));
            }
            if response.double_clicked() {
                set(page.setter, self.range, self.range.default_plain_value());
            }
        }
        for (_, at, response) in limits {
            let handle = Rect::from_center_size(pos2(plot.center().x, at), vec2(30., 9.));
            let fill = if response.dragged() || response.is_pointer_button_down_on() {
                MINT
            } else if response.hovered() {
                PANEL
            } else {
                BG
            };
            ui.painter().rect_filled(handle, 4, fill);
            ui.painter()
                .rect_stroke(handle, 4, Stroke::new(1.6, INK), StrokeKind::Inside);
            ui.painter()
                .hline(handle.shrink(9.).x_range(), at, Stroke::new(1.2, INK));
            response.on_hover_text("Range: drag this limit. Double-click to reset.");
        }
    }
}
