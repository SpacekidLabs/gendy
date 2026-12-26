//! The looks the window can have (NAPKIN round "GENDY · themes", 2026-12-26). The layout is the
//! same in all of them: a theme is only colours, outlines, corners and knobs.
//! One choice for every GENDY window, kept in the settings folder. A click on the plugin's name
//! opens the menu.
use crate::fx::{rgb, N as EFFECTS, SPECS};
use gendy_dsp::SOURCES;
use nih_plug_egui::egui::*;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

/// The panels, by what is in them.
pub(crate) struct Panels {
    pub header: Color32,
    pub wave: Color32,
    pub mutation: Color32,
    pub points: Color32,
    pub interact: Color32,
    pub walk: Color32,
    pub sound: Color32,
}
pub(crate) struct Knobs {
    pub cap: Color32,
    /// The cap has the colour of the knob's arc instead.
    pub coloured: bool,
    pub pointer: Color32,
    /// The dots around it.
    pub ticks: bool,
    /// The whole way of the arc, under it.
    pub track: Color32,
    /// The line around the arc.
    pub arc_line: Color32,
    /// How much a fine light line inside the edge shows.
    pub shine: u8,
}
pub(crate) struct Theme {
    pub name: &'static str,
    /// The window behind the panels, its graph paper (and how far its lines are apart), its edge.
    pub ground: Color32,
    pub paper: Color32,
    pub paper_step: usize,
    pub frame: Color32,
    /// Text and marks on the panels and on the ground, and the quieter ones on the ground.
    pub ink: Color32,
    pub muted: Color32,
    /// The two inks for text on everything else: see `on`.
    pub dark: Color32,
    pub light: Color32,
    pub panels: Panels,
    /// The effects' strips and pictures; `None`: their own colours.
    pub strips: Option<[Color32; EFFECTS]>,
    pub strip_pictures: Option<[Color32; EFFECTS]>,
    pub strip_off: Color32,
    /// Pictures: their background, lines and graph paper, and the mutation field's background.
    pub screen: Color32,
    pub drawn: Color32,
    pub grid: Color32,
    pub field: Color32,
    /// Dots and bars in pictures: oscillator 1, oscillator 2, a third.
    pub points: [Color32; 3],
    /// Whatever shows something that doesn't run.
    pub idle: Color32,
    pub envelope: Color32,
    pub tone: Color32,
    /// Knob arcs: shape, level, output; and the chorus's and Squeeze's.
    pub arcs: [Color32; 3],
    pub chorus_arc: Color32,
    pub squeeze_arc: Color32,
    /// The MOD page: every source's colour, its panel, and the names over the targets.
    pub sources: [Color32; SOURCES],
    pub source_panels: [Color32; SOURCES],
    pub targets: [Color32; 6],
    /// Buttons: plain, joined ones and switches, chosen, under the pointer.
    pub button: Color32,
    pub switch: Color32,
    pub chosen: Color32,
    pub hover: Color32,
    pub reset: Color32,
    pub panic: Color32,
    pub knobs: Knobs,
    /// The boxes with a value: background and edge.
    pub value: Color32,
    pub value_line: Color32,
    /// The lamps and the level meter, lit and not.
    pub lamp: Color32,
    pub unlit: Color32,
    pub error: Color32,
    /// Outlines, and how wide. 0: none.
    pub line: Color32,
    pub outline: f32,
    /// How much a fine light line inside the edge of panels and buttons shows.
    pub shine: u8,
    /// How round corners are, 1 as in Day.
    pub corners: f32,
    /// A soft shadow under panels, buttons and knobs.
    pub shadow: Color32,
    /// The plugin's name, and its shadow.
    pub word: Color32,
    pub word_shadow: Color32,
}

const NONE: Color32 = Color32::TRANSPARENT;
const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
const CREAM: Color32 = c(0xfbf7e5);
const PANEL: Color32 = c(0xe6e5eb);
const INK: Color32 = c(0x18232a);
const MINT: Color32 = c(0xa6f4b7);
const CORAL: Color32 = c(0xffa584);
const BLUE: Color32 = c(0x7dd7f7);
const PINK: Color32 = c(0xf7b0d8);
const LILAC: Color32 = c(0xbeaff9);
const YELLOW: Color32 = c(0xffe780);
const GREEN: Color32 = c(0x46ab68);

