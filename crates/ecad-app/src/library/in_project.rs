//! Library ▸ Libraries ▸ In this project: for each group, which layer of the project's standard counts and which of them has anything of it.
//! A group of a layer is turned off and on here, and the one picked shows what the project gets of it and from whom.
//!
//! It reads the project's own copies ([`ecad_electrical::libraries::says`]) and no library file. Only how many symbols a library has is known
//! from the libraries of this computer.
//!
//! **Update map:** the rows are worked out again when the project or the shelf changed, another group is picked or the language is another.

use std::collections::BTreeSet;

use ecad_drawing_style::REGISTRY;
use ecad_electrical::libraries::commands::things;
use ecad_electrical::libraries::says::{self, What};
use ecad_engine::libraries::{Group, Holds, Shelf};
use ecad_model::registry::{Resolved, Source};
use ecad_model::{Document, LibraryGroup, LibraryId, Word as _};
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::{self, Button, Kind};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, TableEvent, Width};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, RichText};

use super::libraries::{Rows, Seen, Sheet, group_name, rows_h, small};
use super::standard_change::Wanted;
use crate::shell::app::App;
use crate::shell::bar;
use crate::workspace::panels::Stack;

/// Stable ids (author ids).
pub const TABLE: &str = "ecad.libraries.project.groups";
pub const STANDARD: &str = "ecad.libraries.project.standard";
/// Each link that shows the rest of a library's values: this, a point and the library's ID.
pub const MORE: &str = "ecad.libraries.project.more";

/// How many values of a library are shown before the rest is asked for.
const FIRST: usize = 6;
/// The columns before those of the layers. Each layer has two: its switch and what it holds.
const BEFORE: u16 = 2;

/// A layer of the project's standard.
#[derive(Debug, Clone)]
struct Layer {
    id: LibraryId,
    name: String,
    /// Its name and number, as its column is headed.
    title: String,
    /// It gives the last answer: nothing of it is turned off.
    lowest: bool,
    off: BTreeSet<LibraryGroup>,
}

/// What the project gets of a group from one library, or says itself.
#[derive(Debug, Clone)]
struct Part {
    /// The library; `None` for the project's own.
    from: Option<LibraryId>,
    title: String,
    values: Vec<(String, String)>,
}

/// The state of the tab.
#[derive(Debug)]
pub(crate) struct InProject {
    sheet: Sheet,
    pub(crate) group: LibraryGroup,
    layers: Vec<Layer>,
    parts: Vec<Part>,
    /// The libraries whose values are shown to the last.
    whole: BTreeSet<Option<LibraryId>>,
    seen: Option<(Seen, LibraryGroup)>,
}

impl Default for InProject {
    fn default() -> Self {
        InProject {
            sheet: Sheet::new(TABLE, en!("libraries.what_it_goes_by")),
            group: LibraryGroup::Symbols,
            layers: Vec::new(),
            parts: Vec::new(),
            whole: BTreeSet::new(),
            seen: None,
        }
    }
}

/// What `what` is called.
pub(crate) fn name_of(doc: &Document, what: &What) -> String {
    let field = |c: ecad_model::StyleCatalogue, key: &str| {
        let found = REGISTRY.catalogue(c).and_then(|cat| cat.field(key));
        crate::text::name_in_item(found.map_or(key, |f| f.label))
    };
    match what {
        What::Value(key) => REGISTRY.known(key).map_or_else(|| key.clone(), crate::settings::standards_list::name_of),
        What::Field(c, key) => {
            let of = REGISTRY.catalogue(*c).map_or_else(|| c.to_string(), |cat| crate::text::label(cat.one).to_string());
            format!("{of}, {}", field(*c, key))
        }
        What::Style(c, id, key) => {
            let of = REGISTRY.catalogue(*c).map_or_else(|| id.text(), |cat| ecad_model::registry::styles::name(doc, cat, id));
            format!("{}, {}", crate::text::item_label(&of), field(*c, key))
        }
        What::Row(_, key) => key.to_string(),
        What::Check(kind) => crate::text::label(kind.words()).to_string(),
        What::Rule(field) => crate::text::label(field.label()).to_string(),
        What::StandIn(key) => {
            ecad_electrical::symbols::catalogue::by_key(key.as_str()).map_or_else(|| key.to_string(), |s| crate::text::label(s.name).to_string())
        }
    }
}

