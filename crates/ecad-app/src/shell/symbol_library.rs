//! The Symbol library card (left column): every symbol in the group of its kind, found by search, with the connector
//! builder among the connectors; a tile clicked (or Enter on it) starts placing it. Device opens it to choose from
//! ([`crate::shell::placing`]), and the symbol being placed is outlined in it.
//!
//! - **Search** finds a symbol by name, key, alias, group word or tag letter ([`symbols::project::search`],
//!   [`symbols::project::search_finds`]). What it finds stands under three headings: the project's own symbols,
//!   those of the libraries of this computer, then the built-in ones. Enter takes the first tile shown.
//! - **Three icons** on the search's line show or hide the built-in symbols, the project's and those of the libraries ([`Source`]).
//! - **Groups**: Favourites, then one folding heading for each kind ([`GROUPS`]) with its count at the right. Any number are
//!   unfolded at once. The project's symbols come first in each.
//! - **Favourites** are the person's, in every project ([`crate::shell::state::ShellState::favourites`]): a built-in symbol is
//!   in all of them, a project's own where that project has it.
//! - **A right-click** places, edits, copies or deletes a symbol, starts a new one from it, makes it a favourite or shows it
//!   in Library ([`App::symbol_menu_act`]); on a heading it starts a new symbol in that group, or folds or opens them all.
//!   Library ▸ Symbols has the same headings and the same two menus ([`head`], [`menu`], [`heading_menu`]).
//! - **Tiles** are of one size; a wider list has more in a row.
//! - **Keyboard**: Tab reaches the search, the icons, the headings and the tiles; the arrows move between them (left, right,
//!   up and down to the nearest control that way, as everywhere in the window); Enter starts placing.
//! - **Update from library (n)** is there when the project embeds n built-in symbols in an older version than the
//!   library's: it runs `starterupdate`, one step.
//!
//! Update map: the built-in tiles come from the catalogue (no project read); the project's symbols and the out-of-date
//! count are read again only when the project changed (its change count).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ecad_electrical::symbols;
use ecad_electrical::symbols::builder::{DeleteParams, Symboldelete};
use ecad_electrical::symbols::commands::Content;
use ecad_electrical::symbols::groups::family_of;
use ecad_engine::libraries::{Found, LibrarySymbol};
use ecad_model::SymbolFamily;
use ecad_model::naming::prefix::SymbolId;
use ecad_model::{Definition, DefinitionId, Document, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, IconButton, SearchField};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, pos2, vec2};

use crate::AppError;
use crate::library::browser::{Category, GROUPS, Tile, group_name};
use crate::library::search::Pick;
use crate::library::{Draft, Source as From};
use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::placing::Step;

/// Stable ids (author ids) in the card: the search, a source icon (`.built_in`), a heading (`.contacts`, `.favourites`), a
/// tile (`.<symbol key>`), a tile under Favourites, the connector builder's tile, a right-click item (`.edit`).
pub const SEARCH: &str = "ecad.symbol_library.search";
pub const SOURCE: &str = "ecad.symbol_library.source";
pub const GROUP: &str = "ecad.symbol_library.group";
pub const TILE: &str = "ecad.symbol_library.tile";
pub const FAVOURITE: &str = "ecad.symbol_library.favourite";
pub const CONNECTOR: &str = "ecad.symbol_library.connector";
pub const MENU: &str = "ecad.symbol_library.menu";
pub(crate) const UPDATE: &str = "ecad.symbol_library.update";

/// Accessible label of the search.
pub const FIELD: &str = "Find a symbol";
/// The command of the connector builder.
const BUILDER: &str = "place.connector";

/// A tile, its picture, and the lines its name may take.
pub const TILE_SIZE: egui::Vec2 = egui::vec2(96.0, 104.0);
const NAME_LINES: usize = 2;
const PICTURE_H: f32 = 64.0;
/// The connector builder's icon in its tile.
const ICON: f32 = 32.0;
/// A heading's chevron or star.
const MARK: f32 = 12.0;

/// Where a symbol comes from: the source icons show or hide each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// The catalogue's built-in symbols.
    BuiltIn,
    /// The project's own symbols (their latest versions).
    Project,
    /// What the libraries of this computer offer.
    Libraries,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::BuiltIn, Source::Project, Source::Libraries];

    fn index(self) -> usize {
        match self {
            Source::BuiltIn => 0,
            Source::Project => 1,
            Source::Libraries => 2,
        }
    }

    /// Its name, in the language shown.
    fn label(self) -> &'static str {
        match self {
            Source::BuiltIn => tr!("settings.standards_list.built_in"),
            Source::Project => tr!("library.browser.this_project"),
            Source::Libraries => tr!("settings.later.libraries"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Source::BuiltIn => Icon::Book,
            Source::Project => Icon::Folder,
            Source::Libraries => Icon::WorkspaceLibrary,
        }
    }

    /// Its word in ids.
    pub fn word(self) -> &'static str {
        match self {
            Source::BuiltIn => "built_in",
            Source::Project => "project",
            Source::Libraries => "libraries",
        }
    }
}

/// A heading of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Heading {
    Favourites,
    /// The symbols being drawn and not saved (Library).
    Drafts,
    Group(SymbolFamily),
    /// What the search found, by where it comes from.
    Found {
        source: Source,
    },
}

