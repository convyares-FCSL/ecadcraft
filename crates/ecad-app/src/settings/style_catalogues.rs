//! Settings ▸ Standard' style catalogues as column sets on the shared
//! table, and the shared style detail on the right.
//!
//! One [`CatalogueSource`] serves every catalogue (Text styles, Location boxes, Frames, and
//! Wire types): one row per style, built-in first, then the standard's own, then the
//! project's own; a column per field with the resolved value; the layer as a badge (a dot after a
//! built-in with overrides); and **Used by**, filled for the selected row only.
//!
//! **Update map.** Style records and the standard reach the change feed as the project
//! (`props_changes_since` holds `ObjectRef::Project`), like the defaults. Then the catalogue's
//! rows are read again (a style list, not the project) and only the rows that differ are patched;
//! a style added or deleted changes the keys (a patch of every row, never a rebuild). Any other
//! commit: nothing. A full build only on first show or another project. Used by is asked for the
//! selected row once per change count, never per frame.

use crate::AppError;
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{Select, TextEntry, Toggle};
use std::collections::BTreeMap;

use ecad_electrical::commands::input::Said;
use ecad_electrical::styles::commands::styles::{Deletestyle, DeletestyleParams, FieldParam, Promote, PromoteParams, Setstyle, SetstyleParams};
use ecad_electrical::styles::{self};
use ecad_model::StyleLayer;
use ecad_model::registry::Source;
use ecad_model::registry::styles::{Catalogue, Layer};
use ecad_model::{Document, StyleRef};
use ecad_widgets::pick::PickItem;
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, TableSource, Width};
use eframe::egui::{self, RichText};

use crate::settings::AuthorId as _;
use crate::settings::standards_list::{blank_of, box_stored, box_text, source_tone, source_word};
use crate::wires::colour;

/// How wide a field's name is before it wraps.
const LABEL_WIDTH: f32 = 150.0;
/// Entry widths: a field's value, a style's name.
const FIELD_WIDTH: f32 = 110.0;
const NAME_WIDTH: f32 = 160.0;
/// The cores' colours: the list as typed, and a box for each core, two in a row.
const CORES_WIDTH: f32 = 172.0;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub(crate) const DETAIL: &str = "ecad.standards.style";
pub const CONSEQUENCE: &str = "ecad.standards.style.consequence";
pub const NEW: &str = "ecad.standards.style.new";
pub const RENAME: &str = "ecad.standards.style.rename";
pub const DELETE: &str = "ecad.standards.style.delete";
pub(crate) const REPLACE_WITH: &str = "ecad.standards.style.replace_with";
pub(crate) const PROMOTE: &str = "ecad.standards.style.promote";

const NAME: ColumnId = ColumnId(0);
const LAYER: ColumnId = ColumnId(1);
/// Field columns start here, in the catalogue's field order; Used by is the last.
const FIRST_FIELD: u16 = 2;

/// A field's value as a table shows it: a length with its unit.
pub fn value_words(r: &ecad_model::registry::Resolved<'_>) -> String {
    match r.value {
        ecad_model::registry::Value::Length(x) => ecad_model::geometry::units::number_text(x, "mm"),
        ecad_model::registry::Value::Number(x) => ecad_model::geometry::units::number_text(x, ""),
        _ => r.text(),
    }
}

/// One style's row.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRow {
    pub id: StyleRef,
    pub name: String,
    pub layer: Layer,
    pub overridden: bool,
    /// Per field, in the catalogue's order: the value as shown and where it comes from.
    pub values: Vec<(String, Source)>,
}

fn rows_of(doc: &Document, cat: &Catalogue) -> Vec<StyleRow> {
    ecad_model::registry::styles::rows(doc, cat)
        .into_iter()
        .map(|r| {
            let values = cat
                .fields
                .iter()
                .map(|f| {
                    let v = ecad_model::registry::styles::field(doc, cat, &r.id, f, None);
                    // A text style's name of a style field reads better than its ID.
                    let shown = match f.kind {
                        ecad_model::registry::Kind::Style(c) => {
                            StyleRef::parse(&v.text()).map_or_else(|| v.text(), |id| ecad_model::registry::styles::name(doc, c, &id))
                        }
                        _ => value_words(&v),
                    };
                    (shown, v.from)
                })
                .collect();
            StyleRow { id: r.id, name: r.name, layer: r.layer, overridden: r.overridden, values }
        })
        .collect()
}

