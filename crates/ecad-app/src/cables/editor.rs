//! The selected cable's editable Details pane on Project ▸
//! Cables: Identity, Part and Ends edited in place with `ecad_widgets` components, where it is drawn
//! (Go to links, or **Assign in the drawing…**), and's footer (**Change cable type…**,
//! **Add a core**, **Remove**). Each box commits on Enter or focus loss as one `cableedit`; Esc
//! restores; a refusal shows the box invalid with the words under it, and nothing is written.
//!
//! **Update map.** The copy ([`struct@Copy`]) is read with the cable copy's colours, when the selection
//! or the project's change count changed ([`crate::cables::list::CablesView::sync_colours`]); never per
//! frame.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_electrical::cables::commands::cables::{Cableedit, CableeditParams, Cablenew, CablenewParams, Cableremove, CableremoveParams};
use ecad_electrical::cables::commands::core_edit::{Coreedit, CoreeditParams, Grouping};
use ecad_electrical::cables::{self, CableField, Side, Source};
use ecad_electrical::commands::input::{Bounded, TextOrNumber};
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::styles::commands::custom::Customtype;
use ecad_electrical::styles::custom::On;
use ecad_model::naming::words::Word;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::styles::cable::Shield;
use ecad_model::{CableId, Document, PageId};
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::panel;
use ecad_widgets::prim::Tone;
use eframe::egui;

use crate::cables::manager::ASSIGN_IN_DRAWING;
use crate::settings::custom_type::{self, Values};

/// The shield segments, in [`Shield::ALL`] order.
pub const SHIELDS: [&str; 4] = ["None", "Overall", "Pairs", "Both"];
pub const REMOVE: &str = "Remove";
/// Where it is drawn, when it is not.
pub(crate) const NOT_DRAWN_YET: &str = "Not drawn yet";
/// The read-only footer's reason.
pub const READ_ONLY: &str = "This project cannot be changed here (a release, or writes off).";

/// What the editor shows for the selected cable, read from the document when the selection or the
/// project changed (never per frame).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Copy {
    /// How it is supplied when it says so itself, and how as its cable type says.
    pub(crate) supplied: (Option<ecad_model::objects::styles::cable::Supplied>, ecad_model::objects::styles::cable::Supplied),
    /// Whether the BOM lists it, and whether it does with no tick of its own.
    pub(crate) on_bom: (bool, bool),
    pub cable: Option<CableId>,
    pub tag: String,
    pub drawn: bool,
    /// Each text field's value and hint (`set here`, `from type`, `from notation`, `inherited`).
    pub values: BTreeMap<CableField, (String, &'static str)>,
    /// The cable types (ID text, name); the Select's first item is `None`.
    pub types: Vec<(String, String)>,
    pub type_index: usize,
    /// The values typed for this cable alone, when its type is **Custom**.
    pub custom: Option<Values>,
    /// The project's locations and functions in tree order, and the full designation each end is planned at (empty: none).
    pub locations: Vec<designations::Entry>,
    pub functions: Vec<designations::Entry>,
    pub plans: BTreeMap<CableField, String>,
    /// The gland types (ID text, name); each end's Select has them after *chosen by rule* and *no gland*.
    pub gland_types: Vec<(String, String)>,
    /// Each end's gland, From then To.
    pub glands: [GlandCopy; 2],
    pub shield: usize,
    pub shield_hint: &'static str,
    /// `4 · 3 assigned`.
    pub cores_line: String,
    /// The offer **Add a core** writes.
    pub next_offer: String,
    /// The pages it is drawn on (`2/D1`).
    pub pages: Vec<(PageId, String)>,
    /// Each slash with the cores it shows (`2/D1: 1, 2`), and each page with none.
    pub drawn_at: Vec<(PageId, String)>,
    /// Each end drawn away from that end's plan: `planned +FIELD`.
    pub off_plan: [Option<String>; 2],
    /// `=PUMP +CAB1 → =PUMP +FIELD`, the planned ends.
    pub runs: String,
    /// The fields the project renamed (Settings ▸ Checks): the rows are labelled by those names.
    pub names: crate::reports::report::Names,
}

/// The gland at one end as the editor shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlandCopy {
    /// The Select's item: 0 chosen by rule, 1 no gland, then the gland types and **Custom**.
    pub index: usize,
    /// The values typed for this gland alone, when it is **Custom**.
    pub custom: Option<Values>,
    /// Item 0's words: the gland the rule gives (`Chosen by rule: M20`).
    pub by_rule: String,
    /// Why the rule gives none.
    pub why_none: Option<String>,
    /// Why the gland picked does not suit the cable, as Checks says it.
    pub unsuited: Vec<String>,
    pub shield_inside: bool,
    /// Which of the cable's shields are earthed here; `None` while nobody said.
    pub shield_earthed: Option<Shield>,
    /// The words picked from for it, for the shields the cable has; empty with no shield.
    pub earth_choices: Vec<Shield>,
    /// The cable has a shield a gland could connect, so the tick means something.
    pub shielded: bool,
}