impl Heading {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Heading::Favourites => tr!("shell.symbol_library.favourites"),
            Heading::Drafts => tr!("library.browser.drafts"),
            Heading::Group(g) => group_name(g),
            Heading::Found { source } => source.label(),
        }
    }

    /// Its word in ids: `contacts`, `favourites`, `found_project`.
    pub fn word(self) -> &'static str {
        match self {
            Heading::Favourites => "favourites",
            Heading::Drafts => "drafts",
            Heading::Group(g) => g.word(),
            Heading::Found { source: Source::Project } => "found_project",
            Heading::Found { source: Source::BuiltIn } => "found_built_in",
            Heading::Found { source: Source::Libraries } => "found_libraries",
        }
    }
}

/// What is typed, shown and unfolded in the list.
#[derive(Debug, Clone)]
pub struct SymbolList {
    pub query: String,
    /// Which sources are shown, by [`Source::index`].
    pub shown: [bool; Source::ALL.len()],
    /// The unfolded headings. What a search finds is always shown.
    pub open: BTreeSet<Heading>,
    /// The built-in symbols' letters, which the project's libraries give.
    pub(crate) letters: symbols::project::Letters,
}

impl Default for SymbolList {
    fn default() -> Self {
        SymbolList {
            query: String::new(),
            shown: [true; Source::ALL.len()],
            open: BTreeSet::from([Heading::Favourites]),
            letters: symbols::project::Letters::default(),
        }
    }
}

impl SymbolList {
    /// Whether symbols from `s` are shown.
    pub fn shows(&self, s: Source) -> bool {
        self.shown[s.index()]
    }
}

/// One of the project's symbols, its newest version.
#[derive(Debug, Clone)]
pub(crate) struct ProjectSymbol {
    pub lineage: DefinitionId,
    /// What it is placed by; one without cannot be.
    pub key: Option<String>,
    pub name: String,
    seq: u64,
    pub group: SymbolFamily,
    pub def: Definition,
}

impl ProjectSymbol {
    pub(crate) fn tile(&self) -> Tile {
        Tile::Project(self.lineage)
    }
}

/// The project's symbols as last read.
#[derive(Debug, Clone, Default)]
pub struct ProjectSymbols {
    /// The project and its change count they were read at.
    at: Option<crate::library::search::At>,
    list: Rc<Vec<ProjectSymbol>>,
    /// Whether the project stands on ISO ([`Document::stands_on_iso`]).
    on_iso: bool,
    /// The built-in keys it draws with a symbol of its standard ([`symbols::drawn::of_standard`]), as the libraries were at `shelf`.
    of_standard: Rc<BTreeMap<symbols::StarterKey, DefinitionId>>,
    shelf: u64,
    /// How many built-in symbols the project embeds in an older version than the library's.
    pub stale: usize,
}

/// The project's symbols, their latest versions, in name order.
fn project_symbols(doc: &Document) -> Vec<ProjectSymbol> {
    let read = |v: symbols::project::Version<'_>| ProjectSymbol {
        lineage: v.lineage,
        key: v.key().map(str::to_string),
        name: v.def.name.to_string(),
        seq: v.seq,
        group: family_of(v.def),
        def: v.def.clone(),
    };
    // One for another drawing is in Library alone: it can't go on a page.
    symbols::project::project_symbols(doc).into_iter().filter(|v| v.def.drawn_for.is_schematic()).map(read).collect()
}

/// The identity a favourite is kept by.
pub(crate) fn symbol_of(tile: Tile) -> Option<SymbolId> {
    match tile {
        Tile::Project(definition) => Some(SymbolId { library: symbols::project::PROJECT_SYMBOLS, definition }),
        Tile::Builtin(k) => Some(symbols::catalogue::starter(k).symbol()),
        Tile::Library(s) => Some(s),
        Tile::Draft(_) => None,
    }
}

/// What a tile stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item {
    Symbol(Tile),
    /// The connector builder, which makes a connector of any type with its halves and pins.
    Connector,
}

/// One tile: what it shows and what it stands for.
struct Entry<'a> {
    name: &'a str,
    /// Where it comes from, as the hint says.
    source: String,
    def: Option<&'a Definition>,
    item: Item,
    group: SymbolFamily,
    /// Its word in ids: the symbol's key.
    word: String,
}

fn project_entry(p: &ProjectSymbol) -> Entry<'_> {
    Entry {
        name: &p.name,
        source: tr!("library.browser.project_v_seq", seq = p.seq.to_string()),
        def: Some(&p.def),
        item: Item::Symbol(p.tile()),
        group: p.group,
        word: p.key.clone().unwrap_or_else(|| p.lineage.hex()),
    }
}

fn library_entry(s: &LibrarySymbol) -> Entry<'_> {
    Entry {
        name: &s.about.name,
        source: s.from.to_string(),
        def: Some(&s.definition),
        item: Item::Symbol(Tile::Library(s.symbol())),
        group: s.about.group,
        word: s.id.hex(),
    }
}

fn built_in_entry(s: &'static symbols::Starter) -> Entry<'static> {
    Entry {
        name: crate::text::label(s.name),
        source: tr!("library.browser.iso_built_in").to_string(),
        def: s.iso_definition().ok(),
        item: Item::Symbol(Tile::Builtin(s.key)),
        group: s.group,
        word: s.key.to_string(),
    }
}

/// The connector builder among the built-in connectors.
fn connector_entry() -> Option<Entry<'static>> {
    let a = crate::commands::actions::find(BUILDER)?;
    Some(Entry {
        name: crate::text::label(a.label),
        source: tr!("shell.symbol_library.connector_how").to_string(),
        def: None,
        item: Item::Connector,
        group: SymbolFamily::Connectors,
        word: BUILDER.to_string(),
    })
}