/// The first is the default: pastel surfaces, with a single dark ink for outlines and labels.
pub(crate) static THEMES: [Theme; 6] = [
    Theme {
        name: "Day",
        ground: CREAM,
        paper: c(0xe3e1d0),
        paper_step: 18,
        frame: INK,
        ink: INK,
        muted: c(0x414f55),
        dark: INK,
        light: CREAM,
        panels: Panels {
            header: BLUE,
            wave: BLUE,
            mutation: PINK,
            points: MINT,
            interact: LILAC,
            walk: YELLOW,
            sound: BLUE,
        },
        strips: None,
        strip_pictures: None,
        strip_off: PANEL,
        screen: CREAM,
        drawn: INK,
        grid: c(0xe3e1d0),
        field: c(0xfee0e6),
        points: [MINT, CORAL, YELLOW],
        idle: PANEL,
        envelope: c(0xfddac8),
        tone: c(0xd9f6db),
        arcs: [CORAL, MINT, YELLOW],
        chorus_arc: BLUE,
        squeeze_arc: LILAC,
        sources: [PINK, YELLOW, BLUE, LILAC, CORAL, MINT, PANEL],
        source_panels: [PINK, YELLOW, BLUE, LILAC, CORAL, MINT, PANEL],
        targets: [PINK, MINT, YELLOW, LILAC, BLUE, CORAL],
        button: CREAM,
        switch: PANEL,
        chosen: MINT,
        hover: c(0xe3e1d0),
        reset: CORAL,
        panic: PINK,
        knobs: Knobs {
            cap: PANEL,
            coloured: false,
            pointer: INK,
            ticks: true,
            track: NONE,
            arc_line: INK,
            shine: 150,
        },
        value: c(0xe5ffe1),
        value_line: GREEN,
        lamp: GREEN,
        unlit: c(0xd0d0c4),
        error: Color32::from_rgba_premultiplied(153, 99, 79, 153),
        line: INK,
        outline: 2.,
        shine: 90,
        corners: 1.,
        shadow: NONE,
        word: CREAM,
        word_shadow: INK,
    },
    Theme {
        name: "Night",
        ground: c(0x14171d),
        paper: c(0x1a1e26),
        paper_step: 18,
        frame: c(0x2b313b),
        ink: c(0xf3f0e2),
        muted: c(0xc6c5bb),
        dark: c(0x14171d),
        light: c(0xf3f0e2),
        panels: Panels {
            header: c(0x1d4257),
            wave: c(0x1d4257),
            mutation: c(0x57304a),
            points: c(0x20503a),
            interact: c(0x3b3268),
            walk: c(0x54491f),
            sound: c(0x1d4257),
        },
        strips: Some([
            c(0x4a3a70),
            c(0x1f544c),
            c(0x264a70),
            c(0x544a30),
            c(0x47561c),
        ]),
        strip_pictures: Some([
            c(0xb99be8),
            c(0x7fd3c4),
            c(0x9cc4f2),
            c(0xe3d3b0),
            c(0xcfe27a),
        ]),
        strip_off: c(0x2a2f39),
        screen: c(0x0d1015),
        drawn: c(0xf3f0e2),
        grid: c(0x232933),
        field: c(0x0d1015),
        points: [MINT, CORAL, YELLOW],
        idle: c(0x4a515e),
        envelope: c(0x5a3a30),
        tone: c(0x234a33),
        arcs: [CORAL, MINT, YELLOW],
        chorus_arc: BLUE,
        squeeze_arc: LILAC,
        sources: [PINK, YELLOW, BLUE, LILAC, CORAL, MINT, c(0xc9cbd6)],
        source_panels: [
            c(0x57304a),
            c(0x54491f),
            c(0x1d4257),
            c(0x3b3268),
            c(0x5e3426),
            c(0x20503a),
            c(0x363c48),
        ],
        targets: [
            c(0x57304a),
            c(0x20503a),
            c(0x54491f),
            c(0x3b3268),
            c(0x2a5c78),
            c(0x5e3426),
        ],
        button: c(0x2a303b),
        switch: c(0x2a303b),
        chosen: MINT,
        hover: c(0x3a4250),
        reset: CORAL,
        panic: PINK,
        knobs: Knobs {
            cap: c(0xd9dce4),
            coloured: false,
            pointer: c(0x14171d),
            ticks: true,
            track: NONE,
            arc_line: c(0x05070a),
            shine: 36,
        },
        value: c(0x0d1015),
        value_line: NONE,
        lamp: c(0x5fdb90),
        unlit: c(0x333945),
        error: CORAL,
        line: c(0x05070a),
        outline: 2.,
        shine: 22,
        corners: 1.,
        shadow: NONE,
        word: c(0xf3f0e2),
        word_shadow: c(0x05070a),
    },
    // Ink on graph paper: colour only where something moves.
    Theme {
        name: "Score",
        ground: c(0xfcf9f0),
        paper: c(0xf4dac8),
        paper_step: 9,
        frame: c(0x1b2430),
        ink: c(0x1b2430),
        muted: c(0x484f57),
        dark: c(0x1b2430),
        light: c(0xfcf9f0),
        panels: Panels {
            header: NONE,
            wave: NONE,
            mutation: NONE,
            points: NONE,
            interact: NONE,
            walk: NONE,
            sound: NONE,
        },
        strips: Some([NONE; EFFECTS]),
        strip_pictures: Some([
            c(0x1f6fd1),
            c(0xe4572e),
            c(0x1f6fd1),
            c(0x1f6fd1),
            c(0xe4572e),
        ]),
        strip_off: c(0xf1ebdd),
        screen: c(0xfffefa),
        drawn: c(0x1b2430),
        grid: c(0xf3d9c6),
        field: c(0xfffefa),
        points: [c(0x1f6fd1), c(0xe4572e), c(0xf0b429)],
        idle: c(0xd8d2c4),
        envelope: c(0xf9d5c8),
        tone: c(0xd3e2f7),
        arcs: [c(0xe4572e), c(0x1f6fd1), c(0xe4572e)],
        chorus_arc: c(0xe4572e),
        squeeze_arc: c(0x1f6fd1),
        sources: [
            c(0xe4572e),
            c(0xf0b429),
            c(0x1f6fd1),
            c(0x8e6fc4),
            c(0xf2a28a),
            c(0x4f9d69),
            c(0xb9b3a4),
        ],
        source_panels: [NONE; SOURCES],
        targets: [c(0xfffefa); 6],
        button: c(0xfffefa),
        switch: c(0xfffefa),
        chosen: c(0x1b2430),
        hover: c(0xf1ebdd),
        reset: c(0xea6640),
        panic: c(0xfffefa),
        knobs: Knobs {
            cap: c(0xfffefa),
            coloured: false,
            pointer: c(0x1b2430),
            ticks: true,
            track: NONE,
            arc_line: c(0x1b2430),
            shine: 0,
        },
        value: c(0xfffefa),
        value_line: c(0x1b2430),
        lamp: c(0xe4572e),
        unlit: c(0xddd3c2),
        error: c(0xb83a16),
        line: c(0x1b2430),
        outline: 1.3,
        shine: 0,
        corners: 0.25,
        shadow: NONE,
        word: c(0x1b2430),
        word_shadow: NONE,
    },
    // A grey body with black screens and coloured knobs.
    Theme {
        name: "Machine",
        ground: c(0xb4b2a9),
        paper: NONE,
        paper_step: 18,
        frame: NONE,
        ink: c(0x1d1e1c),
        muted: c(0x3b3c38),
        dark: c(0x1d1e1c),
        light: c(0xf4f2ea),
        panels: Panels {
            header: c(0xcfcdc5),
            wave: c(0xcfcdc5),
            mutation: c(0xcfcdc5),
            points: c(0xcfcdc5),
            interact: c(0xcfcdc5),
            walk: c(0xcfcdc5),
            sound: c(0xcfcdc5),
        },
        strips: Some([c(0xcfcdc5); EFFECTS]),
        strip_pictures: Some([
            c(0x36b39c),
            c(0xf4c53a),
            c(0x36b39c),
            c(0x36b39c),
            c(0xf2703f),
        ]),
        strip_off: c(0xbfbdb4),
        screen: c(0x1d1e1c),
        drawn: c(0xf4f2ea),
        grid: c(0x363732),
        field: c(0x1d1e1c),
        points: [c(0x36b39c), c(0xf2703f), c(0xf4c53a)],
        idle: c(0x8f8d85),
        envelope: c(0x5c3526),
        tone: c(0x1f463e),
        arcs: [c(0xf2703f), c(0x36b39c), c(0xf4c53a)],
        chorus_arc: c(0xf4c53a),
        squeeze_arc: c(0xf4c53a),
        sources: [
            c(0xe77fae),
            c(0xf4c53a),
            c(0x5aa9dd),
            c(0xa68be0),
            c(0xf2703f),
            c(0x36b39c),
            c(0xf4f2ea),
        ],
        source_panels: [c(0xcfcdc5); SOURCES],
        targets: [c(0xebe9e1); 6],
        button: c(0xebe9e1),
        switch: c(0xebe9e1),
        chosen: c(0x2b2c29),
        hover: c(0xd9d7ce),
        reset: c(0xf2703f),
        panic: c(0xf2703f),
        knobs: Knobs {
            cap: c(0xebe9e1),
            coloured: true,
            pointer: c(0x1d1e1c),
            ticks: false,
            track: c(0xa3a198),
            arc_line: NONE,
            shine: 0,
        },
        value: c(0x1d1e1c),
        value_line: NONE,
        lamp: c(0x2f9e6e),
        unlit: c(0x9b9990),
        error: c(0xa83a12),
        line: c(0x1d1e1c),
        outline: 0.,
        shine: 0,
        corners: 0.6,
        shadow: Color32::from_rgba_premultiplied(0, 0, 0, 56),
        word: c(0x1d1e1c),
        word_shadow: NONE,
    },
    Theme {
        name: "Clay",
        ground: c(0xc59d78),
        paper: c(0xbd9470),
        paper_step: 18,
        frame: c(0x2e1f17),
        ink: c(0x2e1f17),
        muted: c(0x483427),
        dark: c(0x2e1f17),
        light: c(0xfbf1e0),
        panels: Panels {
            header: c(0x8fb0ac),
            wave: c(0x8fb0ac),
            mutation: c(0xdd8f74),
            points: c(0xb0b67c),
            interact: c(0xc3a3ae),
            walk: c(0xe6b84f),
            sound: c(0x8fb0ac),
        },
        strips: Some([
            c(0xc3a3ae),
            c(0x8fb0ac),
            c(0xa9b9c9),
            c(0xd9bf95),
            c(0xb0b67c),
        ]),
        strip_pictures: None,
        strip_off: c(0xd8bf9f),
        screen: c(0xfbf1e0),
        drawn: c(0x2e1f17),
        grid: c(0xead9bf),
        field: c(0xf8dccb),
        points: [c(0x7f9a4a), c(0xc4502e), c(0xe6b84f)],
        idle: c(0xd8c4a6),
        envelope: c(0xefc3ad),
        tone: c(0xdfe0b8),
        arcs: [c(0xc4502e), c(0xf2c25c), c(0xc4502e)],
        chorus_arc: c(0xc4502e),
        squeeze_arc: c(0xc4502e),
        sources: [
            c(0xdd8f74),
            c(0xe6b84f),
            c(0x6f9c98),
            c(0xb0899a),
            c(0xc4502e),
            c(0x8d9c52),
            c(0xd8c4a6),
        ],
        source_panels: [
            c(0xdd8f74),
            c(0xe6b84f),
            c(0x8fb0ac),
            c(0xc3a3ae),
            c(0xd99a6c),
            c(0xb0b67c),
            c(0xd8bf9f),
        ],
        targets: [
            c(0xdd8f74),
            c(0xb0b67c),
            c(0xe6b84f),
            c(0xc3a3ae),
            c(0xa9b9c9),
            c(0xd9bf95),
        ],
        button: c(0xfbf1e0),
        switch: c(0xeddcc2),
        chosen: c(0x4a3226),
        hover: c(0xead9bf),
        reset: c(0xb5452a),
        panic: c(0xdd8f74),
        knobs: Knobs {
            cap: c(0xf3e4cd),
            coloured: false,
            pointer: c(0x2e1f17),
            ticks: true,
            track: NONE,
            arc_line: c(0x2e1f17),
            shine: 83,
        },
        value: c(0xfbf1e0),
        value_line: c(0x2e1f17),
        lamp: c(0x5d7a2c),
        unlit: c(0xab8664),
        error: c(0xa83a1c),
        line: c(0x2e1f17),
        outline: 2.,
        shine: 50,
        corners: 1.,
        shadow: NONE,
        word: c(0xfbf1e0),
        word_shadow: c(0x2e1f17),
    },
    // One colour in steps, and orange.
    Theme {
        name: "Lilac",
        ground: c(0xe9e1fc),
        paper: NONE,
        paper_step: 18,
        frame: NONE,
        ink: c(0x2b1a5a),
        muted: c(0x51427a),
        dark: c(0x2b1a5a),
        light: c(0xffffff),
        panels: Panels {
            header: c(0x9d85e6),
            wave: c(0xc3b1f4),
            mutation: c(0xae98ec),
            points: c(0xd3c6f9),
            interact: c(0xb8a4f0),
            walk: c(0xcbbcf7),
            sound: c(0xa58ee8),
        },
        strips: Some([
            c(0xc3b1f4),
            c(0xb8a4f0),
            c(0xae98ec),
            c(0xb8a4f0),
            c(0xc3b1f4),
        ]),
        strip_pictures: None,
        strip_off: c(0xd9cffa),
        screen: c(0xf8f5ff),
        drawn: c(0x2b1a5a),
        grid: c(0xe6ddfb),
        field: c(0xf8f5ff),
        points: [c(0x8f74de), c(0xff7d4f), c(0xd3c6f9)],
        idle: c(0xbcaee8),
        envelope: c(0xffd6c6),
        tone: c(0xd9ccfa),
        arcs: [c(0xff7d4f); 3],
        chorus_arc: c(0xff7d4f),
        squeeze_arc: c(0xff7d4f),
        sources: [
            c(0xff7d4f),
            c(0xffc2a8),
            c(0x4b2fa8),
            c(0x8f74de),
            c(0xd05a86),
            c(0xc3b1f4),
            c(0xf8f5ff),
        ],
        source_panels: [
            c(0xae98ec),
            c(0xcbbcf7),
            c(0xc3b1f4),
            c(0xb8a4f0),
            c(0xae98ec),
            c(0xd3c6f9),
            c(0xcbbcf7),
        ],
        targets: [
            c(0xae98ec),
            c(0xd3c6f9),
            c(0xcbbcf7),
            c(0xb8a4f0),
            c(0xa58ee8),
            c(0xe9e1fc),
        ],
        button: c(0xf8f5ff),
        switch: c(0xf8f5ff),
        chosen: c(0x4b2fa8),
        hover: c(0xe6ddfb),
        reset: c(0xff7d4f),
        panic: c(0xf8f5ff),
        knobs: Knobs {
            cap: c(0x4b2fa8),
            coloured: false,
            pointer: c(0xffffff),
            ticks: false,
            track: c(0xf0eafd),
            arc_line: NONE,
            shine: 0,
        },
        value: c(0xf8f5ff),
        value_line: NONE,
        lamp: c(0xff7d4f),
        unlit: c(0xcfc2f3),
        error: c(0xb8330a),
        line: c(0x2b1a5a),
        outline: 0.,
        shine: 0,
        corners: 1.,
        shadow: NONE,
        word: c(0xffffff),
        word_shadow: c(0x2b1a5a),
    },
];

