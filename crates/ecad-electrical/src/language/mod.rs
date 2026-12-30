//! The drawing language: the one language a project's pages and reports print in, whatever language the app is shown in.
//!
//! # Semantics
//! - It is the registry entry [`LANGUAGE`] (`print.language`): the project's, else its standard's, else English.
//! - [`Prints::of`] reads it from the project, and whoever writes a word of ECAD's on a page or in a report passes it on
//!   as a value. There is no language of the process or the thread here, so two open projects each print in their own.
//! - ECAD's words are written in English in the code and looked up in the catalogs the app uses ([`catalog`]):
//!   [`Prints::say`] a word or a heading, [`Prints::said`] a [`Sentence`] with values in it. What has no translation
//!   reads in English.
//! - A location's or function's description is typed in a language and stays under it: a project prints the one in its own,
//!   else the first there is ([`ecad_model::ListEntry::description`]).
//! - Text a person typed is never looked up. A setting's text is ECAD's only while nobody set it ([`Prints::own`]).
//! - The title ECAD gives a new page is in the drawing language, and follows it while nobody renamed the page
//!   ([`titled`], [`titles_followed`]).
//!
//! What a command answers and what is stored stay English. The app's menus, panels and hover cards are in the language
//! the app is shown in (`ecad_app::text`).

pub mod catalog;

use ecad_model::document::effect::{Effect, Effects};
use ecad_model::geometry::colour::ColourWords;
use ecad_model::objects::panel::{Crop, PanelView};
use ecad_model::objects::wire::Colours;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::Builtin;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope, Source, Value, resolve};
use ecad_model::{Document, EnclosureId, FunctionId, GenKind, LocationId, ObjectRef, Op, Page, PageId, PageKind, PageTitle, PanelItemId, StyleRef};

use crate::checks::{Fill, Sentence, Tongue};
use crate::locations::designations::{Aspect, raw};
use crate::panel::checks::{RunName, run_names};
use crate::reports::{Cell, Table};

pub use ecad_model::Language;

/// The language the project's pages and reports print in.
pub static LANGUAGE: Entry = Entry {
    key: "print.language",
    label: "Drawing language",
    group: "Print",

    kind: Kind::Choice(<Language as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: &[Level::Standard, Level::Project],
    project: ProjectSource::Property,
};

/// How a project prints in a [`Language`].
pub trait Prints: Copy {
    /// The language `doc` prints in.
    fn of(doc: &Document) -> Language;

    /// Its catalog's code.
    fn code(self) -> &'static str;

    /// A word or heading of ECAD's own, written `english` in the code, in this language.
    fn say(self, english: &str) -> &str;

    /// `sentence` in this language: its values as they are, its words translated.
    fn said(self, sentence: &Sentence) -> String;

    /// The text of setting `entry` in `doc`: as a person typed it, or ECAD's own in this language while nobody did.
    fn own(self, doc: &Document, entry: &Entry) -> String;

    /// The text of `cell` in this language.
    fn cell(self, cell: &Cell) -> String;

    /// `table` as a file a person opens has it: its headings and ECAD's words in this language, what a person typed as it
    /// is.
    fn table(self, table: Table) -> Table;
}

impl Prints for Language {
    fn of(doc: &Document) -> Language {
        resolve(doc, &LANGUAGE, Scope::project()).choice().unwrap_or_default()
    }

    fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::German => "de",
            Language::French => "fr",
        }
    }

    fn say(self, english: &str) -> &str {
        if self == Language::English {
            return english;
        }
        match catalog::word_id(english).and_then(|id| catalog::message(self.code(), id)) {
            Some(catalog::Message::Text(t)) => t,
            _ => english,
        }
    }

    fn said(self, sentence: &Sentence) -> String {
        if self == Language::English {
            return sentence.english();
        }
        let template = catalog::printed_id(sentence.template()).filter(|_| !sentence.is_subject());
        let template = match template.and_then(|id| catalog::message(self.code(), id)) {
            Some(catalog::Message::Text(t)) => t,
            _ => sentence.template(),
        };
        sentence.render(template, &self)
    }

    fn own(self, doc: &Document, entry: &Entry) -> String {
        self.said(&setting(doc, entry, Sentence::new, Sentence::subject))
    }

    fn cell(self, cell: &Cell) -> String {
        cell.said.as_ref().filter(|_| self != Language::English).map_or_else(|| cell.text.clone(), |s| self.said(s))
    }

    fn table(self, table: Table) -> Table {
        let names = (0..table.headers.len())
            .map(|i| Some(if table.named(i) { table.heading(i).to_string() } else { self.say(table.heading(i)).to_string() }))
            .collect();
        let cell = |c: Cell| Cell { text: self.cell(&c), ..c };
        let rows = table.rows.into_iter().map(|r| r.into_iter().map(cell).collect()).collect();
        Table { names, rows, headers: table.headers, units: table.units }
    }
}