/// Whether the search `q` finds the connector builder: by its name in the language shown or by one of its command's words.
fn finds_connector(q: &str) -> bool {
    let q = q.to_lowercase();
    crate::commands::actions::find(BUILDER)
        .is_some_and(|a| crate::text::label(a.label).to_lowercase().contains(&q) || a.search.iter().any(|w| w.contains(&q)))
}

/// What `view` shows of `of`: its headings in order, each with its tiles.
fn sections<'a>(view: &SymbolList, of: &'a Symbols, favourites: &[SymbolId]) -> Vec<(Heading, Vec<Entry<'a>>)> {
    let project = &of.project[..];
    let q = view.query.trim();
    let mut own: Vec<Entry<'a>> = Vec::new();
    if view.shows(Source::Project) {
        own.extend(project.iter().filter(|p| symbols::project::search_finds(&p.def, q)).map(project_entry));
    }
    let mut built_in: Vec<Entry<'a>> = Vec::new();
    // What the project has a copy of is the project's.
    let held = |s: &LibrarySymbol| project.iter().any(|p| p.lineage == s.id);
    let offered = || of.libraries.iter().map(|s| &**s).filter(|s| view.shows(Source::Libraries) && s.is_for(&of.of_standard) && !held(s));
    if view.shows(Source::BuiltIn) && of.iso {
        // ISO's is not shown for what the project's standard draws itself.
        let found = view.letters.search(q).into_iter().filter(|s| !of.of_standard.contains_key(&s.key));
        built_in.extend(found.map(|s| -> Entry<'a> { built_in_entry(s) }));
    }
    let connector =
        connector_entry().filter(|_| view.shows(Source::BuiltIn) && (of.iso || of.of_standard.contains_key(&symbols::StarterKey::Socket2)));
    if !q.is_empty() {
        // Its own name puts the builder first; any other word lists it after the symbols.
        if let Some(e) = connector.filter(|_| finds_connector(q)) {
            let at = if e.name.eq_ignore_ascii_case(q) { 0 } else { built_in.len() };
            built_in.insert(at, e);
        }
        let is_key = |e: &Entry<'_>| e.word.eq_ignore_ascii_case(q);
        own.sort_by_key(|e| !is_key(e));
        let found = [
            (Heading::Found { source: Source::Project }, own),
            (Heading::Found { source: Source::Libraries }, offered().map(library_entry).collect()),
            (Heading::Found { source: Source::BuiltIn }, built_in),
        ];
        return found.into_iter().filter(|(_, v)| !v.is_empty()).collect();
    }
    let kept = |id: &SymbolId| {
        let starter = symbols::catalogue::by_symbol(*id);
        // One of ISO's is the same thing in the project's standard.
        let is = starter.and_then(|s| of.of_standard.get(&s.key)).copied();
        let own = || view.shows(Source::Project).then(|| project.iter().find(|p| p.lineage == is.unwrap_or(id.definition))).flatten();
        let built_in = || starter.filter(|_| is.is_none() && view.shows(Source::BuiltIn));
        let library = || offered().find(|s| is.map_or(s.symbol() == *id, |is| s.id == is)).map(library_entry);
        built_in().map(built_in_entry).or_else(|| own().map(project_entry)).or_else(library)
    };
    let mut out = vec![(Heading::Favourites, favourites.iter().filter_map(kept).collect())];
    out.extend(GROUPS.iter().map(|(g, _)| (Heading::Group(*g), Vec::new())));
    for e in own.into_iter().chain(offered().map(library_entry)).chain(connector).chain(built_in) {
        if let Some((_, tiles)) = out.iter_mut().find(|(h, _)| *h == Heading::Group(e.group)) {
            tiles.push(e);
        }
    }
    out.retain(|(h, tiles)| *h == Heading::Favourites || !tiles.is_empty());
    out
}

/// What is asked of a symbol in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Place,
    /// Make it a favourite, or no longer one.
    Favourite(bool),
    Edit,
    NewFrom,
    Copy,
    ShowInLibrary,
    /// Delete one of the project's own.
    Delete,
}

impl Ask {
    /// Its word in ids.
    pub fn word(self) -> &'static str {
        match self {
            Ask::Place => "place",
            Ask::Favourite(_) => "favourite",
            Ask::Edit => "edit",
            Ask::NewFrom => "new_from",
            Ask::Copy => "copy",
            Ask::ShowInLibrary => "show",
            Ask::Delete => "delete",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Ask::Place => tr!("library.browser.place"),
            Ask::Favourite(true) => tr!("shell.symbol_library.add_favourite"),
            Ask::Favourite(false) => tr!("shell.symbol_library.remove_favourite"),
            Ask::Edit => tr!("shell.symbol_library.edit"),
            Ask::NewFrom => tr!("shell.symbol_library.new_from"),
            Ask::Copy => tr!("shell.symbol_library.copy"),
            Ask::ShowInLibrary => tr!("inspector.images.show_in_library"),
            Ask::Delete => tr!("shell.symbol_library.delete"),
        }
    }

    /// Why it cannot be done to `tile`, where the project takes changes when `writable`.
    fn off(self, tile: Tile, writable: bool) -> Option<&'static str> {
        let built_in = matches!(tile, Tile::Builtin(_));
        let library = matches!(tile, Tile::Library(_));
        match self {
            Ask::Edit | Ask::NewFrom | Ask::Copy | Ask::Delete if !writable => Some(crate::text::label(crate::commands::actions::READ_ONLY)),
            Ask::Edit | Ask::Copy if library => Some(tr!("libraries.place_it_to_edit")),
            Ask::Edit if built_in => Some(tr!("shell.symbol_library.built_in_no_edit")),
            Ask::Copy if !built_in => Some(tr!("shell.symbol_library.copy_is_here")),
            _ => None,
        }
    }
}