/// The value `said` of `what`, as a person reads it: a symbol by its name, where a library of this computer has it.
pub(crate) fn value_of(doc: &Document, shelf: &Shelf, what: &What, said: &str) -> String {
    use crate::settings::{standards_list as list, style_catalogues as styles};
    match what {
        What::Value(key) => {
            let Some((e, value)) = REGISTRY.known(key).and_then(|e| Some((e, e.parse(said)?))) else { return said.to_string() };
            let text = list::value_text(e, &Resolved { value, from: Source::Builtin }, doc.settings().length_unit);
            list::value_shown(e, &list::type_named(doc, e, &text).unwrap_or(text))
        }
        What::Field(c, key) | What::Style(c, _, key) => {
            let field = REGISTRY.catalogue(*c).and_then(|cat| cat.field(key));
            let value = field.and_then(|f| ecad_model::registry::parse_value(f.kind, said));
            value.map_or_else(|| said.to_string(), |value| styles::value_words(&Resolved { value, from: Source::Builtin }))
        }
        What::Check(_) => {
            if ecad_model::naming::words::flag(said) == Some(true) { tr!("simulation.state.on") } else { tr!("simulation.state.off") }.to_string()
        }
        What::StandIn(_) => {
            let of = |id: &LibraryId| shelf.named(&format!("{}:{said}", id.hex()))?.ok();
            doc.standard_layers().find_map(|(id, _)| of(&id)).map_or_else(|| said.to_string(), |s| s.about.name.clone())
        }
        What::Row(..) | What::Rule(_) => said.to_string(),
    }
}

/// How many symbols the library `id` has, where it is open on this computer.
fn symbols_of(shelf: &Shelf, id: LibraryId) -> usize {
    let listed = shelf.listed();
    let layer = listed.iter().filter_map(|l| l.read.as_ref()).flat_map(|r| &r.layers).find(|l| l.id == id);
    let holds = layer.and_then(|l| l.groups.iter().find(|(g, _)| *g == Group::Symbols));
    holds.and_then(|(_, h)| h.iter().find(|(what, _)| *what == Holds::Symbols)).map_or(0, |(_, n)| *n)
}