/// Read the gland at `side` of cable `k`, `types` being the gland types.
fn gland_copy(doc: &Document, k: CableId, side: Side, types: &[(String, String)]) -> GlandCopy {
    use ecad_electrical::cables::glands::{self, AtEnd};
    let at = glands::at(doc, k, side);
    let custom = custom_type::read(doc, On::Gland(k, side));
    let by_rule = match &at {
        Some(AtEnd::Chosen(id)) => tr!("cables.editor.gland_by_rule_g", g = glands::name(doc, id)),
        _ => tr!("cables.editor.gland_by_rule").to_string(),
    };
    let index = match &at {
        Some(AtEnd::None) => 1,
        Some(AtEnd::Picked(_)) if custom.is_some() => types.len() + 2,
        Some(AtEnd::Picked(id)) => types.iter().position(|(t, _)| *t == id.text()).map_or(0, |i| i + 2),
        _ => 0,
    };
    let why_none = match &at {
        Some(AtEnd::NotChosen(why)) => why.said().map(|why| tr!("cables.editor.no_gland_chosen_why", why = crate::text::said(&why))),
        _ => None,
    };
    let plan = doc.cables().get(&k).map(|c| side.plan(&c.ends));
    let inside = plan.is_some_and(|e| e.shield_inside);
    let has = cables::shield(doc, k).map_or(Shield::None, |(s, _)| s);
    GlandCopy {
        index,
        custom,
        by_rule,
        why_none,
        unsuited: glands::unsuited(doc, k, side).iter().map(crate::text::said).collect(),
        shield_inside: inside,
        shield_earthed: plan.and_then(|e| e.shield_earthed),
        earth_choices: match has {
            Shield::None => Vec::new(),
            Shield::Overall => vec![Shield::Overall, Shield::None],
            Shield::Pairs => vec![Shield::Pairs, Shield::None],
            Shield::OverallAndPairs => vec![Shield::OverallAndPairs, Shield::Overall, Shield::Pairs, Shield::None],
        },
        shielded: glands::overall_shield(doc, k),
    }
}

/// The hint on a part field the cable takes from its cable type.
pub const INHERITED: &str = "inherited";

/// Read cable `k`'s editor copy.
pub fn copy(doc: &Document, k: CableId) -> Copy {
    let mut c = Copy { cable: Some(k), tag: ecad_electrical::cables::cable_title(doc, k), drawn: cables::is_drawn(doc, k), ..Copy::default() };
    c.values.insert(CableField::Tag, (c.tag.clone(), ""));
    c.names = ecad_electrical::required_fields::renamed(doc);
    if let Some((v, s)) = cables::cores_shown(doc, k) {
        c.values.insert(CableField::Cores, (v, s.hint()));
    }
    // A part field from the cable type is inherited (PartLine::over), as a strip's part from the project's.
    for f in [
        CableField::Manufacturer,
        CableField::ManufacturerPartNo,
        CableField::Description,
        CableField::Supplier,
        CableField::SupplierPartNo,
        CableField::PackSize,
        CableField::Datasheet,
        CableField::Link,
    ] {
        if let Some((v, s)) = cables::part_value(doc, k, f) {
            c.values.insert(f, (v, if s == Source::Type { INHERITED } else { s.hint() }));
        }
    }
    // Its own description is over the type's, as the lists have it.
    if let Some(own) = doc.cables().get(&k).and_then(ecad_model::Cable::description) {
        c.values.insert(CableField::Description, (own.to_string(), Source::Here.hint()));
    }
    c.supplied = (doc.cables().get(&k).and_then(|x| x.supplied), cables::supplied_by_type(doc, k));
    c.on_bom = ecad_electrical::reports::supply::cable_on_bom(doc, k);
    if let Some(v) = cables::read(doc, k, CableField::Length) {
        c.values.insert(CableField::Length, (v.trim().trim_end_matches('m').trim().to_string(), ""));
    }
    c.gland_types =
        ecad_model::registry::styles::rows(doc, &ecad_electrical::styles::gland::CATALOGUE).into_iter().map(|r| (r.id.text(), r.name)).collect();
    c.glands = Side::BOTH.map(|side| gland_copy(doc, k, side, &c.gland_types));
    let catalogue = &ecad_electrical::styles::cable::CATALOGUE;
    c.types = ecad_model::registry::styles::rows(doc, catalogue).into_iter().map(|r| (r.id.text(), r.name)).collect();
    let own_type = ecad_electrical::styles::cable::of(doc, k).map(|id| id.text());
    c.type_index = own_type.and_then(|t| c.types.iter().position(|(id, _)| *id == t)).map_or(0, |i| i + 1);
    c.custom = custom_type::read(doc, On::Cable(k));
    if c.custom.is_some() {
        c.type_index = c.types.len() + 1;
    }
    c.locations = designations::entries(doc, Aspect::Location);
    c.functions = designations::entries(doc, Aspect::Function);
    for side in Side::BOTH {
        for (aspect, field) in [(Aspect::Location, CableField::EndLocation(side)), (Aspect::Function, CableField::EndFunction(side))] {
            c.plans.insert(field, cables::planned(doc, k, side, aspect).unwrap_or_default());
        }
    }
    let (sh, src) = cables::shield(doc, k).unwrap_or((Shield::None, Source::Here));
    c.shield = Shield::ALL.iter().position(|s| *s == sh).unwrap_or(0);
    c.shield_hint = match (cables::read(doc, k, CableField::Shield).is_some(), src) {
        (true, _) => Source::Here.hint(),
        (false, Source::Type) => Source::Type.hint(),
        _ => "",
    };
    let members = doc.cables().get(&k).map_or(0, |x| x.cores.len());
    c.cores_line = match ecad_electrical::cables::cores::cable_cores(doc, k).and_then(|n| n.offer) {
        Some(o) => tr!("cables.editor.count_members_assigned", count = o.len().to_string(), members = members.to_string()),
        None => tr!("cables.editor.members_assigned", members = members.to_string()),
    };
    c.next_offer = ecad_electrical::cables::commands::cables::next_offer(doc, k);
    c.pages = cables::drawn_pages(doc, k);
    c.drawn_at = cables::drawn_at(doc, k);
    for o in cables::off_plan(doc, k) {
        if let Some(slot) = c.off_plan.get_mut(usize::from(o.side == Side::To)) {
            *slot = cables::plan_words(doc, k, o.side).map(|p| tr!("cables.editor.planned_p", p = p.to_string()));
        }
    }
    let plan = |s: Side| cables::plan_words(doc, k, s).unwrap_or_else(|| crate::reports::report::DASH.to_string());
    c.runs = format!("{} \u{2192} {}", plan(Side::From), plan(Side::To));
    c
}