static NOW: AtomicUsize = AtomicUsize::new(0);
/// The theme every window has now.
pub(crate) fn t() -> &'static Theme {
    &THEMES[index()]
}
pub(crate) fn index() -> usize {
    NOW.load(Ordering::Relaxed).min(THEMES.len() - 1)
}
/// Every open window takes the theme, and the ones opened later.
pub(crate) fn choose(index: usize) {
    NOW.store(index, Ordering::Relaxed);
    if let Some(file) = file() {
        save(&file, t().name);
    }
}
/// When a window opens: the choice may come from GENDY in another program.
pub(crate) fn use_last_choice() {
    if let Some(index) = file().and_then(|f| load(&f)) {
        NOW.store(index, Ordering::Relaxed);
    }
}
fn file() -> Option<PathBuf> {
    crate::update_check::settings_file("GENDY").map(|f| f.with_file_name("theme.txt"))
}
/// If this fails the window still has the theme; only the next one won't.
fn save(file: &Path, name: &str) {
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::write(file, name);
}
/// `None`: no choice yet. A name this version doesn't know is the first theme.
fn load(file: &Path) -> Option<usize> {
    let name = std::fs::read_to_string(file).ok()?;
    let known = THEMES.iter().position(|t| t.name == name.trim());
    Some(known.unwrap_or(0))
}

