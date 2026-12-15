//! The Symbol library card (left column): every symbol, grouped by its type, found by search; a tile clicked (or
//! Enter on it) starts placing it, as picking it in the Place picker does ([`App::start_pick`]).
//!
//! - **Search** filters by name, key, alias, family word or tag letter ([`symbols::project::search`]); while it has
//!   text, every family with a match is unfolded.
//! - **Source chips** under the search show or hide symbols by where they come from ([`Source`]); all on at first.
//! - **Families**: one folding heading per type with its count; one family is unfolded at a time.
//! - **Keyboard**: Tab reaches the search, the chips, the headings and the tiles; the arrows move between them (left,
//!   right, up and down to the nearest control that way, as everywhere in the window); Enter starts placing.
//!
//! Update map: the built-in tiles come from the catalogue (no project read).

use ecad_electrical::symbols::{self, Family};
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

/// Tiles per row.
const COLUMNS: usize = 2;

/// Where a symbol comes from: the source chips show or hide each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The catalogue's built-in symbols.
    BuiltIn,
}

impl Source {
    pub const ALL: [Source; 1] = [Source::BuiltIn];

    fn index(self) -> usize {
        match self {
            Source::BuiltIn => 0,
        }
    }

    /// The chip's word, in the language shown.
    fn label(self) -> &'static str {
        match self {
            Source::BuiltIn => tr!("settings.standards_list.built_in"),
        }
    }

    /// Its word in ids.
    pub fn word(self) -> &'static str {
        match self {
            Source::BuiltIn => "built_in",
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
    pub open: Option<Family>,
}

impl Default for SymbolLibrary {
    fn default() -> Self {
        SymbolLibrary { query: String::new(), shown: [true; Source::ALL.len()], open: None }
    }
}

impl SymbolLibrary {
    /// Whether symbols from `s` are shown.
    pub fn shows(&self, s: Source) -> bool {
        self.shown[s.index()]
    }
}

/// One tile: what it shows and what it starts.
struct Entry {
    name: &'static str,
    source: Source,
    family: Family,
    starter: &'static symbols::Starter,
    pick: Pick,
    id: String,
}

/// The entries `st` shows, in catalogue order.
fn entries(st: &SymbolLibrary) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    if st.shows(Source::BuiltIn) {
        for s in symbols::project::search(st.query.trim()) {
            out.push(Entry {
                name: crate::text::label(s.name),
                source: Source::BuiltIn,
                family: s.family,
                starter: s,
                pick: Pick::Symbol(s.key),
                id: format!("{TILE}.{}", s.key),
            });
        }
    }
    out
}

/// A family's word in ids: `basic`, `contacts`.
pub fn family_word(f: Family) -> &'static str {
    match f {
        Family::Basic => "basic",
        other => other.word(),
    }
}

/// Draw the card's body in `rect`.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    let mut pick = None;
    let st = &mut t.shell.tools.symbol_library;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, space::S))), |ui| {
        let r = SearchField::new(&mut st.query, crate::text::label(crate::shell::placing::FIELD))
            .id(egui::Id::unique(SEARCH))
            .placeholder(tr!("shell.placing.find_a_symbol_tag_or_family"))
            .char_limit(symbols::project::MAX_QUERY)
            .width(ui.available_width())
            .show(ui);
        ecad_widgets::prim::author_id(&r, SEARCH);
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
        ui.add_space(space::S);
        let searching = !st.query.trim().is_empty();
        let found = entries(st);
        let w = (ui.available_width() - space::S * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
        egui::ScrollArea::vertical().id_salt("ecad.symbol_library.scroll").auto_shrink([false, false]).show(ui, |ui| {
            if found.is_empty() {
                ui.label(egui::RichText::new(tr!("shell.symbol_library.no_symbol_matches")).color(ecad_widgets::color(s.text_2)));
            }
            for (family, name) in FAMILIES {
                let members: Vec<&Entry> = found.iter().filter(|e| e.family == family).collect();
                if members.is_empty() {
                    continue;
                }
                let open = searching || st.open == Some(family);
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
                    st.open = if st.open == Some(family) { None } else { Some(family) };
                }
                if !open {
                    continue;
                }
                for row in members.chunks(COLUMNS) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        for e in row {
                            let source = match e.source {
                                Source::BuiltIn => tr!("library.browser.iec_built_in"),
                            };
                            let r = crate::shell::placing::symbol_tile(ui, e.name, source, e.starter.definition().ok(), w, false);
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
    });
    if let Some(p) = pick {
        let _ = t.start_pick(p);
    }
}
