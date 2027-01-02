//! Settings ▸ Standard as column sets on the shared table: every default of the
//! registry with its value and a badge that says where it comes from, but for those Publish sets ([`entries`]). The style catalogues (text styles
//! among them, one row per style, not per kind) are [`crate::settings::style_catalogues`].
//!
//! **Update map.** The rows show the project's values (resolved at project scope), so only a
//! commit that touched the project (a project property, or the settings, which the change feed
//! reports as "anything") can change them. Then every entry is resolved again (the registry, not
//! the project: a few hundred entries) and only the rows whose value or source changed are
//! patched and tinted. Any other commit: nothing. A full rebuild only on first show or a new
//! project.

use ecad_electrical::CmdError;
use ecad_electrical::libraries::says;
use ecad_model::document::sheet::unit_scale;
use ecad_model::geometry::units::decimal_text;
use ecad_model::registry::{Entry, Kind, Source};
use ecad_model::{Document, LengthUnit};
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, TableSource, Width};

pub(crate) const SETTING: ColumnId = ColumnId(0);
pub(crate) const GROUP: ColumnId = ColumnId(1);
pub(crate) const VALUE: ColumnId = ColumnId(2);
pub(crate) const FROM: ColumnId = ColumnId(3);
pub(crate) const KEY: ColumnId = ColumnId(4);

/// The words of a source on a badge.
pub(crate) fn source_word(s: Source) -> &'static str {
    match s {
        Source::Builtin => tr!("settings.standards_list.built_in"),
        Source::Standard => tr!("library.browser.standard"),
        Source::Project => tr!("inspector.checks_tab.project"),
        Source::Page => tr!("cables.detail.page"),
        Source::Object => tr!("checks.list.object"),
        Source::Symbol => tr!("commands.actions.symbol"),
        // A project symbol's own value, from its definition.
        Source::Definition => tr!("settings.standards_list.definition"),
    }
}

/// The name of a default in the language shown.
pub(crate) fn name_of(e: &Entry) -> String {
    crate::text::item_label(e.label)
}

/// A badge's tone: the built-in and the standard are quiet, the overrides stand out.
pub(crate) fn source_tone(s: Source) -> Tone {
    match s {
        Source::Builtin | Source::Standard | Source::Definition => Tone::Neutral,
        Source::Project | Source::Page => Tone::Ok,
        Source::Object | Source::Symbol => Tone::Provisional,
    }
}

/// Whether `e` is a length kept in millimetres whatever the project's unit: a line's weight and the sizes on a panel are
/// named and sold in millimetres.
fn in_millimetres(e: &Entry) -> bool {
    e.key.ends_with("_weight") || e.key.starts_with("panel.")
}

/// The length `mm` of `e` with the project's unit: `12.5 mm`, `0.4921 in`.
fn length_text(e: &Entry, mm: f64, unit: LengthUnit) -> String {
    millimetres_text(mm, if in_millimetres(e) { LengthUnit::Millimetre } else { unit })
}

/// The length `mm` in `unit`, with its sign: `80 mm`, `3.1496 in`.
pub(crate) fn millimetres_text(mm: f64, unit: LengthUnit) -> String {
    let places = match unit {
        LengthUnit::Millimetre => 3,
        LengthUnit::Inch => 4,
    };
    format!("{} {}", decimal_text(mm * unit_scale(unit), places), unit.sign())
}

/// What is typed for `e` as `setdefault` takes it. A length may name its unit (`5 mm`, `1/2 in`); without one it is in the
/// project's. Anything else goes on as it is typed, and so does what is not a length, to be refused there.
///
/// # Errors
/// A length outside the range `e` may have, which is said in the project's unit.
pub(crate) fn typed_value(e: &Entry, typed: &str, unit: LengthUnit) -> Result<String, CmdError> {
    let Kind::Length { min, max } = e.kind else { return Ok(box_stored(e.key, typed)) };
    let (mm, unit) = typed_millimetres(typed, if in_millimetres(e) { LengthUnit::Millimetre } else { unit });
    match mm.and_then(|x| in_range(x, &(min..=max))) {
        Some(x) => Ok(x.to_string()),
        None => Err(CmdError::refused(crate::text::format_id(
            "settings.standards_list.length_range",
            &[("setting", name_of(e)), ("from", length_text(e, min, unit)), ("to", length_text(e, max, unit))],
        ))),
    }
}