fn luminance(c: Color32) -> f32 {
    let part = |v: u8| (v as f32 / 255.).powi(2);
    0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
}
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
impl Theme {
    /// What is seen where `fill` is: the ground, if it's see-through.
    pub fn solid(&self, fill: Color32) -> Color32 {
        if fill.a() < 128 {
            self.ground
        } else {
            fill
        }
    }
    /// The dark or the light ink, whichever reads better on `fill`.
    pub fn on(&self, fill: Color32) -> Color32 {
        let fill = self.solid(fill);
        if contrast(self.dark, fill) >= contrast(self.light, fill) {
            self.dark
        } else {
            self.light
        }
    }
    /// Quieter marks on `fill`.
    pub fn muted_on(&self, fill: Color32) -> Color32 {
        if self.on(fill) == self.ink {
            self.muted
        } else {
            self.on(fill).gamma_multiply(0.75)
        }
    }
    pub fn dark_screen(&self) -> bool {
        contrast(self.screen, Color32::BLACK) < contrast(self.screen, Color32::WHITE)
    }
    /// The line around a dot in a picture. A light one on a dark screen would look like a glow,
    /// so there it's a gap.
    pub fn ring(&self) -> Color32 {
        if self.dark_screen() {
            self.screen
        } else {
            self.drawn
        }
    }
    /// The line around a dot on `fill`. On a dark one it has the dot's own colour: a light one
    /// would glow, and a gap would cut a small wave into pieces.
    pub fn ring_on(&self, fill: Color32, dot: Color32) -> Color32 {
        if self.on(fill) == self.light {
            dot
        } else {
            self.dark
        }
    }
    /// A plain button under the pointer.
    pub fn hovered(&self) -> Color32 {
        if self.switch == self.button {
            self.hover
        } else {
            self.switch
        }
    }
    pub fn round(&self, radius: u8) -> u8 {
        (radius as f32 * self.corners).round() as u8
    }
    pub fn strip(&self, fx: usize) -> Color32 {
        self.strips.map_or_else(|| signature(fx), |s| s[fx])
    }
    pub fn strip_picture(&self, fx: usize) -> Color32 {
        self.strip_pictures
            .map_or_else(|| self.strip(fx), |s| s[fx])
    }
}
/// An effect's own colour, as in MULTI.
fn signature(fx: usize) -> Color32 {
    let [r, g, b] = rgb(SPECS[fx].colour[0]);
    Color32::from_rgb(r, g, b)
}