/// What is asked of a heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnHeading {
    /// A new symbol of this kind.
    New(SymbolFamily),
    FoldAll,
    OpenAll,
}

impl OnHeading {
    /// Its word in ids.
    fn word(self) -> &'static str {
        match self {
            OnHeading::New(_) => "new",
            OnHeading::FoldAll => "fold_all",
            OnHeading::OpenAll => "open_all",
        }
    }

    fn label(self) -> &'static str {
        match self {
            OnHeading::New(_) => tr!("commands.actions.new_symbol"),
            OnHeading::FoldAll => tr!("shell.symbol_library.fold_all"),
            OnHeading::OpenAll => tr!("shell.symbol_library.open_all"),
        }
    }
}

/// What the person did in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Did {
    /// Enter in the search.
    Entered,
    /// Escape in the search.
    Left,
    Asked(Ask, Tile),
    /// A new symbol in this group.
    New(SymbolFamily),
    /// The connector builder's tile.
    Connector,
}

/// What the right-click menus go by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Offers<'a> {
    pub favourites: &'a [SymbolId],
    /// The project takes changes.
    pub writable: bool,
    /// The menu is Library's own, which shows the symbol already.
    pub in_library: bool,
}

/// The symbols there are to show, those of the libraries as the search finds them.
#[derive(Debug, Clone)]
pub(crate) struct Symbols {
    project: Rc<Vec<ProjectSymbol>>,
    libraries: Found,
    /// The built-in ones are offered.
    iso: bool,
    /// As in [`ProjectSymbols`].
    of_standard: Rc<BTreeMap<symbols::StarterKey, DefinitionId>>,
}

/// What the list is given to show.
pub(crate) struct Shown<'a> {
    pub symbols: &'a Symbols,
    /// The symbol being placed, drawn as chosen.
    pub chosen: Option<Tile>,
    pub offers: Offers<'a>,
}

impl SymbolList {
    /// The first tile shown.
    pub(crate) fn first(&self, of: &Symbols, favourites: &[SymbolId]) -> Option<Item> {
        sections(self, of, favourites).iter().flat_map(|(_, tiles)| tiles).map(|e| e.item).next()
    }

    /// The search with the source icons on its line; the key pressed in it.
    fn search_line(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let icons = Source::ALL.len() as f32 * (size::ICON_BUTTON + space::XS);
            let r = SearchField::new(&mut self.query, crate::text::label(FIELD))
                .id(egui::Id::unique(SEARCH))
                .placeholder(crate::text::label(FIELD))
                .char_limit(symbols::project::MAX_QUERY)
                .width(ui.available_width() - icons)
                .show(ui);
            ecad_widgets::prim::author_id(&r, SEARCH);
            for src in Source::ALL {
                let on = self.shows(src);
                let r = ui.add(IconButton::new(src.icon(), src.label()).soft().selected(on));
                ecad_widgets::prim::author_id(&r, &format!("{SOURCE}.{}", src.word()));
                if r.clicked() {
                    self.shown[src.index()] = !on;
                }
            }
            if !r.lost_focus() {
                None
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                Some(Did::Entered)
            } else {
                crate::shell::keys::escape_pressed(ui.ctx()).then_some(Did::Left)
            }
        })
        .inner
    }

    /// The headings and their tiles, scrolling in the room left.
    fn tiles(&mut self, ui: &mut egui::Ui, with: &Shown<'_>) -> Option<Did> {
        let mut did = None;
        let searching = !self.query.trim().is_empty();
        let shown = sections(self, with.symbols, with.offers.favourites);
        let scroll = egui::ScrollArea::vertical().id_salt("ecad.symbol_library.scroll").auto_shrink([false, false]);
        scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if searching && shown.is_empty() {
                said(ui, tr!("shell.symbol_library.no_symbol_matches"));
            }
            for (heading, tiles) in &shown {
                let open = searching || self.open.contains(heading);
                // The connector builder is no symbol: the count is Library's.
                let symbols = tiles.iter().filter(|e| e.item != Item::Connector).count();
                let row = head(ui, GROUP, *heading, symbols, (!searching).then_some(open));
                if !searching {
                    row.context_menu(|ui| match heading_menu(ui, *heading, with.offers.writable) {
                        Some(OnHeading::New(g)) => did = Some(Did::New(g)),
                        Some(OnHeading::FoldAll) => self.open.clear(),
                        Some(OnHeading::OpenAll) => self.open.extend(shown.iter().map(|(h, _)| *h)),
                        None => {}
                    });
                }
                if row.clicked() {
                    if !self.open.remove(heading) {
                        self.open.insert(*heading);
                    }
                    ui.ctx().request_repaint();
                }
                if !open {
                    continue;
                }
                if tiles.is_empty() {
                    said(ui, tr!("shell.symbol_library.no_favourites"));
                }
                let columns = (((ui.available_width() + space::S) / (TILE_SIZE.x + space::S)) as usize).max(1);
                let base = if *heading == Heading::Favourites { FAVOURITE } else { TILE };
                for row in tiles.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        for e in row {
                            let Item::Symbol(tile) = e.item else {
                                let r = symbol_tile(ui, e, false);
                                ecad_widgets::prim::author_id(&r, CONNECTOR);
                                if r.clicked() {
                                    did = Some(Did::Connector);
                                }
                                continue;
                            };
                            let r = symbol_tile(ui, e, with.chosen == Some(tile));
                            ecad_widgets::prim::author_id(&r, &format!("{base}.{}", e.word));
                            if r.clicked() {
                                did = Some(Did::Asked(Ask::Place, tile));
                            }
                            r.context_menu(|ui| {
                                if let Some(ask) = menu(ui, tile, &with.offers) {
                                    did = Some(Did::Asked(ask, tile));
                                }
                            });
                        }
                    });
                    ui.add_space(space::S);
                }
            }
        });
        did
    }
}