/// The editor's state: the copy, the boxes' text being typed, a refusal to show.
#[derive(Debug, Default)]
pub struct Editor {
    pub copy: Copy,
    pub bufs: BTreeMap<CableField, String>,
    /// The last edit refused, under its row.
    pub error: Option<(CableField, String)>,
    /// A drawn cable's Remove refused: the words and its pages (each a Go to).
    pub refused: Option<(String, Vec<(PageId, String)>)>,
    /// Put focus in the Tag box (after Add cable).
    pub focus_tag: bool,
    /// The name being typed for a new cable type (after **New type…**, or a name no type has typed in the Cables table).
    pub new_type: Option<String>,
    /// The types of cable of the libraries that are on, without a manufacturer: those with one are picked by their number.
    pub(crate) library_types: std::sync::Arc<Vec<crate::library::types::LibraryType>>,
    /// What is being typed under each **Custom**: the cable's type, then its two glands, From first.
    pub custom: [custom_type::State; 3],
}

impl Editor {
    /// Take a new copy: the boxes show its values again; a refusal about another cable is dropped.
    pub(crate) fn set_copy(&mut self, c: Copy) {
        if c.cable != self.copy.cable {
            self.error = None;
            self.refused = None;
            self.new_type = None;
            self.custom = Default::default();
        } else if c != self.copy {
            // The cable changed since: an older refusal no longer applies.
            self.error = None;
            self.custom.iter_mut().for_each(|s| s.error = None);
        }
        self.bufs = c.values.iter().map(|(f, (v, _))| (*f, v.clone())).collect();
        self.copy = c;
    }

    pub(crate) fn value(&self, f: CableField) -> (String, &'static str) {
        self.copy.values.get(&f).map_or((String::new(), ""), |(v, h)| (v.clone(), *h))
    }
}

/// What the editor asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// `cableedit {cable, set}`, and the field it changes (for its error).
    Edit(CableField, Box<CablenewParams>),
    /// Change the values of its own type or gland (**Custom**).
    Custom(On, custom_type::Change),
    Remove,
    Assign,
    Go(PageId),
    /// Take this type of cable from a library.
    Take(crate::library::types::TypeRef),
    /// Open Settings ▸ Standard on the cable types, where a cable type is made.
    CableTypes,
}

impl Ask {
    /// `cableedit` with the fields `set`, changing `field`.
    pub fn edit(field: CableField, set: CablenewParams) -> Ask {
        Ask::Edit(field, Box::new(set))
    }
}

impl Editor {
    /// The ask that adds the next core the cable offers.
    pub(crate) fn add_core(&self) -> Ask {
        Ask::edit(
            CableField::Cores,
            CablenewParams { cores: Some(Some(TextOrNumber::Text(self.copy.next_offer.clone()))), ..CablenewParams::default() },
        )
    }
}

/// One text box row named `label` for a screen reader, with `name` as its stable id (its author id);
/// commits on Enter or focus loss, Esc restores.
pub fn entry(ui: &mut egui::Ui, ed: &mut Editor, field: CableField, label: &str, name: &str, writable: bool, out: &mut Vec<Ask>) {
    let (value, hint) = ed.value(field);
    let error = ed.error.as_ref().filter(|(f, _)| *f == field).map(|(_, m)| m.clone());
    let focus = ed.focus_tag && field == CableField::Tag;
    let buf = ed.bufs.entry(field).or_insert_with(|| value.clone());
    control::row(ui, label, |ui| {
        let mut te =
            TextEntry::new(buf, label).author_id(name).hint(crate::text::label(hint)).read_only(!writable).invalid(error.as_ref().map(|_| ""));
        if field == CableField::Tag {
            te = te.bold(true);
        }
        if field == CableField::Length {
            te = te.number("m");
        }
        let r = te.show(ui);
        if focus {
            r.request_focus();
        }
        if r.lost_focus() {
            if crate::shell::keys::escape_pressed(ui.ctx()) {
                *buf = value.clone();
            } else if buf.trim() != value.trim() {
                out.push(Ask::edit(field, CablenewParams::one(field, buf)));
            }
        }
    });
    if focus {
        ed.focus_tag = false;
    }
    if let Some(m) = error {
        crate::inspector::fields::refusal(ui, &m);
    }
}

