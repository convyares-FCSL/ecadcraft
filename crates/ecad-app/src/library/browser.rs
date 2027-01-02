//! The Library browser (Library ▸ Symbols): the search and the Source filter (All, Built-in, Project)
//! across the top, the category tree at the left with the sources under it, the tiles in the centre
//! grouped by kind ([`GROUPS`], as in the Symbol library panel), and the selected symbol in the right panel. Project symbols and drafts are
//! listed with the built-ins; every tile names its source; hovering a tile shows its connection points
//! and text slots. A lineage shows its newest version only. The Library's other tabs draw themselves
//! ([`crate::library::view`]).

use ecad_text_macros::tr;
use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_electrical::symbols::groups::family_of;
use ecad_electrical::symbols::{self, Starter};
use ecad_engine::libraries::Shelf;
use ecad_model::SymbolFamily;
use ecad_model::naming::prefix::SymbolId;
use ecad_model::{Definition, DefinitionId, Document, Primitive, Pt};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, pos2, vec2};

use crate::shell::bar;
use crate::shell::symbol_library::{Ask, Heading, Offers, OnHeading, head as heading_row, heading_menu, menu};

/// A point mark's ring stroke, px, and where its label sits.
const PIN_PX: f32 = 1.25;
const PIN_LABEL: egui::Vec2 = egui::vec2(5.0, -5.0);
/// A point mark's radius and a slot mark's, px.
const POINT_R: f32 = 3.5;
const SLOT_R: f32 = 2.0;
/// A chip's height in the filter row.
const CHIP_H: f32 = 22.0;
/// A symbol tile: its picture's height, and its name's inset and height.
const TILE_PICTURE_H: f32 = 84.0;
const TILE_TEXT_INSET: f32 = 10.0;
const TILE_TEXT_H: f32 = 36.0;
/// The preview's height in the details.
const PREVIEW_H: f32 = 170.0;

/// Stable ids (author ids); the browser's own is its area's id.
pub(crate) const BROWSER: &str = "library.browser";
pub const NEW: &str = "library.browser.new";
pub const SEARCH: &str = "library.browser.search";
pub const RETURN: &str = "library.browser.return";
pub const PLACE: &str = "library.browser.place";
pub(crate) const RESUME: &str = "library.browser.resume";
pub(crate) const FORGET: &str = "library.browser.forget";
pub const PLACED_NEXT: &str = "library.browser.placed-next";
/// A tile is `library.browser.tile.<lineage hex>` (a project symbol) or `.<key>` (a built-in).
pub const TILE: &str = "library.browser.tile";
/// A group's heading is `library.browser.group.<word>` ([`Heading::word`]).
pub const GROUP: &str = "library.browser.group";
/// Where the symbol picked is used, in the panel at the right.
pub const USED: &str = "library.browser.used";
/// Why what a right-click asked was not done.
pub const REFUSED: &str = "library.browser.refused";
/// The tree's width inside the main view.
pub(crate) const TREE_W: f32 = 236.0;
/// A tile's size: its picture, a name of two lines and its source.
pub const TILE_W: f32 = 164.0;
pub const TILE_H: f32 = 160.0;
/// The filter row's height.
pub(crate) const FILTERS_H: f32 = 40.0;
/// The search field's width in the filter row.
const SEARCH_W: f32 = 280.0;

/// The Library's tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LibraryTab {
    #[default]
    Symbols,
    Parts,
    TitleBlocks,
    Images,
    Libraries,
}

/// What a tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tile {
    Project(DefinitionId),
    Builtin(ecad_electrical::symbols::StarterKey),
    /// A symbol of a library of this computer, which the project has no copy of.
    Library(SymbolId),
    Draft(u64),
}

impl Tile {
    /// The tile's stable id (author id).
    pub fn name(self) -> String {
        match self {
            Tile::Project(l) => format!("{TILE}.{}", l.hex()),
            Tile::Builtin(k) => format!("{TILE}.{k}"),
            Tile::Library(s) => format!("{TILE}.{}", s.definition.hex()),
            Tile::Draft(n) => format!("{TILE}.draft.{n}"),
        }
    }
}

/// A category of the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Category {
    #[default]
    All,
    Project,
    Drafts,
    /// The symbols of one kind, the project's and the built-in ones.
    Group(SymbolFamily),
}

/// The Source filter (the filter row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceFilter {
    #[default]
    All,
    Builtin,
    Project,
    /// The libraries of this computer, ISO apart.
    Libraries,
}

/// The groups of the symbol lists in their order, with their names.
pub const GROUPS: [(SymbolFamily, &str); 11] = [
    (SymbolFamily::Contacts, "Contacts"),
    (SymbolFamily::Actuators, "Coils and actuators"),
    (SymbolFamily::Protection, "Protection"),
    (SymbolFamily::Supplies, "Power supplies"),
    (SymbolFamily::Sensors, "Sensors"),
    (SymbolFamily::Signals, "Signals and lamps"),
    (SymbolFamily::Terminals, "Terminals"),
    (SymbolFamily::Connectors, "Connectors"),
    (SymbolFamily::References, "References"),
    (SymbolFamily::Plc, "PLC"),
    (SymbolFamily::Other, "Other"),
];