/// A catalogue as a table source. Keys are row positions.
#[derive(Debug)]
pub struct CatalogueSource {
    pub catalogue: &'static Catalogue,
    cols: Vec<Column>,
    keys: Vec<u16>,
    pub rows: Vec<StyleRow>,
    /// Used by of one row: (row, words).
    pub used: Option<(u16, String)>,
}

impl CatalogueSource {
    /// An empty source of `catalogue`.
    pub fn new(catalogue: &'static Catalogue) -> Self {
        let mut cols = vec![
            Column::read(NAME.0, en!("history.panel.name"), Width::Initial(170.0)),
            Column::read(LAYER.0, en!("library.browser.source"), Width::Initial(110.0)).groupable(),
        ];
        for (i, f) in catalogue.fields.iter().enumerate() {
            let id = FIRST_FIELD.saturating_add(u16::try_from(i).unwrap_or(u16::MAX - FIRST_FIELD));
            cols.push(Column::read(id, f.label, Width::Initial(95.0)));
        }
        cols.push(Column::read(Self::used_col(catalogue).0, en!("settings.style_catalogues.used_by"), Width::Remainder));
        Self { catalogue, cols, keys: Vec::new(), rows: Vec::new(), used: None }
    }

    fn used_col(c: &Catalogue) -> ColumnId {
        ColumnId(FIRST_FIELD.saturating_add(u16::try_from(c.fields.len()).unwrap_or(0)))
    }

    /// Every row from `doc` (first show, another project).
    pub fn build(&mut self, doc: &Document) {
        self.rows = rows_of(doc, self.catalogue);
        self.keys = (0..self.rows.len()).filter_map(|i| u16::try_from(i).ok()).collect();
        self.used = None;
    }

    /// Read the rows again and return those that differ (every row when one was added or removed).
    pub fn patch(&mut self, doc: &Document) -> Changed<u16> {
        let fresh = rows_of(doc, self.catalogue);
        if fresh.len() != self.rows.len() || fresh.iter().zip(&self.rows).any(|(a, b)| a.id != b.id) {
            self.rows = fresh;
            self.keys = (0..self.rows.len()).filter_map(|i| u16::try_from(i).ok()).collect();
            self.used = None;
            return Changed::All;
        }
        let mut touched = Vec::new();
        for (i, (new, old)) in fresh.into_iter().zip(self.rows.iter_mut()).enumerate() {
            if new != *old {
                *old = new;
                if let Ok(k) = u16::try_from(i) {
                    touched.push(k);
                }
            }
        }
        if !touched.is_empty() {
            self.used = None;
        }
        if touched.is_empty() { Changed::Nothing } else { Changed::Keys(touched) }
    }

    /// The row of style `id`.
    pub fn key_of(&self, id: &StyleRef) -> Option<u16> {
        self.rows.iter().position(|r| r.id == *id).and_then(|i| u16::try_from(i).ok())
    }

    /// The row at `key`.
    pub fn row(&self, key: u16) -> Option<&StyleRow> {
        self.rows.get(usize::from(key))
    }
}

impl TableSource for CatalogueSource {
    type Key = u16;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[u16] {
        &self.keys
    }

    fn contains(&self, key: u16) -> bool {
        usize::from(key) < self.rows.len()
    }