/// The shadow under something raised, where the theme has one.
pub(crate) fn shadow(painter: &Painter, r: Rect, radius: u8, scale: f32) {
    let colour = t().shadow;
    if colour != NONE {
        let shadow = Shadow {
            offset: [0, (2. * scale).round() as i8],
            blur: (4. * scale) as u8,
            spread: 0,
            color: colour,
        };
        painter.add(shadow.as_shape(r, radius));
    }
}
/// An outline that is `width` wide in Day.
pub(crate) fn line(width: f32) -> Stroke {
    Stroke::new(width * t().outline / 2., t().line)
}
/// The outline of a panel, a button or a picture.
pub(crate) fn outline(painter: &Painter, r: Rect, radius: u8, width: f32) {
    if t().outline > 0. {
        painter.rect_stroke(r, radius, line(width), StrokeKind::Inside);
    }
}
/// Between joined buttons.
pub(crate) fn divider() -> Stroke {
    if t().outline > 0. {
        line(1.5)
    } else {
        Stroke::new(1., t().on(t().switch).gamma_multiply(0.18))
    }
}
/// The fine light line inside an edge that gives flat colour a little enamel depth.
pub(crate) fn shine(painter: &Painter, r: Rect, radius: u8) {
    if t().shine > 0 {
        painter.rect_stroke(
            r.shrink(2.),
            radius.saturating_sub(2),
            Stroke::new(1., Color32::from_white_alpha(t().shine)),
            StrokeKind::Inside,
        );
    }
}
/// The box with a value under a knob.
pub(crate) fn value_box(painter: &Painter, r: Rect, fill: Color32, line: Color32) {
    let radius = t().round(7);
    painter.rect_filled(r, radius, fill);
    if t().value_line != NONE {
        painter.rect_stroke(r, radius, Stroke::new(1.2, line), StrokeKind::Inside);
    }
}

