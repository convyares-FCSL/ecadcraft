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
use ecad_model::geometry::colour::{ColourWords, ColourWriter};
use ecad_model::objects::wire::Colours;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::Builtin;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope, Source, Value, resolve};
use ecad_model::{Document, FunctionId, LocationId, ObjectRef, StyleRef};

use crate::checks::{Fill, Sentence, Tongue};
use crate::locations::aspects::{Aspect, raw};
use crate::reports::{Cell, Table};

pub use ecad_model::Language;

pub(crate) use crate::pages::titles::{DETAIL, VIEWS, panel_title, rails_shown};
pub use crate::pages::titles::{Titled, titled, titles_followed};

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
    let own = ColourWriter { words: ColourWords::Name, ..ColourWriter::default() };
    let colours = Colours::parse(shown).filter(|c| own.write(c) == shown);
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
    // ECAD has the words of its own text; what a library says otherwise is as it stands there.
    match (r.from, entry.builtin()) {
        (Source::Builtin, Value::Text(t)) if r.value == Value::Text(t) => built_in(t),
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
        Effect::Standard { changed } => *changed,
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
