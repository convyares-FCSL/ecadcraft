//! Settings ▸ Drawing: what happens as a person draws and what a drawing shows, kept on this computer: whether a symbol placed
//! is joined in line and how far away, whether a cable is asked about, the marks of the connection points, where a tool's
//! card opens, the grid, and the step a simulation is worked out in.

use ecad_engine::simulation::CALCULATED_IN_MS;
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::prim;
use eframe::egui;

use crate::settings::page::{framed, hairline};
use crate::settings::standards_list::{in_range, millimetres_text, typed_millimetres};
use crate::shell::app::App;
use crate::shell::tool_card::Spot;

/// The stable ids of the page's switches and boxes.
pub const JOIN_SWITCH: &str = "ecad.settings.join-in-line";
pub const JOIN_DISTANCE: &str = "ecad.settings.join-in-line.distance";
pub const ASK_CABLE: &str = "ecad.settings.ask-cable";
pub const POINTS: &str = "ecad.settings.points";
pub const CARD_PLACE: &str = "ecad.settings.tool-card";
pub const GRID: &str = "ecad.settings.grid";
pub const GRID_LOOK: &str = "ecad.settings.grid.look";
pub const CALCULATION_STEP: &str = "ecad.settings.calculation-step";

/// The widest the page grows, and the widths of its boxes.
const MAX_W: f32 = 900.0;
const DISTANCE_W: f32 = 120.0;
const PICK_W: f32 = 200.0;

/// A line of the page.
fn line(ui: &mut egui::Ui, name: &str, what: &str, add: impl FnOnce(&mut egui::Ui)) {
    framed(ui, name, what, add);
    ui.add_space(ecad_widgets::tokens::space::S);
    hairline(ui);
}

/// Draw the page.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(MAX_W));
    let name = tr!("settings.appearance.join_in_line");
    line(ui, name, tr!("settings.line.join_in_line.what"), |ui| {
        Toggle::new(&mut t.shell.state.join_in_line, name).author_id(JOIN_SWITCH).show(ui);
    });
    join_distance(t, ui);
    let state = &mut t.shell.state;
    let name = tr!("settings.line.ask_cable");
    line(ui, name, tr!("settings.line.ask_cable.what"), |ui| {
        Toggle::new(&mut state.ask_cable, name).author_id(ASK_CABLE).show(ui);
    });
    let name = tr!("settings.line.points_shown");
    line(ui, name, tr!("settings.line.points_shown.what"), |ui| {
        Toggle::new(&mut state.points_shown, name).author_id(POINTS).show(ui);
    });
    let name = tr!("settings.line.card_place");
    line(ui, name, tr!("settings.line.card_place.what"), |ui| {
        let mut at = Spot::ALL.iter().position(|s| *s == state.tool_card.spot).unwrap_or(0);
        if Select::new(&mut at, &Spot::ALL.map(Spot::label), name).author_id(CARD_PLACE).width(PICK_W).show(ui).changed()
            && let Some(spot) = Spot::ALL.get(at)
        {
            state.tool_card.spot = *spot;
        }
    });
    let name = tr!("settings.line.grid");
    line(ui, name, tr!("settings.line.grid.what"), |ui| {
        ui.horizontal(|ui| {
            Toggle::new(&mut state.grid, name).author_id(GRID).show(ui);
            let mut at = usize::from(state.grid_lines);
            if prim::Segmented::new(&mut at, &[tr!("shell.toggles.dots"), tr!("shell.toggles.lines")]).name(GRID_LOOK).show(ui).clicked.is_some() {
                state.grid_lines = at == 1;
            }
        });
    });
    calculation_step(t, ui);
}

/// The step that a trial on the screen is worked out in.
fn calculation_step(t: &mut App, ui: &mut egui::Ui) {
    let name = tr!("settings.line.calculation_step");
    line(ui, name, tr!("settings.line.calculation_step.what"), |ui| {
        let set = &mut t.shell.state.calculated_in_ms;
        let mut at = CALCULATED_IN_MS.iter().position(|ms| ms == set).unwrap_or(0);
        let names = CALCULATED_IN_MS.map(|ms| format!("{ms} ms"));
        if prim::Segmented::new(&mut at, &names.each_ref().map(String::as_str)).name(CALCULATION_STEP).show(ui).clicked.is_some()
            && let Some(ms) = CALCULATED_IN_MS.get(at)
        {
            *set = *ms;
        }
    });
}

/// How far away a symbol placed looks for points to be joined to: typed in the project's length unit, millimetres with no
/// project open.
fn join_distance(t: &mut App, ui: &mut egui::Ui) {
    let unit = t.read_doc(|d| d.settings().length_unit).unwrap_or_default();
    let range = ecad_electrical::wires::facing::RANGE_MM;
    let read = |typed: &str| typed_millimetres(typed, unit).0.and_then(|mm| in_range(mm, &range));
    let now = millimetres_text(t.shell.state.join_in_line_mm, unit);
    let id = egui::Id::unique(JOIN_DISTANCE);
    let mut text = ui.data(|d| d.get_temp::<String>(id)).filter(|_| ui.memory(|m| m.has_focus(id))).unwrap_or(now);
    let wrong = read(&text).is_none().then(|| {
        tr!("settings.appearance.join_in_line_range", from = millimetres_text(*range.start(), unit), to = millimetres_text(*range.end(), unit))
    });
    let name = tr!("settings.line.up_to");
    let mut changed = false;
    line(ui, name, tr!("settings.line.up_to.what"), |ui| {
        let entry = TextEntry::new(&mut text, name).id(id).author_id(JOIN_DISTANCE).invalid(wrong.as_deref()).width(DISTANCE_W);
        changed = entry.show(ui).changed();
    });
    if changed && let Some(mm) = read(&text) {
        t.shell.state.join_in_line_mm = mm;
    }
    ui.data_mut(|d| d.insert_temp(id, text));
}
