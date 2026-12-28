//! The Symbol library card (left column): every symbol, grouped by its type, found by search; a tile clicked (or
//! Enter on it) starts placing it, as picking it in the Place picker does ([`App::start_pick`]).
//!
//! - **Search** filters by name, key, alias, family word or tag letter ([`symbols::project::search`]); while it has
//!   text, every family with a match is unfolded.
//! - **Source chips** under the search show or hide symbols by where they come from ([`Source`]); all on at first.
//! - **Families**: one folding heading per type with its count; one family is unfolded at a time. A project symbol
//!   given no type is under Other.
//! - **Update from library (n)** under the chips, when the project embeds n built-in symbols in an older version
//!   than the library's: runs `starterupdate`, one step. Hidden when every built-in is current.
//! - **Keyboard**: Tab reaches the search, the chips, the headings and the tiles; the arrows move between them (left,
//!   right, up and down to the nearest control that way, as everywhere in the window); Enter starts placing.
//!
//! Update map: the built-in tiles come from the catalogue (no project read); the project's symbols and the out-of-date
//! count are read again only when the project changed (its change count).

use std::borrow::Cow;

use ecad_electrical::symbols;
use ecad_model::{Definition, Document, SymbolFamily};
use ecad_text_macros::tr;
use ecad_widgets::prim::{Chip, SearchField};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Rect, vec2};

use crate::library::browser::FAMILIES;
use crate::library::search::Pick;
use crate::shell::app::App;

/// Stable ids (author ids): the search, a source chip (`.built_in`), a family heading (`.contacts`), a tile
/// (`.<symbol key>`).
pub const SEARCH: &str = "ecad.symbol_library.search";
pub const SOURCE: &str = "ecad.symbol_library.source";
pub const FAMILY: &str = "ecad.symbol_library.family";
pub const TILE: &str = "ecad.symbol_library.tile";
/// **Update from library (n)**.
pub const UPDATE: &str = "ecad.symbol_library.update";

/// Tiles per row.
const COLUMNS: usize = 2;

/// Where a symbol comes from: the source chips show or hide each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The catalogue's built-in symbols.
    BuiltIn,
    /// The project's own symbols (their latest versions).
    Project,
}

impl Source {
    pub const ALL: [Source; 2] = [Source::BuiltIn, Source::Project];

    fn index(self) -> usize {
        match self {
            Source::BuiltIn => 0,
            Source::Project => 1,
        }
    }

    /// The chip's word, in the language shown.
    fn label(self) -> &'static str {
        match self {
            Source::BuiltIn => tr!("settings.standards_list.built_in"),
            Source::Project => tr!("inspector.checks_tab.project"),
        }
    }

    /// Its word in ids.
    pub fn word(self) -> &'static str {
        match self {
            Source::BuiltIn => "built_in",
            Source::Project => "project",
        }
    }
}

/// The card's state between frames.
#[derive(Debug, Clone)]
pub struct SymbolLibrary {
    pub query: String,
    /// Which sources are shown, by [`Source::index`].
    pub shown: [bool; Source::ALL.len()],
    /// The unfolded family (none: all folded); a search unfolds every family with a match.
    pub open: Option<SymbolFamily>,
    /// The project's symbols as last read, with the change count they were read at.
    project: Option<(u64, Vec<ProjectSymbol>)>,
    /// How many built-in symbols the project embeds in an older version than the library's, read with `project`.
    pub stale: usize,
}

impl Default for SymbolLibrary {
    fn default() -> Self {
        SymbolLibrary { query: String::new(), shown: [true; Source::ALL.len()], open: None, project: None, stale: 0 }
    }
}

impl SymbolLibrary {
    /// Whether symbols from `s` are shown.
    pub fn shows(&self, s: Source) -> bool {
        self.shown[s.index()]
    }
}

/// One of the project's symbols, as the card keeps it between reads.
#[derive(Debug, Clone)]
struct ProjectSymbol {
    key: String,
    name: String,
    seq: u64,
    /// Its type; a symbol given none is grouped under Other.
    family: SymbolFamily,
    def: Definition,
}

/// The project's symbols, their latest versions, in name order (one without a key cannot be placed by it and is
/// left out).
fn project_symbols(doc: &Document) -> Vec<ProjectSymbol> {
    symbols::project::project_symbols(doc)
        .into_iter()
        .filter_map(|v| {
            Some(ProjectSymbol {
                key: v.key()?.to_string(),
                name: v.def.name.to_string(),
                seq: v.seq,
                family: v.def.defaults.family.unwrap_or(SymbolFamily::Other),
                def: v.def.clone(),
            })
        })
        .collect()
}

/// One tile: what it shows and what it starts.
struct Entry<'a> {
    name: &'a str,
    /// Where it comes from, as the tile's second line says.
    source: String,
    family: SymbolFamily,
    def: Option<Cow<'a, Definition>>,
    pick: Pick,
    id: String,
}