    fn cell(&self, key: u16, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(usize::from(key)) else { return Cell::Empty };
        if col == NAME {
            return Cell::Text(r.name.clone());
        }
        if col == LAYER {
            let tone = match r.layer {
                Layer::Builtin if r.overridden => Tone::Ok,
                Layer::Builtin | Layer::Standard => Tone::Neutral,
                Layer::Project => Tone::Ok,
            };
            let dot = if r.overridden { " •" } else { "" };
            return Cell::Badge(format!("{}{dot}", crate::text::label(r.layer.badge())), tone);
        }
        if col == Self::used_col(self.catalogue) {
            return match &self.used {
                Some((k, w)) if *k == key => Cell::Text(w.clone()),
                _ => Cell::read("—"),
            };
        }
        let i = usize::from(col.0.saturating_sub(FIRST_FIELD));
        // A switch and an empty value are read in words, never as they are stored.
        let flag = self.catalogue.fields.get(i).is_some_and(|f| matches!(f.kind, ecad_model::registry::Kind::Flag));
        let words = |v: &str| match ecad_model::naming::words::flag(v).filter(|_| flag) {
            Some(true) => tr!("sure.yes").to_string(),
            Some(false) => tr!("sure.no").to_string(),
            None if v == "none" => tr!("cables.editor.none").to_string(),
            None => v.to_string(),
        };
        match r.values.get(i) {
            Some((v, Source::Builtin)) => Cell::read(words(v)),
            Some((v, _)) => Cell::Text(words(v)),
            None => Cell::Empty,
        }
    }

    fn row_label(&self, key: u16, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(usize::from(key)).map(|r| format!("{} {} ({})", self.catalogue.catalogue, r.name, r.layer.badge())).unwrap_or_default()
    }

    fn chips(&self) -> &[&'static str] {
        // Names the table translates where it draws them.
        const CHIPS: &[&str] = &["Overridden"];
        CHIPS
    }

    fn chip(&self, key: u16, _chip: usize) -> bool {
        self.rows.get(usize::from(key)).is_some_and(|r| r.overridden || r.values.iter().any(|(_, s)| *s != Source::Builtin))
    }
}

/// What the style detail shows of one style, read in one go.
#[derive(Debug, Clone)]
pub struct Detail {
    pub id: StyleRef,
    pub name: String,
    pub layer: Layer,
    /// Per field: label, key, the chain (Built-in, Standard, Project) and the value in use.
    pub fields: Vec<FieldDetail>,
    pub has_standard: bool,
    /// Explicit + implicit users, and the explicit users in words.
    pub users: (usize, String),
}

#[derive(Debug, Clone)]
pub struct FieldDetail {
    pub key: &'static str,
    pub label: &'static str,
    pub builtin: String,
    /// The built-in value as it is stored.
    pub stored_builtin: String,
    pub standard: Option<String>,
    pub project: Option<String>,
    pub from: Source,
    pub current: String,
}

/// Read the detail of style `id` of `cat`.
pub fn detail(doc: &Document, cat: &Catalogue, id: &StyleRef) -> Detail {
    use ecad_model::StyleLayer;
    let fields = cat
        .fields
        .iter()
        .map(|f| {
            let r = ecad_model::registry::styles::field(doc, cat, id, f, None);
            let at = |l| {
                ecad_model::registry::styles::record(doc, l, cat.catalogue, id).and_then(|rec| ecad_model::registry::styles::record_text(rec, f.key))
            };
            let builtin = cat.builtin(id).and_then(|b| b.value(f.key)).unwrap_or_else(|| f.builtin());
            let builtin = ecad_model::registry::Resolved { value: builtin, from: Source::Builtin };
            FieldDetail {
                key: f.key,
                label: f.label,
                builtin: value_words(&builtin),
                stored_builtin: builtin.text(),
                standard: at(StyleLayer::Standard),
                project: at(StyleLayer::Project),
                from: r.from,
                current: r.text(),
            }
        })
        .collect();
    let c = styles::users(doc, cat, id);
    let boxes = styles::box_users(doc, cat.catalogue, id).len();
    let explicit = ecad_electrical::styles::commands::styles::users_words(&styles::explicit_users(doc, cat, id), boxes);
    let layer = ecad_model::registry::styles::rows(doc, cat).into_iter().find(|r| r.id == *id).map_or(Layer::Project, |r| r.layer);
    Detail {
        id: id.clone(),
        name: ecad_model::registry::styles::name(doc, cat, id),
        layer,
        fields,
        has_standard: doc.standard().is_some(),
        users: (c.explicit + c.implicit, explicit),
    }
}