impl InProject {
    fn fill(&mut self, doc: &Document, shelf: &Shelf) {
        let holds: Vec<_> = says::held(doc).into_iter().collect();
        self.layers = doc
            .standard_layers()
            .map(|(id, l)| Layer { id, name: l.name.to_string(), title: l.named(), lowest: l.stands_on.is_none(), off: l.off.clone() })
            .collect();
        let counts = says::counts(doc);
        let own = says::own(doc, &REGISTRY, counts.keys());
        let held = |at: usize, g: LibraryGroup| holds.get(at).and_then(|(_, h)| h.get(&g)).copied().unwrap_or_default();
        let symbols: Vec<usize> = self.layers.iter().map(|l| symbols_of(shelf, l.id)).collect();
        let mut cols = vec![
            Column::read(0, en!("reports.panel.group"), Width::Initial(190.0)).stays(),
            Column::read(1, en!("libraries.you_get"), Width::Initial(270.0)),
        ];
        for (n, l) in (0_u16..).zip(&self.layers) {
            let title = if l.lowest {
                tr!("libraries.layer_always_on", n = (n + 1).to_string(), name = l.title.clone())
            } else {
                format!("{}  {}", n + 1, l.title)
            };
            cols.push(Column::read(BEFORE + 2 * n, title, Width::Initial(165.0)));
            cols.push(Column::read(BEFORE + 2 * n + 1, en!("terminal_strips.strips.holds"), Width::Initial(65.0)).align(Align::Right));
        }
        cols.push(Column::read(BEFORE + 2 * u16::try_from(self.layers.len()).unwrap_or_default(), "", Width::Remainder));
        let cols = cols.into_iter().map(Column::unsorted).collect();
        let row = |g: &LibraryGroup| {
            let has = |at: usize, l: &Layer| {
                let symbols = if *g == LibraryGroup::Symbols { symbols.get(at).copied().unwrap_or_default() } else { 0 };
                (held(at, *g).max(symbols), !l.off.contains(g))
            };
            let of: Vec<(usize, bool)> = self.layers.iter().enumerate().map(|(at, l)| has(at, l)).collect();
            let from: Vec<&str> = self.layers.iter().zip(&of).filter(|(_, (n, on))| *n > 0 && *on).map(|(l, _)| l.name.as_str()).collect();
            let get = from.split_first().map_or_else(
                || tr!("libraries.what_the_program_has").to_string(),
                |(first, rest)| rest.iter().fold((*first).to_string(), |all, next| tr!("libraries.then", first = all, next = (*next).to_string())),
            );
            let mut cells = vec![Cell::Text(group_name((*g).into()).to_string()), Cell::Text(get)];
            for (at, (l, (n, on))) in self.layers.iter().zip(&of).enumerate() {
                // A switch only where it does something: what a library is only picked from counts nowhere.
                cells.push(if held(at, *g) > 0 && !l.lowest { Cell::Toggle(*on) } else { Cell::Empty });
                cells.push(if *n > 0 { Cell::Number(*n as f64, "") } else { Cell::Empty });
            }
            cells
        };
        self.sheet.put(Rows::new(cols, LibraryGroup::ALL.iter().map(row).collect()));
        self.sheet.pick(LibraryGroup::ALL.iter().position(|g| *g == self.group));

        let said = |w: &What, value: &str| (name_of(doc, w), value_of(doc, shelf, w, value));
        let group = self.group;
        let here = || counts.iter().filter(|(w, _)| w.group() == Some(group));
        let project = Part {
            from: None,
            title: tr!("libraries.this_project").to_string(),
            values: here().filter_map(|(w, _)| Some(said(w, own.get(w)?))).collect(),
        };
        let layers = self.layers.iter().map(|l| Part {
            from: Some(l.id),
            title: l.name.clone(),
            values: here().filter(|(w, s)| s.from == l.id && !own.contains_key(w)).map(|(w, s)| said(w, &s.value)).collect(),
        });
        self.parts = std::iter::once(project).chain(layers).filter(|p| !p.values.is_empty()).collect();
        let edited: Vec<(String, String)> = things(doc)
            .into_iter()
            .filter(|t| t.edited && t.kind.group() == Some(group))
            .map(|t| (t.name, doc.libraries().iter().find(|(id, _)| id.hex() == t.library).map(|(_, l)| l.name.to_string()).unwrap_or_default()))
            .collect();
        if !edited.is_empty() {
            self.parts.push(Part { from: None, title: tr!("libraries.copy_edited").to_string(), values: edited });
        }
    }
}

/// What a person did in the tab.
enum Did {
    Change(Wanted),
    Standard,
}

impl App {
    fn read_in_project(&mut self) {
        let seen = (self.libraries_seen(), self.library.libraries.project.group);
        if self.library.libraries.project.seen == Some(seen) {
            return;
        }
        let shelf = self.library.libraries.shelf.clone();
        let mut v = std::mem::take(&mut self.library.libraries.project);
        if self.read_doc(|doc| v.fill(doc, &shelf)).is_none() {
            (v.layers, v.parts) = (Vec::new(), Vec::new());
        }
        v.seen = Some(seen);
        self.library.libraries.project = v;
    }

