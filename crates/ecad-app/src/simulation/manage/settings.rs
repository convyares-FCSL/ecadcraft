//! **Settings**: what the project's trials and tests begin with, how fast time goes, what the page shows, the devices nothing is known of, and
//! the kinds that were given.
//!
//! # Semantics
//! - The setup holds for the next Run and, under what a test says itself, for every test. A trial that began with another says so, with the
//!   way to begin again.

use std::sync::Arc;

use ecad_electrical::checks::About;
use ecad_engine::simulation::STEPS_MS;
use ecad_engine::simulation::drawn::Grey;
use ecad_model::DeviceId;
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{TextEntry, Toggle};
use ecad_widgets::prim::{self, Button, Segmented, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, vec2};

use super::form::Form;
use super::{Reading, low_table, plain_table, renew};
use crate::checks::column::{self, Checked, RowChecks};
use crate::shell::app::App;
use crate::simulation::panel::read_number;
use crate::simulation::ribbon::SPEEDS;
use crate::simulation::words;
use crate::workspace::panels::Stack;

const NAME: ColumnId = ColumnId(0);
const SYMBOL: ColumnId = ColumnId(1);
const MISSING: ColumnId = ColumnId(2);
/// The column of what is done to a device.
const DO: ColumnId = ColumnId(3);
const DO_W: f32 = 200.0;
/// The place of its button for a kind.
const GIVE: usize = 1;
const STEP_W: f32 = 90.0;
/// The widest the two columns are together, and the narrowest that there are two.
const WIDEST: f32 = 1500.0;
const TWO_FROM: f32 = 1050.0;

/// The devices nothing is known of.
struct Greys {
    cols: Vec<Column>,
    keys: Vec<DeviceId>,
    rows: Vec<Grey>,
    checks: RowChecks,
}

impl Checked for Greys {
    column::kept!();

    fn about(&self, key: DeviceId) -> Vec<About> {
        vec![About::Device(key)]
    }
}

impl TableSource for Greys {
    type Key = DeviceId;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[DeviceId] {
        &self.keys
    }

