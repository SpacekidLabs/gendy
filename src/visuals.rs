//! Live pictures: an oscillator's wave, and a walk with limits to drag.
use crate::{editor::Page, sound::set, theme::t, GendyParams};
use gendy_dsp::{Engine, Oscillator, SourcePicture, MAX_POINTS, SOURCES, VOICES};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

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
        for (to, from) in self.amplitudes.iter().zip(*osc.heights()) {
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
    /// The wave as it is now: one plain line, with the colour in its breakpoints.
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
                let u = j as f32 / 12.;
                let blend = u + (u * u * (3. - 2. * u) - u) * curve;
                path.push(pos2(
                    segment[0].x + (segment[1].x - segment[0].x) * u,
                    segment[0].y + (segment[1].y - segment[0].y) * blend,
                ));
            }
        }
        path.push(nodes[count]);
        ui.painter()
            .add(Shape::line(path, Stroke::new(2., t().drawn)));
        let (radius, line) = if graph.height() > 100. {
            (4.5, 2.)
        } else {
            (3.5, 1.6)
        };
        let ring = t().ring_on(t().screen, colour);
        for point in nodes {
            ui.painter().circle_filled(point, radius, colour);
            ui.painter()
                .circle_stroke(point, radius, Stroke::new(line, ring));
        }
    }
}
/// Where the voices sit between left and right, and how loud each is.
#[derive(Default)]
pub struct Stage([(AtomicF32, AtomicF32); Self::SIZE]);
impl Stage {
    /// Every voice and the drone.
    const SIZE: usize = VOICES + 1;
    pub fn store(&self, engine: &Engine) {
        let voices = engine.display_places().chain(std::iter::repeat((0.5, 0.)));
        for (to, (place, loudness)) in self.0.iter().zip(voices) {
            to.0.store(place, Ordering::Relaxed);
            to.1.store(loudness, Ordering::Relaxed);
        }
    }
    /// The span that Width opens for notes, and every sounding voice in it.
    pub(crate) fn draw(&self, ui: &Ui, r: Rect, width: f32) {
        let base = r.bottom() - 13.;
        let x = |place: f32| r.center().x + (place - 0.5) * width * r.width();
        // Notes sit between 0.15 and 0.85 (see `Voice::start`).
        let span = Rect::from_x_y_ranges(x(0.15) - 1.5..=x(0.85) + 1.5, r.top()..=base);
        ui.painter().rect_filled(span, 0, t().tone);
        ui.painter()
            .vline(r.center().x, r.top()..=base, Stroke::new(0.7, t().grid));
        ui.painter()
            .hline(r.x_range(), base, Stroke::new(1.4, t().drawn));
        for (place, loudness) in &self.0 {
            let loudness = loudness.load(Ordering::Relaxed);
            if loudness < 0.001 {
                continue;
            }
            let x = x(place.load(Ordering::Relaxed));
            let top = base - 7. - loudness.min(1.) * (base - r.top() - 11.);
            ui.painter()
                .vline(x, top..=base, Stroke::new(1.5, t().drawn));
            let ring = Stroke::new(1.5, t().ring());
            ui.painter().circle(pos2(x, top), 3.8, t().points[0], ring);
        }
        for (x, align, side) in [
            (r.left(), Align2::LEFT_CENTER, "L"),
            (r.right(), Align2::RIGHT_CENTER, "R"),
        ] {
            let at = pos2(x, r.bottom() - 4.);
            ui.painter()
                .text(at, align, side, FontId::monospace(8.), t().drawn);
        }
    }
}
/// The phaser's sweep, as the audio thread last left it.
pub struct Sweep {
    /// 0..1, 1 = highest.
    position: AtomicF32,
    /// How far each stage has drifted from its place, as a ratio.
    drift: [AtomicF32; Self::STAGES],
}
impl Default for Sweep {
    fn default() -> Self {
        Self {
            position: AtomicF32::new(0.5),
            drift: std::array::from_fn(|_| AtomicF32::new(1.)),
        }
    }
}
impl Sweep {
    pub const STAGES: usize = 8;
    /// `None` while the phaser is off: the middle of the sweep.
    pub fn store(&self, now: Option<(f32, [f32; Self::STAGES])>) {
        let (position, drift) = now.unwrap_or((0.5, [1.; Self::STAGES]));
        self.position.store(position, Ordering::Relaxed);
        for (to, from) in self.drift.iter().zip(drift) {
            to.store(from, Ordering::Relaxed);
        }
    }
    pub fn load(&self) -> (f32, [f32; Self::STAGES]) {
        let drift = std::array::from_fn(|i| self.drift[i].load(Ordering::Relaxed));
        (self.position.load(Ordering::Relaxed), drift)
    }
}
/// The MOD page's sources, as the audio thread last left them: the newest note's.
#[derive(Default)]
pub struct Sources {
    now: [AtomicF32; SOURCES],
    /// The bits of an f64.
    cycles: AtomicU64,
    seed: AtomicU32,
    stage: AtomicU32,
    stage_time: AtomicF32,
    /// Note, and velocity (0: no note here; below 0: let go).
    notes: [(AtomicU32, AtomicF32); Self::NOTES],
}
impl Sources {
    /// Every voice and the drone.
    const NOTES: usize = VOICES + 1;
    pub fn store(&self, engine: &Engine) {
        let s = engine.display_sources();
        for (to, from) in self.now.iter().zip(s.now) {
            to.store(from, Ordering::Relaxed);
        }
        self.cycles.store(s.cycles.to_bits(), Ordering::Relaxed);
        self.seed.store(s.seed, Ordering::Relaxed);
        self.stage.store(s.stage, Ordering::Relaxed);
        self.stage_time.store(s.stage_time, Ordering::Relaxed);
        let notes = engine
            .display_notes()
            .chain(std::iter::repeat((0, 0., true)));
        for (to, (note, velocity, held)) in self.notes.iter().zip(notes) {
            to.0.store(note as u32, Ordering::Relaxed);
            let velocity = if held { velocity } else { -velocity };
            to.1.store(velocity, Ordering::Relaxed);
        }
    }
    pub fn load(&self) -> SourcePicture {
        SourcePicture {
            now: std::array::from_fn(|i| self.now[i].load(Ordering::Relaxed)),
            cycles: f64::from_bits(self.cycles.load(Ordering::Relaxed)),
            seed: self.seed.load(Ordering::Relaxed),
            stage: self.stage.load(Ordering::Relaxed),
            stage_time: self.stage_time.load(Ordering::Relaxed),
        }
    }
    /// Note, velocity and whether it is held, of every sounding note.
    pub fn notes(&self) -> impl Iterator<Item = (u32, f32, bool)> + '_ {
        self.notes
            .iter()
            .map(|(n, v)| (n.load(Ordering::Relaxed), v.load(Ordering::Relaxed)))
            .filter(|(_, v)| *v != 0.)
            .map(|(n, v)| (n, v.abs(), v > 0.))
    }
}
/// A flat colour from `line` to `base`, in one mesh so it has no seams.
pub(crate) fn area(ui: &Ui, line: &[Pos2], base: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    for p in line {
        mesh.colored_vertex(*p, colour);
        mesh.colored_vertex(pos2(p.x, base), colour);
    }
    for i in 1..line.len() as u32 {
        let a = 2 * (i - 1);
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 2, a + 3);
    }
    ui.painter().add(Shape::mesh(mesh));
}
/// A held note's level: a straight rise, a fall to Sustain, and one to -60 dB at Release, as in
/// the engine. The times are where their knobs are, 0..1.
pub(crate) fn envelope(ui: &Ui, r: Rect, p: &GendyParams) {
    let long = |p: &FloatParam| p.modulated_normalized_value();
    let sustain = p.sustain.value();
    let parts = [
        0.02 + long(&p.attack) * 0.38,
        // At full sustain there is nothing to see of it.
        if sustain < 1. {
            0.03 + long(&p.decay) * 0.41
        } else {
            0.
        },
        0.16,
        0.03 + long(&p.release) * 0.41,
    ];
    // As long as they are, or all of it squeezed into the picture.
    let whole = parts.iter().sum::<f32>().max(1.);
    let [attack, decay, hold, release] = parts.map(|part| part / whole);
    let mut line = vec![vec2(0., 1.), vec2(attack, 0.)];
    let mut fall = |start: f32, width: f32, from: f32, to: f32| {
        line.extend((0..=30).map(|i| i as f32 / 30.).map(|x| {
            let level = to + (from - to) * (-6.907755 * x).exp();
            vec2(start + x * width, 1. - level)
        }));
    };
    fall(attack, decay, 1., sustain);
    fall(attack + decay + hold, release, sustain, 0.);
    let line: Vec<Pos2> = line.into_iter().map(|v| r.lerp_inside(v)).collect();
    area(ui, &line, r.bottom(), t().envelope);
    ui.painter()
        .add(Shape::line(line, Stroke::new(1.8, t().drawn)));
}
/// The level of each pitch through Tone's two one-pole filters, from 40 Hz to 20 kHz.
pub(crate) fn tone(ui: &Ui, r: Rect, cutoff: f32) {
    let line: Vec<Pos2> = (0..=60)
        .map(|i| i as f32 / 60.)
        .map(|x| {
            let hz = 40. * 500f32.powf(x);
            let db = -20. * (1. + (hz / cutoff.max(80.)).powi(2)).log10();
            r.lerp_inside(vec2(x, (0.12 - db / 34.).min(1.)))
        })
        .collect();
    area(ui, &line, r.bottom(), t().tone);
    ui.painter()
        .add(Shape::line(line, Stroke::new(1.8, t().drawn)));
}
/// Graph paper: `columns` by `rows`.
pub(crate) fn graph_lines(ui: &Ui, graph: Rect, columns: usize, rows: usize) {
    let line = Stroke::new(0.7, t().grid);
    for i in 0..=columns {
        let x = graph.left() + i as f32 / columns as f32 * graph.width();
        ui.painter().vline(x, graph.y_range(), line);
    }
    for i in 0..=rows {
        let y = graph.top() + i as f32 / rows as f32 * graph.height();
        ui.painter().hline(graph.x_range(), y, line);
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
                Stroke::new(1.2, t().drawn),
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
            .add(Shape::line(path, Stroke::new(1.6, t().drawn)));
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
                t().chosen
            } else if response.hovered() {
                t().hovered()
            } else {
                t().button
            };
            ui.painter().rect_filled(handle, 4, fill);
            if !t().dark_screen() {
                let edge = Stroke::new(1.6, t().drawn);
                ui.painter()
                    .rect_stroke(handle, 4, edge, StrokeKind::Inside);
            }
            let mark = Stroke::new(1.2, t().on(fill));
            ui.painter().hline(handle.shrink(9.).x_range(), at, mark);
            response.on_hover_text("Range: drag this limit. Double-click to reset.");
        }
    }
}