/// The description a drawing of `doc` shows of the location or function with key `key`: the one in its language, else the
/// first there is.
pub fn description(doc: &Document, aspect: Aspect, key: &str) -> Option<String> {
    let (id, language) = (raw(key)?, Language::of(doc));
    match aspect {
        Aspect::Function => doc.project().function(FunctionId(id))?.description(language),
        Aspect::Location => doc.project().location(LocationId(id))?.description(language),
    }
    .map(ToString::to_string)
}

/// The two colours of a wire, by their names.
const TWO_COLOURS: &str = "{first}/{second}";

/// A colour as a report shows it (`BU`, `Blue`, `Green/Yellow`): its name is a word of ECAD's, a code and what a person
/// typed are as they are.
pub(crate) fn colour(shown: &str) -> Sentence {
    let colours = Colours::parse(shown).filter(|c| c.shown(ColourWords::Name) == shown);
    match colours.as_ref().map(Colours::list) {
        Some([one]) => Sentence::new(one.shown(ColourWords::Name)),
        Some([a, b]) => {
            Sentence::new(TWO_COLOURS).with("first", Fill::Word(a.shown(ColourWords::Name))).with("second", Fill::Word(b.shown(ColourWords::Name)))
        }
        _ => Sentence::subject(shown),
    }
}

/// The name of wire type `id`, shown as `name`: a built-in type's own name is a word of ECAD's, one somebody gave it is
/// as they typed it.
pub(crate) fn wire_type(id: &StyleRef, name: &str) -> Sentence {
    let own = |b: &&Builtin| matches!(id, StyleRef::Builtin(w) if w == b.id) && b.name == name;
    crate::styles::wire::CATALOGUE.builtins.iter().find(own).map_or_else(|| Sentence::subject(name), |b| Sentence::new(b.name))
}

/// The text of setting `entry` in `doc` as words: `built_in` of ECAD's own while no level sets it, else `typed`.
pub(crate) fn setting(
    doc: &Document, entry: &Entry, built_in: impl FnOnce(&'static str) -> Sentence, typed: impl FnOnce(String) -> Sentence,
) -> Sentence {
    let r = resolve(doc, entry, Scope::project());
    match (r.from, entry.builtin()) {
        (Source::Builtin, Value::Text(t)) => built_in(t),
        _ => typed(r.text()),
    }
}

impl Tongue for Language {
    fn word(&self, english: &str) -> String {
        self.say(english).to_string()
    }
    fn said(&self, sentence: &Sentence) -> String {
        Prints::said(*self, sentence)
    }
}

/// Whether `effects` can change the drawing language: the project's or its standard's choice, or another standard.
pub fn touched(effects: &Effects<'_>) -> bool {
    effects.iter().any(|e| match e {
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } => key.raw == LANGUAGE.key,
        Effect::Standard { before, after } => before != after,
        Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::FieldRule { .. }
        | Effect::Project { .. }
        | Effect::Designation { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report => false,
    })
}

/// What a page of an area of a mounting plate is titled by.
pub(crate) const DETAIL: &str = "detail";
/// What a page of further views of an enclosure is titled by.
pub(crate) const VIEWS: &str = "views";

/// The titles ECAD gives a generated page of kind `page`, in English: the kind's, a graphic terminal plan's, and the name of the
/// ready-made report it shows.
fn titles(page: PageKind) -> impl Iterator<Item = &'static str> {
    let kind = page.generated_kind();
    let graphic = (kind == Some(GenKind::TerminalBlocks)).then_some(crate::terminal_strips::pages::TITLE);
    let report = page.report().and_then(ecad_model::objects::report::shipped_name);
    kind.map(GenKind::title).into_iter().chain(graphic).chain(report)
}