/// The name of group `g`, in the language shown.
pub(crate) fn group_name(g: SymbolFamily) -> &'static str {
    GROUPS.iter().find(|(x, _)| *x == g).map_or("", |(_, name)| crate::text::label(name))
}

/// The browser's state between frames.
#[derive(Debug, Clone, Default)]
pub struct Browser {
    pub tab: LibraryTab,
    pub query: String,
    pub category: Category,
    pub source: SourceFilter,
    pub selected: Option<Tile>,
    /// After Save: "Placed next: `<name>`" with its Place button.
    pub placed_next: Option<String>,
    /// What was asked of a symbol and could not be done, with the reason, under the tiles.
    pub refused: Option<String>,
    /// The tool that waits on the page meanwhile, by its name: a button goes back to it.
    pub waits: Option<String>,
}

/// One tile's data, read from the project before drawing.
#[derive(Debug, Clone)]
pub struct Entry {
    pub tile: Tile,
    pub name: String,
    pub key: String,
    /// `Project · v3`, `Built-in · read-only`, `Draft`.
    pub source: String,
    pub def: Option<Arc<Definition>>,
    /// The group of its kind; a draft has none yet.
    pub group: Option<SymbolFamily>,
    /// Placed copies (all versions of a project symbol).
    pub placed: usize,
    /// `v3 (12 placed) · v2 (1 placed)`.
    pub versions: Option<String>,
    /// A project copy of a built-in: `from Coil (built-in v1)`.
    pub from: Option<String>,
    /// A built-in's tag prefix (`-K`).
    pub prefix: Option<String>,
}

/// What the browser shows: the project's symbols and drafts, then the built-ins.
#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// The symbols of the libraries that the search finds.
    found: BTreeSet<DefinitionId>,
    /// The built-in symbols' letters, which the project's libraries give.
    letters: symbols::project::Letters,
}

impl Listing {
    /// Read the listing from `doc` (`None`: no project), the drafts and what `shelf` offers; `query` is what is searched for.
    pub fn read(doc: Option<&Document>, drafts: &[crate::library::Draft], shelf: &Shelf, query: &str) -> Self {
        let by = if let Some(doc) = doc { doc } else { ecad_engine::project::no_project() };
        let mut entries = Vec::new();
        let mut held = BTreeSet::new();
        if let Some(doc) = doc {
            for v in symbols::project::project_symbols(doc) {
                held.insert(v.lineage);
                let versions = symbols::project::versions_of(doc, v.lineage);
                let placed: Vec<usize> = versions.iter().map(|x| doc.items_using(x.id).len()).collect();
                let words: Vec<String> = versions
                    .iter()
                    .zip(&placed)
                    .rev()
                    .map(|(x, n)| tr!("library.browser.v_seq_n_placed", seq = x.seq.to_string(), n = n.to_string()))
                    .collect();
                let from = v
                    .def
                    .derived_from
                    .as_ref()
                    .and_then(symbols::project::starter_of_origin)
                    .map(|s| tr!("library.browser.from_name_built_in_v1", name = crate::text::label(s.name).to_string()));
                entries.push(Entry {
                    tile: Tile::Project(v.lineage),
                    name: v.def.name.to_string(),
                    key: v.key().unwrap_or_default().to_string(),
                    source: tr!("library.browser.project_v_seq", seq = v.seq.to_string()),
                    def: Some(Arc::new(v.def.clone())),
                    group: Some(family_of(v.def)),
                    placed: placed.iter().sum(),
                    versions: Some(words.join(" · ")),
                    from,
                    prefix: None,
                });
            }
        }
        for d in drafts {
            entries.push(Entry {
                tile: Tile::Draft(d.id),
                name: d.shown_name().to_string(),
                key: d.key.clone(),
                source: tr!("library.browser.draft_not_saved").into(),
                def: d.content().definition().ok().map(Arc::new),
                group: None,
                placed: 0,
                versions: None,
                from: None,
                prefix: None,
            });
        }
        // What the project has a copy of is listed as the project's.
        let of_standard = doc.map(symbols::drawn::of_standard).unwrap_or_default();
        for s in shelf.find("").iter().filter(|s| s.is_for(&of_standard) && !held.contains(&s.id)) {
            entries.push(Entry {
                tile: Tile::Library(s.symbol()),
                name: s.about.name.clone(),
                key: s.about.key.clone(),
                source: s.from.to_string(),
                def: Some(s.definition.clone()),
                group: Some(s.about.group),
                placed: 0,
                versions: None,
                from: None,
                prefix: None,
            });
        }
        let found = if query.trim().is_empty() { BTreeSet::new() } else { shelf.find(query).iter().map(|s| s.id).collect() };
        let iso = shelf.offers_iso_symbols(by.stands_on_iso());
        for s in symbols::catalogue::STARTERS.iter().filter(|s| iso && !s.is_size() && !of_standard.contains_key(&s.key)) {
            let placed = doc.and_then(|d| symbols::catalogue::embedded(d, s).map(|id| d.items_using(id).len())).unwrap_or(0);
            entries.push(Entry {
                tile: Tile::Builtin(s.key),
                name: crate::text::label(s.name).to_string(),
                key: s.key.to_string(),
                source: tr!("library.browser.iso_built_in").into(),
                def: s.iso_definition().ok().map(|d| Arc::new(d.clone())),
                group: Some(s.group),
                placed,
                versions: None,
                from: None,
                prefix: Some(ecad_electrical::defaults::symbols::library_prefix(by, s).to_string()),
            });
        }
        Listing { entries, found, letters: symbols::project::Letters::of(by) }
    }