/// The length typed, in millimetres, and the unit it was typed in: the one it names, else `unit`. No length when it is none.
pub(crate) fn typed_millimetres(typed: &str, unit: LengthUnit) -> (Option<f64>, LengthUnit) {
    let lower = typed.trim().replace(',', ".").to_lowercase();
    let (number, unit) = [LengthUnit::Millimetre, LengthUnit::Inch]
        .into_iter()
        .find_map(|u| lower.strip_suffix(u.sign()).map(|n| (n.trim(), u)))
        .unwrap_or((lower.as_str(), unit));
    // A few digits of an inch are not a whole number of tenths of a millimetre: rounded to the micrometre.
    (ecad_canvas::session::parse_distance(number).map(|v| (v / unit_scale(unit) * 1000.0).round() / 1000.0), unit)
}

/// `mm` when it is in `range`. The ends of the range as they are said in inches count as in it.
pub(crate) fn in_range(mm: f64, range: &std::ops::RangeInclusive<f64>) -> Option<f64> {
    const NEAR: f64 = 0.005;
    (range.start() - NEAR..=range.end() + NEAR).contains(&mm).then(|| mm.clamp(*range.start(), *range.end()))
}

/// A word that is stored for a value that is left empty, and what a person reads in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Blank {
    stored: &'static str,
    pub(crate) words: &'static str,
}

/// The stored word that the default or the style field `key` has for an empty value. A box shows it empty, with the words as
/// its hint, and is left empty to store it.
pub(crate) fn blank_of(key: &str) -> Option<Blank> {
    match key {
        "rating.bundling"
        | "wiring.number_pattern"
        | "wiring.label_copy_colour"
        | "wiring.incoming_supply"
        | "wiring.incoming_protected_at"
        | "terminal_block.level.separator"
        | "front.cover.heading"
        | "colour"
        | "line_colour"
        | "fill" => Some(Blank { stored: "none", words: tr!("cables.editor.none") }),
        "tags.sub.separator" => Some(Blank { stored: "space", words: tr!("settings.blank.space") }),
        _ => None,
    }
}

/// What a box shows of the value of `key`: nothing for its word of an empty value.
pub(crate) fn box_text(key: &str, stored: &str) -> String {
    let blank = blank_of(key).is_some_and(|b| b.stored.eq_ignore_ascii_case(stored));
    if blank { String::new() } else { stored.to_string() }
}

/// What is stored for `typed` in the box of `key`: [`box_text`] the other way round.
pub(crate) fn box_stored(key: &str, typed: &str) -> String {
    match blank_of(key) {
        Some(b) if typed.trim().is_empty() => b.stored.to_string(),
        _ => typed.to_string(),
    }
}

/// A value as shown: a length with its unit, the project's (`unit`).
pub(crate) fn value_text(e: &Entry, r: &ecad_model::registry::Resolved<'_>, unit: LengthUnit) -> String {
    match r.value {
        ecad_model::registry::Value::Length(x) => length_text(e, x, unit),
        ecad_model::registry::Value::Number(x) => ecad_model::geometry::units::number_text(x, ""),
        _ if e.key.ends_with(".prefix") => ecad_electrical::fields::tag_prefix_shown(&r.text()),
        _ => r.text(),
    }
}

/// The word of a choice or a switch as a person reads it, in the language shown: `Shown` for a text's `yes`.
pub fn choice_shown(e: &Entry, word: &str) -> &'static str {
    use ecad_model::Word as _;
    use ecad_model::look::{PlaceSide, ShowAs};
    use ecad_model::objects::aid::BoxShows;
    let known = if e.key.starts_with("text.") && e.key.contains(".show") {
        ShowAs::parse(word).map(|s| crate::text::label(s.label()))
    } else if e.key == ecad_electrical::defaults::print::TAG_FORM.key {
        ecad_electrical::defaults::print::TagForm::parse(word).map(|f| match f {
            ecad_electrical::defaults::print::TagForm::Tag => tr!("cables.editor.tag"),
            ecad_electrical::defaults::print::TagForm::Full => tr!("inspector.texts.full_tag"),
        })
    } else if e.key == ecad_electrical::language::LANGUAGE.key {
        // A language is said in its own words, as in the choice of the interface's.
        use ecad_electrical::language::Language;
        Language::parse(word).map(|l| match l {
            Language::English => tr!("languages.english"),
            Language::German => tr!("languages.deutsch"),
            Language::French => tr!("languages.fran_ais"),
        })
    } else if e.key == ecad_drawing_style::defaults::text::PLACE_SIDE.key {
        PlaceSide::parse(word).map(|p| match p {
            PlaceSide::Under => tr!("settings.choice.under_the_description"),
            PlaceSide::Across => tr!("settings.choice.opposite_the_tag"),
        })
    } else if e.key == ecad_electrical::defaults::print::BOX_SHOWS.key {
        BoxShows::parse(word).map(|b| match b {
            BoxShows::Tag => tr!("cables.editor.tag"),
            BoxShows::Description => tr!("cables.editor.description"),
            BoxShows::Both => tr!("settings.choice.tag_and_description"),
        })
    } else {
        None
    };
    let word = || match e.kind {
        ecad_model::registry::Kind::Choice(words) => words.iter().copied().find(|w| *w == word),
        _ => ecad_model::naming::words::flag(word).map(ecad_model::naming::words::flag_word),
    };
    // A word has a message where its default gives it a meaning of its own, else one for every default that has it, else the
    // catalog has it as a sentence starts.
    let message = |w: &'static str| {
        let own = crate::text::known(&format!("settings.choice.{}.{w}", e.key));
        let shared = || crate::text::known(&format!("settings.choice.word.{w}"));
        let starts = || {
            let mut letters = w.chars();
            let first = letters.next()?.to_uppercase();
            crate::text::id_of(&first.chain(letters).collect::<String>()).map(crate::text::by_id)
        };
        own.or_else(shared).or_else(starts).unwrap_or_else(|| crate::text::label(w))
    };
    known.or_else(|| word().map(message)).unwrap_or_default()
}