/// `31 objects use 24 V DC. Colour BU → RD.`: what a change does, said first.
pub fn consequence(cat: &Catalogue, d: &Detail, field: &str, from: &str, to: &str) -> String {
    let noun = match cat.catalogue {
        ecad_model::StyleCatalogue::Text => tr!("settings.style_catalogues.texts_owners"),
        ecad_model::StyleCatalogue::Location => tr!("settings.style_catalogues.location_boxes"),
        ecad_model::StyleCatalogue::Wire => "wires",
        _ => "objects",
    };
    let label = cat.field(field).map_or(field, |f| f.label);
    let who = match d.users.0 {
        1 => tr!("settings.style_catalogues.n1_of_the_noun_uses_name", noun = noun.to_string(), name = d.name.to_string()),
        n => tr!("settings.style_catalogues.n_noun_use_name", n = n.to_string(), noun = noun.to_string(), name = d.name.to_string()),
    };
    format!("{who}. {label} {from} → {to}.")
}

/// What the detail asks the screen for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DetailAction {
    /// Run this command line, or say why it could not be written.
    Run(Result<String, AppError>),
}

/// The detail's typing state.
#[derive(Debug, Default)]
pub struct DetailState {
    /// The field being edited and its text.
    pub field: Option<&'static str>,
    pub edit: String,
    /// The text was sent to be written: it is dropped once it was not refused.
    sent: bool,
    /// Edit at the standard level (when there is a standard), else the project.
    pub at_standard: bool,
    /// New style / Rename name, Delete's replacement.
    pub name: Option<(bool, String)>,
    pub replace: Option<String>,
    pub error: Option<String>,
}

/// `C`'s line for `params`, as a detail action (a call that cannot be written says why).
fn run<C: ecad_electrical::commands::request::Request>(params: &C::Params) -> DetailAction {
    DetailAction::Run(ecad_engine::commands::line::<C>(params).map_err(AppError::from))
}

/// A `setstyle` naming the detail's style in its catalogue.
pub(crate) fn setstyle(cat: &Catalogue, d: &Detail) -> SetstyleParams {
    SetstyleParams { catalogue: cat.catalogue, id: Some(d.id.text()), name: None, new: None, copy_of: None, rename: None, fields: None, layer: None }
}