/// The entries `st` shows: the project's symbols by name, then the built-ins in catalogue order.
fn entries(st: &SymbolLibrary) -> Vec<Entry<'_>> {
    let mut out: Vec<Entry<'_>> = Vec::new();
    let q = st.query.trim().to_lowercase();
    if st.shows(Source::Project) {
        for p in st.project.iter().flat_map(|(_, v)| v) {
            let word = family_word(p.family);
            if !q.is_empty() && !p.name.to_lowercase().contains(&q) && !p.key.to_lowercase().contains(&q) && !word.contains(q.as_str()) {
                continue;
            }
            out.push(Entry {
                name: &p.name,
                source: tr!("library.browser.project_v_seq", seq = p.seq.to_string()),
                family: p.family,
                def: Some(Cow::Borrowed(&p.def)),
                pick: Pick::Project(p.key.clone()),
                id: format!("{TILE}.{}", p.key),
            });
        }
    }
    if st.shows(Source::BuiltIn) {
        for s in symbols::project::search(st.query.trim()) {
            out.push(Entry {
                name: crate::text::label(s.name),
                source: tr!("library.browser.iec_built_in").to_string(),
                family: s.family,
                def: s.definition().ok().map(Cow::Borrowed),
                pick: Pick::Symbol(s.key),
                id: format!("{TILE}.{}", s.key),
            });
        }
    }
    out
}

/// A family's word in ids: `basic`, `contacts`.
pub fn family_word(f: SymbolFamily) -> &'static str {
    ecad_model::Word::word(f)
}

/// Draw the card's body in `rect`.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    let mut pick = None;
    let mut entered = false;
    let mut update = false;
    let count = t.change_count();
    if t.shell.tools.symbol_library.project.as_ref().is_none_or(|(n, _)| *n != count) {
        let (read, stale) = t
            .project
            .clone()
            .and_then(|p| {
                p.read(&mut t.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    (project_symbols(doc), symbols::starter_update::stale(doc).len())
                })
                .ok()
            })
            .unwrap_or_default();
        t.shell.tools.symbol_library.project = Some((count, read));
        t.shell.tools.symbol_library.stale = stale;
    }
    let st = &mut t.shell.tools.symbol_library;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, space::S))), |ui| {
        let r = SearchField::new(&mut st.query, crate::text::label(crate::shell::placing::FIELD))
            .id(egui::Id::unique(SEARCH))
            .placeholder(tr!("shell.placing.find_a_symbol_tag_or_family"))
            .char_limit(symbols::project::MAX_QUERY)
            .width(ui.available_width())
            .show(ui);
        ecad_widgets::prim::author_id(&r, SEARCH);
        entered = crate::shell::placing::searched(ui, &r) && !st.query.trim().is_empty();
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            for src in Source::ALL {
                let on = st.shows(src);
                let r = Chip::new(src.label()).selected(on).show(ui).response;
                ecad_widgets::prim::author_id(&r, &format!("{SOURCE}.{}", src.word()));
                if r.clicked() {
                    st.shown[src.index()] = !on;
                }
            }
        });
        if st.stale > 0 {
            ui.add_space(space::S);
            let words = tr!("shell.symbol_library.update_from_library_n", n = st.stale.to_string());
            let r = ui.add(ecad_widgets::prim::Button::new(&words).small());
            ecad_widgets::prim::author_id(&r, UPDATE);
            let r = r.on_hover_text(tr!("shell.symbol_library.update_from_library_hint"));
            update = r.clicked();
        }
        ui.add_space(space::S);
        let searching = !st.query.trim().is_empty();
        let mut open_now = st.open;
        let found = entries(st);
        if entered {
            // The first tile shown: the types in their order, each type's symbols in theirs.
            pick = FAMILIES.iter().find_map(|(f, _)| found.iter().find(|e| e.family == *f)).map(|e| e.pick.clone());
        }
        let w = (ui.available_width() - space::S * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
        egui::ScrollArea::vertical().id_salt("ecad.symbol_library.scroll").auto_shrink([false, false]).show(ui, |ui| {
            if found.is_empty() {
                ui.label(egui::RichText::new(tr!("shell.symbol_library.no_symbol_matches")).color(ecad_widgets::color(s.text_2)));
            }
            for (family, name) in FAMILIES {
                let members: Vec<&Entry<'_>> = found.iter().filter(|e| e.family == family).collect();
                if members.is_empty() {
                    continue;
                }
                let open = searching || open_now == Some(family);
                let label = crate::text::label(name);
                let head = ui.add(
                    egui::Button::new(
                        egui::RichText::new(format!("{} {label}   {}", if open { "\u{25be}" } else { "\u{25b8}" }, members.len()))
                            .color(ecad_widgets::color(s.text)),
                    )
                    .frame(false),
                );
                let spoken = tr!("shell.symbol_library.family_count", family = label.to_string(), n = members.len().to_string());
                head.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &spoken));
                ecad_widgets::prim::author_id(&head, &format!("{FAMILY}.{}", family_word(family)));
                if head.clicked() && !searching {
                    open_now = if open_now == Some(family) { None } else { Some(family) };
                }
                if !open {
                    continue;
                }
                for row in members.chunks(COLUMNS) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        for e in row {
                            let r = crate::shell::placing::symbol_tile(ui, e.name, &e.source, e.def.as_deref(), w, false);
                            ecad_widgets::prim::author_id(&r, &e.id);
                            if r.clicked() {
                                pick = Some(e.pick.clone());
                            }
                        }
                    });
                }
                ui.add_space(space::S);
            }
        });
        drop(found);
        st.open = open_now;
    });
    if let Some(p) = pick {
        let _ = t.start_pick(p);
    } else if entered && t.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("place")) {
        // Nothing found: the symbol being placed does not stay on the cursor as if it had been.
        t.cad.session.cancel();
    }
    if update {
        t.panel_action(crate::pages::project_panel::Action::UpdateStarters);
    }
}