/// A quiet line in the list.
fn said(ui: &mut egui::Ui, words: &str) {
    let text = egui::RichText::new(words).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
    ui.add(egui::Label::new(text).wrap());
    ui.add_space(space::S);
}

/// A heading's row: its mark, its name and, at the right, its count. `open`: it folds, and is open or not. `base` starts its
/// stable id.
pub(crate) fn head(ui: &mut egui::Ui, base: &str, heading: Heading, count: usize, open: Option<bool>) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let sense = if open.is_some() { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW_LIST), sense);
    let family = heading.name().to_string();
    let spoken = match count {
        1 => tr!("shell.symbol_library.family_one", family = family),
        n => tr!("shell.symbol_library.family_count", family = family, n = n.to_string()),
    };
    resp.widget_info(|| match open {
        Some(open) => egui::WidgetInfo::selected(egui::Role::Button, true, open, &spoken),
        None => egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken),
    });
    ecad_widgets::prim::author_id(&resp, &format!("{base}.{}", heading.word()));
    let p = ui.painter();
    if open.is_some() && resp.hovered() {
        p.rect_filled(r, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(s.hover));
    }
    if resp.has_focus() {
        let ring = egui::Stroke::new(line::FOCUS_RING_PX, ecad_widgets::color(s.accent_text));
        p.rect_stroke(r, ecad_widgets::style::corner(radius::CHIP), ring, egui::StrokeKind::Inside);
    }
    let ink = ecad_widgets::color(s.text_2);
    let mut x = r.left() + space::XS;
    let mut mark = |icon: Icon| {
        ecad_widgets::icons::paint(p, Rect::from_min_size(pos2(x, r.center().y - MARK / 2.0), vec2(MARK, MARK)), icon, ink);
        x += MARK + space::S;
    };
    if let Some(open) = open {
        mark(if open { Icon::ChevronDown } else { Icon::ChevronRight });
    }
    if heading == Heading::Favourites {
        mark(Icon::Star);
    }
    bar::text_at(ui, x, r.center().y, heading.name(), ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
    let at = pos2(r.right() - space::XS, r.center().y);
    p.text(at, egui::Align2::RIGHT_CENTER, count.to_string(), bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_3));
    resp
}

/// One line of a right-click menu, greyed with the reason `off`. Whether it was chosen, which closes the menu.
fn menu_item(ui: &mut egui::Ui, word: &str, label: &str, off: Option<&str>) -> bool {
    let mut r = ui.add_enabled(off.is_none(), egui::Button::new(label));
    ecad_widgets::prim::author_id(&r, &format!("{MENU}.{word}"));
    if let Some(why) = off {
        r = r.on_disabled_hover_text(why);
    }
    if r.clicked() {
        ui.close();
    }
    r.clicked()
}

/// What a right-click on `tile` offers; what was chosen.
pub(crate) fn menu(ui: &mut egui::Ui, tile: Tile, with: &Offers<'_>) -> Option<Ask> {
    let mut asked = None;
    let kept = symbol_of(tile).is_some_and(|id| with.favourites.iter().any(|k| k.definition == id.definition));
    let show: &[Ask] = if with.in_library { &[] } else { &[Ask::ShowInLibrary] };
    let delete: &[Ask] = if matches!(tile, Tile::Project(_)) { &[Ask::Delete] } else { &[] };
    let parts: [&[Ask]; 4] = [&[Ask::Place, Ask::Favourite(!kept)], &[Ask::Edit, Ask::NewFrom, Ask::Copy], show, delete];
    for (i, part) in parts.into_iter().filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            ui.separator();
        }
        for ask in part {
            if menu_item(ui, ask.word(), ask.label(), ask.off(tile, with.writable)) {
                asked = Some(*ask);
            }
        }
    }
    asked
}

/// What a right-click on `heading` offers; what was chosen.
pub(crate) fn heading_menu(ui: &mut egui::Ui, heading: Heading, writable: bool) -> Option<OnHeading> {
    let mut asked = None;
    if let Heading::Group(g) = heading {
        let off = (!writable).then(|| crate::text::label(crate::commands::actions::READ_ONLY));
        let new = OnHeading::New(g);
        if menu_item(ui, new.word(), new.label(), off) {
            asked = Some(new);
        }
        ui.separator();
    }
    for all in [OnHeading::FoldAll, OnHeading::OpenAll] {
        if menu_item(ui, all.word(), all.label(), None) {
            asked = Some(all);
        }
    }
    asked
}