    pub fn project_count(&self) -> usize {
        self.entries.iter().filter(|e| matches!(e.tile, Tile::Project(_))).count()
    }

    /// How many symbols group `g` has.
    pub fn group_count(&self, g: SymbolFamily) -> usize {
        self.entries.iter().filter(|e| e.group == Some(g)).count()
    }

    pub fn draft_count(&self) -> usize {
        self.entries.iter().filter(|e| matches!(e.tile, Tile::Draft(_))).count()
    }

    pub fn builtin_count(&self) -> usize {
        self.entries.iter().filter(|e| matches!(e.tile, Tile::Builtin(_))).count()
    }

    pub fn library_count(&self) -> usize {
        self.entries.iter().filter(|e| matches!(e.tile, Tile::Library(_))).count()
    }

    /// The tiles shown for the category, the source and the query.
    pub fn shown(&self, b: &Browser) -> Vec<&Entry> {
        let q = b.query.trim().to_lowercase();
        let starters: Option<Vec<&'static Starter>> = (!q.is_empty()).then(|| self.letters.search_library(&q));
        self.entries
            .iter()
            .filter(|e| match b.category {
                Category::All => true,
                Category::Project => matches!(e.tile, Tile::Project(_)),
                Category::Drafts => matches!(e.tile, Tile::Draft(_)),
                Category::Group(g) => e.group == Some(g),
            })
            .filter(|e| match b.source {
                SourceFilter::All => true,
                SourceFilter::Builtin => matches!(e.tile, Tile::Builtin(_)),
                SourceFilter::Project => matches!(e.tile, Tile::Project(_) | Tile::Draft(_)),
                SourceFilter::Libraries => matches!(e.tile, Tile::Library(_)),
            })
            .filter(|e| match (&starters, e.tile) {
                (None, _) => true,
                (Some(found), Tile::Builtin(k)) => found.iter().any(|s| s.key == k),
                (Some(_), Tile::Library(s)) => self.found.contains(&s.definition),
                (Some(_), Tile::Project(_)) => e.def.as_ref().is_some_and(|d| symbols::project::search_finds(d, &q)),
                (Some(_), Tile::Draft(_)) => e.name.to_lowercase().contains(&q) || e.key.to_lowercase().contains(&q),
            })
            .collect()
    }

    pub fn get(&self, t: Tile) -> Option<&Entry> {
        self.entries.iter().find(|e| e.tile == t)
    }
}

/// The heading a tile is listed under in the centre: Drafts, then the groups, a project's symbols first in each.
fn heading_of(e: &Entry) -> Heading {
    e.group.map_or(Heading::Drafts, Heading::Group)
}

/// The numbers of the pages symbol `tile` is on, in the order of the book, where no copy of it is a device's: a reference
/// arrow, a cable's mark. `None` when it is on no page or stands for devices.
pub fn pages_without_devices(doc: &Document, tile: Tile) -> Option<Vec<String>> {
    let defs: Vec<DefinitionId> = match tile {
        Tile::Project(l) => symbols::project::versions_of(doc, l).iter().map(|v| v.id).collect(),
        Tile::Builtin(k) => symbols::catalogue::embedded(doc, symbols::catalogue::starter(k)).into_iter().collect(),
        Tile::Library(_) | Tile::Draft(_) => Vec::new(),
    };
    let copies = || defs.iter().flat_map(|d| doc.items_using(*d)).filter_map(|i| doc.representation_of_item(i));
    if copies().any(|(_, r)| matches!(r.subject, ecad_model::Subject::Device(_))) {
        return None;
    }
    let on: BTreeSet<ecad_model::PageId> = copies().map(|(_, r)| r.page).collect();
    let pages = doc.page_order().iter().filter(|p| on.contains(p)).map(|p| ecad_model::document::book::page_number(doc, *p));
    Some(pages.collect::<Vec<_>>()).filter(|p| !p.is_empty())
}

/// What the browser asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// A new symbol of this kind.
    New(SymbolFamily),
    /// What the right-click menu of a symbol asks.
    Asked(Ask, Tile),
    Place(Tile),
    Edit(Tile),
    Resume(u64),
    Forget(u64),
    /// Back to the page and the tool that waits there.
    Return,
}

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// The connection points and text slots drawn over a symbol.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Marks {
    point: Color32,
    slot: Color32,
    /// Each slot's name beside it, where there is room: in the card at the side. A tile has only its dot, and its hint the name.
    names: bool,
}

