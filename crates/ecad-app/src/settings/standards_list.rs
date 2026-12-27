//! Settings ▸ Standards as column sets on the shared table: every default of the
//! registry with its value and an origin badge, but for those Publish sets ([`entries`]). The style catalogues (text styles
//! among them, one row per style, not per kind) are [`crate::settings::style_catalogues`].
//!
//! **Update map.** The rows show the project's values (resolved at project scope), so only a
//! commit that touched the project (a project property, or the settings, which the change feed
//! reports as "anything") can change them. Then every entry is resolved again (the registry, not
//! the project: a few hundred entries) and only the rows whose value or source changed are
//! patched and tinted. Any other commit: nothing. A full rebuild only on first show or a new
//! project.

use ecad_model::Document;
use ecad_model::registry::{Entry, Source};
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

/// A badge's tone: the built-in and the standard are quiet, the overrides stand out.
pub(crate) fn source_tone(s: Source) -> Tone {
    match s {
        Source::Builtin | Source::Standard | Source::Definition => Tone::Neutral,
        Source::Project | Source::Page => Tone::Ok,
        Source::Object | Source::Symbol => Tone::Provisional,
    }
}

/// A value as shown: a length with its unit.
pub(crate) fn value_text(e: &Entry, r: &ecad_model::registry::Resolved<'_>) -> String {
    match r.value {
        ecad_model::registry::Value::Length(x) => ecad_model::geometry::units::number_text(x, "mm"),
        ecad_model::registry::Value::Number(x) => ecad_model::geometry::units::number_text(x, ""),
        _ if e.key.ends_with(".prefix") => ecad_electrical::fields::tag_prefix_shown(&r.text()),
        _ => r.text(),
    }
}

/// A value as the person reads it: [`value_text`], with a choice's or a switch's word (stored as
/// written, `yes`, `left`) in the language shown. Not for an edit box, which takes the stored words.
pub(crate) fn value_shown(e: &Entry, value: &str) -> String {
    match e.kind {
        ecad_model::registry::Kind::Choice(_) | ecad_model::registry::Kind::Flag => crate::text::label(value).to_string(),
        // An empty list's word.
        ecad_model::registry::Kind::Parsed { .. } if value == "none" => crate::text::label(value).to_string(),
        _ => value.to_string(),
    }
}

/// One row: the entry and what the project resolves it to.
#[derive(Debug, Clone)]
struct Row {
    entry: &'static Entry,
    value: String,
    from: Source,
}

impl PartialEq for Row {
    fn eq(&self, o: &Row) -> bool {
        self.entry.key == o.entry.key && self.value == o.value && self.from == o.from
    }
}

/// The defaults Settings shows: the registry's, but for what is set in Publish.
pub(crate) fn entries() -> impl Iterator<Item = &'static Entry> {
    let in_publish = |e: &Entry| ecad_electrical::defaults::print::IN_PUBLISH.iter().any(|p| p.key == e.key);
    ecad_drawing_style::REGISTRY.entries().filter(move |e| !in_publish(e))
}

fn row(doc: &Document, entry: &'static Entry) -> Row {
    let r = ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project());
    Row { entry, value: value_text(entry, &r), from: r.from }
}

/// The table's widths under which the Key column, then the Group column too, are left out, so the others keep the room
/// they need.
pub(crate) const NARROW: f32 = 640.0;
pub(crate) const NARROWER: f32 = 480.0;
/// The Setting column's first width when the table is that narrow.
const SETTING_NARROW_W: f32 = 150.0;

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
            Column::read(SETTING.0, en!("settings.standards_list.setting"), Width::Initial(220.0)),
            Column::read(GROUP.0, en!("reports.panel.group"), Width::Initial(130.0)).groupable(),
            Column::read(VALUE.0, en!("settings.sheets.value"), Width::Remainder),
            Column::read(FROM.0, en!("cables.list.from"), Width::Initial(90.0)).groupable(),
            Column::read(KEY.0, en!("library.browser.key"), Width::Initial(210.0)),
        ];
        Self {
            cols_narrow: [
                cols.iter().filter(|c| c.id != KEY).cloned().collect(),
                // Setting and Value alone share what is left of a short window beside the detail.
                cols.iter()
                    .filter(|c| c.id != KEY && c.id != GROUP)
                    .cloned()
                    .map(|c| if c.id == SETTING { Column { width: Width::Initial(SETTING_NARROW_W), ..c } } else { c })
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
            SETTING => Cell::Text(crate::text::label(r.entry.label).to_string()),
            GROUP => Cell::read(crate::text::label(r.entry.group)),
            VALUE => Cell::Text(value_shown(r.entry, &r.value)),
            FROM => Cell::Badge(source_word(r.from).to_string(), source_tone(r.from)),
            KEY => Cell::read(r.entry.key),
            _ => Cell::Empty,
        }
    }

    fn row_label(&self, key: u16, _: &ecad_widgets::table::Words) -> String {
        self.rows
            .get(usize::from(key))
            .map(|r| format!("{}: {} ({})", r.entry.key, value_shown(r.entry, &r.value), source_word(r.from)))
            .unwrap_or_default()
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