/// The measures of a knob.
pub(crate) struct KnobShape {
    pub radius: f32,
    /// The dots around it: how far from the middle, how many and how big.
    pub ticks: (f32, usize, f32),
    /// The arc: its radius where a theme has no dots (else it runs over them), its pieces, and
    /// how wide with and without its line.
    pub arc: (f32, usize, f32, f32),
    pub edge: f32,
    /// The pointer: from, to, width.
    pub pointer: (f32, f32, f32),
}
/// A knob at `value` (0..1), without its texts. `tint` dims its colours while an effect is off.
pub(crate) fn knob(
    painter: &Painter,
    center: Pos2,
    shape: &KnobShape,
    value: f32,
    colour: Color32,
    tint: (bool, impl Fn(Color32) -> Color32),
) {
    let (on, dim) = tint;
    let (t, k) = (t(), &t().knobs);
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    let at = |part: f32, radius: f32| {
        let a = start + sweep * part;
        center + vec2(a.cos(), a.sin()) * radius
    };
    let (radius, colour) = (shape.radius, dim(colour));
    let (mut arc, pieces, wide, narrow) = shape.arc;
    let (far, count, size) = shape.ticks;
    // At the bottom there is no arc, only the first dot.
    let turned = value > 0.004;
    let mut from = 0.;
    if k.ticks {
        arc = far;
        // Starts a little early, so the first dot isn't cut in half.
        if turned {
            from = -2.2 / (arc * sweep);
        }
    }
    let draw_arc = |to: f32, width: f32, colour: Color32| {
        let points = (0..=pieces)
            .map(|i| at(from + (to - from) * i as f32 / pieces as f32, arc))
            .collect();
        painter.add(Shape::line(points, Stroke::new(width, colour)));
    };
    if k.ticks {
        // Not where the arc is, nor half under its end.
        let end = value + 1.6 / (far * sweep);
        for part in (0..=count).map(|i| i as f32 / count as f32) {
            if !turned || part >= end {
                painter.circle_filled(at(part, far), size, dim(t.ink));
            }
        }
    }
    if k.track != NONE {
        draw_arc(1., wide * 0.76, dim(k.track));
    }
    if turned && k.arc_line != NONE {
        draw_arc(value, wide, dim(k.arc_line));
        draw_arc(value, narrow, colour);
    } else if turned {
        draw_arc(value, wide * 0.76, colour);
    }
    if t.shadow != NONE {
        let r = Rect::from_center_size(center, Vec2::splat(radius * 2.));
        shadow(painter, r, radius.round() as u8, 0.6);
    } else {
        let shade = Color32::from_black_alpha(if on { 28 } else { 14 });
        painter.circle_filled(center + vec2(1., 2.), radius, shade);
    }
    let cap = if k.coloured { colour } else { dim(k.cap) };
    painter.circle_filled(center, radius, cap);
    if k.shine > 0 {
        let shine = if on {
            k.shine
        } else {
            (k.shine as f32 * 0.6) as u8
        };
        painter.circle_stroke(
            center - vec2(0.5, 0.5),
            radius - 2.,
            Stroke::new(1., Color32::from_white_alpha(shine)),
        );
    }
    if t.outline > 0. {
        let edge = Stroke::new(shape.edge * t.outline / 2., dim(t.line));
        painter.circle_stroke(center, radius, edge);
    }
    let pointer = if k.coloured { t.on(cap) } else { k.pointer };
    let (from, to, width) = shape.pointer;
    painter.line_segment(
        [at(value, from), at(value, to)],
        Stroke::new(width, dim(pointer)),
    );
}

