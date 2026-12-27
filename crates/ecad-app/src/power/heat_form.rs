//! An enclosure's **Heat** in Properties: what is typed of its heat, in one place wherever Properties shows the enclosure
//! (Panels, its layout page, Calculations ▸ Heat), and what comes of it: the temperature inside, what that rests on, and
//! which temperature its panel wires are rated at.
//!
//! What is typed is written with `enclosure`, one step to undo each. A blank value takes the project's, shown faint; with no
//! heat transfer nothing is worked out and nothing is said.
//!
//! **Update map:** [`HeatForm`] is read again after a commit, for the one enclosure shown.

use ecad_electrical::panel::commands::{EnclosureParams, HeaterParams, OtherLoadParams, SideWord, StandWord};
use ecad_electrical::panel::heat::{ClimateDevice, InsideReads, NotCounted};
use ecad_electrical::panel::heat_facts::{self, HeatFacts};
use ecad_model::EnclosureId;
use ecad_model::objects::power::{ClimateFigure, EnclosureHeat, SideFit, Stand};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, author_id};
use ecad_widgets::tokens::Icon;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::error::AppError;
use crate::inspector::widgets as w;
use crate::shell::app::App;
use crate::workspace::detail::{DETAIL_FIELD, FIELD_LINE, FieldOwner, FieldStore, Section, Selected, prop_row, read};

/// The stable ids of an other load's two entries and of what removes it, each followed by its place (`.0`).
const LOAD_WHAT: &str = "ecad.heat.load.what";
const LOAD_WATTS: &str = "ecad.heat.load.watts";
const LOAD_REMOVE: &str = "ecad.heat.load.remove";
/// The width of a load's watts.
const WATTS_W: f32 = 76.0;

const STANDS: [(StandWord, &str); 2] = [(StandWord::Wall, en!("power.detail.wall")), (StandWord::FreeStanding, en!("power.detail.free_standing"))];
const SIDES: [(SideWord, &str); 2] = [(SideWord::Free, en!("heat.free")), (SideWord::Against, en!("heat.against"))];

/// The heat of the enclosure shown.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeatForm {
    pub(crate) id: EnclosureId,
    /// What is typed.
    heat: EnclosureHeat,
    /// What comes of it.
    facts: HeatFacts,
}

/// The form of the enclosure Properties shows, with the project and change count it was read at.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    at: Option<(u64, u64, EnclosureId)>,
    form: Option<HeatForm>,
}

/// The enclosure Properties shows with `key` picked in the list.
fn shown(t: &App, key: Option<Selected>) -> Option<EnclosureId> {
    if t.panels_shown() {
        return t.panels_picked().map(|(e, _)| e);
    }
    if let Some((e, _)) = t.panel_page_enclosure() {
        return Some(e);
    }
    match key? {
        Selected::Enclosure(c) => t.dialogs.reports.as_ref()?.power.cards.get(c).map(|(e, _)| *e),
        _ => None,
    }
}

/// Bring the form of the enclosure shown up to date with the project.
pub(crate) fn sync(t: &mut App, key: Option<Selected>) {
    // The load tree is built with the Checks list: the form waits for its first build.
    let e = shown(t, key).filter(|_| !t.panel.checks.building);
    let Some((e, p)) = e.zip(t.project.clone()) else {
        t.shell.panels.heat = Kept::default();
        return;
    };
    let serial = t.seen.project_serial;
    let kept = &mut t.shell.panels.heat;
    let _ = p.configure(&mut t.cad.session, |p| {
        let at = Some((serial, p.change_count(), e));
        if kept.at != at {
            let form = p.power(|doc, view| {
                let heat = doc.enclosures().get(&e)?.heat.clone().unwrap_or_default();
                Some(HeatForm { id: e, heat, facts: heat_facts::of(doc, view.tree(), e)? })
            });
            *kept = Kept { at, form };
        }
    });
}

/// The Heat section of enclosure `id`, once it is read.
pub(crate) fn section(t: &App, id: EnclosureId) -> Option<Section> {
    let form = t.shell.panels.heat.form.as_ref().filter(|f| f.id == id)?;
    let hint = inside_words(&form.facts).unwrap_or_default();
    Some(Section { title: tr!("shell.workspace.heat"), hint, heat: Some(form.clone()), ..Section::default() })
}

fn number(v: f64) -> String {
    ecad_model::geometry::units::number_text(v, "")
}

fn celsius(v: f64) -> String {
    format!("{} \u{b0}C", number(v))
}

fn watts(v: f64) -> String {
    format!("{} W", number((v * 10.0).round() / 10.0))
}