/// A planned function or location row: the project's list, named `label`, its stable id `name`; its first row plans none.
fn plan(ui: &mut egui::Ui, ed: &Editor, field: CableField, label: &str, name: &str, writable: bool, out: &mut Vec<Ask>) {
    let (aspect, list) = match field {
        CableField::EndLocation(_) => (Aspect::Location, &ed.copy.locations),
        _ => (Aspect::Function, &ed.copy.functions),
    };
    let now = ed.copy.plans.get(&field).map_or("", String::as_str);
    let shown = if now.is_empty() { crate::reports::report::DASH } else { now };
    let picked = control::row(ui, label, |ui| {
        let pick = |ui: &mut egui::Ui| {
            crate::inspector::fields::tree_select(
                ui,
                aspect,
                list,
                now,
                crate::inspector::fields::TreeBox { shown, label, name, none: Some(crate::reports::report::DASH), add: true, open: false },
            )
        };
        ui.add_enabled_ui(writable, pick).inner.value
    });
    if let Some(code) = picked.filter(|c| c != now) {
        out.push(Ask::edit(field, CablenewParams::one(field, &code)));
    }
}

/// One end's gland: a Select of *chosen by rule*, *no gland* and the gland types, what is wrong with it, and the
/// **Shield connected inside** tick when the cable has a shield to connect.
fn gland(ui: &mut egui::Ui, ed: &mut Editor, side: Side, label: &str, writable: bool, out: &mut Vec<Ask>) {
    let (name, tick, note) = match side {
        Side::From => {
            ("ecad.project.detail.cable.gland.from", "ecad.project.detail.cable.shield_inside.from", "ecad.project.detail.cable.gland.from.note")
        }
        Side::To => ("ecad.project.detail.cable.gland.to", "ecad.project.detail.cable.shield_inside.to", "ecad.project.detail.cable.gland.to.note"),
    };
    let field = CableField::Gland(side);
    let Some(g) = ed.copy.glands.get(usize::from(side == Side::To)) else { return };
    let own = custom_type::item();
    let mut opts: Vec<&str> = vec![&g.by_rule, tr!("cables.editor.no_gland")];
    opts.extend(ed.copy.gland_types.iter().map(|(_, n)| n.as_str()));
    opts.push(crate::text::label(&own.1));
    let mut at = g.index;
    control::row(ui, label, |ui| Select::new(&mut at, &opts, label).author_id(name).read_only(!writable).show(ui));
    if at != g.index {
        let value = match at {
            0 => String::new(),
            1 => ecad_model::document::doc::cable::NO_GLAND.to_string(),
            i => i.checked_sub(2).and_then(|i| ed.copy.gland_types.get(i)).map_or(own.0, |(id, _)| id.clone()),
        };
        out.push(Ask::edit(field, CablenewParams::one(field, &value)));
    } else if let Some(values) = &g.custom
        && let Some(state) = ed.custom.get_mut(custom_state(values.on()))
    {
        out.extend(custom_type::show(ui, name, values, state, writable).map(|(on, c)| Ask::Custom(on, c)));
    }
    // Item 1 is no gland: no shield to join there.
    if (g.shielded && g.index != 1) || g.shield_inside {
        let mut on = g.shield_inside;
        let words = tr!("cables.editor.shield_connected_inside");
        control::row(ui, "", |ui| {
            let r = control::switch_row(ui, &mut on, words, writable);
            ecad_widgets::prim::author_id(&r, tick);
        });
        if on != g.shield_inside {
            let field = CableField::ShieldInside(side);
            out.push(Ask::edit(field, CablenewParams::one(field, ecad_model::naming::words::flag_word(on))));
        }
    }
    // Which shield is earthed here: said by a person, nothing while it is not known.
    if !g.earth_choices.is_empty() || g.shield_earthed.is_some() {
        let mut choices = g.earth_choices.clone();
        choices.extend(g.shield_earthed.filter(|s| !g.earth_choices.contains(s)));
        let words = |s: &Shield| match (s, g.earth_choices.len()) {
            (Shield::None, _) => tr!("cables.editor.not_earthed"),
            (Shield::Overall | Shield::Pairs, 2) => tr!("cables.editor.earthed"),
            (Shield::Overall, _) => tr!("cables.editor.overall_earthed"),
            (Shield::Pairs, _) => tr!("cables.editor.pairs_earthed"),
            (Shield::OverallAndPairs, _) => tr!("cables.editor.all_earthed"),
        };
        let opts: Vec<&str> = std::iter::once(tr!("cables.editor.earth_not_said")).chain(choices.iter().map(words)).collect();
        let now = g.shield_earthed.and_then(|s| choices.iter().position(|c| *c == s)).map_or(0, |i| i + 1);
        let mut at = now;
        let head = tr!("cables.editor.shield_earth");
        let id = match side {
            Side::From => "ecad.project.detail.cable.shield_earthed.from",
            Side::To => "ecad.project.detail.cable.shield_earthed.to",
        };
        control::row(ui, head, |ui| Select::new(&mut at, &opts, head).author_id(id).read_only(!writable).show(ui));
        if at != now {
            let field = CableField::ShieldEarthed(side);
            let word = at.checked_sub(1).and_then(|i| choices.get(i)).map_or("", |s| ecad_model::Word::word(*s));
            out.push(Ask::edit(field, CablenewParams::one(field, word)));
        }
    }
    // Whole sentences, wrapped: what to change is at their end.
    let s = ecad_widgets::SHELL;
    for (words, ink) in g.why_none.iter().map(|w| (w, s.text_2)).chain(g.unsuited.iter().map(|w| (w, s.warning))) {
        let text = egui::RichText::new(words).size(ecad_widgets::tokens::ui_type::SMALL.size).color(ecad_widgets::color(ink));
        let r = ui.add(egui::Label::new(text).wrap());
        ecad_widgets::prim::author_id(&r, note);
    }
    if let Some((_, m)) =
        ed.error.as_ref().filter(|(f, _)| *f == field || *f == CableField::ShieldInside(side) || *f == CableField::ShieldEarthed(side))
    {
        panel::status_pill(ui, Tone::Error, m, m);
    }
}