/// Where a slot's name of `size` stands for its dot at `at`: beside the symbol, which is drawn in `symbol`, at the height of
/// the dot or a line or two off it; with no room there, beside the dot. It is inside `room` and clear of `taken`. `left`: the
/// slot is left of the symbol's middle, so its name goes that way first.
fn name_place(at: egui::Pos2, size: egui::Vec2, left: bool, symbol: Rect, room: Rect, taken: &[Rect]) -> Option<Rect> {
    let step = size.y + 1.0;
    let heights = [0.0, step, -step, 2.0 * step, -2.0 * step].map(|dy| at.y + dy - size.y / 2.0);
    let left_of = |x: f32| x.min(at.x) - space::S - size.x;
    let right_of = |x: f32| x.max(at.x) + space::S;
    let beside = [left_of(symbol.left()), right_of(symbol.right())];
    let near = [left_of(at.x), right_of(at.x)];
    let sides = [beside, near].map(|[l, r]| if left { [l, r] } else { [r, l] });
    let mut places = sides.into_iter().flatten().flat_map(|x| heights.map(|y| Rect::from_min_size(pos2(x, y), size)));
    places.find(|r| room.contains_rect(*r) && !taken.iter().any(|t| t.intersects(*r)))
}

/// Where definition `d` is on the screen when it is fitted in `rect`. `None`: there is no room for it.
pub(crate) fn fitted(rect: Rect, d: &Definition) -> Option<crate::sketch::Place> {
    let (lo, hi) = symbols::graphics::bounds(d);
    let (w, h) = ((hi.x - lo.x).max(5.0), (hi.y - lo.y).max(5.0));
    let s = ((rect.width() as f64) / w).min((rect.height() as f64) / h).min(8.0);
    let c = Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let origin = pos2(rect.center().x - (c.x * s) as f32, rect.center().y + (c.y * s) as f32);
    (s.is_finite() && s > 0.0).then_some(crate::sketch::Place { origin, scale: s as f32 })
}

/// Draw definition `d` fitted in `rect` in `ink`, with its points and slots where `marks` are given.
pub(crate) fn paint_symbol(p: &egui::Painter, rect: Rect, d: &Definition, ink: Color32, marks: Option<Marks>) {
    let Some(place) = fitted(rect, d) else { return };
    let s = f64::from(place.scale);
    let at = |q: Pt| place.to_screen(q);
    let st = Stroke::new(((0.35 * s) as f32).clamp(1.0, 2.0), ink);
    for g in &d.graphics {
        match &g.shape {
            Primitive::Text { at: a, height, value, .. } => {
                p.text(at(*a), Align2::LEFT_BOTTOM, value, ecad_widgets::style::ui_font(((*height * s) as f32 * 1.25).clamp(5.0, 14.0)), ink);
            }
            Primitive::Point { at: a } => {
                p.circle_filled(at(*a), 1.5, ink);
            }
            _ => crate::sketch::paint_shape(p, place, g, st, false),
        }
    }
    let Some(marks) = marks else { return };
    let (lo, hi) = symbols::graphics::bounds(d);
    let small = || ecad_widgets::style::ui_font(ui_type::MICRO.size);
    let mut taken = Vec::new();
    for t in &d.connection_points {
        p.circle_stroke(at(t.at), POINT_R, Stroke::new(PIN_PX, marks.point));
        taken.push(Rect::from_center_size(at(t.at), egui::Vec2::splat(2.0 * POINT_R)));
        taken.push(p.text(at(t.at) + PIN_LABEL, Align2::LEFT_BOTTOM, &t.key, small(), marks.point));
    }
    for sl in &d.texts {
        p.circle_filled(at(sl.at), SLOT_R, marks.slot);
        taken.push(Rect::from_center_size(at(sl.at), egui::Vec2::splat(2.0 * SLOT_R)));
    }
    for sl in d.texts.iter().filter(|_| marks.names) {
        let name = p.layout_no_wrap(crate::library::draft::slot_label(&sl.text.word()), small(), marks.slot);
        let symbol = Rect::from_two_pos(at(lo), at(hi));
        if let Some(r) = name_place(at(sl.at), name.size(), sl.at.x < (lo.x + hi.x) / 2.0, symbol, p.clip_rect(), &taken) {
            let end = if r.center().x < at(sl.at).x { r.right_center() } else { r.left_center() };
            p.line_segment([at(sl.at), end], Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, marks.slot));
            p.galley(r.min, name, marks.slot);
            taken.push(r);
        }
    }
}

/// A chip in the filter row, lit when `on`. Returns whether it was clicked.
fn chip(ui: &mut egui::Ui, text: &str, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let font = bar::font(ui, ui_type::SMALL);
    let w = bar::text_width(ui, text, ui_type::SMALL) + 2.0 * space::S;
    let (r, resp) = ui.allocate_exact_size(vec2(w, CHIP_H), Sense::click());
    let fill = if on {
        s.accent_soft
    } else if resp.hovered() {
        s.hover
    } else {
        s.raised
    };
    ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), c32(fill));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, font, c32(if on { s.accent_text } else { s.text_2 }));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    ecad_widgets::prim::author_id(&resp, &format!("library.filter.{}", text.to_lowercase().replace(' ', "_")));
    resp.clicked()
}

fn filter_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(bar::font(ui, ui_type::SMALL)).color(c32(ecad_widgets::SHELL.text_3)));
}