/// A value as the person reads it: [`value_text`], with a choice's or a switch's word (stored as
/// written, `yes`, `left`) in the language shown. Not for an edit box, which takes the stored words.
pub(crate) fn value_shown(e: &Entry, value: &str) -> String {
    match e.kind {
        ecad_model::registry::Kind::Choice(_) | ecad_model::registry::Kind::Flag => choice_shown(e, value).to_string(),
        _ if is_connector_type(e) => crate::text::label(value).to_string(),
        _ if e.key == ecad_electrical::defaults::pages::COVER_BLOCKS.key => {
            crate::settings::cover::order_words(value).unwrap_or_else(|| value.to_string())
        }
        _ => match blank_of(e.key) {
            Some(b) if b.stored == value => b.words.to_string(),
            _ => value.to_string(),
        },
    }
}

/// One row: the entry and what the project resolves it to.
#[derive(Debug, Clone)]
struct Row {
    entry: &'static Entry,
    value: String,
    /// The name a stored type is read by.
    named: Option<String>,
    from: Source,
    /// The layer of the standard that says it, where no nearer level does.
    library: Option<String>,
}

impl Row {
    /// Where its value comes from: a library by its name, or the level.
    fn source(&self) -> &str {
        self.library.as_deref().unwrap_or_else(|| source_word(self.from))
    }

    fn shown(&self) -> String {
        value_shown(self.entry, self.named.as_deref().unwrap_or(&self.value))
    }
}

impl PartialEq for Row {
    fn eq(&self, o: &Row) -> bool {
        self.entry.key == o.entry.key && self.value == o.value && self.named == o.named && self.from == o.from && self.library == o.library
    }
}

/// The defaults Settings shows: the registry's, but for what is set in Publish.
pub(crate) fn entries() -> impl Iterator<Item = &'static Entry> {
    use ecad_electrical::defaults::print::IN_PUBLISH;
    let elsewhere = |e: &Entry| IN_PUBLISH.iter().any(|p| p.key == e.key);
    ecad_drawing_style::REGISTRY.entries().filter(move |e| !elsewhere(e))
}

fn row(doc: &Document, entry: &'static Entry) -> Row {
    let r = ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project());
    let value = value_text(entry, &r, doc.settings().length_unit);
    let library = matches!(r.from, Source::Builtin | Source::Standard).then(|| says::said_by(doc, entry.key)).flatten();
    Row { entry, named: type_named(doc, entry, &value), value, from: r.from, library: library.map(|l| l.name.to_string()) }
}

/// Whether `e` is a connector type, picked from the list of them.
pub(crate) fn is_connector_type(e: &Entry) -> bool {
    e.key == ecad_electrical::defaults::connectors::BUILDER_FAMILY.key
}

/// The name of the connector type `value` stands for, where `e` is one.
pub(crate) fn type_named(doc: &Document, e: &Entry, value: &str) -> Option<String> {
    is_connector_type(e).then(|| ecad_electrical::connectors::saved::shown(doc, value))
}

/// The table's widths under which the Key column, then the Group column too, are left out, so the others keep the room
/// they need.
pub(crate) const NARROW: f32 = 780.0;
pub(crate) const NARROWER: f32 = 480.0;
/// The Setting column's first width when the table is that narrow.
const SETTING_NARROW_W: f32 = 150.0;

/// The names of the defaults, in English: a table with room for it has them whole in every language.
static NAMES: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| entries().map(|e| e.label).collect());

/// The groups the defaults stand under, in English.
static GROUPS: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| entries().map(|e| e.group).collect());