/// Draw the style detail of `d`: the consequence line first, then each field's
/// chain with its editor and Reset per level, then New style from this, Rename, Delete… and
/// Promote to standard. Returns the command lines to run.
pub(crate) fn show_detail(
    ui: &mut egui::Ui, cat: &Catalogue, d: &Detail, st: &mut DetailState, writable: bool, others: &[(String, String)],
) -> Vec<DetailAction> {
    let mut out = Vec::new();
    if std::mem::take(&mut st.sent) && st.error.is_none() {
        st.field = None;
    }
    let level = if st.at_standard && d.has_standard { StyleLayer::Standard } else { StyleLayer::Project };
    // The consequence line comes first.
    if let Some(field) = st.field
        && let Some(f) = d.fields.iter().find(|f| f.key == field)
        && st.edit.trim() != f.current
        && !st.edit.trim().is_empty()
    {
        let words = |v: &str| blank_of(f.key).filter(|_| box_text(f.key, v).is_empty()).map_or_else(|| v.to_string(), |b| b.words.to_string());
        let line = consequence(cat, d, field, &words(&f.current), &words(st.edit.trim()));
        let r = ui.label(RichText::new(line).small());
        ecad_widgets::prim::author_id(&r, CONSEQUENCE);
    }
    ui.label(RichText::new(&d.name).strong()).on_hover_text(d.id.text());
    ui.label(RichText::new(format!("{} · {}", crate::text::label(cat.one), layer_words(d.layer))).small());
    ui.add_space(ecad_widgets::tokens::space::S);
    level_row(ui, d, st, writable);
    let is_wire = cat.catalogue == ecad_model::StyleCatalogue::Wire;
    // A stored word as a person reads it; what is typed freely is as it stands.
    let said = |key: &str, v: &str| if is_wire { super::wire_types::word_shown(key, v) } else { v.to_string() };
    egui::Grid::new(("ecad.standards.style.fields", cat.catalogue)).num_columns(3).spacing([10.0, 4.0]).show(ui, |ui| {
        for f in &d.fields {
            let chain = tr!(
                "settings.style_catalogues.built_in_builtin_standard_project",
                builtin = said(f.key, &f.builtin),
                standard =
                    (f.standard.as_ref().map_or(String::new(), |v| tr!("settings.style_catalogues.standard_v", v = said(f.key, v)))).to_string(),
                project = (f.project.as_ref().map_or(String::new(), |v| tr!("settings.style_catalogues.project_v", v = said(f.key, v)))).to_string()
            );
            // The levels under the field's name, so its value is always in view.
            ui.vertical(|ui| {
                ui.set_max_width(LABEL_WIDTH);
                ui.add(egui::Label::new(RichText::new(crate::text::label(f.label)).small()).wrap());
                if f.standard.is_some() || f.project.is_some() {
                    ui.add(egui::Label::new(RichText::new(chain).small().weak()).wrap());
                }
            });
            let name = format!("{DETAIL}.field.{}", f.key);
            // An id of its own: the line that comes over the fields while one is typed must not take the keyboard from it.
            let own = egui::Id::unique((&name, cat.catalogue));
            let editing = st.field == Some(f.key);
            let mut text = if editing { st.edit.clone() } else { f.current.clone() };
            let mut picked = None;
            let flag = cat.field(f.key).is_some_and(|x| matches!(x.kind, ecad_model::registry::Kind::Flag));
            let r = if flag {
                let mut on = ecad_model::naming::words::flag(&text).unwrap_or(false);
                let r = Toggle::new(&mut on, crate::text::label(f.label)).author_id(&name).read_only(!writable).show(ui);
                text = ecad_model::naming::words::flag_word(on).to_string();
                r
            } else if writable && let Some(words) = super::wire_types::words_of(f.key).filter(|_| is_wire) {
                let shown: Vec<String> = words.iter().map(|w| said(f.key, w)).collect();
                let names: Vec<&str> = shown.iter().map(String::as_str).collect();
                let mut at = words.iter().position(|w| *w == text).unwrap_or(usize::MAX);
                let r = Select::new(&mut at, &names, crate::text::label(f.label)).author_id(&name).width(FIELD_WIDTH).show(ui);
                picked = words.get(at).filter(|w| **w != text).map(|w| (*w).to_string());
                r
            } else if writable && is_wire && f.key == "line_colour" {
                let words = ["ink", "wire"];
                let first = words.map(|value| PickItem { text: said(f.key, value), value: value.into(), ..PickItem::default() });
                let offers = colour::single(first.to_vec(), text.clone());
                let now = text.clone();
                let mut shown = if words.contains(&text.as_str()) { said(f.key, &text) } else { text.clone() };
                let entry = TextEntry::new(&mut shown, crate::text::label(f.label)).id(own).width(FIELD_WIDTH);
                let (r, code) = ui.horizontal(|ui| colour::entry(ui, entry, &offers, &now, &name)).inner;
                text = words.iter().find(|w| said(f.key, w) == shown).map_or(shown, |w| (*w).to_string());
                picked = code;
                r
            } else if writable && cat.catalogue == ecad_model::StyleCatalogue::Cable && f.key == "core_colours" {
                let now = text.clone();
                ui.vertical(|ui| {
                    ui.set_max_width(CORES_WIDTH);
                    let r = TextEntry::new(&mut text, crate::text::label(f.label)).author_id(&name).id(own).width(CORES_WIDTH).show(ui);
                    picked = colour::cores(ui, &name, &now);
                    r
                })
                .inner
            } else {
                ui.horizontal(|ui| {
                    crate::shell::web::beside(ui, &name, f.key, &f.current, |ui, _| {
                        let hint = blank_of(f.key).map_or("", |b| b.words);
                        let mut shown = box_text(f.key, &text);
                        let entry =
                            TextEntry::new(&mut shown, crate::text::label(f.label)).author_id(&name).id(own).placeholder(hint).width(FIELD_WIDTH);
                        let r = ui.add_enabled_ui(writable, |ui| entry.show(ui)).inner;
                        text = box_stored(f.key, &shown);
                        r
                    })
                })
                .inner
            };
            // What is picked or switched is written at once, what is typed when its box is left; Esc puts it back.
            let picked = picked.map(|to| text = to).is_some() || (flag && r.changed());
            if r.changed() || picked {
                st.field = Some(f.key);
                st.edit = text;
            }
            let typed = st.field == Some(f.key) && r.lost_focus();
            if typed && ecad_widgets::keys::take_escape(ui.ctx()) {
                st.field = None;
            } else if writable && (picked || typed) && st.edit.trim() != f.current {
                let fields = BTreeMap::from([(f.key.to_string(), Some(FieldParam::of_text(st.edit.trim())))]);
                out.push(run::<Setstyle>(&SetstyleParams { layer: Some(Said(level)), fields: Some(fields), ..setstyle(cat, d) }));
                st.sent = true;
            }
            let at_level = if level == StyleLayer::Standard { &f.standard } else { &f.project };
            ui.horizontal(|ui| {
                if at_level.is_some() {
                    let reset = format!("{DETAIL}.reset.{}.{}", level.word(), f.key);
                    let r = ui.add_enabled(writable, egui::Button::new(tr!("inspector.reset")).small());
                    ecad_widgets::prim::author_id(&r, &reset);
                    if r.clicked() {
                        let fields = BTreeMap::from([(f.key.to_string(), None)]);
                        out.push(run::<Setstyle>(&SetstyleParams { layer: Some(Said(level)), fields: Some(fields), ..setstyle(cat, d) }));
                    }
                }
            });
            ui.end_row();
        }
    });
    ui.add_space(ecad_widgets::tokens::space::S);
    ui.label(
        RichText::new(tr!(
            "settings.style_catalogues.used_by_users_users2",
            users = d.users.0.to_string(),
            users2 = (if d.users.1.is_empty() { tr!("settings.style_catalogues.none_of_their_own") } else { &d.users.1 }).to_string()
        ))
        .small(),
    );
    out.extend(foot(ui, cat, d, st, writable, others));
    out
}