    fn cell(&self, key: DeviceId, col: ColumnId) -> Cell {
        let Some(at) = self.rows.iter().find(|r| r.device == key) else { return Cell::Empty };
        match col {
            NAME => Cell::Text(if at.words.is_empty() { at.name.clone() } else { format!("{}  {}", at.name, at.words) }),
            SYMBOL => Cell::read(at.symbol.clone()),
            MISSING => Cell::read(missing(at)),
            column::CHECKS => self.checks_cell(key),
            DO => {
                let give = at.can_give.then(|| tr!("simulation.kind.give").to_string());
                Cell::Buttons(std::iter::once(tr!("cables.manager.go_to").to_string()).chain(give).collect())
            }
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: DeviceId, col: ColumnId) -> Option<String> {
        self.rows.iter().find(|r| r.device == key).filter(|_| col == MISSING).map(missing)
    }
}

fn missing(of: &Grey) -> String {
    of.missing.iter().map(|unknown| crate::text::said(&unknown.sentence())).collect::<Vec<_>>().join(". ")
}

/// Settings between frames.
pub(crate) struct Settings {
    form: Form,
    /// The milliseconds of a step being typed.
    step: Option<String>,
    greys: Greys,
    greys_table: Table<DeviceId>,
    pub(super) given: super::given::Given,
    of: Option<Arc<Reading>>,
}

impl Default for Settings {
    fn default() -> Settings {
        let cols = vec![
            Column::read(NAME.0, en!("commands.actions.device"), Width::Initial(150.0)).holds(Holds::Item),
            Column::read(SYMBOL.0, en!("commands.actions.symbol"), Width::Initial(140.0)),
            Column::read(DO.0, "", Width::Initial(DO_W)).unsorted(),
            Column::read(MISSING.0, en!("simulation.settings.missing"), Width::Remainder).unsorted(),
            column::column(),
        ];
        Settings {
            form: Form::new(["ecad.simulation.start", "ecad.simulation.sensors", "ecad.simulation.figures"], false),
            step: None,
            greys: Greys { cols, keys: Vec::new(), rows: Vec::new(), checks: RowChecks::default() },
            greys_table: plain_table("ecad.simulation.greys", "greys", en!("simulation.settings.all_known")),
            given: super::given::Given::default(),
            of: None,
        }
    }
}

/// One part of the form, in a frame of its own under its title.
fn card(ui: &mut egui::Ui, title: &str, about: &str, add: impl FnOnce(&mut egui::Ui)) {
    let inside = Stack::inside(ui);
    Stack::frame().show(ui, |ui| {
        ui.set_width(inside);
        prim::heading(ui, title);
        if !about.is_empty() {
            prim::note(ui, about, Tone::Neutral);
        }
        ui.add_space(space::S);
        add(ui);
    });
    ui.add_space(space::M);
}

impl Settings {
    /// Brings the marks of its devices up to date; the row whose checks were asked for.
    pub(crate) fn follow_marks(
        &mut self, doc: &ecad_model::Document, marks: Option<&ecad_electrical::checks::marks::Marks>,
    ) -> Option<column::Asked> {
        column::follow(&mut self.greys_table, &mut self.greys, doc, marks)
    }
}

impl App {
    pub(super) fn settings_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let setup = self.simulation_view().setup;
        self.others_in_project(ui, &setup);
        let s = &mut self.simulation.manage.settings;
        s.form.set(&setup, reading);
        if s.of.as_ref().is_none_or(|was| !Arc::ptr_eq(was, reading)) {
            s.greys.rows.clone_from(&reading.grey);
            s.greys.keys = reading.grey.iter().map(|g| g.device).collect();
            s.greys.checks.copied();
            renew(&mut s.greys_table, &s.greys);
            s.of = Some(reading.clone());
        }
        self.follow_marks();
        let room = ui.available_rect_before_wrap();
        let mut set = None;
        let (mut go, mut give) = (None, None);
        crate::inspector::in_scroll(ui, room, "ecad.simulation.settings", |ui| {
            let wide = (ui.available_width() - space::M).min(WIDEST);
            ui.set_width(wide);
            let is_two = wide >= TWO_FROM;
            let top = ui.cursor().min;
            let col = if is_two { (wide - space::M) / 2.0 } else { wide };
            let column = |ui: &mut egui::Ui, left: f32, y: f32| {
                let rect = Rect::from_min_size(egui::pos2(left, y), vec2(col, f32::INFINITY));
                ui.new_child(
                    egui::UiBuilder::new().id_salt(("column", left as i32, y as i32)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)),
                )
            };
            let mut first = column(ui, top.x, top.y);
            self.began_otherwise(&mut first, &setup);
            card(&mut first, tr!("simulation.settings.general"), "", |ui| {
                prim::property_row(ui, tr!("simulation.settings.supply"), |ui| {
                    set = self.simulation.manage.settings.form.supply(ui, "ecad.simulation.settings.supply");
                });
                if let Some(why) = self.simulation.manage.settings.form.supply_refused() {
                    prim::note(ui, why, Tone::Error);
                }
                self.speed_and_step(ui);
                self.shown_on_page(ui);
            });
            card(&mut first, tr!("simulation.settings.start"), tr!("simulation.settings.start_how"), |ui| {
                set = self.simulation.manage.settings.form.start(ui).or(set.take());
            });
            card(&mut first, tr!("simulation.settings.sensors"), tr!("simulation.settings.sensors_how"), |ui| {
                set = self.simulation.manage.settings.form.sensors(ui).or(set.take());
            });
            let below = first.min_rect().bottom();
            let mut second = if is_two { column(ui, top.x + col + space::M, top.y) } else { column(ui, top.x, below) };
            card(&mut second, tr!("simulation.settings.greys"), tr!("simulation.settings.greys_how"), |ui| {
                let s = &mut self.simulation.manage.settings;
                for event in low_table(ui, &mut s.greys_table, &s.greys) {
                    if s.greys.asks_checks(&event) {
                        continue;
                    }
                    match event {
                        TableEvent::Button { key, index: GIVE, .. } => give = Some(key),
                        TableEvent::Button { key, .. } | TableEvent::Open(key) => go = Some(key),
                        TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Commit { .. } | TableEvent::Export(_) => {}
                    }
                }
            });
            card(&mut second, tr!("simulation.kind.given"), tr!("simulation.kind.given_how"), |ui| self.given_kinds(ui, reading));
            card(&mut second, tr!("simulation.settings.figures"), tr!("simulation.settings.figures_how"), |ui| {
                set = self.simulation.manage.settings.form.figures(ui).or(set.take());
            });
            let bottom = second.min_rect().bottom().max(below);
            ui.allocate_rect(Rect::from_min_max(top, egui::pos2(top.x + wide, bottom)), egui::Sense::hover());
        });
        if let Some(setup) = set {
            self.set_settings(setup);
        }
        if let Some(device) = go {
            self.go_to_drawn(device);
        }
        if let Some(device) = give {
            self.open_kind(device);
        }
    }

    /// Says that the circuit that is tried began with another setup, with the way to begin again.
    fn began_otherwise(&mut self, ui: &mut egui::Ui, setup: &ecad_simulation::setup::Setup) {
        if !self.simulation.is_on || self.simulation.began == *setup {
            return;
        }
        let inside = Stack::inside(ui);
        let mut again = false;
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            ui.horizontal(|ui| {
                ui.set_min_height(size::CONTROL);
                again = ui.add(Button::new(tr!("simulation.settings.again")).kind(prim::Kind::Primary).small()).clicked();
                let shown = prim::note(ui, tr!("simulation.settings.began_otherwise"), Tone::Warning);
                ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.settings.again", tr!("simulation.settings.began_otherwise"));
            });
        });
        ui.add_space(space::M);
        if again {
            let is_running = self.simulation.now.is_running;
            self.start_simulation(is_running);
        }
    }

    fn speed_and_step(&mut self, ui: &mut egui::Ui) {
        prim::property_row(ui, tr!("simulation.ribbon.speed"), |ui| {
            let names: Vec<String> = SPEEDS.iter().map(|s| words::speed(*s)).collect();
            let items: Vec<&str> = names.iter().map(String::as_str).collect();
            let at = SPEEDS.iter().position(|s| *s == self.simulation.speed).unwrap_or(usize::MAX);
            let mut set = at;
            Segmented::new(&mut set, &items).name("ecad.simulation.settings.speed").hover_text(tr!("simulation.speed_how")).show(ui);
            if let Some(speed) = SPEEDS.get(set).filter(|_| set != at) {
                self.set_simulation_speed(*speed);
            }
        });
        prim::property_row(ui, tr!("simulation.settings.step"), |ui| {
            let s = &mut self.simulation.manage.settings;
            let mut text = s.step.clone().unwrap_or_else(|| self.simulation.step_ms.to_string());
            let read =
                |text: &str| read_number(text).filter(|ms| ms.fract() == 0.0 && *ms >= 0.0).map(|ms| ms as u32).filter(|ms| STEPS_MS.contains(ms));
            let takes = tr!("simulation.settings.takes", low = STEPS_MS.start(), high = STEPS_MS.end(), unit = "ms");
            let wrong = read(&text).is_none().then_some(takes.as_str());
            let name = tr!("simulation.settings.step");
            let field = TextEntry::new(&mut text, name).author_id("ecad.simulation.settings.step").number("ms").width(STEP_W).invalid(wrong).show(ui);
            // The field ends after its unit.
            ui.add_space(space::XXL + space::XL);
            if field.changed() {
                s.step = Some(text.clone());
            }
            if field.lost_focus()
                && s.step.take().is_some()
                && let Some(ms) = read(&text)
            {
                self.set_simulation_step(ms);
            }
            prim::note(ui, tr!("simulation.settings.step_how"), Tone::Neutral);
        });
    }

    fn shown_on_page(&mut self, ui: &mut egui::Ui) {
        prim::property_row(ui, tr!("inspector.shown_on_the_page"), |ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            let mut shows = self.simulation.shows;
            let was = shows;
            let all = [
                (&mut shows.flow, tr!("simulation.ribbon.flow")),
                (&mut shows.potentials, tr!("shell.workspace.potentials")),
                (&mut shows.figures, tr!("simulation.ribbon.figures")),
            ];
            for (on, name) in all {
                Toggle::new(on, name).show(ui);
                prim::body(ui, name, false);
                ui.add_space(space::M);
            }
            if shows != was {
                self.show_simulated(|s| *s = shows);
            }
        });
    }
}