/// The browser in the main view; `folded` are its folded headings.
pub(crate) fn show(
    ui: &mut egui::Ui, main: Rect, b: &mut Browser, list: &Listing, sheet: &ecad_model::palette::Sheet, offers: &Offers<'_>,
    folded: &mut BTreeSet<Heading>,
) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let line = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line));
    let was = (b.selected, b.category, b.source);
    let mut acts = Vec::new();
    ui.painter().rect_filled(main, 0.0, c32(s.bg));

    // No row of its own tabs: the ribbon's tabs are the Library's, and New symbol is the ribbon's.
    let head = Rect::from_min_size(main.min, vec2(main.width(), 0.0));
    let total = list.entries.len();

    // The filter row.
    let shown = list.shown(b);
    let filters = Rect::from_min_size(pos2(main.left(), head.bottom()), vec2(main.width(), FILTERS_H));
    ui.painter().rect_filled(filters, 0.0, c32(s.panel));
    ui.painter().hline(filters.x_range(), filters.bottom() - 0.5, line);
    ui.scope_builder(egui::UiBuilder::new().max_rect(filters.shrink2(vec2(space::M, space::XS))), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            if let Some(tool) = &b.waits {
                let words = tr!("library.browser.back_to_tool", tool = tool.clone());
                let r = ui.add(ecad_widgets::prim::Button::new(&words).kind(ecad_widgets::prim::Kind::Primary).small());
                ecad_widgets::prim::author_id(&r, RETURN);
                if r.clicked() {
                    acts.push(Act::Return);
                }
                ui.add_space(space::M);
            }
            let search = ecad_widgets::prim::Field::new(&mut b.query, ecad_widgets::prim::FieldKind::Search, tr!("shell.placing.search_symbols"))
                .placeholder(tr!("library.browser.find_a_symbol_by_name_tag"))
                .width(SEARCH_W)
                .show(ui);
            ecad_widgets::prim::author_id(&search, SEARCH);
            ui.add_space(space::M);
            filter_label(ui, tr!("library.browser.source"));
            let project = list.project_count() + list.draft_count();
            for (f, text) in [
                (SourceFilter::All, tr!("devices.renumber_dialog.all").to_string()),
                (SourceFilter::Builtin, tr!("library.browser.built_in_list", list = list.builtin_count().to_string())),
                (SourceFilter::Project, tr!("library.browser.project_project", project = project.to_string())),
                (SourceFilter::Libraries, tr!("libraries.libraries_n", n = list.library_count().to_string())),
            ] {
                if f == SourceFilter::Libraries && list.library_count() == 0 && b.source != f {
                    continue;
                }
                if chip(ui, &text, b.source == f) {
                    b.source = f;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(tr!("library.browser.count_of_total_shown", count = shown.len().to_string(), total = total.to_string()))
                        .font(bar::font(ui, ui_type::SMALL))
                        .color(c32(s.text_3)),
                );
            });
        });
    });

    // The tree, with the sources at its foot.
    let tree = Rect::from_min_max(pos2(main.left(), filters.bottom()), pos2(main.left() + TREE_W, main.bottom()));
    ui.painter().rect_filled(tree, 0.0, c32(s.panel));
    ui.painter().vline(tree.right() - 0.5, tree.y_range(), line);
    let sources_h = 112.0;
    let tree_top = Rect::from_min_max(tree.min, pos2(tree.right(), tree.bottom() - sources_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_top.shrink2(vec2(0.0, space::S))), |ui| {
        let row = |ui: &mut egui::Ui, b: &mut Browser, c: Category, label: &str, n: usize| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ecad_widgets::tokens::size::ROW_LIST), Sense::click());
            let on = b.category == c;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
            ecad_widgets::prim::author_id(&resp, &format!("library.category.{}", label.to_lowercase()));
            if on {
                ecad_widgets::prim::picked(ui.painter(), r, 0.0);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, c32(s.hover));
            }
            bar::text_at(ui, r.left() + space::L, r.center().y, label, ui_type::BODY, c32(if on { s.text } else { s.text_2 }));
            let f = bar::font(ui, ui_type::SMALL);
            ui.painter().text(pos2(r.right() - space::M, r.center().y), Align2::RIGHT_CENTER, n.to_string(), f, c32(s.text_3));
            if resp.clicked() {
                b.category = c;
            }
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        row(ui, b, Category::All, tr!("library.browser.all_symbols"), total);
        if list.project_count() > 0 {
            row(ui, b, Category::Project, tr!("library.browser.this_project"), list.project_count());
        }
        if list.draft_count() > 0 {
            row(ui, b, Category::Drafts, tr!("library.browser.drafts"), list.draft_count());
        }
        for (g, _) in GROUPS {
            row(ui, b, Category::Group(g), group_name(g), list.group_count(g));
        }
    });
    let src = Rect::from_min_max(pos2(tree.left(), tree.bottom() - sources_h), tree.max);
    ui.painter().hline(src.x_range(), src.top() + 0.5, line);
    let mut y = src.top() + space::M + 6.0;
    bar::text_at(ui, src.left() + space::L, y, tr!("library.browser.sources"), ui_type::CAPTION, c32(s.text_3));
    y += 22.0;
    let f = bar::font(ui, ui_type::SMALL);
    for (name, n) in [
        (tr!("library.browser.iso_built_in"), tr!("library.browser.list_read_only", list = list.builtin_count().to_string())),
        (tr!("library.browser.this_project"), list.project_count().to_string()),
        (tr!("settings.later.libraries"), list.library_count().to_string()),
    ] {
        bar::text_at(ui, src.left() + space::L, y, name, ui_type::SMALL, c32(s.text));
        ui.painter().text(pos2(src.right() - space::M, y), Align2::RIGHT_CENTER, n, f.clone(), c32(s.text_3));
        y += 20.0;
    }
    if list.draft_count() > 0 {
        bar::text_at(ui, src.left() + space::L, y, tr!("library.browser.drafts"), ui_type::SMALL, c32(s.text));
        ui.painter().text(pos2(src.right() - space::M, y), Align2::RIGHT_CENTER, list.draft_count().to_string(), f.clone(), c32(s.warning));
    }

    // The tiles, grouped by category.
    let grid = Rect::from_min_max(pos2(tree.right(), filters.bottom()), main.max);
    let footer_h = if b.placed_next.is_some() || b.refused.is_some() { 40.0 } else { 0.0 };
    let body = Rect::from_min_max(grid.min, pos2(grid.right(), grid.bottom() - footer_h));
    let mut groups: Vec<(Heading, Vec<&Entry>)> = Vec::new();
    for e in &shown {
        let g = heading_of(e);
        match groups.iter_mut().find(|(k, _)| *k == g) {
            Some((_, v)) => v.push(e),
            None => groups.push((g, vec![e])),
        }
    }
    groups.sort_by_key(|(h, _)| GROUPS.iter().position(|(g, _)| *h == Heading::Group(*g)));
    // What a search finds, and the one group picked at the left, are always open.
    let folds = b.query.trim().is_empty() && !matches!(b.category, Category::Group(_));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(space::XL, space::L))), |ui| {
        egui::ScrollArea::vertical().id_salt("library.browser.scroll").auto_shrink([false, false]).show(ui, |ui| {
            // Clear of the scroll bar.
            ui.set_max_width(ui.available_width() - space::S);
            if shown.is_empty() {
                ui.label(egui::RichText::new(tr!("library.browser.nothing_matches_query", query = b.query.trim().to_string())).color(c32(s.text_3)));
            }
            for (heading, entries) in &groups {
                let open = !folds || !folded.contains(heading);
                let row = heading_row(ui, GROUP, *heading, entries.len(), folds.then_some(open));
                if folds {
                    row.context_menu(|ui| match heading_menu(ui, *heading, offers.writable) {
                        Some(OnHeading::New(g)) => acts.push(Act::New(g)),
                        Some(OnHeading::FoldAll) => folded.extend(groups.iter().map(|(h, _)| *h)),
                        Some(OnHeading::OpenAll) => folded.clear(),
                        None => {}
                    });
                }
                if row.clicked() {
                    if !folded.remove(heading) {
                        folded.insert(*heading);
                    }
                    ui.ctx().request_repaint();
                }
                if !open {
                    continue;
                }
                ui.add_space(space::S);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::M, space::M);
                    for e in entries {
                        tile(ui, b, e, sheet, offers, &mut acts);
                    }
                });
                ui.add_space(space::L);
            }
        });
    });
    if let Some(words) = b.refused.clone() {
        let f = Rect::from_min_max(pos2(grid.left(), grid.bottom() - footer_h), grid.max);
        ui.painter().rect_filled(f, 0.0, c32(s.panel));
        ui.painter().hline(f.x_range(), f.top() + 0.5, line);
        ui.scope_builder(egui::UiBuilder::new().max_rect(f.shrink2(vec2(space::L, space::XS))), |ui| {
            ui.horizontal_centered(|ui| {
                let shut = ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Close, tr!("developer.debugger.close")));
                if shut.clicked() {
                    b.refused = None;
                }
                let l = ui.add(egui::Label::new(egui::RichText::new(&words).color(c32(s.error))).truncate()).on_hover_text(&words);
                ecad_widgets::prim::author_id(&l, REFUSED);
            });
        });
    } else if let Some(name) = b.placed_next.clone() {
        let f = Rect::from_min_max(pos2(grid.left(), grid.bottom() - footer_h), grid.max);
        ui.painter().rect_filled(f, 0.0, c32(s.panel));
        ui.painter().hline(f.x_range(), f.top() + 0.5, line);
        ui.scope_builder(egui::UiBuilder::new().max_rect(f.shrink2(vec2(space::L, space::XS))), |ui| {
            ui.horizontal_centered(|ui| {
                let l = ui.label(tr!("library.browser.placed_next_name", name = name.to_string()));
                ecad_widgets::prim::author_id(&l, PLACED_NEXT);
                if let Some(t) = b.selected {
                    let r = ui.add(ecad_widgets::prim::Button::new(tr!("library.browser.place")).kind(ecad_widgets::prim::Kind::Primary).small());
                    if r.clicked() {
                        acts.push(Act::Place(t));
                    }
                }
            });
        });
    }
    // The refusal is about what was asked last.
    if was != (b.selected, b.category, b.source) {
        b.refused = None;
    }
    acts
}