/// The defaults as a table source. Keys are the registry's order.
#[derive(Debug)]
pub struct DefaultsSource {
    cols: Vec<Column>,
    /// The columns without Key (under [`NARROW`]) and without Group too (under [`NARROWER`]).
    cols_narrow: [Vec<Column>; 2],
    /// How many of those a table this wide shows: 0, 1 or 2 left out.
    pub(crate) narrow: usize,
    keys: Vec<u16>,
    rows: Vec<Row>,
}

impl Default for DefaultsSource {
    fn default() -> Self {
        let cols = vec![
            Column::read(SETTING.0, en!("settings.standards_list.setting"), Width::Initial(220.0)).words(&NAMES),
            Column::read(GROUP.0, en!("cables.cores.group"), Width::Initial(130.0)).words(&GROUPS).groupable(),
            Column::read(VALUE.0, en!("settings.sheets.value"), Width::Remainder),
            Column::read(FROM.0, en!("cables.list.from"), Width::Initial(130.0)).groupable(),
            Column::read(KEY.0, en!("library.browser.key"), Width::Initial(210.0)),
        ];
        Self {
            cols_narrow: [
                cols.iter().filter(|c| c.id != KEY).cloned().map(|c| Column { words: &[], ..c }).collect(),
                // Setting and Value alone share what is left of a short window beside the detail.
                cols.iter()
                    .filter(|c| c.id != KEY && c.id != GROUP)
                    .cloned()
                    .map(|c| if c.id == SETTING { Column { width: Width::Initial(SETTING_NARROW_W), words: &[], ..c } } else { c })
                    .collect(),
            ],
            cols,
            narrow: 0,
            keys: Vec::new(),
            rows: Vec::new(),
        }
    }
}

impl DefaultsSource {
    /// Every row from `doc` (first show, new project).
    pub fn build(&mut self, doc: &Document) {
        self.rows = entries().map(|e| row(doc, e)).collect();
        self.keys = (0..self.rows.len()).filter_map(|i| u16::try_from(i).ok()).collect();
    }

    /// Resolve every entry again and return the rows whose value or source changed.
    pub fn patch(&mut self, doc: &Document) -> Changed<u16> {
        let mut touched = Vec::new();
        for (i, e) in entries().enumerate() {
            let fresh = row(doc, e);
            match self.rows.get_mut(i) {
                Some(r) if *r == fresh => {}
                Some(r) => {
                    *r = fresh;
                    if let Ok(k) = u16::try_from(i) {
                        touched.push(k);
                    }
                }
                None => return Changed::All,
            }
        }
        if touched.is_empty() { Changed::Nothing } else { Changed::Keys(touched) }
    }

    /// The entry of row `key`.
    pub fn entry(&self, key: u16) -> Option<&'static Entry> {
        self.rows.get(usize::from(key)).map(|r| r.entry)
    }

    /// The row of the entry with this registry key.
    pub fn key_of(&self, registry_key: &str) -> Option<u16> {
        self.rows.iter().position(|r| r.entry.key == registry_key).and_then(|i| u16::try_from(i).ok())
    }

    /// The value of row `key` as the table shows it.
    pub fn value(&self, key: u16) -> Option<&str> {
        self.rows.get(usize::from(key)).map(|r| r.value.as_str())
    }

    /// The source of row `key`'s value.
    pub fn from(&self, key: u16) -> Option<Source> {
        self.rows.get(usize::from(key)).map(|r| r.from)
    }
}

impl TableSource for DefaultsSource {
    type Key = u16;

    fn columns(&self) -> &[Column] {
        match self.narrow {
            0 => &self.cols,
            n => &self.cols_narrow[(n - 1).min(1)],
        }
    }

    fn keys(&self) -> &[u16] {
        &self.keys
    }

    fn contains(&self, key: u16) -> bool {
        usize::from(key) < self.rows.len()
    }

    fn cell(&self, key: u16, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(usize::from(key)) else { return Cell::Empty };
        match col {
            SETTING => Cell::Text(name_of(r.entry)),
            GROUP => Cell::read(crate::text::label(r.entry.group)),
            VALUE => Cell::Text(r.shown()),
            FROM => Cell::Badge(r.source().to_string(), source_tone(r.from)),
            KEY => Cell::read(r.entry.key),
            _ => Cell::Empty,
        }
    }

    fn row_label(&self, key: u16, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(usize::from(key)).map(|r| format!("{}: {} ({})", r.entry.key, r.shown(), r.source())).unwrap_or_default()
    }

    fn chips(&self) -> &[&'static str] {
        // Names the table translates where it draws them.
        const CHIPS: &[&str] = &["Overridden"];
        CHIPS
    }

    fn chip(&self, key: u16, _chip: usize) -> bool {
        self.rows.get(usize::from(key)).is_some_and(|r| r.from != Source::Builtin)
    }
}