/// The level a change is written at, where the project has a standard.
pub(crate) fn level_row(ui: &mut egui::Ui, d: &Detail, st: &mut DetailState, writable: bool) {
    if d.has_standard {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("settings.style_catalogues.change_at")).small());
            for (on, word) in [(false, tr!("inspector.checks_tab.project")), (true, tr!("library.browser.standard"))] {
                let name = format!("{DETAIL}.level.{}", word.to_lowercase());
                let r = ui.selectable_label(st.at_standard == on, word);
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, writable, st.at_standard == on, word));
                ecad_widgets::prim::author_id(&r, &name);
                if r.clicked() {
                    st.at_standard = on;
                }
            }
        });
    } else {
        ui.label(RichText::new(tr!("settings.style_catalogues.standard_level_make_a_standard_to")).small().weak());
    }
}

/// New style from this, Rename, Delete… with what takes its place, and Promote to standard, and why the last was refused. A
/// frame is copied by its page, with its title block; what uses it is told in whole sentences.
pub(crate) fn foot(
    ui: &mut egui::Ui, cat: &Catalogue, d: &Detail, st: &mut DetailState, writable: bool, others: &[(String, String)],
) -> Vec<DetailAction> {
    let mut out = Vec::new();
    let is_frame = cat.catalogue == ecad_model::StyleCatalogue::Frame;
    let level = if st.at_standard && d.has_standard { StyleLayer::Standard } else { StyleLayer::Project };
    ui.horizontal_wrapped(|ui| {
        if !is_frame
            && ui.add_enabled(writable, egui::Button::new(tr!("settings.style_catalogues.new_style_from_this")).small()).with_author_id(NEW).clicked()
        {
            st.name = Some((true, tr!("settings.style_catalogues.name_copy", name = d.name.to_string())));
        }
        let own = !d.id.is_builtin();
        if own && ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.rename")).small()).with_author_id(RENAME).clicked() {
            st.name = Some((false, d.name.clone()));
        }
        if own && ui.add_enabled(writable, egui::Button::new(tr!("settings.pages.delete")).small()).with_author_id(DELETE).clicked() {
            st.replace = Some(others.first().map(|o| o.0.clone()).unwrap_or_default());
        }
        if own
            && d.has_standard
            && d.layer == Layer::Project
            && ui
                .add_enabled(writable, egui::Button::new(tr!("settings.style_catalogues.promote_to_standard")).small())
                .with_author_id(PROMOTE)
                .clicked()
        {
            out.push(run::<Promote>(&PromoteParams { key: None, catalogue: Some(cat.catalogue), id: Some(d.id.text()), name: None }));
        }
    });
    if let Some((new, text)) = &mut st.name {
        let is_new = *new;
        let mut go = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let id = format!("{DETAIL}.name");
            let r = TextEntry::new(text, tr!("history.panel.name")).author_id(&id).width(NAME_WIDTH).show(ui);
            go = ui.small_button(if is_new { tr!("plc.slot_editor.add") } else { tr!("commands.actions.rename") }).clicked()
                || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel = ui.small_button(tr!("agent.undo_session.cancel")).clicked() || crate::shell::keys::escape_pressed(ui.ctx());
        });
        if go {
            let n = Some(text.trim().to_string());
            out.push(run::<Setstyle>(&if is_new {
                SetstyleParams { id: None, new: Some(true), name: n, copy_of: Some(d.id.text()), layer: Some(Said(level)), ..setstyle(cat, d) }
            } else {
                SetstyleParams { rename: n, ..setstyle(cat, d) }
            }));
        }
        if go || cancel {
            st.name = None;
        }
    }
    if let Some(pick) = &mut st.replace {
        let users = d.users.1.clone();
        // The accessories of a part type keep its name: nothing takes its place.
        let keeps_name = cat.catalogue == ecad_model::StyleCatalogue::PartType;
        ui.label(
            RichText::new(if users.is_empty() {
                tr!("settings.style_catalogues.delete_name", name = d.name.to_string())
            } else if is_frame {
                tr!("settings.frames.delete_replace_with", used = users, name = d.name.to_string())
            } else if keeps_name {
                tr!("settings.style_catalogues.delete_name_kept", name = d.name.to_string())
            } else {
                tr!("settings.style_catalogues.users_use_name_replace_with", users = users.to_string(), name = d.name.to_string())
            })
            .small(),
        );
        let mut go = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let names: Vec<&str> = others.iter().map(|o| o.1.as_str()).collect();
            let mut at = others.iter().position(|o| o.0 == *pick).unwrap_or(usize::MAX);
            if !keeps_name
                && Select::new(&mut at, &names, tr!("settings.style_catalogues.replace_with"))
                    .author_id(REPLACE_WITH)
                    .placeholder(pick.as_str())
                    .width(NAME_WIDTH)
                    .show(ui)
                    .changed()
                && let Some((oid, _)) = others.get(at)
            {
                *pick = oid.clone();
            }
            go = ui.small_button(tr!("commands.actions.delete")).clicked();
            cancel = ui.small_button(tr!("agent.undo_session.cancel")).clicked() || crate::shell::keys::escape_pressed(ui.ctx());
        });
        if go {
            let replace_with = (!keeps_name && !users.is_empty() && !pick.is_empty()).then(|| pick.clone());
            out.push(run::<Deletestyle>(&DeletestyleParams { catalogue: cat.catalogue, id: Some(d.id.text()), name: None, replace_with }));
        }
        if go || cancel {
            st.replace = None;
        }
    }
    if let Some(e) = &st.error {
        ui.label(RichText::new(e).small().color(ui.visuals().error_fg_color));
    }
    out
}

/// Where a style's record is, in words.
fn layer_words(l: Layer) -> &'static str {
    match l {
        Layer::Builtin => tr!("settings.style_catalogues.badge_built_in"),
        Layer::Standard => tr!("library.browser.standard"),
        Layer::Project => tr!("settings.style_catalogues.badge_project_only"),
    }
}

/// The tone of a field's source on a badge.
pub fn tone(s: Source) -> Tone {
    source_tone(s)
}

/// The words of a field's source.
pub fn word(s: Source) -> &'static str {
    source_word(s)
}