/// egui's own parts: menus, dialogs, tooltips.
pub(crate) fn visuals() -> Visuals {
    let t = t();
    let text = t.on(t.button);
    // Without outlines a button in a dialog needs a colour of its own.
    let plain = if t.outline > 0. { t.button } else { t.hover };
    let mut v = if text == t.dark {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.panel_fill = t.ground;
    v.window_fill = t.button;
    v.window_stroke = line(2.);
    v.widgets.inactive.bg_fill = t.button;
    v.widgets.hovered.bg_fill = t.button;
    v.widgets.active.bg_fill = t.chosen;
    v.widgets.noninteractive.bg_fill = t.switch;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., t.line);
    v.widgets.inactive.weak_bg_fill = plain;
    v.widgets.hovered.weak_bg_fill = plain;
    v.widgets.active.weak_bg_fill = t.chosen;
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        widget.corner_radius = CornerRadius::same(t.round(8));
        widget.bg_stroke = line(1.5);
    }
    v.selection.bg_fill = t.chosen;
    if index() == 0 {
        v.override_text_color = Some(text);
        return v;
    }
    // Here the chosen entry may need the other ink, so no colour for all text.
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.open,
    ] {
        widget.fg_stroke.color = text;
    }
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.active.fg_stroke.color = t.on(t.chosen);
    v.selection.stroke.color = t.on(t.chosen);
    v.widgets.open.weak_bg_fill = t.hover;
    v.widgets.open.bg_fill = t.hover;
    v.window_corner_radius = CornerRadius::same(t.round(v.window_corner_radius.nw));
    v.menu_corner_radius = CornerRadius::same(t.round(v.menu_corner_radius.nw));
    v
}
/// For a field to type in: its edge and marked text, which else take the chosen entry's colours.
pub(crate) fn dress_field(v: &mut Visuals) {
    if index() == 0 {
        return;
    }
    let (t, text) = (t(), t().on(t().button));
    v.extreme_bg_color = t.button;
    v.text_cursor.stroke.color = text;
    v.selection.stroke.color = text;
    v.selection.bg_fill = t.hover;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contrast of WCAG, with its exact curve.
    fn wcag(a: Color32, b: Color32) -> f32 {
        let part = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let of = |c: Color32| 0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b());
        let (a, b) = (of(a), of(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_reads_on_what_is_behind_it() {
        let mut weak = Vec::new();
        for t in &THEMES {
            let p = &t.panels;
            let mut behind = vec![t.ground, t.strip_off];
            behind.extend([p.header, p.wave, p.mutation, p.points]);
            behind.extend([p.interact, p.walk, p.sound]);
            behind.extend(t.source_panels);
            behind.extend((0..EFFECTS).map(|fx| t.strip(fx)));
            let mut pairs: Vec<_> = behind.iter().map(|f| ("panel", t.ink, *f)).collect();
            pairs.push(("footer", t.muted, t.ground));
            pairs.push(("picture", t.drawn, t.screen));
            // Day keeps the pale one it always had.
            if t.name != "Day" {
                pairs.push(("error", t.error, t.button));
            }
            let mut fills = vec![t.button, t.switch, t.chosen, t.hover, t.reset];
            fills.extend([t.panic, t.value, t.field]);
            fills.extend(t.targets);
            pairs.extend(fills.iter().map(|f| ("button", t.on(*f), *f)));
            for (what, ink, fill) in pairs {
                let c = wcag(ink, t.solid(fill));
                if c < 4.5 {
                    weak.push(format!("{}: {what} {ink:?} on {fill:?}: {c:.2}", t.name));
                }
            }
        }
        assert!(weak.is_empty(), "{weak:#?}");
    }
    #[test]
    fn dots_show_on_the_screen() {
        for t in &THEMES {
            // With a dark line around it, a pale dot shows too.
            if t.dark_screen() {
                for dot in t.points.iter().chain(&t.sources) {
                    assert!(wcag(*dot, t.screen) >= 3., "{} {dot:?}", t.name);
                }
            }
            for (i, a) in t.sources.iter().enumerate() {
                assert!(!t.sources[..i].contains(a), "{}: two sources alike", t.name);
            }
        }
    }
    #[test]
    fn the_choice_is_kept() {
        let folder = std::env::temp_dir().join(format!("gendy-theme-{}", std::process::id()));
        let file = folder.join("deep").join("theme.txt");
        assert_eq!(load(&file), None);
        for (i, theme) in THEMES.iter().enumerate() {
            save(&file, theme.name);
            assert_eq!(load(&file), Some(i));
        }
        save(&file, "A theme of a later version");
        assert_eq!(load(&file), Some(0));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
