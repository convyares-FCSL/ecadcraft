//! How the BOM is made, asked when it is: which cables and wires it lists, and the level of locations it is rolled up to. The
//! same fields are in the **BOM setup** dialog (Parts list) and in Add to project when the page is a BOM.

use ecad_electrical::defaults::bom::{CablesOnBom, RollUp, WiresOnBom};
use ecad_electrical::locations::designations::{Aspect, entries, levels};
use ecad_electrical::reports::bom::Setup;
use ecad_electrical::reports::commands::bom::{Bomsetup, BomsetupParams};
use ecad_model::Word;
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Checkbox, Kind, Tone};
use eframe::egui;

/// The dialog's stable id, and those of its parts (author ids).
pub const DIALOG: &str = "ecad.bom_setup";
pub const CABLES: &str = "ecad.bom_setup.cables";
pub const WIRES: &str = "ecad.bom_setup.wires";
pub const ROLL_UP: &str = "ecad.bom_setup.roll_up";
pub const COMPANY: &str = "ecad.bom_setup.company";
pub const OK: &str = "ecad.bom_setup.ok";
pub const CANCEL: &str = "ecad.bom_setup.cancel";

/// A choice's width.
const FIELD_WIDTH: f32 = 240.0;

/// The command that makes the BOM as `to`, kept in the project or as the company's defaults.
pub(crate) fn line(to: Setup, company: bool) -> Option<String> {
    let level = company.then_some(ecad_electrical::commands::input::Said(ecad_model::registry::Level::Standard));
    let p = BomsetupParams { cables: Some(Some(to.cables)), wires: Some(Some(to.wires)), roll_up: Some(Some(to.roll_up)), level };
    ecad_engine::commands::line::<Bomsetup>(&p).ok()
}

/// The levels of the project's locations: the first location of each, from the top.
pub(crate) fn location_levels(doc: &ecad_model::Document) -> Vec<String> {
    let deepest = entries(doc, Aspect::Location).into_iter().rev().max_by_key(|e| e.depth);
    deepest.map(|e| levels(&e.designation).into_iter().map(str::to_string).collect()).unwrap_or_default()
}

/// The level the BOM is rolled up to: every location, or a level above the deepest of `places`.
fn roll_up(ui: &mut egui::Ui, places: &[String], value: &mut RollUp) {
    let offered: Vec<(RollUp, String)> = RollUp::ALL
        .iter()
        .filter_map(|r| {
            let Some(n) = r.level() else { return Some((*r, tr!("reports.bom_setup.every_location").to_string())) };
            let example = places.get(n - 1);
            match example {
                Some(at) if n < places.len() => Some((*r, tr!("reports.bom_setup.level_n_as", n = n.to_string(), example = at.clone()))),
                _ => (r == value).then(|| (*r, tr!("reports.bom_setup.level_n", n = n.to_string()))),
            }
        })
        .collect();
    let words: Vec<&str> = offered.iter().map(|(_, w)| w.as_str()).collect();
    let label = tr!("reports.bom_setup.roll_up");
    let mut at = offered.iter().position(|(r, _)| r == value).unwrap_or(0);
    prim::property_row(ui, label, |ui| {
        if Select::new(&mut at, &words, label).author_id(ROLL_UP).width(FIELD_WIDTH).show(ui).changed()
            && let Some((r, _)) = offered.get(at)
        {
            *value = *r;
        }
    });
}

/// One choice of `W`, its words beside its label.
fn choice<W: Word + Copy + PartialEq + 'static>(ui: &mut egui::Ui, label: &str, id: &str, words: &[&str], value: &mut W) {
    let mut at = W::ALL.iter().position(|w| w == value).unwrap_or(0);
    prim::property_row(ui, label, |ui| {
        if Select::new(&mut at, words, label).author_id(id).width(FIELD_WIDTH).show(ui).changed()
            && let Some(w) = W::ALL.get(at)
        {
            *value = *w;
        }
    });
}

/// The choices, each with its words; `places` are the levels of the project's locations ([`location_levels`]).
pub(crate) fn fields(ui: &mut egui::Ui, s: &mut Setup, places: &[String]) {
    choice::<CablesOnBom>(
        ui,
        tr!("devices.renumber_dialog.cables"),
        CABLES,
        &[tr!("reports.bom_setup.premade_only"), tr!("reports.bom_setup.all_cables"), tr!("reports.bom_setup.no_cables")],
        &mut s.cables,
    );
    choice::<WiresOnBom>(
        ui,
        tr!("devices.renumber_dialog.wires"),
        WIRES,
        &[tr!("reports.bom_setup.wires_out"), tr!("reports.bom_setup.wires_in")],
        &mut s.wires,
    );
    prim::note(ui, tr!("reports.bom_setup.tick_wins"), Tone::Neutral);
    roll_up(ui, places, &mut s.roll_up);
}

/// The dialog's state.
#[derive(Debug, Clone, PartialEq)]
pub struct BomSetup {
    pub setup: Setup,
    /// The levels of the project's locations ([`location_levels`]).
    pub places: Vec<String>,
    /// Keep the choices as the company's defaults.
    pub company: bool,
    /// Whether the project has a company standard to keep them in.
    pub has_standard: bool,
}

/// What the dialog asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Run(String),
    Cancel,
}

impl BomSetup {
    /// The dialog, each frame.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("reports.bom_setup.title"), DIALOG).small().show(
            ctx,
            |ui| {
                fields(ui, &mut self.setup, &self.places);
                let r = ui.add_enabled_ui(self.has_standard, |ui| Checkbox::new(&mut self.company, tr!("reports.bom_setup.company")).show(ui)).inner;
                prim::author_id(&r, COMPANY);
                r.on_disabled_hover_text(tr!("reports.bom_setup.no_standard"));
            },
            |ui| {
                let ok = action(ui, tr!("reports.bom_setup.use"), Kind::Primary, OK, None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (ok, cancel)
            },
        );
        let (ok, cancel) = shown.footer;
        if ok {
            return line(self.setup, self.company).map(Out::Run);
        }
        (cancel || shown.closed).then_some(Out::Cancel)
    }
}
