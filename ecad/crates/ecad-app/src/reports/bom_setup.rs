//! How the BOM is made, asked when it is: what its Order qty proposes, and which cables and wires it lists. The same three
//! fields are in the **BOM setup** dialog (Parts list) and in Add to project when the page is a BOM.

use ecad_electrical::defaults::bom::{CablesOnBom, OrderBy, WiresOnBom};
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
pub const ORDER: &str = "ecad.bom_setup.order";
pub const CABLES: &str = "ecad.bom_setup.cables";
pub const WIRES: &str = "ecad.bom_setup.wires";
pub const COMPANY: &str = "ecad.bom_setup.company";
pub const OK: &str = "ecad.bom_setup.ok";
pub const CANCEL: &str = "ecad.bom_setup.cancel";

/// A choice's width.
const FIELD_WIDTH: f32 = 240.0;

/// The command that makes the BOM as `to`, kept in the project or as the company's defaults.
pub(crate) fn line(to: Setup, company: bool) -> Option<String> {
    let level = company.then_some(ecad_electrical::commands::input::Said(ecad_model::registry::Level::Standard));
    let p = BomsetupParams { order: Some(Some(to.order)), cables: Some(Some(to.cables)), wires: Some(Some(to.wires)), level };
    ecad_engine::commands::line::<Bomsetup>(&p).ok()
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

/// The three choices, each with its words.
pub(crate) fn fields(ui: &mut egui::Ui, s: &mut Setup) {
    choice::<OrderBy>(ui, tr!("reports.bom_setup.order_qty"), ORDER, &[tr!("reports.bom_setup.each"), tr!("reports.bom_setup.packs")], &mut s.order);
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
}

/// The dialog's state.
#[derive(Debug, Clone, PartialEq)]
pub struct BomSetup {
    pub setup: Setup,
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
                fields(ui, &mut self.setup);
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