/// Where the typing of `on`'s own values is kept in [`Editor::custom`].
fn custom_state(on: On) -> usize {
    match on {
        On::Cable(_) | On::Wire(_) => 0,
        On::Gland(_, Side::From) => 1,
        On::Gland(_, Side::To) => 2,
    }
}

fn nonempty(s: &str) -> String {
    if s.trim().is_empty() || s == "?" { crate::reports::report::DASH.into() } else { s.to_string() }
}

/// The `set` choosing cable type item `i` of the Select (`0`: none, which clears it; after the types, **Custom**).
fn type_value(c: &Copy, i: usize) -> CablenewParams {
    let id = i.checked_sub(1).map(|j| c.types.get(j).map_or_else(|| custom_type::item().0, |(id, _)| id.clone())).map(TextOrNumber::Text);
    CablenewParams { cable_type: Some(id), ..CablenewParams::default() }
}

/// The cable's own sections in Properties: Identity, then `middle` (the panel's Parts (BOM) and Rating),
/// then Ends and where it is drawn. `ends` are its drawn ends (`+CAB1 -X01`). Returns what was asked for; the caller runs it.
pub fn show(
    ui: &mut egui::Ui, ed: &mut Editor, ends: [String; 2], writable: bool, rule: &dyn Fn(&mut egui::Ui), middle: &mut dyn FnMut(&mut egui::Ui),
) -> Vec<Ask> {
    let mut out = Vec::new();
    // Identity: its tag, the cable type it is (which gives its cores), how long, how it is shielded.
    panel::section_header(ui, true, tr!("cables.editor.identity"), tr!("cables.editor.set_here"));
    entry(ui, ed, CableField::Tag, tr!("cables.editor.tag"), "ecad.project.detail.cable.tag", writable, &mut out);
    // None, the project's cable types, Custom (its boxes are below), New type… (a name box below makes and picks it), then the types of the
    // libraries that the project does not have.
    let of_library: Vec<_> = ed.library_types.iter().filter(|t| !ed.copy.types.iter().any(|(_, n)| *n == t.name)).cloned().collect();
    let names: Vec<String> = std::iter::once(tr!("cables.editor.none").to_string())
        .chain(ed.copy.types.iter().map(|(_, n)| n.clone()))
        .chain(std::iter::once(crate::text::label(&custom_type::item().1).to_string()))
        .chain(std::iter::once(tr!("cables.editor.new_type").to_string()))
        .chain(of_library.iter().map(|t| tr!("library.types.of_library", name = t.name.clone(), library = t.from.clone()).to_string()))
        .collect();
    let new_item = ed.copy.types.len() + 2;
    let opts: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut ti = if ed.new_type.is_some() { new_item } else { ed.copy.type_index };
    let names = ed.copy.names.clone();
    let named = |f: FieldId, own: &'static str| crate::reports::report::field_label(&names, f, own).to_string();
    let type_label = named(FieldId::CableType, tr!("cables.editor.cable_type"));
    control::row(ui, &type_label, |ui| {
        Select::new(&mut ti, &opts, &type_label).author_id("ecad.project.detail.cable.cable_type").read_only(!writable).show(ui)
    });
    // No cable type in the project yet: say where they are kept.
    if ed.copy.types.is_empty() && control::link(ui, tr!("cables.editor.make_a_cable_type")).clicked() {
        out.push(Ask::CableTypes);
    }
    if ti == new_item {
        let buf = ed.new_type.get_or_insert_with(String::new);
        let mut done = None;
        control::row(ui, tr!("cables.editor.new_type_name"), |ui| {
            let label = tr!("cables.editor.new_type_name");
            let r = TextEntry::new(buf, label).author_id("ecad.project.detail.cable.new_type").hint("H07RN-F 4G1.5").show(ui);
            if r.lost_focus() {
                // Only Enter makes it: a click elsewhere leaves the cable as it was.
                done = Some(ui.input(|i| i.key_pressed(egui::Key::Enter)) && !buf.trim().is_empty());
            } else if !r.has_focus() {
                r.request_focus();
            }
        });
        let how = tr!("cables.editor.enter_makes_the_type");
        ecad_widgets::live::announce_new(ui.ctx(), "ecad.cables.new_type", how);
        ecad_widgets::prim::note(ui, how, ecad_widgets::prim::Tone::Neutral);
        match done {
            Some(true) => {
                let name = ed.new_type.take().unwrap_or_default();
                out.push(Ask::edit(CableField::CableType, CablenewParams::one(CableField::CableType, name.trim())));
            }
            Some(false) => ed.new_type = None,
            None => {}
        }
    } else {
        ed.new_type = None;
        if let Some(t) = ti.checked_sub(new_item + 1).and_then(|n| of_library.get(n)) {
            out.push(Ask::Take(t.of.clone()));
        } else if ti != ed.copy.type_index {
            out.push(Ask::edit(CableField::CableType, type_value(&ed.copy, ti)));
        } else if let (Some(values), [state, ..]) = (&ed.copy.custom, &mut ed.custom) {
            let id = "ecad.project.detail.cable.cable_type";
            out.extend(custom_type::show(ui, id, values, state, writable).map(|(on, c)| Ask::Custom(on, c)));
        }
    }
    if let Some((CableField::CableType, why)) = &ed.error {
        ecad_widgets::prim::note(ui, why, ecad_widgets::prim::Tone::Error);
    }
    // Its cores as typed (`7G1.5`, `4x2x0.25`, `BN, BK`), else its type's, shown with where they come from.
    entry(ui, ed, CableField::Cores, &named(FieldId::CableCores, tr!("cables.editor.cores")), "ecad.project.detail.cable.cores", writable, &mut out);
    entry(
        ui,
        ed,
        CableField::Length,
        &named(FieldId::CableLength, tr!("cables.editor.length")),
        "ecad.project.detail.cable.length",
        writable,
        &mut out,
    );
    // A selector, not a row of four choices: it fits the panel at any width.
    let mut sh = ed.copy.shield;
    let shields: Vec<&str> = SHIELDS.iter().map(|w| crate::text::label(w)).collect();
    let shield_label = named(FieldId::CableShield, tr!("cables.editor.shield"));
    control::row(ui, &shield_label, |ui| {
        Select::new(&mut sh, &shields, &shield_label)
            .author_id("ecad.project.detail.cable.shield")
            .hint(crate::text::label(ed.copy.shield_hint))
            .read_only(!writable)
            .show(ui)
    });
    if sh != ed.copy.shield
        && let Some(w) = Shield::ALL.get(sh)
    {
        out.push(Ask::edit(CableField::Shield, CablenewParams { shield: Some(Some(*w)), ..CablenewParams::default() }));
    }
    rule(ui);
    // Parts (BOM) and Rating, the panel's own sections.
    middle(ui);
    // Ends: each end's drawn end, then its planned function and location.
    panel::section_header(ui, true, tr!("cables.editor.ends"), tr!("cables.editor.planned_and_drawn"));
    for (i, side) in Side::BOTH.into_iter().enumerate() {
        let (label, name, f, l) = match side {
            Side::From => (
                tr!("cables.list.from"),
                "ecad.project.detail.cable.end.from",
                "ecad.project.detail.cable.end.from.function",
                "ecad.project.detail.cable.end.from.location",
            ),
            Side::To => (
                tr!("cables.list.to"),
                "ecad.project.detail.cable.end.to",
                "ecad.project.detail.cable.end.to.function",
                "ecad.project.detail.cable.end.to.location",
            ),
        };
        let drawn = if ed.copy.drawn { nonempty(ends.get(i).map_or("", String::as_str)) } else { crate::reports::report::DASH.to_string() };
        let warn = ed.copy.off_plan.get(i).cloned().flatten().unwrap_or_default();
        control::row(ui, label, |ui| {
            let r = control::read_text(ui, &drawn, control::Decor { hint: &warn, ..control::Decor::default() }, label);
            ecad_widgets::prim::author_id(&r, name);
        });
        plan(ui, ed, CableField::EndFunction(side), tr!("cables.editor.function"), f, writable, &mut out);
        plan(ui, ed, CableField::EndLocation(side), &named(FieldId::CableEndLocation, tr!("cables.editor.location")), l, writable, &mut out);
        gland(ui, ed, side, &named(FieldId::CableGland, tr!("cables.editor.gland")), writable, &mut out);
    }
    rule(ui);
    // Where it is drawn.
    panel::section_header(ui, true, tr!("cables.editor.where_it_is_drawn"), "");
    if ed.copy.pages.is_empty() {
        control::row(ui, "", |ui| {
            let r = control::read_text(ui, crate::text::label(NOT_DRAWN_YET), control::Decor::default(), tr!("cables.editor.where_it_is_drawn"));
            ecad_widgets::prim::author_id(&r, "ecad.project.detail.cable.drawn");
            if writable && control::link(ui, crate::text::label(ASSIGN_IN_DRAWING)).clicked() {
                out.push(Ask::Assign);
            }
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            for (page, words) in &ed.copy.drawn_at {
                if control::link(ui, &format!("\u{2192} {words}")).clicked() {
                    out.push(Ask::Go(*page));
                }
            }
        });
    }
    // A drawn cable's Remove refused, with a Go to per page.
    if let Some((words, pages)) = ed.refused.clone() {
        let pill = panel::status_pill(ui, Tone::Warning, &words, &words);
        ecad_widgets::prim::author_id(&pill, "ecad.lists.cables.remove.refused");
        ui.horizontal_wrapped(|ui| {
            for (page, w) in &pages {
                if control::link(ui, &format!("\u{2192} {w}")).clicked() {
                    out.push(Ask::Go(*page));
                }
            }
        });
    }
    rule(ui);
    out
}