/// One tile: the symbol on paper, its name and its source; hover names its points and slots.
fn tile(ui: &mut egui::Ui, b: &mut Browser, e: &Entry, sheet: &ecad_model::palette::Sheet, offers: &Offers<'_>, acts: &mut Vec<Act>) {
    let (r, resp) = ui.allocate_exact_size(vec2(TILE_W, TILE_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, b.selected == Some(e.tile), &e.name));
    ecad_widgets::prim::author_id(&resp, &e.tile.name());
    if ui.is_rect_visible(r) {
        paint_tile(ui, r, &resp, b.selected == Some(e.tile), e, sheet);
    }
    if resp.clicked() {
        b.selected = Some(e.tile);
    }
    if resp.double_clicked() {
        acts.push(match e.tile {
            Tile::Draft(n) => Act::Resume(n),
            t => Act::Place(t),
        });
    }
    if !matches!(e.tile, Tile::Draft(_)) {
        resp.context_menu(|ui| acts.extend(menu(ui, e.tile, offers).map(|ask| Act::Asked(ask, e.tile))));
    }
    if let Some(d) = &e.def {
        resp.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(&e.name).strong());
            let keys: Vec<String> = d.connection_points.iter().map(|t| t.key.to_string()).collect();
            let n = keys.len();
            ui.label(
                egui::RichText::new(tr!(
                    "library.browser.points_keys",
                    points = tr!("library.browser.n_connection_point", n = n as u64),
                    keys = keys.join(", ")
                ))
                .color(c32(ecad_widgets::SHELL.connect)),
            );
            if !d.texts.is_empty() {
                let slots: Vec<String> = d.texts.iter().map(|sl| crate::library::draft::slot_label(&sl.text.word()).to_string()).collect();
                ui.label(tr!(
                    "library.browser.count_slots",
                    count = tr!("library.browser.n_text_slot", n = slots.len() as u64),
                    slots = slots.join(", ")
                ));
            }
            if let Some(px) = &e.prefix {
                ui.label(
                    egui::RichText::new(tr!("library.browser.tag_letter_px", px = (ecad_electrical::fields::tag_prefix(px)).to_string()))
                        .color(c32(ecad_widgets::SHELL.text_2)),
                );
            }
        });
    }
}

