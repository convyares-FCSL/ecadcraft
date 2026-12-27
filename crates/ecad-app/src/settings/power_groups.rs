//! Settings ▸ Panel, power and ratings: the project's diversity groups, loads that are not all on at once. One line per
//! group (its name, how many of its loads are on at once, how many loads it has) and a blank line to add one.
//!
//! An entry writes when it is left with its text changed (Enter, Tab or a click elsewhere): one `powergroup`, one step to
//! undo, so an agent sets the same through the same command. Nothing is kept here but the text being typed.
//!
//! Not here: which group a load is in (its own Properties, under Rating and datasheet).

use std::collections::BTreeMap;

use ecad_electrical::circuits::powergroup_command::{Powergroup, PowergroupParams};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{author_id, icon_button};
use ecad_widgets::tokens::Icon;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::error::AppError;
use crate::shell::app::App;

/// Stable ids (author ids), each followed by the line's place (`.0`).
pub const NAME: &str = "ecad.power_groups.name";
pub const ON: &str = "ecad.power_groups.on";
pub const REMOVE: &str = "ecad.power_groups.remove";
const NAME_W: f32 = 200.0;
const ON_W: f32 = 100.0;

/// What is being typed, by the group's name (empty for the blank line): its name and how many are on at once. And the last
/// refusal.
#[derive(Debug, Default)]
pub struct PowerGroupsView {
    edits: BTreeMap<String, (String, String)>,
    error: Option<String>,
}

impl PowerGroupsView {
    /// The last refusal, shown under the lines.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

/// A group as stored: its name, how many are on at once and how many loads it has.
struct Group {
    name: String,
    on: String,
    loads: usize,
}

fn read(t: &mut App) -> Vec<Group> {
    let Some(p) = t.project.clone() else { return Vec::new() };
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let mut loads: BTreeMap<String, usize> = BTreeMap::new();
        for g in doc.devices().values().filter_map(|d| d.datasheet.power.diversity_group.as_ref()) {
            *loads.entry(g.as_str().to_ascii_lowercase()).or_default() += 1;
        }
        let one = |g: &ecad_model::objects::power::DiversityGroup| Group {
            name: g.name.to_string(),
            on: g.on.shown(),
            loads: loads.get(&g.name.as_str().to_ascii_lowercase()).copied().unwrap_or_default(),
        };
        doc.settings().power.groups.iter().map(one).collect()
    })
    .unwrap_or_default()
}

/// The call that sets group `name` to what was typed: `4` for a count, `70 %` for a share.
fn on_at_once(name: String, text: &str) -> Result<PowergroupParams, AppError> {
    let t = text.trim().replace(',', ".");
    let p = PowergroupParams { name: Some(name), ..PowergroupParams::default() };
    let wrong = || AppError::refused(tr!("heat.not_on_at_once", text = text.trim().to_string()));
    match t.strip_suffix('%') {
        Some(share) => share.trim().parse().map(|f| PowergroupParams { factor: Some(f), ..p }).map_err(|_| wrong()),
        None => t.parse().map(|n| PowergroupParams { on_at_once: Some(n), ..p }).map_err(|_| wrong()),
    }
}

/// What line `was` (none: the blank one) asks for with `name` and `on` typed; nothing while the blank one is half typed.
fn asked(was: Option<&Group>, name: &str, on: &str) -> Option<Result<PowergroupParams, AppError>> {
    let (name, on) = (name.trim(), on.trim());
    match was {
        None if name.is_empty() || on.is_empty() => None,
        None => Some(on_at_once(name.to_string(), on)),
        Some(g) if name != g.name => {
            Some(Ok(PowergroupParams { rename: Some(g.name.clone()), to: Some(name.to_string()), ..PowergroupParams::default() }))
        }
        Some(g) if on != g.on => Some(on_at_once(g.name.clone(), on)),
        Some(_) => None,
    }
}

/// Draw the card.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    if t.project.is_none() {
        return;
    }
    let groups = read(t);
    let on = t.project_open() && !t.header().read_only;
    let view = &mut t.settings.power_groups;
    let s = ecad_widgets::SHELL;
    let small = |text: &str, ink| egui::RichText::new(text).small().color(ecad_widgets::color(ink));
    let mut todo: Option<(String, Result<PowergroupParams, AppError>)> = None;
    crate::settings::card(
        ui,
        tr!("heat.groups"),
        |ui| {
            ui.label(small(tr!("heat.groups_note"), s.text_3));
        },
        |ui| {
            egui::Grid::new("ecad.power_groups").num_columns(4).spacing([space::M, space::S]).show(ui, |ui| {
                for heading in [tr!("reports.panel.group"), tr!("heat.group_on"), tr!("shell.ribbon.loads"), ""] {
                    ui.label(small(heading, s.text_2));
                }
                ui.end_row();
                for (k, g) in groups.iter().map(Some).chain([None]).enumerate() {
                    let (key, stored) = g.map(|g| (g.name.clone(), g.on.clone())).unwrap_or_default();
                    let e = view.edits.entry(key.clone()).or_insert_with(|| (key.clone(), stored.clone()));
                    let hint = if g.is_none() { tr!("heat.add_a_group") } else { "" };
                    let entry = |ui: &mut egui::Ui, text: &mut String, name: &str, hint: &str, id: &str, width: f32| {
                        let r = ui
                            .add_enabled_ui(on, |ui| {
                                TextEntry::new(text, name).placeholder(hint).author_id(&format!("{id}.{k}")).width(width).show(ui)
                            })
                            .inner;
                        r.lost_focus()
                    };
                    let mut left = entry(ui, &mut e.0, tr!("reports.panel.group"), hint, NAME, NAME_W);
                    left |= entry(ui, &mut e.1, tr!("heat.group_on"), tr!("heat.on_how"), ON, ON_W);
                    // Escape left the entry: its text is as stored again.
                    if left && ecad_widgets::keys::take_escape(ui.ctx()) {
                        view.edits.remove(&key);
                    } else if left && let Some(call) = asked(g, &e.0, &e.1) {
                        todo = Some((key.clone(), call));
                    }
                    if let Some(g) = g {
                        ui.label(small(&g.loads.to_string(), s.text));
                        let r = ui.add_enabled_ui(on, |ui| icon_button(ui, Icon::Close, tr!("heat.remove_group"))).inner;
                        author_id(&r, &format!("{REMOVE}.{k}"));
                        if r.clicked() {
                            todo = Some((key, Ok(PowergroupParams { remove: Some(g.name.clone()), ..PowergroupParams::default() })));
                        }
                    }
                    ui.end_row();
                }
            });
            if let Some(why) = &view.error {
                ui.label(small(why, s.error));
            }
            if !on {
                ui.label(egui::RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
            }
        },
    );
    ui.add_space(space::XL);
    let Some((key, call)) = todo else { return };
    let refusal = match call {
        Ok(call) => t.run_typed::<Powergroup>(&call),
        Err(why) => Some(why.to_string()),
    };
    let view = &mut t.settings.power_groups;
    if refusal.is_none() {
        view.edits.remove(&key);
    }
    view.error = refusal;
}