impl crate::shell::app::App {
    /// Run what the cable editor asked for, on cable `k`.
    /// The ribbon's Remove: the core picked in Cores when the person last clicked there (the cable's offer
    /// without it, one `cableedit`; a cable with a type marks it spare instead, [`App::cable_mark_spare`]), else the
    /// cable.
    pub fn cable_remove(&mut self, k: CableId) {
        let Some(core) = self.dialogs.reports.as_ref().and_then(|r| r.cables.picked_core()) else {
            self.cable_ask(k, Ask::Remove);
            return;
        };
        if self.dialogs.reports.as_ref().is_some_and(|r| r.cables.selected_typed) {
            self.cable_mark_spare(k);
            return;
        }
        use ecad_electrical::cables::commands::cables::offer_without;
        let offer = self.project.clone().map(|p| p.read(&mut self.cad.session, |p, _| offer_without(p.ledger.document(), k, &core)));
        let refusal = match offer {
            Some(Ok(Ok(o))) => self
                .call::<Cableedit>(CableeditParams {
                    cable: k.hex(),
                    set: Some(CablenewParams::one(CableField::Cores, &ecad_electrical::cables::cores::offer_record(&o))),
                    swap_ends: false,
                })
                .err()
                .map(|e| e.to_string()),
            Some(Ok(Err(why))) => Some(core_kept_words(why, &core, &self.core_wire(&core))),
            _ => Some(core_kept_words(ecad_electrical::cables::commands::cables::CoreKept::NotOffered, &core, "")),
        };
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.cables.core_refusal = refusal;
            r.invalidate();
        }
    }

    /// The wire number core `core` of the picked cable carries, as its Cores row shows it (`?` with none yet).
    fn core_wire(&self, core: &str) -> String {
        let Some(r) = self.dialogs.reports.as_ref() else { return "?".into() };
        let c = &r.cables.cores.rows;
        let header = ecad_electrical::reports::kept::CoreColumn::WireNumber.header();
        let core_h = ecad_electrical::reports::kept::CoreColumn::Core.header();
        c.keys.iter().find(|k| c.text(**k, core_h) == core).map(|k| c.text(*k, header)).filter(|w| !w.is_empty()).unwrap_or_else(|| "?".into())
    }

    /// The ribbon's Mark spare: the core picked in Cores of a cable with a type is set aside (ticked Not used, one
    /// step that Undo takes back); the cable keeps its type and its cores. The earth core and a wired core are
    /// refused in words.
    pub fn cable_mark_spare(&mut self, k: CableId) {
        let Some(core) = self.dialogs.reports.as_ref().and_then(|r| r.cables.picked_core()) else { return };
        use ecad_electrical::cables::commands::cables::{CoreKept, mark_spare_check};
        let check = self.project.clone().map(|p| p.read(&mut self.cad.session, |p, _| mark_spare_check(p.ledger.document(), k, &core)));
        let refusal = match check {
            Some(Ok(Ok(()))) => {
                let key = ecad_electrical::styles::cable::unused_key(&core);
                self.run_value("setprop", serde_json::json!({"cable": k.hex(), "key": key, "value": "yes"})).err().map(|e| e.to_string())
            }
            Some(Ok(Err(why))) => Some(core_kept_words(why, &core, &self.core_wire(&core))),
            _ => Some(core_kept_words(CoreKept::NotOffered, &core, "")),
        };
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.cables.core_refusal = refusal;
            r.invalidate();
        }
    }

    /// Swap cable `k`'s ends in the project (`cableedit {swap_ends}`): one step, undone by Undo. A refusal
    /// shows under the cores.
    pub fn cable_swap_ends(&mut self, k: CableId) {
        let refusal = self.call::<Cableedit>(CableeditParams { cable: k.hex(), set: None, swap_ends: true }).err().map(|e| e.to_string());
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.cables.core_refusal = refusal;
            r.invalidate();
        }
    }

    /// The cores picked in Cores of cable `k`, put in a pair or a group together or taken out of theirs: one step. A refusal
    /// shows over the cores.
    pub(crate) fn cable_cores_together(&mut self, k: CableId, how: Grouping) {
        let Some(cores) = self.dialogs.reports.as_ref().map(|r| r.cables.picked_cores()) else { return };
        self.cable_cores_edit(CoreeditParams { cable: k.hex(), cores: Bounded(cores), group: Some(how), size: None });
    }

    /// Give `cores` of cable `k` the size `size`; none: as the cable type.
    pub(crate) fn cable_cores_sized(&mut self, k: CableId, cores: Vec<String>, size: Option<String>) {
        self.cable_cores_edit(CoreeditParams { cable: k.hex(), cores: Bounded(cores), group: None, size: Some(size.map(TextOrNumber::Text)) });
    }

    /// `asked` of cores in the Cores table, with why not over them.
    fn cable_cores_edit(&mut self, asked: CoreeditParams) {
        let refusal = self.call::<Coreedit>(asked).err().map(|e| e.to_string());
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.cables.core_refusal = refusal;
            r.invalidate();
        }
    }

    /// `name` typed as cable `k`'s type in the Cables table: a type it has is set, and for any other name its Properties
    /// offer to make it.
    pub(crate) fn cable_type_typed(&mut self, k: CableId, name: &str) {
        use ecad_electrical::styles;
        let known = name.trim().is_empty()
            || styles::custom::is_word(name)
            || self
                .project
                .clone()
                .is_some_and(|p| p.read(&mut self.cad.session, |p, _| styles::cable::named(p.ledger.document(), name).is_ok()).unwrap_or(false));
        if known {
            self.cable_ask(k, Ask::edit(CableField::CableType, CablenewParams::one(CableField::CableType, name)));
        } else if let Some(r) = self.dialogs.reports.as_mut().filter(|r| r.cables.edit.copy.cable == Some(k)) {
            r.cables.details = true;
            r.cables.edit.error = None;
            r.cables.edit.new_type = Some(name.trim().to_string());
        }
    }

    pub fn cable_ask(&mut self, k: CableId, a: Ask) {
        match a {
            Ask::Edit(field, set) => {
                let cores = set.cores.clone().flatten().filter(|_| field == CableField::Cores).map(|t| t.text());
                let res = self.call::<Cableedit>(CableeditParams { cable: k.hex(), set: Some(*set), swap_ends: false });
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.cables.edit.error = res.err().map(|e| {
                        // Cores that do not read are said in the language shown.
                        let unread = cores.as_deref().and_then(ecad_electrical::cables::cores::unread);
                        (field, unread.map_or_else(|| e.to_string(), |why| crate::text::said(&why)))
                    });
                }
            }
            Ask::Take(of) => {
                let res = self.call::<ecad_engine::libraries::parts::Partpick>(of.take(vec![k.hex()], Vec::new()));
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.cables.edit.error = res.err().map(|e| (CableField::CableType, e.to_string()));
                }
            }
            Ask::Custom(on, change) => {
                let res = self.call::<Customtype>(custom_type::params(on, change));
                let state = self.dialogs.reports.as_mut().and_then(|r| r.cables.edit.custom.get_mut(custom_state(on)));
                if let Some(s) = state {
                    s.error = res.err().map(|e| e.to_string());
                }
            }
            Ask::Remove => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.cables.edit.refused = None;
                }
                let Some(p) = self.project.clone() else { return };
                let check = p.read(&mut self.cad.session, |p, _| ecad_electrical::cables::commands::cables::drawn(p.ledger.document(), k));
                match check {
                    Ok(Some(d)) => {
                        if let Some(r) = self.dialogs.reports.as_mut() {
                            r.cables.edit.refused = Some((d.words(), d.pages));
                        }
                    }
                    _ => {
                        let _ = self.call::<Cableremove>(CableremoveParams { cable: k.hex() });
                    }
                }
            }
            Ask::Assign => self.assign_in_drawing(k),
            Ask::CableTypes => self.open_catalogue(ecad_model::StyleCatalogue::Cable),
            Ask::Go(page) => {
                let _ = self.show_page(page);
            }
        }
    }

    /// **Add cable**: a new cable at once, its row selected and its details open,
    /// focus in its Tag box. No dialog.
    pub(crate) fn new_cable(&mut self) {
        let Ok(made) = self.call::<Cablenew>(CablenewParams::default()) else { return };
        let k = made.cable;
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.cables.pending_select = vec![k];
            r.cables.details = true;
            r.cables.edit.focus_tag = true;
        }
    }
}

/// Why core `core` stays, in words.
fn core_kept_words(why: ecad_electrical::cables::commands::cables::CoreKept, core: &str, wire: &str) -> String {
    use ecad_electrical::cables::commands::cables::CoreKept;
    let core = core.to_string();
    match why {
        CoreKept::Earth => ecad_text_macros::tr!("cables.editor.core_is_the_earth", core = core).to_string(),
        CoreKept::LastOne => ecad_text_macros::tr!("cables.editor.core_is_the_only_one", core = core).to_string(),
        CoreKept::Wired => ecad_text_macros::tr!("cables.editor.core_carries_wire", core = core.clone(), wire = wire.to_string()).to_string(),
        CoreKept::NotOffered => ecad_text_macros::tr!("cables.editor.core_not_offered", core = core).to_string(),
    }
}