/// A number typed, with or without its unit, a comma read as a point.
fn typed_number(text: &str, unit: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_suffix(unit).unwrap_or(t).trim();
    t.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// An inside temperature as it is meant: `36.7 °C`, at least that, or that or below.
pub(crate) fn as_read(t: String, reads: InsideReads) -> String {
    match reads {
        InsideReads::Exactly => t,
        InsideReads::AtLeast => tr!("power.list.at_least", value = t),
        InsideReads::OrBelow => tr!("heat.or_below", value = t),
    }
}

/// `36.7 °C`, or at least that where some load's current is not known.
fn inside_words(f: &HeatFacts) -> Option<String> {
    Some(as_read(celsius(f.inside()?), f.budget.inside_reads()))
}

/// What of cooler or heater `c` is counted, as it was typed: `100 m³/h`, `800 W at 35 °C inside, 35 °C ambient`.
pub(crate) fn counted(c: &ClimateDevice) -> Option<String> {
    let figure = |f| c.is.figure(f);
    let per_kelvin = c.per_kelvin.map(|k| match figure(ClimateFigure::Airflow) {
        Some(air) => format!("{} m\u{b3}/h", number(air)),
        None => format!("{} W/K", number(k)),
    });
    let cooling = c
        .cooling
        .zip(figure(ClimateFigure::CoolingAmbient))
        .map(|((power, inside), ambient)| tr!("heat.power_stated_at", power = watts(power), inside = celsius(inside), ambient = celsius(ambient)));
    let all: Vec<String> = per_kelvin.into_iter().chain(cooling).chain(c.heating.map(watts)).collect();
    Some(all.join(", ")).filter(|s| !s.is_empty())
}

/// Why cooler or heater `c` is not counted: `not counted: no airflow typed`.
pub(crate) fn not_counted(c: &ClimateDevice, ambient: f64) -> Option<String> {
    Some(match c.not_counted.as_ref()? {
        NotCounted::NotTyped(figures) => {
            let names: Vec<&str> = figures.iter().map(|f| crate::text::label(f.words())).collect();
            tr!("heat.not_counted_blank", figures = names.join(tr!("devices.place.or")))
        }
        NotCounted::WarmerAmbient(stated) => tr!(
            "heat.not_counted_warmer",
            power = watts(c.is.figure(ClimateFigure::CoolingPower).unwrap_or_default()),
            stated = celsius(*stated),
            ambient = celsius(ambient)
        ),
    })
}

/// The devices of `f` that cool (or, with `cools` off, heat) and are not counted, each with why, after `line`.
fn with_not_counted(line: String, f: &HeatFacts, cools: bool) -> String {
    let left_out = f.budget.climate.iter().filter(|c| c.cools() == cools);
    left_out
        .filter_map(|c| Some(format!("{} {}", f.tag_of(c.device), not_counted(c, f.budget.ambient)?)))
        .fold(line, |line, w| format!("{line}; {w}"))
}

/// What the temperature inside rests on: `36.7 °C, from 226 W and +CAB1's surface; 3 devices have no heat loss typed`. With
/// coolers, it is the temperature with them running, and each is named with what of it is counted.
pub(crate) fn rests_on(f: &HeatFacts) -> Option<String> {
    let b = &f.budget;
    let (inside, heat, tag) = (inside_words(f)?, watts(b.heat_loss), f.tag.clone());
    // Where the temperature is not said to be at least that, the heat it is from is.
    let heat = if b.at_least() && b.or_below() { tr!("power.list.at_least", value = heat) } else { heat };
    let coolers: Vec<String> =
        b.climate.iter().filter(|c| c.cooling_counts()).filter_map(|c| Some(format!("{} ({})", f.tag_of(c.device), counted(c)?))).collect();
    let from = if coolers.is_empty() {
        tr!("heat.from_surface", inside = inside, heat = heat, tag = tag)
    } else {
        tr!("heat.from_surface_and_coolers", inside = inside, heat = heat, tag = tag, coolers = coolers.join(", "))
    };
    let from = with_not_counted(from, f, true);
    let blank = b.no_heat_loss();
    Some(if blank == 0 { from } else { format!("{from}; {}", tr!("heat.n_no_heat_loss", n = blank as u64)) })
}

/// Which of the two temperatures the panel wires are rated at, and why.
pub(crate) fn rated_at(f: &HeatFacts) -> Option<String> {
    let inside = f.inside()?;
    Some(if f.rated_at_worked_out() {
        tr!("heat.rated_at_worked_out", inside = celsius(inside), typed = celsius(f.typed.celsius))
    } else {
        tr!("heat.rated_at_typed", inside = celsius(inside), typed = celsius(f.typed.celsius))
    })
}

impl HeatForm {
    /// A call of `enclosure` on it, with nothing changed yet.
    fn call(&self) -> EnclosureParams {
        EnclosureParams { location: self.facts.tag.clone(), ..EnclosureParams::default() }
    }

    fn loads(&self) -> Vec<OtherLoadParams> {
        let one =
            |l: &ecad_model::objects::power::OtherLoad| OtherLoadParams { what: l.what.as_ref().map(ToString::to_string), heat_loss: l.heat_loss.0 };
        self.heat.other_loads.iter().map(one).collect()
    }

    /// Draw it: what is typed, then what comes of it. Returns the command line a change asks for, or why what was typed is none.
    pub(crate) fn show(&self, ui: &mut egui::Ui, store: &mut FieldStore, writable: bool) -> Option<Result<String, AppError>> {
        let mut asked = ui.add_enabled_ui(writable, |ui| self.typed(ui, store)).inner;
        let text = |ui: &mut egui::Ui, words: String| {
            let ink = ecad_widgets::color(ecad_widgets::SHELL.text);
            ui.add(egui::Label::new(egui::RichText::new(words).size(ui_type::BODY.size).color(ink)).wrap());
        };
        if let Some((ua, _)) = &self.facts.budget.ua {
            prop_row(ui, &read(tr!("power.detail.surface_heat_transfer"), format!("{} W/K", number((ua * 100.0).round() / 100.0))));
        }
        if let Some(need) = self.facts.budget.heater_needed() {
            let line = tr!("heat.heating_needed", need = watts(need), have = watts(self.facts.budget.heating()));
            text(ui, with_not_counted(line, &self.facts, false));
        }
        let Some((rests, rated)) = rests_on(&self.facts).zip(rated_at(&self.facts)) else { return asked.take().map(line) };
        let typed = self.facts.typed;
        let whose = if typed.on_box { tr!("heat.typed_on_box") } else { tr!("heat.of_the_project") };
        prop_row(ui, &read(tr!("releases.compare.panel_temperature"), celsius(typed.celsius)).hint_text(whose));
        text(ui, rests);
        for (c, power, stated) in self.facts.budget.stated_above_limit() {
            let (device, limit) = (self.facts.tag_of(c.device), celsius(self.facts.budget.limit));
            text(ui, tr!("heat.not_in_capacity", device = device, power = watts(power), stated = celsius(stated), limit = limit));
        }
        text(ui, rated);
        // A supply's derating takes the box's as it is typed, also where the worked-out one is above it.
        if typed.on_box && self.facts.inside() != Some(typed.celsius) {
            text(ui, tr!("heat.derated_at_typed", typed = celsius(typed.celsius)));
        }
        asked.take().map(line)
    }

    /// The fields. Returns the call a change asks for.
    fn typed(&self, ui: &mut egui::Ui, store: &mut FieldStore) -> Option<Result<EnclosureParams, AppError>> {
        let b = &self.facts.budget;
        let mut asked = None;
        let i = self.heat.installation;
        let stand = if i.stand == Stand::Wall { StandWord::Wall } else { StandWord::FreeStanding };
        if let Some(to) = pick(ui, tr!("power.detail.mounting"), "installation", &STANDS, stand) {
            asked = Some(Ok(EnclosureParams { installation: Some(to), ..self.call() }));
        }
        let side = |s: SideFit| if s == SideFit::Free { SideWord::Free } else { SideWord::Against };
        if let Some(to) = pick(ui, tr!("panels.views.left"), "left", &SIDES, side(i.left)) {
            asked = Some(Ok(EnclosureParams { left: Some(to), ..self.call() }));
        }
        if let Some(to) = pick(ui, tr!("panels.views.right"), "right", &SIDES, side(i.right)) {
            asked = Some(Ok(EnclosureParams { right: Some(to), ..self.call() }));
        }
        let own = |t: Option<ecad_model::geometry::units::Celsius>| t.map(|t| number(t.0)).unwrap_or_default();
        let owner = FieldOwner::Enclosure(self.id);
        // What the project gives is shown faint: only what is typed for this enclosure is its own.
        if let Some(v) = field(ui, store, owner, ("ambient", tr!("power.detail.ambient_c")), &own(self.heat.ambient), &number(b.ambient)) {
            asked = Some(temperature(&v).map(|t| EnclosureParams { ambient: Some(t), ..self.call() }));
        }
        if let Some(v) = field(ui, store, owner, ("inside_limit", tr!("power.detail.inside_limit_c")), &own(self.heat.inside_limit), &number(b.limit))
        {
            asked = Some(temperature(&v).map(|t| EnclosureParams { inside_limit: Some(t), ..self.call() }));
        }
        if let Some(v) = self.transfer(ui, store) {
            let to = Some(v).filter(|v| !v.is_empty()).map(ecad_electrical::commands::input::TextOrNumber::Text);
            asked = Some(Ok(EnclosureParams { transfer: Some(to), ..self.call() }));
        }
        asked = self.heated(ui, store).or(asked);
        // Between the fields, as the end of so long a section is often below what is in view.
        if let Some(e) = store.refused_in(tr!("shell.workspace.heat")) {
            let ink = ecad_widgets::color(ecad_widgets::SHELL.error);
            ui.add(egui::Label::new(egui::RichText::new(e).size(ui_type::SMALL.size).color(ink)).wrap());
        }
        self.other_loads(ui, store).or(asked)
    }

    /// The heat transfer: a name of the project's table, picked or typed, or W/K for the whole enclosure.
    fn transfer(&self, ui: &mut egui::Ui, store: &mut FieldStore) -> Option<String> {
        let label = tr!("power.detail.heat_transfer");
        let id = format!("{DETAIL_FIELD}.transfer");
        if self.facts.entries.is_empty() {
            let r = field(ui, store, FieldOwner::Enclosure(self.id), ("transfer", label), &self.facts.transfer, "");
            note(ui, tr!("power.detail.transfer_how"));
            return r;
        }
        let e = store.text(FieldOwner::Enclosure(self.id), FIELD_LINE, "transfer", &self.facts.transfer);
        let (r, chevron) = w::row(ui, label, |ui| TextEntry::new(&mut e.1, label).author_id(&id).show_choice(ui, tr!("inspector.fields.choose")));
        let mut to = left(ui, &r).then(|| e.1.trim().to_string()).filter(|v| v != e.0.trim());
        egui::Popup::menu(&chevron).show(|ui| {
            for name in &self.facts.entries {
                if ui.button(name).clicked() {
                    to = Some(name.clone());
                }
            }
        });
        note(ui, tr!("power.detail.transfer_how"));
        to
    }

    /// The coldest around it and the least inside, which belong together: a heated enclosure has both, any other none.
    fn heated(&self, ui: &mut egui::Ui, store: &mut FieldStore) -> Option<Result<EnclosureParams, AppError>> {
        let own = self.heat.heater;
        let text = |t: Option<f64>| t.map(number).unwrap_or_default();
        let owner = FieldOwner::Enclosure(self.id);
        let (ambient, inside) = (text(own.map(|h| h.min_ambient.0)), text(own.map(|h| h.min_inside.0)));
        let a = field(ui, store, owner, ("min_ambient", tr!("heat.min_ambient")), &ambient, "");
        let i = field(ui, store, owner, ("min_inside", tr!("heat.min_inside")), &inside, "");
        let changed = a.is_some() || i.is_some();
        let a = store.text(owner, FIELD_LINE, "min_ambient", &ambient).1.trim().to_string();
        let i = store.text(owner, FIELD_LINE, "min_inside", &inside).1.trim().to_string();
        note(ui, if a.is_empty() == i.is_empty() { tr!("heat.min_how") } else { tr!("heat.min_both") });
        if !changed {
            return None;
        }
        match (a.is_empty(), i.is_empty()) {
            (false, false) => Some(temperature(&a).and_then(|a| Ok(a.zip(temperature(&i)?))).map(|both| {
                let need = both.map(|(min_ambient, min_inside)| HeaterParams { min_ambient, min_inside });
                EnclosureParams { heater: Some(need), ..self.call() }
            })),
            // One cleared of a heated enclosure: it is heated no more. One typed of two waits for the other.
            _ => own.map(|_| Ok(EnclosureParams { heater: Some(None), ..self.call() })),
        }
    }

    /// The other loads, a line each, and a blank line to add one.
    fn other_loads(&self, ui: &mut egui::Ui, store: &mut FieldStore) -> Option<Result<EnclosureParams, AppError>> {
        ui.add_space(space::XS);
        let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
        ui.label(egui::RichText::new(tr!("heat.other_loads")).size(ui_type::BODY.size).color(ink)).on_hover_text(tr!("heat.other_loads_how"));
        let loads = self.loads();
        let owner = FieldOwner::Enclosure(self.id);
        let set = |loads: Vec<OtherLoadParams>| Ok(EnclosureParams { other_loads: Some(Some(loads)), ..self.call() });
        let mut asked = None;
        for k in 0..=loads.len() {
            let load = loads.get(k);
            let line = u8::try_from(k).unwrap_or(u8::MAX);
            let what = load.and_then(|l| l.what.clone()).unwrap_or_default();
            let given = load.map(|l| number(l.heat_loss)).unwrap_or_default();
            let mut done = false;
            let mut remove = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                let button = ecad_widgets::tokens::size::CONTROL;
                let room = ui.available_width() - WATTS_W - button - 2.0 * space::XS;
                let hint = if load.is_none() { tr!("heat.add_a_load") } else { "" };
                let e = store.text(owner, line, "load_what", &what);
                let r = TextEntry::new(&mut e.1, tr!("heat.what_it_is"))
                    .placeholder(hint)
                    .author_id(&format!("{LOAD_WHAT}.{k}"))
                    .width(room.max(WATTS_W))
                    .show(ui);
                done |= left(ui, &r) && e.1.trim() != e.0.trim();
                let e = store.text(owner, line, "load_watts", &given);
                let r =
                    TextEntry::new(&mut e.1, tr!("power.heat_loss_w")).number("W").author_id(&format!("{LOAD_WATTS}.{k}")).width(WATTS_W).show(ui);
                done |= left(ui, &r) && e.1.trim() != e.0.trim();
                if load.is_some() {
                    let r = prim::icon_button(ui, Icon::Close, tr!("heat.remove_load"));
                    author_id(&r, &format!("{LOAD_REMOVE}.{k}"));
                    remove = r.clicked();
                }
            });
            if !(done || remove) {
                continue;
            }
            let what = store.text(owner, line, "load_what", &what).1.trim().to_string();
            let typed = store.text(owner, line, "load_watts", &given).1.trim().to_string();
            let mut to = loads.clone();
            if remove || (typed.is_empty() && load.is_some()) {
                to.remove(k);
                asked = Some(set(to));
            } else if !typed.is_empty() {
                asked = Some(match typed_number(&typed, "W") {
                    Some(heat_loss) => {
                        let l = OtherLoadParams { what: Some(what).filter(|w| !w.is_empty()), heat_loss };
                        match to.get_mut(k) {
                            Some(at) => *at = l,
                            None => to.push(l),
                        }
                        set(to)
                    }
                    None => Err(AppError::refused(tr!("heat.not_watts", text = typed))),
                });
            }
        }
        asked
    }
}