/// The title ECAD gives a panel layout page of the location shown as `code`: `Panel layout +CP1`, and for a page of a
/// part of it `what` that is: `Panel layout +CP1 Rail 2`.
pub(crate) fn panel_title(code: &str, what: Option<Sentence>) -> Sentence {
    match what {
        Some(w) => Sentence::new("Panel layout {location} {what}").with("location", code).with("what", w),
        None => Sentence::new("Panel layout {location}").with("location", code),
    }
}

/// What a page of the rails `rails` of enclosure `e`, or of one of its fitted plates, is titled by: their names, in the order given.
pub(crate) fn rails_shown(doc: &Document, e: EnclosureId, rails: &[PanelItemId]) -> Sentence {
    let names = run_names(doc, e);
    let of = |r: &PanelItemId| names.iter().find(|(x, _)| x == r).map(|(_, n)| n.sentence());
    Sentence::subject(Fill::Saids(rails.iter().filter_map(of).collect()))
}

/// The title of a panel layout page of enclosure `e`, showing `view` of it.
fn title_of_panel(doc: &Document, e: EnclosureId, view: &PanelView) -> Option<Sentence> {
    let what = match (view.plate(), view.crop()) {
        (Some(plate), _) => Some(rails_shown(doc, e, &[plate])),
        (None, None) => (!view.is_overview()).then(|| Sentence::new(VIEWS)),
        (None, Some(crop)) => Some(part_shown(doc, e, crop)?),
    };
    let code = doc.project().location_designation(doc.enclosures().get(&e)?.location)?;
    Some(panel_title(&code, what))
}

/// What the page of part `crop` of a face of enclosure `e` is titled by.
fn part_shown(doc: &Document, e: EnclosureId, crop: Crop) -> Option<Sentence> {
    match crop {
        Crop::Rail(r) => Some(rails_shown(doc, e, &[r])),
        Crop::Rails { first, last } => {
            let rails: Vec<PanelItemId> = run_names(doc, e).into_iter().filter(|(_, n)| matches!(n, RunName::Rail(_))).map(|(r, _)| r).collect();
            let at = |x: PanelItemId| rails.iter().position(|r| *r == x);
            Some(rails_shown(doc, e, rails.get(at(first)?..=at(last)?)?))
        }
        Crop::Rect { .. } => Some(Sentence::new(DETAIL)),
    }
}

/// The title of `page` as ECAD gave it, as a sentence that reads in any language: `None` for one a person named.
fn title_given(doc: &Document, page: &Page) -> Option<Sentence> {
    let lang = Language::of(doc);
    let of_kind = || titles(page.kind).map(Sentence::new);
    let of_panel = || match page.kind {
        PageKind::PanelLayout { enclosure, view, .. } => title_of_panel(doc, enclosure, &view),
        _ => None,
    };
    of_kind().chain(of_panel()).find(|t| lang.said(t) == page.title.as_str())
}

/// A page whose title is still the one ECAD gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Titled {
    page: PageId,
    said: Sentence,
    title: PageTitle,
}

/// The drawing language of `doc`, and its pages titled by ECAD; one that somebody renamed is not among them.
pub fn titled(doc: &Document) -> (Language, Vec<Titled>) {
    let given = |(id, p): (&PageId, &Page)| Some(Titled { page: *id, said: title_given(doc, p)?, title: p.title.clone() });
    (Language::of(doc), doc.pages().iter().filter_map(given).collect())
}

/// The ops that give each page of `before` ([`titled`] before a change) its title in `doc`'s drawing language, when the
/// change was one of language. A page the change itself renamed keeps that name.
pub fn titles_followed(doc: &Document, before: &(Language, Vec<Titled>)) -> Vec<Op> {
    let lang = Language::of(doc);
    if lang == before.0 {
        return Vec::new();
    }
    let mut ops = Vec::new();
    for t in &before.1 {
        let Some(was) = doc.pages().get(&t.page).filter(|p| p.title == t.title) else { continue };
        let Some(title) = PageTitle::new(&lang.said(&t.said)).ok().filter(|x| *x != t.title) else { continue };
        ops.push(Op::ModifyPage { id: t.page, before: was.clone(), after: Page { title, ..was.clone() } });
    }
    ops
}