/// One tile: the symbol on paper and its name under it (cut short with `…` after two lines; whole, with where the symbol
/// comes from, in its hint). A tile with the keyboard, and the one chosen (`on`), are outlined.
fn symbol_tile(ui: &mut egui::Ui, e: &Entry<'_>, on: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(TILE_SIZE, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, e.name));
    if ui.is_rect_visible(r) {
        let fill = if on {
            s.accent_soft
        } else if resp.hovered() {
            s.hover
        } else {
            s.raised
        };
        let stroke = if on || resp.has_focus() { s.accent } else { s.line };
        let width = if resp.has_focus() { 2.0 * line::HAIRLINE_PX } else { line::HAIRLINE_PX };
        ui.painter().rect(
            r,
            ecad_widgets::style::corner(radius::TILE),
            ecad_widgets::color(fill),
            egui::Stroke::new(width, ecad_widgets::color(stroke)),
            egui::StrokeKind::Inside,
        );
        let picture = Rect::from_min_size(r.min + vec2(space::XS, space::XS), vec2(r.width() - 2.0 * space::XS, PICTURE_H));
        thumb(ui, picture, e.def);
        if e.item == Item::Connector {
            let ink = ecad_widgets::color(ecad_model::palette::sheet::PAPER.ink);
            ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(picture.center(), vec2(ICON, ICON)), Icon::Connector, ink);
        }
        let format = egui::TextFormat { font_id: bar::font(ui, ui_type::SMALL), color: ecad_widgets::color(s.text), ..Default::default() };
        let mut job = egui::text::LayoutJob::single_section(e.name.to_string(), format);
        job.halign = egui::Align::Center;
        let room = r.width() - 2.0 * space::XS;
        job.wrap = egui::text::TextWrapping { max_width: room, max_rows: NAME_LINES, break_anywhere: false, overflow_character: Some('\u{2026}') };
        let text = ui.painter().layout_job(job);
        let y = (picture.bottom() + r.bottom() - text.size().y) / 2.0;
        ui.painter().galley(pos2(r.center().x, y), text, ecad_widgets::color(s.text));
    }
    resp.on_hover_text(format!("{} \u{b7} {}", e.name, e.source))
}

/// Definition `def` drawn in `r` on a light tile (the sheet's paper), or a plain tile.
pub(crate) fn thumb(ui: &egui::Ui, r: Rect, def: Option<&Definition>) {
    let paper = ecad_model::palette::sheet::PAPER;
    ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(paper.sheet));
    if let Some(d) = def {
        crate::library::browser::paint_symbol(ui.painter(), r.shrink(space::XS), d, ecad_widgets::color(paper.ink), None);
    }
}