/// The command line of a call.
fn line(call: Result<EnclosureParams, AppError>) -> Result<String, AppError> {
    ecad_engine::commands::line::<ecad_electrical::panel::commands::EnclosureCmd>(&call?).map_err(AppError::from)
}

/// A temperature typed; blank is none of its own.
fn temperature(text: &str) -> Result<Option<f64>, AppError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    typed_number(text, "\u{b0}C").map(Some).ok_or_else(|| AppError::refused(tr!("heat.not_a_temperature", text = text.trim().to_string())))
}

/// Whether entry `r` was left, or Enter pressed in it.
fn left(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
}

/// One of a few, written as soon as it is picked: what it was changed to.
fn pick<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, key: &str, of: &[(T, &'static str)], now: T) -> Option<T> {
    let names: Vec<&str> = of.iter().map(|(_, english)| crate::text::label(english)).collect();
    let mut k = of.iter().position(|(v, _)| *v == now).unwrap_or(usize::MAX);
    w::row(ui, label, |ui| Select::new(&mut k, &names, label).author_id(&format!("{DETAIL_FIELD}.{key}")).show(ui));
    of.get(k).map(|(v, _)| *v).filter(|v| *v != now)
}

/// A typed value, `faint` what holds while it is blank: the text it was left with, when that is another.
fn field(
    ui: &mut egui::Ui, store: &mut FieldStore, owner: FieldOwner, (key, label): (&'static str, &str), value: &str, faint: &str,
) -> Option<String> {
    let e = store.text(owner, FIELD_LINE, key, value);
    let r = w::row(ui, label, |ui| TextEntry::new(&mut e.1, label).placeholder(faint).author_id(&format!("{DETAIL_FIELD}.{key}")).show(ui));
    (left(ui, &r) && e.1.trim() != e.0.trim()).then(|| e.1.trim().to_string())
}

fn note(ui: &mut egui::Ui, words: &str) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_3);
    ui.add(egui::Label::new(egui::RichText::new(words).size(ui_type::SMALL.size).color(ink)).wrap());
}