    /// The tab, in the room under its head.
    pub(crate) fn in_project_view(&mut self, ui: &mut egui::Ui) {
        if !self.project_open() {
            small(ui, tr!("publish.no_project_is_open"));
            return;
        }
        self.read_in_project();
        let (named, writable) = (self.standard_words(), !self.header().read_only);
        let v = &mut self.library.libraries.project;
        let (mut did, mut picked) = (None, None);
        let inside = Stack::inside(ui);
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            ui.set_min_height(ui.available_height());
            let ink = ecad_widgets::color(ecad_widgets::SHELL.text);
            ui.label(RichText::new(tr!("libraries.what_it_goes_by")).font(bar::font(ui, ui_type::BODY_EMPHASIS)).color(ink));
            ui.horizontal(|ui| {
                ui.label(RichText::new(named).font(bar::font(ui, ui_type::BODY)).color(ink));
                let b = ui.add(Button::new(tr!("libraries.change_standard")).kind(Kind::Secondary).small());
                prim::author_id(&b, STANDARD);
                if b.clicked() {
                    did = Some(Did::Standard);
                }
                small(ui, tr!("libraries.further_left_counts"));
            });
            ui.add_space(space::S);
            let high = rows_h(LibraryGroup::ALL.len()).min(ui.available_height());
            for e in v.sheet.show(ui, high) {
                match e {
                    TableEvent::Selected(keys) => picked = keys.last().and_then(|k| LibraryGroup::ALL.get(*k)).copied(),
                    TableEvent::Button { key, col: ColumnId(col), .. } if writable => {
                        let layer = v.layers.get(usize::from(col.saturating_sub(BEFORE) / 2));
                        did = layer.zip(LibraryGroup::ALL.get(key)).map(|(l, g)| {
                            let on = l.off.contains(g);
                            Did::Change(Wanted::Group { library: l.id, group: *g, on })
                        });
                    }
                    _ => {}
                }
            }
        });
        if let Some(g) = picked {
            self.library.libraries.project.group = g;
            self.open_inspector();
        }
        match did {
            Some(Did::Change(wanted)) => self.library.libraries.wanted = Some(wanted),
            Some(Did::Standard) => self.open_settings(crate::settings::Section::Standard),
            None => {}
        }
    }

    /// The Properties of the group picked: what the project gets of it, library by library.
    pub(crate) fn in_project_right(&mut self, ui: &mut egui::Ui) {
        use crate::workspace::detail::{prop_row, read, section_head};
        if !self.project_open() {
            return;
        }
        self.read_in_project();
        let v = &mut self.library.libraries.project;
        let title =
            RichText::new(group_name(v.group.into())).font(bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(ecad_widgets::SHELL.text));
        ui.add(egui::Label::new(title).wrap());
        small(ui, tr!("libraries.what_this_project_gets"));
        ui.add_space(space::M);
        if v.parts.is_empty() {
            small(ui, tr!("libraries.only_picked_from"));
        }
        for p in &v.parts {
            if section_head(ui, egui::Id::unique(("ecad.libraries.project", &p.title)), &p.title, &p.values.len().to_string()) {
                let shown = if v.whole.contains(&p.from) { p.values.len() } else { FIRST };
                for (name, value) in p.values.iter().take(shown) {
                    prop_row(ui, &read(name.clone(), value.clone()));
                }
                let more = p.values.len().saturating_sub(shown);
                if more > 0 {
                    let link = ecad_widgets::control::link(ui, &tr!("libraries.show_n_more", n = more.to_string()));
                    prim::author_id(&link, &format!("{MORE}.{}", p.from.map(|id| id.hex()).unwrap_or_default()));
                    if link.clicked() {
                        v.whole.insert(p.from);
                    }
                }
            }
            ui.add_space(space::S);
        }
    }
}