/// Draw tile `e` in `r`; `chosen`: it is the one picked.
fn paint_tile(ui: &egui::Ui, r: Rect, resp: &egui::Response, chosen: bool, e: &Entry, sheet: &ecad_model::palette::Sheet) {
    let s = ecad_widgets::SHELL;
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, c32(if chosen { s.accent_soft } else { s.panel }));
    p.rect_stroke(
        r,
        6.0,
        Stroke::new(
            if chosen { 2.0 } else { 1.0 },
            c32(if chosen {
                s.accent
            } else if resp.hovered() {
                s.line_strong
            } else {
                s.line
            }),
        ),
        egui::StrokeKind::Inside,
    );
    let pic = Rect::from_min_size(
        r.min + egui::Vec2::splat(ecad_widgets::tokens::space::M),
        vec2(r.width() - 2.0 * ecad_widgets::tokens::space::M, TILE_PICTURE_H),
    );
    p.rect_filled(pic, 3.0, c32(sheet.sheet));
    if let Some(d) = &e.def {
        let marks = resp.hovered().then(|| Marks { point: c32(sheet.connection_point), slot: c32(sheet.placement_preview), names: false });
        paint_symbol(&p, pic.shrink(10.0), d, c32(sheet.ink), marks);
    }
    let name = p.layout(e.name.clone(), ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::BODY.size), c32(s.text), r.width() - 20.0);
    let name_h = name.size().y.min(36.0);
    p.with_clip_rect(Rect::from_min_size(pos2(r.left() + 10.0, pic.bottom() + 6.0), vec2(r.width() - 2.0 * TILE_TEXT_INSET, TILE_TEXT_H))).galley(
        pos2(r.left() + 10.0, pic.bottom() + 6.0),
        name,
        c32(s.text),
    );
    let tone = if matches!(e.tile, Tile::Draft(_)) { s.warning } else { s.text_3 };
    let src = match e.tile {
        Tile::Project(_) => tr!("inspector.checks_tab.project"),
        _ => e.source.as_str(),
    };
    let drawn_for = e.def.as_ref().map(|d| d.drawn_for).filter(|d| !d.is_schematic());
    let src = drawn_for.map_or_else(|| src.to_string(), |d| format!("{src} · {}", super::drawing_words(d)));
    p.text(
        pos2(r.left() + 10.0, (pic.bottom() + 10.0 + name_h).max(r.bottom() - 22.0)),
        Align2::LEFT_TOP,
        src,
        ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::CAPTION.size),
        c32(tone),
    );
}