impl App {
    /// The project's symbols, read again when the project changed.
    pub(crate) fn listed_symbols(&mut self) -> Rc<Vec<ProjectSymbol>> {
        let at = (self.seen.project_serial, self.change_count());
        let shelf = self.library.libraries.shelf.serial();
        if self.shell.tools.symbols.at != Some(at) || self.shell.tools.symbols.shelf != shelf {
            let read = self.project.clone().and_then(|p| {
                p.read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    let (list, stale) = (project_symbols(doc), symbols::starter_update::stale(doc).len());
                    (list, stale, symbols::project::Letters::of(doc), doc.stands_on_iso(), symbols::drawn::of_standard(doc))
                })
                .ok()
            });
            let (list, stale, letters, on_iso, of_standard) = read.unwrap_or_else(|| (Vec::new(), 0, Default::default(), true, Default::default()));
            self.shell.tools.symbol_library.letters = letters;
            self.shell.tools.symbols = ProjectSymbols { at: Some(at), list: Rc::new(list), stale, on_iso, of_standard: Rc::new(of_standard), shelf };
        }
        self.shell.tools.symbols.list.clone()
    }

    /// The symbols to pick from now.
    fn symbols_shown(&mut self) -> Symbols {
        let project = self.listed_symbols();
        let shelf = &self.library.libraries.shelf;
        Symbols {
            project,
            libraries: shelf.find(&self.shell.tools.symbol_library.query),
            iso: shelf.offers_iso_symbols(self.shell.tools.symbols.on_iso),
            of_standard: self.shell.tools.symbols.of_standard.clone(),
        }
    }

    /// How many symbols are offered beside the project's own: the built-in ones, and those of libraries that the project has no copy of.
    pub(crate) fn symbols_offered(&self) -> usize {
        let (shelf, own, of_standard) = (&self.library.libraries.shelf, &self.shell.tools.symbols.list, &self.shell.tools.symbols.of_standard);
        let iso = if shelf.offers_iso_symbols(self.shell.tools.symbols.on_iso) {
            symbols::catalogue::STARTERS.iter().filter(|s| s.is_offered() && !of_standard.contains_key(&s.key)).count()
        } else {
            0
        };
        iso + shelf.find("").iter().filter(|s| s.is_for(of_standard) && !own.iter().any(|p| p.lineage == s.id)).count()
    }

    /// The symbol `id` of a library of this computer.
    pub(crate) fn library_symbol(&self, id: SymbolId) -> Option<std::sync::Arc<LibrarySymbol>> {
        self.library.libraries.shelf.symbol(id.definition)
    }

    /// Do what was asked of the symbol `tile`.
    pub fn symbol_menu_act(&mut self, ask: Ask, tile: Tile) {
        if !matches!(ask, Ask::Place | Ask::Favourite(_)) && self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let r = match ask {
            Ask::Place => self.place_symbol(tile),
            Ask::Favourite(on) => {
                if let Some(id) = symbol_of(tile) {
                    let kept = &mut self.shell.state.favourites;
                    // A copy the project took from a library is the same symbol.
                    kept.retain(|k| k.definition != id.definition);
                    if on {
                        kept.push(id);
                    }
                }
                Ok(())
            }
            Ask::Edit => {
                self.browser_acts(vec![crate::library::browser::Act::Edit(tile)]);
                Ok(())
            }
            Ask::NewFrom => self.draft_from(tile).map(|draft| {
                self.library.back_to_page = false;
                self.open_builder(draft);
            }),
            Ask::Copy => self.copy_symbol(tile),
            Ask::ShowInLibrary => {
                self.show_symbol_in_library(tile);
                Ok(())
            }
            Ask::Delete => self.delete_symbol(tile),
        };
        let in_library = self.shell.state.workspace == crate::shell::Workspace::Library;
        self.library.browser.refused = None;
        match r {
            // The line that says it on a page is not in Library.
            Err(e) if in_library => {
                let words = format!("{}: {e}", ask.label());
                self.note_error(None, &words);
                self.cad.session.echo(words.clone());
                self.library.browser.refused = Some(words);
            }
            Err(e) => self.refuse(ask.label(), e.to_string(), None),
            Ok(()) => {}
        }
    }

    /// Delete the project's symbol `tile`; one that is used is refused, and the refusal says where.
    fn delete_symbol(&mut self, tile: Tile) -> Result<(), AppError> {
        let Tile::Project(lineage) = tile else { return Ok(()) };
        let r = self.call::<Symboldelete>(DeleteParams { lineage });
        self.after_logic();
        let gone = r?.version;
        if self.library.browser.selected == Some(tile) {
            self.library.browser.selected = None;
        }
        self.cad.session.echo(tr!("shell.symbol_library.deleted", name = gone.name.unwrap_or_default()));
        Ok(())
    }

    /// Open the symbol builder on a new symbol of kind `group`.
    pub(crate) fn new_symbol_in(&mut self, group: SymbolFamily) {
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        self.library.back_to_page = false;
        let mut draft = Draft::new();
        draft.family = group.word().to_string();
        self.open_builder(draft);
    }

    /// Start the connector builder.
    fn build_connector(&mut self) {
        if let Some(a) = crate::commands::actions::find(BUILDER) {
            self.start_tool(a);
        }
    }

    /// Enter in the search takes the first tile shown; with nothing typed, the symbol a running Place Symbol has; with no
    /// match, none is left on the cursor.
    pub(crate) fn enter_search(&mut self) {
        let placing = self.placing_step() != Step::Idle;
        let of = self.symbols_shown();
        let list = &self.shell.tools.symbol_library;
        let empty = list.query.trim().is_empty();
        let item = if !empty {
            list.first(&of, &self.shell.state.favourites)
        } else if placing {
            self.chosen_tile().map(Item::Symbol)
        } else {
            None
        };
        match item {
            Some(Item::Symbol(tile)) => self.symbol_menu_act(Ask::Place, tile),
            Some(Item::Connector) => self.build_connector(),
            None if placing && !empty => self.place_no_symbol(),
            None => {}
        }
    }

    /// Start placing the symbol `tile`.
    fn place_symbol(&mut self, tile: Tile) -> Result<(), AppError> {
        let pick = match tile {
            Tile::Builtin(k) => Pick::Symbol(k),
            Tile::Project(l) => {
                let key = self.listed_symbols().iter().find(|p| p.lineage == l).and_then(|p| p.key.clone());
                Pick::Project(key.ok_or_else(|| AppError::refused(tr!("library.view.that_symbol_has_no_key_to")))?)
            }
            // By its library and its key there: the project's own copy of it is placed, or made.
            Tile::Library(id) => {
                let found = self.library_symbol(id).ok_or_else(|| AppError::refused(tr!("libraries.symbol_gone")))?;
                Pick::Project(found.place_key())
            }
            Tile::Draft(_) => return Ok(()),
        };
        if self.shell.state.workspace == crate::shell::Workspace::Library {
            self.go_to_a_drawing_page();
        }
        // What the tool refuses it says itself.
        let _ = self.start_pick(pick);
        Ok(())
    }

    /// The tag letter of built-in symbol `s`: the open project's libraries', else the program's.
    fn letter_of(&mut self, s: &symbols::Starter) -> String {
        let letter = |doc: &Document| ecad_electrical::defaults::symbols::library_prefix(doc, s).to_string();
        let project = self.project.clone();
        let own = project.and_then(|p| p.read(&mut self.cad.session, |p, _| letter(p.ledger.document())).ok());
        own.unwrap_or_else(|| letter(ecad_engine::project::no_project()))
    }

    /// A new symbol to be drawn, as the symbol `tile` is: its drawing, points, texts and defaults, with no key yet.
    ///
    /// # Errors
    /// No such symbol.
    pub(crate) fn draft_from(&mut self, tile: Tile) -> Result<Draft, AppError> {
        let (def, name, prefix, from) = match tile {
            Tile::Builtin(k) => {
                let s = symbols::catalogue::starter(k);
                (s.iso_definition()?.clone(), crate::text::label(s.name).to_string(), Some(self.letter_of(s)), s.id)
            }
            Tile::Project(l) => {
                let p = self.project.clone().ok_or(AppError::refused("No project is open."))?;
                let newest = p.read(&mut self.cad.session, |p, _| symbols::project::newest(p.ledger.document(), l).map(|v| (v.id, v.def.clone())))?;
                let (id, def) = newest.ok_or(AppError::refused("No such symbol."))?;
                let name = def.name.to_string();
                (def, name, None, id)
            }
            Tile::Library(id) => {
                let found = self.library_symbol(id).ok_or(AppError::refused("No such symbol."))?;
                (Definition::clone(&found.definition), found.about.name.clone(), None, id.definition)
            }
            Tile::Draft(_) => return Err(AppError::refused("No such symbol.")),
        };
        let mut draft = Draft::of_content(&Content::of(&def).saying_earth(&def), From::New);
        draft.key.clear();
        draft.name = name;
        if let Some(prefix) = prefix {
            draft.prefix = prefix;
        }
        if let Tile::Builtin(k) = tile {
            // One with texts of its own needs a place for its tag only.
            let bare = draft.shape.slots.is_empty();
            let missing = symbols::anchors::slots(symbols::catalogue::starter(k), &def).into_iter();
            draft.shape.slots.extend(missing.filter(|s| bare || s.text == ecad_model::SlotText::Tag));
        }
        // The project has nothing that one of a library would come from.
        draft.from = (!matches!(tile, Tile::Library(_))).then(|| from.hex());
        draft.mark_start();
        Ok(draft)
    }

    /// Copy the built-in symbol `tile` to the project, as a symbol of its own to edit; its group is unfolded.
    fn copy_symbol(&mut self, tile: Tile) -> Result<(), AppError> {
        let Tile::Builtin(k) = tile else { return Ok(()) };
        let mut draft = self.draft_from(tile)?;
        draft.name = tr!("shell.symbol_library.copy_of", name = draft.name.clone());
        draft.key = free_key(k.word(), &self.listed_symbols());
        let mut params = draft.params();
        params["from"] = serde_json::json!(draft.from);
        let r = self.cad.run("symbolnew", params).map_err(AppError::from);
        self.after_logic();
        r?;
        self.shell.tools.symbol_library.open.insert(Heading::Group(symbols::catalogue::starter(k).group));
        self.cad.session.echo(tr!("shell.symbol_library.copied", name = draft.name));
        Ok(())
    }

    /// Open Library on the symbol `tile`, in its group.
    pub(crate) fn show_symbol_in_library(&mut self, tile: Tile) {
        let group = match tile {
            Tile::Builtin(k) => Some(symbols::catalogue::starter(k).group),
            Tile::Project(l) => self.listed_symbols().iter().find(|p| p.lineage == l).map(|p| p.group),
            Tile::Library(id) => self.library_symbol(id).map(|s| s.about.group),
            Tile::Draft(_) => None,
        };
        self.browse_symbols();
        let b = &mut self.library.browser;
        b.query.clear();
        b.source = Default::default();
        b.category = group.map_or(Category::All, Category::Group);
        b.selected = Some(tile);
        if self.device_card_on() {
            self.open_inspector();
        }
    }

    /// Open Library on its symbols.
    pub(crate) fn browse_symbols(&mut self) {
        self.library.browser.tab = crate::library::browser::LibraryTab::Symbols;
        self.set_workspace(crate::shell::Workspace::Library);
        self.shell.state.set_tab(crate::shell::Tab::Symbols);
    }
}

