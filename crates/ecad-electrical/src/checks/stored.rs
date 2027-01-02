//! Stored values the program cannot use, each a row naming the object, the field and the value: `value-unread`,
//! `designation-missing` for a function or location no longer in the project's list, and `style-unknown` for a title
//! block that is gone. `field-misfit` is a value of a user field that is not of the field's kind. Without the row the next value down (the page's, the project's, the built-in one) is used and
//! nobody is told.
//!
//! What a typed field can hold is settled by its type: a file holding anything else does not decode. What is left are
//! the values kept as text under a key ([`Registry`]'s entries), numbers past their limits, and ids of entries that a
//! merge of two branches removed on one side. A blank value is no value and never a row.
//!
//! # Update map
//! An effect on an object checks that object again. The settings, the project's lists, the standard and the styles are
//! what any object's value is read against, so a change of one of those checks every object ([`note`]). So does a change of a
//! user field's rule, which has its name and its kind; the rule of any other field reaches nothing here.

use std::collections::BTreeSet;

use ecad_model::document::effect::Effect;
use ecad_model::naming::numbering::Places;
use ecad_model::objects::fields::Object as Of;
use ecad_model::objects::styles::is_choice_key;
use ecad_model::objects::user::object_of;
use ecad_model::registry::data::Registry;
use ecad_model::registry::{Entry, Kind as EntryKind, Level, ProjectSource, Resolved, Scope as At, Value, resolve};
use ecad_model::{Document, ObjectRef, PageId, PotentialId, Properties, Subject, UserFieldKind, UserValues};

pub use super::key::Holder;
use super::{Check, Fill, Fix, Kind, Object, Sentence};
use crate::locations::designations::{self, Aspect};

/// The holders to check again.
#[derive(Debug, Clone, Default)]
pub(super) struct Touched {
    pub(super) all: bool,
    pub(super) holders: BTreeSet<Holder>,
}

/// Add what `effect` reaches.
pub(super) fn note(touched: &mut Touched, effect: &Effect<'_>) {
    let holder = match effect {
        // No stored value is read against what wire a potential takes.
        Effect::Settings { before, after } if before.rewired(after).is_some() => return,
        // A row names its object, and a name has its location and function in it.
        Effect::Settings { .. } | Effect::Project { .. } | Effect::Designation { .. } | Effect::Standard { .. } | Effect::Style { .. } => {
            touched.all = true;
            return;
        }
        Effect::FieldRule { field, .. } => {
            touched.all |= field.user_no().is_some();
            return;
        }
        Effect::Prop { object, .. } => match *object {
            ObjectRef::Project | ObjectRef::Standard => Holder::Project,
            ObjectRef::Page(p) => Holder::Page(p),
            ObjectRef::Device(c) => Holder::Device(c),
            ObjectRef::Wire(w) => Holder::Wire(w),
            ObjectRef::Cable(k) => Holder::Cable(k),
        },
        Effect::Page { id, .. } => Holder::Page(*id),
        Effect::Device { id, before, after } => {
            // The runs of a busbar that is gone.
            if before.is_some() != after.is_some() {
                touched.all |= before.or(*after).is_some_and(|d| matches!(d.device_type, ecad_model::DeviceType::Busbar(_)));
            }
            Holder::Device(*id)
        }
        Effect::Wire { id, .. } => Holder::Wire(*id),
        Effect::Route { id, .. } => Holder::Route(*id),
        Effect::Cable { id, .. } => Holder::Cable(*id),
        Effect::Enclosure { id, .. } => Holder::Enclosure(*id),
        Effect::LoosePart { id, .. } => Holder::LoosePart(*id),
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Aid { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => return,
    };
    touched.holders.insert(holder);
}

/// Every holder of `doc`.
pub(super) fn holders(doc: &Document) -> impl Iterator<Item = Holder> {
    std::iter::once(Holder::Project)
        .chain(doc.pages().keys().copied().map(Holder::Page))
        .chain(doc.devices().keys().copied().map(Holder::Device))
        .chain(doc.wires().keys().copied().map(Holder::Wire))
        .chain(doc.routes().keys().copied().map(Holder::Route))
        .chain(doc.cables().keys().copied().map(Holder::Cable))
        .chain(doc.enclosures().keys().copied().map(Holder::Enclosure))
        .chain(doc.loose_parts().keys().copied().map(Holder::LoosePart))
}

/// The values of `props`, held at `level`, that the program reads there: each with its entry.
pub(super) fn held<'a>(
    registry: &'a Registry, props: &'a Properties, level: Level,
) -> impl Iterator<Item = (&'a String, &'static Entry, &'a String)> {
    props.iter().filter_map(move |(key, value)| {
        let (entry, level) = super::words_check::entry_of(registry, key, level)?;
        // A project value an entry keeps in the settings is typed there, not stored as text.
        let in_settings = level == Level::Project && matches!(entry.project, ProjectSource::Settings(_));
        (entry.allows(level) && !in_settings).then_some((key, entry, value))
    })
}