/// The selected symbol in the right panel; `pages`: those it is on, when no device is drawn with it
/// ([`pages_without_devices`]).
pub fn details(ui: &mut egui::Ui, b: &Browser, list: &Listing, pages: Option<&[String]>) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    let Some(e) = b.selected.and_then(|t| list.get(t)) else {
        ui.add_space(space::L);
        ui.label(egui::RichText::new(tr!("library.browser.select_a_symbol_to_see_its")).small().color(c32(s.text_3)));
        return acts;
    };
    if let Some(d) = &e.def {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_H), Sense::hover());
        let sheet = &ecad_model::palette::sheet::PAPER;
        ui.painter().rect_filled(r, 4.0, c32(sheet.sheet));
        let marks = Marks { point: c32(sheet.connection_point), slot: c32(sheet.placement_preview), names: true };
        paint_symbol(&ui.painter_at(r), r.shrink(24.0), d, c32(sheet.ink), Some(marks));
    }
    ui.add_space(space::M);
    ui.label(egui::RichText::new(&e.name).font(bar::font(ui, ui_type::TITLE)).color(c32(s.text)));
    // What kind of thing it is, then where it comes from, as on every Properties panel.
    let source = match e.tile {
        Tile::Builtin(_) => tr!("library.browser.iso_built_in"),
        Tile::Project(_) => tr!("library.browser.this_project"),
        Tile::Library(_) => e.source.as_str(),
        Tile::Draft(_) => tr!("library.browser.not_saved"),
    };
    let from = e.from.as_ref().map(|f| tr!("library.browser.project_f", f = f.to_string()).to_string()).unwrap_or_default();
    let kind = crate::workspace::detail::kind_line(tr!("commands.actions.symbol"), &[source, &from]);
    ui.label(egui::RichText::new(kind).font(bar::font(ui, ui_type::SMALL)).color(c32(s.text_2)));
    if matches!(e.tile, Tile::Builtin(_)) {
        ui.label(
            egui::RichText::new(tr!("library.browser.read_only_editing_makes_a_project")).font(bar::font(ui, ui_type::SMALL)).color(c32(s.text_3)),
        );
    }
    if matches!(e.tile, Tile::Library(_)) {
        ui.label(egui::RichText::new(tr!("libraries.placing_makes_a_copy")).font(bar::font(ui, ui_type::SMALL)).color(c32(s.text_3)));
    }
    ui.add_space(space::M);
    // Sections fold like the other panels' (the same head).
    let fold = |ui: &mut egui::Ui, title: &str, hint: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
        if crate::workspace::detail::section_head(ui, egui::Id::unique(("library.details", title)), title, hint) {
            add(ui);
        }
        ui.add_space(space::S);
    };
    let kv = |ui: &mut egui::Ui, k: &'static str, v: &str| crate::workspace::detail::prop_row(ui, &crate::workspace::detail::read(k, v));
    fold(ui, tr!("commands.actions.symbol"), "", &mut |ui| {
        kv(ui, tr!("library.browser.category"), heading_of(e).name());
        if let Some(px) = &e.prefix {
            kv(ui, tr!("library.browser.tag_letter"), &ecad_electrical::fields::tag_prefix(px));
        }
        if !e.key.is_empty() {
            kv(ui, tr!("library.browser.key"), &e.key);
        }
        if let Some(d) = &e.def {
            if !d.drawn_for.is_schematic() {
                kv(ui, tr!("library.details.drawn_for"), super::drawing_words(d.drawn_for));
            }
            let keys: Vec<String> = d.connection_points.iter().map(|t| t.key.to_string()).collect();
            kv(ui, tr!("library.browser.connects_at"), &if keys.is_empty() { tr!("properties.none").to_string() } else { keys.join(", ") });
            let slots: Vec<String> = d.texts.iter().map(|sl| crate::library::draft::slot_label(&sl.text.word()).to_string()).collect();
            kv(ui, tr!("library.browser.text_slots"), &if slots.is_empty() { tr!("properties.none").to_string() } else { slots.join(", ") });
        }
        if let Some(v) = &e.versions {
            kv(ui, tr!("history.panel.versions"), v);
        }
    });
    if !matches!(e.tile, Tile::Draft(_)) {
        let n = e.placed;
        fold(ui, tr!("library.browser.used_in_this_project"), &n.to_string(), &mut |ui| {
            let words = match pages {
                _ if n == 0 => tr!("library.browser.not_placed_yet").to_string(),
                Some([page]) => tr!("library.browser.on_page", page = page.clone()),
                Some(pages) => tr!("library.browser.on_pages", pages = pages.join(", ")),
                None => tr!("library.browser.its_devices_are_listed_in_project").to_string(),
            };
            let l = ui.label(egui::RichText::new(words).small().color(c32(s.text_3)));
            ecad_widgets::prim::author_id(&l, USED);
        });
    }
    ui.add_space(space::M);
    ui.horizontal(|ui| {
        // Place and Edit are in the ribbon; a draft is resumed or discarded here.
        if let Tile::Draft(n) = e.tile {
            let r = ui.add(ecad_widgets::prim::Button::new(tr!("agent.banner.resume")).kind(ecad_widgets::prim::Kind::Primary).small());
            ecad_widgets::prim::author_id(&r, RESUME);
            if r.clicked() {
                acts.push(Act::Resume(n));
            }
            let f = ui.add(ecad_widgets::prim::Button::new(tr!("library.browser.discard")).kind(ecad_widgets::prim::Kind::Danger).small());
            ecad_widgets::prim::author_id(&f, FORGET);
            if f.clicked() {
                acts.push(Act::Forget(n));
            }
        }
    });
    acts
}
