//! The preset menu: factory sounds, your own, and what you can do with them.
use crate::{
    dice::{self, Extras},
    editor::{icon_button, menu, raised, Choice, Icon, Mark},
    presets::{to_json, Bank, Chosen, KINDS},
    sound::{self, History, Sent, Value},
    theme::{self, t},
    GendyParams, Shared,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant, SystemTime},
};

enum Dialog {
    Save(String),
    Rename(String, String),
    Delete(String),
}
pub struct Browser {
    bank: Bank,
    names: Vec<String>,
    listed: Option<Instant>,
    /// The values of the preset chosen last, to tell whether the sound was changed.
    reference: Option<(Chosen, Option<Vec<Value>>)>,
    dialog: Option<Dialog>,
    /// Sounds before Randomise, with the preset chosen then.
    history: History<Chosen>,
    /// What the die rolls besides the sound, and whether its menu is open.
    extras: Extras,
    dice_menu: bool,
    sent: Sent,
    message: String,
}
impl Default for Browser {
    fn default() -> Self {
        Self {
            bank: Bank::of_the_user(),
            names: Vec::new(),
            listed: None,
            reference: None,
            dialog: None,
            history: History::default(),
            extras: Extras::last().unwrap_or_default(),
            dice_menu: false,
            sent: Sent::default(),
            message: String::new(),
        }
    }
}
impl Browser {
    fn refresh(&mut self) {
        self.names = self.bank.names();
        self.listed = Some(Instant::now());
    }
    fn chosen(p: &GendyParams) -> Chosen {
        p.preset
            .lock()
            .map_or(Chosen::Factory(0), |text| Chosen::parse(&text))
    }
    fn remember(&mut self, p: &GendyParams, chosen: Chosen) {
        if let Ok(mut text) = p.preset.lock() {
            *text = chosen.text();
        }
        self.reference = None;
    }
    pub fn choose(
        &mut self,
        chosen: Chosen,
        p: &GendyParams,
        setter: &ParamSetter,
        shared: &Shared,
    ) {
        match self.bank.values(&chosen, p) {
            Ok(values) => {
                self.sent.apply(setter, &values);
                shared.restart.store(true, Ordering::Relaxed);
                self.remember(p, chosen);
                self.message.clear();
            }
            Err(message) => self.message = message,
        }
    }
    fn label(&mut self, p: &GendyParams) -> String {
        let chosen = Self::chosen(p);
        if self.reference.as_ref().map(|(c, _)| c) != Some(&chosen) {
            self.reference = Some((chosen.clone(), self.bank.values(&chosen, p).ok()));
        }
        match &self.reference {
            Some((_, Some(values))) if sound::matches(values) => chosen.name(),
            Some((_, None)) => format!("{} (no file)", chosen.name()),
            // A dot: the sound was edited since it was loaded.
            _ => format!("{}  •", chosen.name()),
        }
    }
    /// Randomise, and the way back.
    pub fn chance(
        &mut self,
        ui: &mut Ui,
        p: &GendyParams,
        setter: &ParamSetter,
        shared: &Shared,
        [random, back]: [Rect; 2],
    ) {
        let mut r = icon_button(ui, random, true, Icon::Die);
        if !self.dice_menu {
            let what = match (self.extras.modulation, self.extras.fx) {
                (false, false) => "Find a new sound.",
                (true, false) => "Find a new sound with MOD routes.",
                (false, true) => "Find a new sound with effects.",
                (true, true) => "Find a new sound with MOD routes and effects.",
            };
            r = r.on_hover_text(format!(
                "{what} Output and the playing settings stay.\nRight-click to choose what it rolls."
            ));
        }
        // On a Mac, Control and a click is a right-click too. (The window passes Control on as
        // `command`, on every system.)
        let control = cfg!(target_os = "macos") && ui.input(|i| i.modifiers.command);
        if r.secondary_clicked() || (r.clicked() && control) {
            self.dice_menu = !self.dice_menu;
            // Chosen in another window since.
            self.extras = Extras::last().unwrap_or(self.extras);
        } else if r.clicked() {
            self.extras = Extras::last().unwrap_or(self.extras);
            self.history.push(sound::current(p), Self::chosen(p));
            let seed = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(1, |now| now.as_nanos() as u64);
            self.sent.apply(setter, &dice::roll(p, seed, self.extras));
            shared.restart.store(true, Ordering::Relaxed);
        }
        if self.dice_menu {
            self.dice_choices(ui, random);
        }
        let enabled = !self.history.is_empty();
        let response = icon_button(ui, back, enabled, Icon::Undo).on_hover_text(
            "Back to the sound before the last roll. Press again to go further back.",
        );
        if enabled && response.clicked() {
            if let Some((values, chosen)) = self.history.pop() {
                self.sent.apply(setter, &values);
                shared.restart.store(true, Ordering::Relaxed);
                self.remember(p, chosen);
            }
        }
    }
    /// What the die rolls. Ticking keeps the menu open.
    fn dice_choices(&mut self, ui: &Ui, die: Rect) {
        let Extras { modulation, fx } = self.extras;
        let rows = [
            (
                "Sound only",
                "A new sound without MOD routes and effects.",
                Mark::Chosen(!modulation && !fx),
            ),
            (
                "MOD",
                "Also two to four routes on the MOD page. Never to Pitch or Output.",
                Mark::Tick(modulation),
            ),
            (
                "FX",
                "Also one to three effects on the FX page.",
                Mark::Tick(fx),
            ),
        ];
        match menu(ui, "gendy-dice-menu", die, 128., &rows) {
            Choice::Open => return,
            Choice::Closed => {
                self.dice_menu = false;
                return;
            }
            Choice::Picked(1) => self.extras.modulation = !modulation,
            Choice::Picked(2) => self.extras.fx = !fx,
            Choice::Picked(_) => {
                self.extras = Extras::default();
                self.dice_menu = false;
            }
        }
        self.extras.remember();
    }
    /// The floppy: save this sound as a preset.
    pub fn save_button(&mut self, ui: &mut Ui, p: &GendyParams, rect: Rect) {
        if icon_button(ui, rect, true, Icon::Floppy)
            .on_hover_text("Save this sound as a preset. Your presets are in the preset menu.")
            .clicked()
        {
            let name = match Self::chosen(p) {
                Chosen::User(name) => name,
                Chosen::Init | Chosen::Factory(_) => String::new(),
            };
            self.open(Dialog::Save(name));
        }
    }
    /// ◀ preset ▶ in one box; the name opens the menu.
    pub fn menu(
        &mut self,
        ui: &mut Ui,
        p: &GendyParams,
        setter: &ParamSetter,
        shared: &Shared,
        r: Rect,
    ) {
        if self.listed.is_none() {
            self.refresh();
        }
        raised(ui, r, 9, t().button);
        let aw = 30.;
        for (ar, glyph, by, hint) in [
            (
                Rect::from_min_size(r.min, vec2(aw, r.height())),
                "◀",
                -1,
                "Previous preset",
            ),
            (
                Rect::from_min_size(pos2(r.right() - aw, r.top()), vec2(aw, r.height())),
                "▶",
                1,
                "Next preset",
            ),
        ] {
            let response = ui
                .interact(ar, ui.id().with(glyph), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(hint);
            if response.hovered() {
                ui.painter()
                    .rect_filled(ar.shrink(4.), t().round(6), t().hover);
            }
            ui.painter().text(
                ar.center(),
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(11.),
                t().on(t().button),
            );
            if response.clicked() {
                self.refresh();
                let chosen = Self::chosen(p).step(by, &self.names);
                self.choose(chosen, p, setter, shared);
            }
        }
        for x in [r.left() + aw, r.right() - aw] {
            ui.painter().line_segment(
                [pos2(x, r.top() + 6.), pos2(x, r.bottom() - 6.)],
                Stroke::new(1.2, t().on(t().button).gamma_multiply(0.35)),
            );
        }
        let label = self.label(p);
        let chosen = Self::chosen(p);
        let middle = Rect::from_min_max(
            pos2(r.left() + aw + 2., r.top() + 1.),
            pos2(r.right() - aw - 2., r.bottom() - 1.),
        );
        ui.scope_builder(UiBuilder::new().max_rect(middle), |ui| {
            // The box above is the frame: the combo box draws none of its own.
            let visuals = ui.visuals_mut();
            // The name in bold takes the colour of a pressed button.
            visuals.widgets.active.fg_stroke.color = visuals.widgets.hovered.fg_stroke.color;
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.bg_stroke = Stroke::NONE;
                widget.bg_fill = Color32::TRANSPARENT;
                widget.weak_bg_fill = Color32::TRANSPARENT;
            }
            ComboBox::from_id_salt("presets")
                .width(middle.width())
                .height(590.)
                .truncate()
                .selected_text(RichText::new(label).strong())
                .show_ui(ui, |ui| {
                    self.entries(ui, p, setter, shared, &chosen);
                })
                .response
                .on_hover_text("Presets: choose one, save, rename, or open the presets folder.\nA dot after the name: you changed the sound since loading it.");
        });
        self.dialog(ui, p);
    }
    fn entries(
        &mut self,
        ui: &mut Ui,
        p: &GendyParams,
        setter: &ParamSetter,
        shared: &Shared,
        chosen: &Chosen,
    ) {
        // Files may have been added while the menu was closed.
        if self
            .listed
            .is_none_or(|at| at.elapsed() > Duration::from_secs(1))
        {
            self.refresh();
        }
        // Close together, so the whole menu fits in the window.
        ui.spacing_mut().button_padding.y = 2.;
        ui.spacing_mut().item_spacing.y = 3.;
        ui.set_min_width(410.);
        let mut pick = None;
        if ui
            .selectable_label(*chosen == Chosen::Init, Chosen::Init.name())
            .on_hover_text("A still sine to start from: no drift, no routes, no effects.")
            .clicked()
        {
            pick = Some(Chosen::Init);
        }
        ui.separator();
        // Side by side, so everything below stays in sight.
        ui.columns(KINDS.len(), |columns| {
            for (ui, kinds) in columns.iter_mut().zip(KINDS) {
                for (i, (kind, sounds)) in kinds.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.);
                    }
                    ui.weak(*kind);
                    for &sound in *sounds {
                        let entry = Chosen::Factory(sound);
                        if ui
                            .selectable_label(*chosen == entry, entry.name())
                            .clicked()
                        {
                            pick = Some(entry);
                        }
                    }
                }
            }
        });
        ui.separator();
        ui.weak("Your presets");
        if self.names.is_empty() {
            ui.weak("None yet: use Save as… below");
        }
        for name in &self.names {
            let entry = Chosen::User(name.clone());
            if ui.selectable_label(*chosen == entry, name).clicked() {
                pick = Some(entry);
            }
        }
        ui.separator();
        if let Some(entry) = pick {
            self.choose(entry, p, setter, shared);
        }
        if ui.selectable_label(false, "Save as…").clicked() {
            let name = match chosen {
                Chosen::User(name) => name.clone(),
                Chosen::Init | Chosen::Factory(_) => String::new(),
            };
            self.open(Dialog::Save(name));
        }
        if let Chosen::User(name) = chosen {
            if ui.selectable_label(false, "Rename…").clicked() {
                self.open(Dialog::Rename(name.clone(), name.clone()));
            }
            if ui.selectable_label(false, "Delete…").clicked() {
                self.open(Dialog::Delete(name.clone()));
            }
        }
        let folder = ui
            .selectable_label(false, "Open presets folder")
            .on_hover_text(format!(
                "{}\nTo load a .gendy file from elsewhere, copy it into this folder.",
                self.bank.folder().display()
            ));
        if folder.clicked() {
            self.open_folder();
        }
    }
    fn open(&mut self, dialog: Dialog) {
        self.message.clear();
        self.dialog = Some(dialog);
    }
    fn open_folder(&mut self) {
        let folder = self.bank.folder();
        let command = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        // Not waited for here: a file manager may take its time, and the window would hang.
        let opened = std::fs::create_dir_all(folder)
            .and_then(|()| std::process::Command::new(command).arg(folder).spawn())
            .map(|mut child| std::thread::spawn(move || child.wait()));
        if opened.is_err() {
            self.message = format!("Couldn't open {}", folder.display());
        }
    }
    fn dialog(&mut self, ui: &mut Ui, p: &GendyParams) {
        if self.dialog.is_none() && self.message.is_empty() {
            return;
        }
        let mut dialog = self.dialog.take();
        let title = match &dialog {
            Some(Dialog::Save(_)) => "Save preset",
            Some(Dialog::Rename(..)) => "Rename preset",
            Some(Dialog::Delete(_)) => "Delete preset",
            None => "Presets",
        };
        let (mut accept, mut cancel) = (false, false);
        Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0., -80.))
            .show(ui.ctx(), |ui| {
                let label = match &mut dialog {
                    Some(Dialog::Save(name) | Dialog::Rename(_, name)) => {
                        let field = ui
                            .scope(|ui| {
                                theme::dress_field(ui.visuals_mut());
                                ui.text_edit_singleline(name)
                            })
                            .inner;
                        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            accept = true;
                        } else if !field.has_focus() && name.is_empty() {
                            field.request_focus();
                        }
                        // Enter never replaces a file without this being read first.
                        if title == "Save preset" && self.bank.exists(name.trim()) {
                            "Replace"
                        } else if title == "Save preset" {
                            "Save"
                        } else {
                            "Rename"
                        }
                    }
                    Some(Dialog::Delete(name)) => {
                        ui.label(format!("Delete “{name}”? This can't be undone."));
                        "Delete"
                    }
                    None => "OK",
                };
                if !self.message.is_empty() {
                    ui.colored_label(t().error, &self.message);
                }
                ui.horizontal(|ui| {
                    if ui.button(label).clicked() {
                        accept = true;
                    } else if accept && label == "Replace" {
                        accept = false;
                        self.message = "There is already a preset with this name.".into();
                    }
                    if dialog.is_some() && ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel || (accept && dialog.is_none()) {
            self.message.clear();
            return;
        }
        if !accept {
            self.dialog = dialog;
            return;
        }
        let result = match dialog.as_ref() {
            Some(Dialog::Save(name)) => self.save(name, p),
            Some(Dialog::Rename(from, to)) => self.bank.rename(from, to).map(|name| {
                self.remember(p, Chosen::User(name));
            }),
            Some(Dialog::Delete(name)) => self.bank.delete(name).map(|()| {
                // The sound stays; it just has no preset of its own any more.
                self.remember(p, Chosen::Factory(0));
            }),
            None => Ok(()),
        };
        self.refresh();
        match result {
            Ok(()) => self.message.clear(),
            Err(message) => {
                self.message = message;
                self.dialog = dialog;
            }
        }
    }
    fn save(&mut self, name: &str, p: &GendyParams) -> Result<(), String> {
        let name = Bank::check_name(name)?;
        // The dialog's button said so if this replaces a file.
        self.bank
            .save(&name, &to_json(p, &sound::current(p)), true)?;
        self.remember(p, Chosen::User(name));
        Ok(())
    }
}