/// A key for a copy of the built-in symbol `word`, which no symbol of `project` has: `coil-2`.
fn free_key(word: &str, project: &[ProjectSymbol]) -> String {
    let taken = |k: &str| project.iter().any(|p| p.key.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(k)));
    let numbered = (2_usize..).map(|n| {
        let end = format!("-{n}");
        let room = symbols::project::MAX_KEY.saturating_sub(end.len());
        format!("{}{end}", word.chars().take(room).collect::<String>())
    });
    numbered.into_iter().find(|k| !taken(k)).unwrap_or_default()
}

/// Draw the card's body in `rect`.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let symbols = t.symbols_shown();
    let writable = t.project_open() && t.writable();
    let placing = t.placing_step() != Step::Idle;
    let chosen = if placing { t.chosen_tile() } else { None };
    let mut update = false;
    let mut did = None;
    let stale = t.shell.tools.symbols.stale;
    let view = &mut t.shell.tools.symbol_library;
    let with = Shown { symbols: &symbols, chosen, offers: Offers { favourites: &t.shell.state.favourites, writable, in_library: false } };
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, space::S))), |ui| {
        did = view.search_line(ui);
        if stale > 0 {
            ui.add_space(space::S);
            let words = tr!("shell.symbol_library.update_from_library_n", n = stale.to_string());
            let r = ui.add(Button::new(&words).small());
            ecad_widgets::prim::author_id(&r, UPDATE);
            update = r.on_hover_text(tr!("shell.symbol_library.update_from_library_hint")).clicked();
        }
        ui.add_space(space::XS);
        did = view.tiles(ui, &with).or(did);
    });
    match did {
        Some(Did::Asked(ask, tile)) => t.symbol_menu_act(ask, tile),
        Some(Did::New(group)) => t.new_symbol_in(group),
        Some(Did::Connector) => t.build_connector(),
        Some(Did::Entered) => t.enter_search(),
        // Escape ends the tool, as it does on the page.
        Some(Did::Left) if placing => {
            crate::shell::keys::take_escape(ui.ctx());
            t.end_tool();
        }
        Some(Did::Left) | None => {}
    }
    if update {
        t.panel_action(crate::pages::project_panel::Action::UpdateStarters);
    }
}