/// The rows of `holder`: none for one that is gone.
pub(super) fn rows(places: &mut Places<'_>, holder: Holder, registry: &Registry) -> Vec<Check> {
    let doc = places.doc();
    let mut out = Vec::new();
    match holder {
        Holder::Project => project_rows(doc, registry, &mut out),
        Holder::Page(p) => {
            let Some(page) = doc.pages().get(&p) else { return out };
            let whose = Fill::own(Sentence::new("Page {page}").with("page", Fill::own(ecad_model::document::book::page_number(doc, p))));
            let row = Row { whose, page: Some(p), at: None, object: Object::None };
            row.unread(doc, registry, &page.display, Level::Page, At { page: Some(p), ..At::project() }, &mut out);
            if let Some(s) = page.sheet.filter(|s| s.check().is_err()) {
                out.push(row.value(Fill::Word(SHEET), &s.text(), &ecad_model::document::sheet::sheet_of(doc, p).text()));
            }
            if let Some(id) = page.title_block.as_ref().filter(|id| !ecad_model::document::sheet::frame_exists(doc, id)) {
                let used = ecad_model::document::sheet::title_block_style(doc, p);
                let said = Sentence::new("{whose}: {kind} {value} not found; drawn as {used}")
                    .with(
                        "used",
                        registry
                            .catalogue(ecad_model::StyleCatalogue::Frame)
                            .map_or_else(|| used.text(), |c| ecad_model::registry::styles::name(doc, c, &used)),
                    )
                    .with("whose", row.whose.clone())
                    .with("kind", Fill::Word("Title block"))
                    .with("value", format!("{:?}", id.text()));
                out.push(Check { kind: Kind::StyleUnknown, page: Some(p), at: None, object: Object::None, said, fix: None });
            }
            row.missing(doc, [(Aspect::Location, page.location.map(|x| x.0)), (Aspect::Function, page.function.map(|x| x.0))], &mut out);
            row.misfits(doc, Of::Page, &page.user, None, &mut out);
        }
        // A device's own function and location have their rows with its other ones (`checks::devices`).
        Holder::Device(c) => {
            let Some(d) = doc.devices().get(&c) else { return out };
            let of = object_of(&d.device_type);
            let strip = if let ecad_model::DeviceType::TerminalStrip(s) = &d.device_type { Some(s) } else { None };
            let blocks = || strip.into_iter().flat_map(|s| s.blocks());
            let sound = held(registry, &d.properties, Level::Object).all(|(k, e, v)| reads(doc, k, e, v));
            if sound && fits(doc, of, &d.user) && blocks().all(|(_, b)| fits(doc, Of::TerminalBlock, &b.user)) {
                return out;
            }
            let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
            let row = Row { whose: Fill::own(crate::devices::tags::tag_words(doc, c)), page, at, object: Object::Device(c) };
            row.unread(doc, registry, &d.properties, Level::Object, At { component: Some(c), page, ..At::project() }, &mut out);
            row.misfits(doc, of, &d.user, None, &mut out);
            for (id, b) in blocks() {
                let whose = format!("{}:{}", crate::devices::tags::tag_words(doc, c), b.label);
                Row { whose: Fill::own(whose), ..row.clone() }.misfits(doc, Of::TerminalBlock, &b.user, Some(id.hex()), &mut out);
            }
        }
        Holder::Wire(w) => {
            let Some(x) = doc.wires().get(&w) else { return out };
            let sound = held(registry, &x.display, Level::Object).all(|(k, e, v)| reads(doc, k, e, v));
            let bar = x.busbar.filter(|b| !doc.devices().contains_key(b));
            if sound && has_potential(doc, x.potential) && bar.is_none() && fits(doc, Of::Wire, &x.user) {
                return out;
            }
            let (page, at) = ecad_model::naming::numbering::rep_anchor_in(places, Subject::Wire(w)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
            let whose = match crate::wires::words::number_known(doc, w) {
                Some(n) => Fill::from(Sentence::new("Wire {wire}").with("wire", Fill::own(n))),
                None => Fill::own(Fill::Word("A wire with no number")),
            };
            let row = Row { whose, page, at, object: Object::Wire(w) };
            row.unread(doc, registry, &x.display, Level::Object, At { conductor: Some(w), page, ..At::project() }, &mut out);
            row.potential(doc, x.potential, &mut out);
            row.misfits(doc, Of::Wire, &x.user, None, &mut out);
            if bar.is_some() {
                let said = Sentence::new(
                    "{whose} is part of a busbar that is not in the project, so it has no wire number and is not counted with the wires.",
                );
                out.push(row.says(said));
            }
        }
        Holder::Route(r) => {
            let Some(x) = doc.routes().get(&r).filter(|x| !has_potential(doc, x.potential)) else { return out };
            let row = Row { whose: Fill::own(Fill::Word("A line")), page: Some(x.page), at: None, object: Object::Route(r) };
            row.potential(doc, x.potential, &mut out);
        }
        Holder::Cable(k) => {
            let Some(x) = doc.cables().get(&k) else { return out };
            let (page, at) = ecad_model::naming::numbering::rep_anchor_in(places, Subject::Cable(k)).unzip();
            let row = Row { whose: Fill::own(crate::cables::cable_title(doc, k)), page, at, object: Object::Cable(k) };
            row.unread(doc, registry, &x.properties, Level::Object, At { cable: Some(k), ..At::project() }, &mut out);
            for end in [&x.ends.from, &x.ends.to] {
                row.missing(doc, [(Aspect::Location, end.location.map(|x| x.0)), (Aspect::Function, end.function.map(|x| x.0))], &mut out);
            }
            row.misfits(doc, Of::Cable, &x.user, None, &mut out);
        }
        Holder::Enclosure(e) => {
            let Some(x) = doc.enclosures().get(&e) else { return out };
            let row = Row { whose: Fill::own(Fill::Word("An enclosure")), page: None, at: None, object: Object::Enclosure(e) };
            row.missing(doc, [(Aspect::Location, Some(x.location.0))], &mut out);
            if !fits(doc, Of::PanelPart, &x.user) {
                let whose = Sentence::new("{code}'s enclosure").with("code", Fill::own(crate::panel::checks::code(doc, x)));
                Row { whose: Fill::own(whose), ..row }.misfits(doc, Of::PanelPart, &x.user, None, &mut out);
            }
        }
        Holder::LoosePart(l) => {
            let Some(x) = doc.loose_parts().get(&l) else { return out };
            let whose = x.description().map_or_else(|| Fill::own(Fill::Word("A loose part")), |d| Fill::own(d.to_string()));
            let row = Row { whose, page: None, at: None, object: Object::None };
            row.missing(doc, [(Aspect::Location, x.location.map(|x| x.0)), (Aspect::Function, x.function.map(|x| x.0))], &mut out);
            row.misfits(doc, Of::Item, &x.user, Some(l.hex()), &mut out);
        }
    }
    out
}

/// The settings' word for a sheet, as the screens say it.
const SHEET: &str = "Sheet";

/// The most characters of a stored value a row shows.
const SHOWN_CHARS: usize = 80;

fn project_rows(doc: &Document, registry: &Registry, out: &mut Vec<Check>) {
    let row = Row { whose: Fill::Word("Project"), page: None, at: None, object: Object::None };
    row.unread(doc, registry, doc.display(), Level::Project, At::project(), out);
    if let Some(s) = doc.company() {
        let standard = Row { whose: Fill::Word("Company standard"), ..row.clone() };
        standard.unread(doc, registry, &s.values, Level::Standard, At::project(), out);
    }
    for entry in registry.entries() {
        let ProjectSource::Settings(read) = entry.project else { continue };
        if let Some(value) = read(doc.settings()).filter(|v| !entry.accepts(v)) {
            let from = ecad_model::registry::Source::Project;
            // A number past its limits is read as the nearest one within them.
            let used = match (entry.kind, value) {
                (EntryKind::Number { min, max }, Value::Number(n)) => Resolved { value: Value::Number(n.clamp(min, max)), from },
                _ => resolve(doc, entry, At::project()),
            };
            out.push(row.value(Fill::Word(entry.label), &Resolved { value, from }.text(), &used.text()));
        }
    }
    if let Some(s) = doc.settings().sheet.filter(|s| s.check().is_err()) {
        out.push(row.value(Fill::Word(SHEET), &s.text(), &doc.sheet().text()));
    }
    // A potential's own voltage, and what is ahead of it: everything it feeds is worked out from them.
    for p in &doc.settings().wiring.potentials {
        let potential = |said: Sentence, value: String| row.says(said.with("potential", Fill::own(p.name.to_string())).with("value", value));
        if let Some(s) = p.supply.filter(|s| s.problem().is_some()) {
            let said = Sentence::new(
                "Potential {potential} has a supply of {value}, which no supply can have. Type it again in Wiring \u{25b8} Potentials.",
            );
            out.push(potential(said, s.to_string()));
        }
        if let Some(a) = p.protected_at.filter(|a| !(a.0 > 0.0 && a.0 <= crate::devices::ratings::parse::MAX_AMPS)) {
            let said = Sentence::new(
                "Potential {potential} is protected at {value}, which no device can be rated. Type it again in Wiring \u{25b8} Potentials.",
            );
            out.push(potential(said, format!("{} A", a.0)));
        }
    }
    // A symbol's own description or rating.
    for (key, value) in doc.display() {
        let Some((symbol, field)) = crate::defaults::symbols::override_of(key) else { continue };
        if !value.trim().is_empty() && !field.accepts(value) {
            // A symbol the project no longer has: nothing reads its values.
            let Some(whose) = symbol_name(doc, symbol) else { continue };
            out.push(Row { whose, ..row.clone() }.value(Fill::Word(field.label()), value, ""));
        }
    }
    // The rows a person changed on the cover.
    for (key, what) in [(crate::pages::front::WIRE_ROWS_KEY, "Wire colours"), (crate::pages::front::LEGEND_ROWS_KEY, "Symbol legend")] {
        let Some(text) = doc.display().get(key) else { continue };
        let bad = |t: &str| crate::pages::front::check_overrides(t).is_err();
        if bad(text) {
            // The line that does not read; with none, there are too many of them.
            let line = text.lines().find(|l| bad(l)).or_else(|| text.lines().last()).unwrap_or_default();
            out.push(row.value(Fill::Word(what), &line.replace('\t', " "), ""));
        }
    }
    let p = doc.project();
    row.missing(doc, [(Aspect::Location, p.location.map(|x| x.0)), (Aspect::Function, p.function.map(|x| x.0))], out);
    for l in p.locations.iter().filter(|l| !fits(doc, Of::Designation, &l.user)) {
        let whose = p.location_designation(l.id).map_or_else(|| row.whose.clone(), Fill::own);
        Row { whose, ..row.clone() }.misfits(doc, Of::Designation, &l.user, Some(l.id.hex()), out);
    }
}

/// Whether each of `values`, in the user fields of `of`, is of its field's kind.
fn fits(doc: &Document, of: Of, values: &UserValues) -> bool {
    values.iter().filter_map(|(n, v)| Some((n.field(of)?, v))).all(|(f, v)| crate::user_fields::kind(doc, f).fits(v.as_str()))
}

/// `said` with `value` in quotes, cut where it is long.
fn quoted(said: Sentence, value: &str) -> Sentence {
    let cut: String = value.chars().take(SHOWN_CHARS).collect();
    if cut.len() == value.len() {
        said.with("value", format!("\"{value}\""))
    } else {
        said.with("value", format!("\"{cut}…\"")).also(value.to_string())
    }
}

/// Whether `entry` reads `value`, stored under `key`. A blank is no value, and a drawing style that is gone has its own
/// row (`style-unknown`).
fn reads(doc: &Document, key: &str, entry: &Entry, value: &str) -> bool {
    let own_row = matches!(entry.kind, EntryKind::Style(_)) && is_choice_key(key);
    value.trim().is_empty() || own_row || entry.parse_in(doc, value).is_some()
}

/// The name of `symbol`, one of ECAD's or the project's.
fn symbol_name(doc: &Document, symbol: ecad_model::naming::prefix::SymbolId) -> Option<Fill> {
    if let Some(s) = crate::symbols::catalogue::by_symbol(symbol) {
        return Some(Fill::own(Fill::Word(s.name)));
    }
    let version = crate::symbols::project::project_symbols(doc).into_iter().find(|v| v.symbol() == symbol)?;
    Some(Fill::own(version.key()?.to_string()))
}

fn has_potential(doc: &Document, potential: Option<PotentialId>) -> bool {
    potential.is_none_or(|p| doc.settings().wiring.by_id(p).is_some())
}

/// Whose rows, and where they point.
#[derive(Clone)]
struct Row {
    whose: Fill,
    page: Option<PageId>,
    at: Option<ecad_model::Pt>,
    object: Object,
}

impl Row {
    fn says(&self, said: Sentence) -> Check {
        Check { kind: Kind::ValueUnread, page: self.page, at: self.at, object: self.object, said: said.with("whose", self.whose.clone()), fix: None }
    }

    /// `value` of `what` is not used; `used` is, when there is one to name.
    fn value(&self, what: Fill, value: &str, used: &str) -> Check {
        let said = if used.is_empty() {
            Sentence::new("{whose}: {what} {value} is not a value ECAD reads, so it is not used.")
        } else {
            Sentence::new("{whose}: {what} {value} is not a value ECAD reads; {used} is used.").with("used", Fill::own(used.to_string()))
        };
        self.says(quoted(said.with("what", what), value))
    }

    /// The values of the user fields of `of` that are not of their field's kind. A field with no name is out of sight, and
    /// so is what it holds. `id` is of the one it is about, where the row's object is not that.
    fn misfits(&self, doc: &Document, of: Of, values: &UserValues, id: Option<String>, out: &mut Vec<Check>) {
        for (field, value) in values.iter().filter_map(|(n, v)| Some((n.field(of)?, v.as_str()))) {
            let kind = crate::user_fields::kind(doc, field);
            if kind.fits(value) {
                continue;
            }
            let Some(name) = crate::required_fields::name_of(doc, field) else { continue };
            let said = match kind {
                UserFieldKind::List(_) => Sentence::new("{whose}: {field} {value} is not in its list"),
                UserFieldKind::Number | UserFieldKind::Text => Sentence::new("{whose}: {field} {value} is not a number"),
            };
            let said = quoted(said.with("field", Fill::own(name)), value).also(field.word());
            let said = id.iter().fold(said, |said, id| said.also(id.clone()));
            out.push(Check { kind: Kind::FieldMisfit, ..self.says(said) });
        }
    }

    /// The values of `props` that do not read.
    fn unread(&self, doc: &Document, registry: &Registry, props: &Properties, level: Level, at: At, out: &mut Vec<Check>) {
        for (key, entry, value) in held(registry, props, level).filter(|(k, e, v)| !reads(doc, k, e, v)) {
            let mut row = self.value(Fill::Word(entry.label), value, &resolve(doc, entry, at).text());
            // Two symbols of one device may hold the same value.
            row.said = row.said.also(key.clone());
            out.push(row);
        }
    }

    /// The functions and locations of `entries` that the project's list does not have.
    fn missing(&self, doc: &Document, entries: impl IntoIterator<Item = (Aspect, Option<u128>)>, out: &mut Vec<Check>) {
        for (aspect, id) in entries {
            let Some(id) = id.filter(|id| designations::designation_of(doc, aspect, &format!("{id:032x}")).is_none()) else { continue };
            out.push(Check {
                kind: Kind::DesignationMissing,
                said: Sentence::new("{whose}: its {aspect} is no longer in the list")
                    .with("whose", self.whose.clone())
                    .with("aspect", Fill::Word(aspect.word()))
                    .also(format!("{id:032x}")),
                fix: Some(Fix::ShowDesignations),
                ..self.says(Sentence::none())
            });
        }
    }

    fn potential(&self, doc: &Document, potential: Option<PotentialId>, out: &mut Vec<Check>) {
        if !has_potential(doc, potential) {
            out.push(self.says(Sentence::new("{whose} was given a potential that is no longer in the project's list, so it is not used.")));
        }
    }
}
