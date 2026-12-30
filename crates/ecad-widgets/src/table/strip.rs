//! The table's group strip: a horizontal row of tiles over a
//! table, one per group; selecting a tile tells the owner to filter the rows to its group. Part of
//! the table component, like its toolbar and group rows: not a panel.
//!
//! A tile has a head line (its place at the left, its title and a mark at the right that goes to it or
//! makes its page), lines under it, link lines, and at its foot a grid of marks as wide as the tile
//! ([`MARKS_PER_ROW`] a row, at most [`MARK_ROWS`] rows). The tiles lie in one row or two; an arrow at
//! each end pages along a strip wider than the view, and the selected tile is brought into view.
//! Above a strip, [`picker`] is a row of small tiles between the same arrows, to choose what the strip
//! shows, with a dashed one to add. Both draw and report events; neither runs a command. Generic: they
//! know nothing of what the groups are.
//!
//! Tokens (`ecad.plc.*` used generically here): tile width [`TILE_WIDTH`], mark
//! [`MARK`], gap [`MARK_GAP`].

use egui::{Id, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};
use {crate::tokens::line, crate::tokens::radius, crate::tokens::space, crate::tokens::ui_type};

use crate::color;
use crate::style::corner;
use crate::table::cells;
use crate::tokens::hue::Hue;

/// `ecad.plc.tile_width`: a tile's width, px (a card per slot).
pub const TILE_WIDTH: f32 = 196.0;
/// `ecad.plc.square`: a mark's side, px.
pub const MARK: f32 = 13.0;
/// `ecad.plc.square_gap`: between marks, px.
pub const MARK_GAP: f32 = 4.0;
/// A tile's least height, px.
pub const TILE_MIN_HEIGHT: f32 = 72.0;
/// Marks in a row (one byte).
pub const MARKS_PER_ROW: usize = 8;
/// The most mark rows a tile draws; a tile with more marks ends in a count of the rest, in the room of its last two.
pub const MARK_ROWS: usize = 2;
/// A picker tile's width and height, px.
pub const PICK_WIDTH: f32 = 196.0;
pub const PICK_HEIGHT: f32 = 48.0;

/// How a mark looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Filled `text_2` (in use).
    On,
    /// An outline (free).
    Off,
    /// Filled `provisional` (reserved).
    Soft,
    /// Filled `error` (has a check).
    Alert,
}

/// A link's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    #[default]
    Accent,
    Warning,
    Error,
    /// Plain text, not a link.
    Plain,
}

/// One part of a link line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub text: String,
    pub tone: Tone,
    /// It can be clicked (a greyed one shows `tip`).
    pub enabled: bool,
    pub tip: Option<String>,
    /// Its stable id (its author id; empty: none). Its accessible name is its text.
    pub name: String,
}

/// What the mark beside a tile's title does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GoKind {
    /// It goes to where the tile's thing is drawn.
    #[default]
    GoTo,
    /// It makes the page the thing is not drawn on yet.
    Make,
}

/// One tile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    /// Its stable id (its author id, `ecad.plc.tile.<slot>`). Its accessible name is its words.
    pub name: String,
    /// The head line's left words (`Slot 2`).
    pub head: String,
    /// The head line's right words, in bold (the tag); empty for a free place.
    pub title: String,
    /// The lines under the head (a description).
    pub lines: Vec<String>,
    /// The small line under them (what it is, `16 outputs, relay`).
    pub kind: String,
    /// The colour of what it is, down its left edge: `kind` says the same in words.
    pub hue: Option<Hue>,
    pub marks: Vec<Mark>,
    /// Each mark's stable id (its author id) is this followed by its index (`ecad.plc.tile.2.ch.`); its
    /// accessible name is its hover line, else its index.
    pub mark_name: String,
    /// One hover line per mark (empty: none).
    pub tips: Vec<String>,
    /// Link lines, each of one or more parts.
    pub links: Vec<Vec<Link>>,
    /// A dashed border (a free place).
    pub dashed: bool,
    /// It is picked along with the selected one.
    pub also: bool,
    /// The mark at the title's right: its stable id (its author id) and what it does (`None`: no mark).
    pub go: Option<(String, GoKind)>,
    /// The mark's words: its accessible name, shown when the pointer rests on it.
    pub go_tip: String,
    /// The mark can be used (a greyed one shows its name only).
    pub go_enabled: bool,
}

/// What the strip reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripEvent {
    /// Tile `i` was clicked.
    Select(usize),
    /// Tile `tile` was clicked with Ctrl, to pick it as well or no longer; or with Shift, to pick all up to it (`to`).
    Also { tile: usize, to: bool },
    /// Mark `mark` of tile `tile` was clicked (`double`: double-clicked).
    Mark { tile: usize, mark: usize, double: bool },
    /// Part `part` of link line `line` of tile `tile` was clicked.
    Link { tile: usize, line: usize, part: usize },
    /// The go-to mark of tile `i` was clicked.
    Go(usize),
}

/// The names of the strip's two paging arrows.
#[derive(Clone, Copy, Debug)]
pub struct Arrows<'a> {
    pub earlier: &'a str,
    pub later: &'a str,
}

/// What [`show`] drew: the clicks, and the first and last tile in view (`None` with no tiles).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub events: Vec<StripEvent>,
    pub in_view: Option<(usize, usize)>,
}

fn mark_rows(n: usize) -> usize {
    n.div_ceil(MARKS_PER_ROW).min(MARK_ROWS)
}

/// The height of a tile's words under its head line: its lines, its kind line and its link lines, px.
fn words_height(t: &Tile) -> f32 {
    (t.lines.len() + t.links.len()) as f32 * (ui_type::BODY.line + space::XS) + if t.kind.is_empty() { 0.0 } else { ui_type::SMALL.line }
}

/// A tile's height for `words` px of words under its head and `marks` mark rows, px.
fn tile_height(words: f32, marks: usize) -> f32 {
    let m = if marks > 0 { marks as f32 * (MARK + MARK_GAP) - MARK_GAP + space::S } else { 0.0 };
    (2.0 * space::M + ui_type::BODY_EMPHASIS.line + words + m).max(TILE_MIN_HEIGHT)
}

/// Lay `content` out between an arrow at each end, `height` high; the arrows page along it when it is
/// wider than the view. Both strips over a table use it, so their arrows and first tiles line up.
fn paged(ui: &mut Ui, id: Id, height: f32, arrows: Arrows<'_>, content: impl FnOnce(&mut Ui)) {
    let side = crate::tokens::size::ICON_BUTTON;
    let ask_id = id.with("ask");
    let ask: Option<f32> = ui.data_mut(|d| d.remove_temp(ask_id));
    // Whether there is anything out of view each way, from the last frame.
    let ends_id = id.with("ends");
    let (more_before, more_after): (bool, bool) = ui.data(|d| d.get_temp(ends_id)).unwrap_or((false, false));
    let row = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(height);
        ui.spacing_mut().item_spacing.x = space::S;
        let view_w = (ui.available_width() - 2.0 * (side + space::S)).max(TILE_WIDTH);
        let arrow = |ui: &mut Ui, icon, label: &str, on: bool| ui.add_enabled_ui(on, |ui| crate::prim::icon_button(ui, icon, label)).inner;
        let earlier = arrow(ui, crate::tokens::Icon::ChevronLeft, arrows.earlier, more_before);
        let mut area = egui::ScrollArea::horizontal()
            .id_salt(id)
            .max_width(view_w)
            .max_height(height)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        if let Some(x) = ask {
            area = area.horizontal_scroll_offset(x);
        }
        let shown = area.show(ui, content);
        let later = arrow(ui, crate::tokens::Icon::ChevronRight, arrows.later, more_after);
        let (at, page, end) = (shown.state.clamped_offset().x, shown.inner_rect.width(), (shown.content_size.x - shown.inner_rect.width()).max(0.0));
        ui.data_mut(|d| d.insert_temp(ends_id, (at > 0.5, at < end - 0.5)));
        let step = (page - TILE_WIDTH).max(TILE_WIDTH);
        if earlier.clicked() {
            ui.data_mut(|d| d.insert_temp(ask_id, (at - step).max(0.0)));
            ui.ctx().request_repaint();
        }
        if later.clicked() {
            ui.data_mut(|d| d.insert_temp(ask_id, (at + step).min(end)));
            ui.ctx().request_repaint();
        }
    });
}

/// The colour bar down the left edge of `rect`, inside its border: beside words that say the same.
pub fn edge(ui: &Ui, rect: Rect, hue: Hue) {
    let at = rect.shrink2(vec2(space::XS, space::S));
    ui.painter().rect_filled(Rect::from_min_size(at.min, vec2(space::XS, at.height())), corner(1.0), color(hue.shown()));
}

/// Paint one mark at `r`.
fn paint_mark(ui: &Ui, r: Rect, m: Mark) {
    let s = crate::SHELL;
    let p = ui.painter();
    match m {
        Mark::On => p.rect_filled(r, corner(1.0), color(s.text_2)),
        Mark::Soft => p.rect_filled(r, corner(1.0), color(s.provisional)),
        Mark::Alert => p.rect_filled(r, corner(1.0), color(s.error)),
        Mark::Off => p.rect_stroke(r, corner(1.0), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)), StrokeKind::Inside),
    };
}

/// The legend under the strip: each mark with its words.
pub fn legend(ui: &mut Ui, items: &[(Mark, &str)]) {
    let s = crate::SHELL;
    ui.horizontal(|ui| {
        for (m, words) in items {
            let (r, _) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::hover());
            paint_mark(ui, r, *m);
            let g = cells::fitted(ui, words, ui_type::SMALL, color(s.text_3), 200.0);
            let (gr, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
            resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, *words));
            ui.painter().galley(gr.min, g, color(s.text_3));
            ui.add_space(space::M);
        }
    });
}

/// Draw `tiles` in `rows` rows (one or two), `selected` with the accent border. A strip wider than the
/// view pages with the arrow at each end, and a newly selected tile is brought into view. `menu` is handed each tile in view, to
/// hang a right-click menu on. Returns what was clicked and which tiles are in view.
pub fn show(
    ui: &mut Ui, id: Id, tiles: &[Tile], selected: Option<usize>, rows: usize, arrows: Arrows<'_>, menu: &mut dyn FnMut(&egui::Response, usize),
) -> Shown {
    let mut out = Vec::new();
    let words = tiles.iter().map(words_height).fold(0.0, f32::max);
    let marks = tiles.iter().map(|t| mark_rows(t.marks.len())).max().unwrap_or(0);
    let h = tile_height(words, marks);
    let per_row = tiles.len().div_ceil(rows.clamp(1, 2)).max(1);
    let full = tiles.len().div_ceil(per_row).max(1) as f32;
    let strip_h = full * h + (full - 1.0) * space::M;
    let sel_id = id.with("selected");
    let moved = ui.data(|d| d.get_temp::<Option<usize>>(sel_id)) != Some(selected);
    ui.data_mut(|d| d.insert_temp(sel_id, selected));
    let mut in_view = None;
    paged(ui, id, strip_h, arrows, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = space::M;
            for (r, row) in tiles.chunks(per_row).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    for (k, t) in row.iter().enumerate() {
                        let i = r * per_row + k;
                        let rect = tile(ui, id.with(i), i, t, selected == Some(i), h, &mut out, menu);
                        if moved && selected == Some(i) {
                            ui.scroll_to_rect(rect, None);
                        }
                        if ui.clip_rect().x_range().contains(rect.center().x) {
                            in_view = Some(in_view.map_or((i, i), |(a, b): (usize, usize)| (a.min(i), b.max(i))));
                        }
                    }
                });
            }
        });
    });
    Shown { events: out, in_view }
}

/// One choice of a [`picker`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    /// Its stable id (its author id). Its accessible name is its words.
    pub name: String,
    /// The bold word (a tag) and the grey words after it.
    pub title: String,
    pub kind: String,
    /// The line under them.
    pub line: String,
}

/// What a [`picker`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickEvent {
    Select(usize),
    Add,
}

/// A row of small tiles between the paging arrows, `selected` with the accent border, then a dashed tile
/// `add` (greyed when `can_add` is false). `menu` is handed each tile, to hang a right-click menu on. Returns what was clicked.
#[allow(clippy::too_many_arguments)]
pub fn picker(
    ui: &mut Ui, id: Id, picks: &[Pick], selected: Option<usize>, add: &Pick, can_add: bool, arrows: Arrows<'_>,
    menu: &mut dyn FnMut(&egui::Response, usize),
) -> Option<PickEvent> {
    let mut out = None;
    paged(ui, id, PICK_HEIGHT, arrows, |ui| out = pick_row(ui, picks, selected, add, can_add, menu));
    out
}

fn pick_row(
    ui: &mut Ui, picks: &[Pick], selected: Option<usize>, add: &Pick, can_add: bool, menu: &mut dyn FnMut(&egui::Response, usize),
) -> Option<PickEvent> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        for (i, p) in picks.iter().enumerate() {
            let resp = pick_tile(ui, p, selected == Some(i));
            if resp.clicked() {
                out = Some(PickEvent::Select(i));
            }
            menu(&resp, i);
        }
        if add_tile(ui, add, can_add).clicked() {
            out = Some(PickEvent::Add);
        }
    });
    out
}

/// The ground and edge of a small tile: dashed for the one that adds, the accent edge when selected.
fn pick_ground(ui: &Ui, rect: Rect, resp: &egui::Response, on: bool, dashed: bool) {
    let s = crate::SHELL;
    let ground = if on {
        s.accent_soft
    } else if resp.hovered() && resp.sense.senses_click() {
        s.hover
    } else {
        s.raised
    };
    let pt = ui.painter();
    pt.rect_filled(rect, corner(radius::CHIP), color(s.raised));
    pt.rect_filled(rect, corner(radius::CHIP), color(ground));
    if dashed {
        let st = Stroke::new(line::HAIRLINE_PX, color(s.line_strong));
        pt.add(egui::Shape::dashed_line(
            &[rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()],
            st,
            4.0,
            3.0,
        ));
    } else if on {
        pt.rect_stroke(rect, corner(radius::CHIP), Stroke::new(2.0, color(s.accent_text)), StrokeKind::Inside);
    } else {
        pt.rect_stroke(rect, corner(radius::CHIP), Stroke::new(line::HAIRLINE_PX, color(s.line)), StrokeKind::Inside);
    }
}

/// One small tile of a [`picker`], also used on its own (a node in a network drawing): its bold title, the
/// grey words after it and the line under them; `on` gives it the accent edge. Returns its response.
pub fn pick_tile(ui: &mut Ui, p: &Pick, on: bool) -> egui::Response {
    let s = crate::SHELL;
    let (rect, resp) = ui.allocate_exact_size(vec2(PICK_WIDTH, PICK_HEIGHT), Sense::click());
    let words = joined([p.title.as_str(), p.kind.as_str(), p.line.as_str()]);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &words));
    crate::prim::author_id(&resp, &p.name);
    pick_ground(ui, rect, &resp, on, false);
    let inner = rect.shrink2(vec2(space::L, space::S));
    let g = cells::fitted(ui, &p.title, ui_type::BODY_EMPHASIS, color(s.text), inner.width());
    let w = g.size().x;
    ui.painter().galley(inner.min, g, color(s.text));
    let x = inner.left() + w + space::S;
    let g = cells::fitted(ui, &p.kind, ui_type::BODY, color(s.text_2), (inner.right() - x).max(0.0));
    ui.painter().galley(pos2(x, inner.top()), g, color(s.text_2));
    let g = cells::fitted(ui, &p.line, ui_type::SMALL, color(s.text_3), inner.width());
    ui.painter().galley(pos2(inner.left(), inner.bottom() - g.size().y), g, color(s.text_3));
    resp
}

/// The dashed tile that adds one more: a plus and `p`'s title; greyed when it cannot.
fn add_tile(ui: &mut Ui, p: &Pick, can: bool) -> egui::Response {
    let s = crate::SHELL;
    let (rect, resp) = ui.allocate_exact_size(vec2(PICK_WIDTH, PICK_HEIGHT), if can { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, can, &p.title));
    crate::prim::author_id(&resp, &p.name);
    pick_ground(ui, rect, &resp, false, true);
    let inner = rect.shrink2(vec2(space::L, space::S));
    let side = crate::tokens::size::ICON;
    let ink = if can { s.accent_text } else { s.text_3 };
    crate::icons::paint(
        ui.painter(),
        Rect::from_min_size(pos2(inner.left(), rect.center().y - side / 2.0), vec2(side, side)),
        crate::tokens::Icon::Plus,
        color(ink),
    );
    let g = cells::fitted(ui, &p.title, ui_type::BODY, color(ink), inner.width() - side - space::S);
    ui.painter().galley(pos2(inner.left() + side + space::S, rect.center().y - g.size().y / 2.0), g, color(ink));
    resp
}

/// The non-empty parts of a tile's or a pick's words, joined for a screen reader.
fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

/// What a click on tile `i` asks for, by the keys held with it.
fn clicked(ui: &Ui, i: usize) -> StripEvent {
    let held = ui.input(|x| x.modifiers);
    if held.command || held.shift { StripEvent::Also { tile: i, to: held.shift } } else { StripEvent::Select(i) }
}

/// One tile.
#[allow(clippy::too_many_arguments)]
fn tile(
    ui: &mut Ui, id: Id, i: usize, t: &Tile, selected: bool, h: f32, out: &mut Vec<StripEvent>, menu: &mut dyn FnMut(&egui::Response, usize),
) -> Rect {
    let s = crate::SHELL;
    let (rect, resp) = ui.allocate_exact_size(vec2(TILE_WIDTH, h), Sense::click());
    let words = joined([t.head.as_str(), t.title.as_str()].into_iter().chain(t.lines.iter().map(String::as_str)).chain([t.kind.as_str()]));
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected || t.also, &words));
    crate::prim::author_id(&resp, &t.name);
    if !ui.is_rect_visible(rect) {
        if resp.clicked() {
            out.push(clicked(ui, i));
        }
        return rect;
    }
    let p = ui.painter();
    let ground = if selected || t.also {
        s.accent_soft
    } else if resp.hovered() {
        s.hover
    } else {
        s.raised
    };
    p.rect_filled(rect, corner(radius::CHIP), color(s.raised));
    p.rect_filled(rect, corner(radius::CHIP), color(ground));
    if t.dashed {
        let st = Stroke::new(line::HAIRLINE_PX, color(s.line_strong));
        p.add(egui::Shape::dashed_line(&[rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()], st, 4.0, 3.0));
    } else if selected {
        p.rect_stroke(rect, corner(radius::CHIP), Stroke::new(2.0, color(s.accent_text)), StrokeKind::Inside);
    } else {
        let ink = if t.also { s.accent_text } else { s.line };
        p.rect_stroke(rect, corner(radius::CHIP), Stroke::new(line::HAIRLINE_PX, color(ink)), StrokeKind::Inside);
    }
    if let Some(h) = t.hue {
        edge(ui, rect, h);
    }
    let inner = rect.shrink2(vec2(space::L, space::M));
    let w = inner.width();
    let mut y = inner.top();
    let row = ui_type::BODY_EMPHASIS.line;
    // The head line: the place at the left; the title and its mark at the right.
    let mut right = inner.right();
    let mut go_hit = false;
    // A right-click on a mark is one on its tile.
    let mut whole = resp.clone();
    if let Some((name, kind)) = &t.go {
        let side = crate::tokens::size::ICON;
        let r = Rect::from_min_size(pos2(right - side, y + (row - side) / 2.0), vec2(side, side));
        let gr = ui.interact(r.expand(space::XS), id.with("go"), if t.go_enabled { Sense::click() } else { Sense::hover() });
        let go_words = if t.go_tip.is_empty() { t.title.as_str() } else { t.go_tip.as_str() };
        gr.widget_info(|| WidgetInfo::labeled(Role::Link, t.go_enabled, go_words));
        crate::prim::author_id(&gr, name);
        let icon = match kind {
            GoKind::GoTo => crate::tokens::Icon::GoTo,
            GoKind::Make => crate::tokens::Icon::NewPage,
        };
        let ink = match (t.go_enabled, kind, gr.hovered()) {
            (false, ..) => s.text_3,
            (true, _, true) | (true, GoKind::Make, _) => s.accent_text,
            (true, GoKind::GoTo, false) => s.text_3,
        };
        crate::icons::paint(ui.painter(), r, icon, color(ink));
        if t.go_enabled && gr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        whole = whole.union(gr.clone());
        go_hit = gr.on_hover_text(go_words).clicked() && t.go_enabled;
        right = r.left() - space::S;
    }
    let title_w = if t.title.is_empty() {
        0.0
    } else {
        let g = cells::fitted(ui, &t.title, ui_type::BODY_EMPHASIS, color(s.text), (right - inner.left()) * 0.65);
        let gw = g.size().x;
        ui.painter().galley(pos2(right - gw, y), g, color(s.text));
        gw + space::S
    };
    let head_ink = if selected { s.accent_text } else { s.text_3 };
    let g = cells::fitted(ui, &t.head, ui_type::SMALL, color(head_ink), (right - inner.left() - title_w).max(0.0));
    ui.painter().galley(pos2(inner.left(), y + (row - g.size().y) / 2.0), g, color(head_ink));
    y += row;
    for l in &t.lines {
        y += space::XS;
        let g = cells::fitted(ui, l, ui_type::BODY, color(s.text_2), w);
        ui.painter().galley(pos2(inner.left(), y), g, color(s.text_2));
        y += ui_type::BODY.line;
    }
    if !t.kind.is_empty() {
        let g = cells::fitted(ui, &t.kind, ui_type::SMALL, color(s.text_3), w);
        ui.painter().galley(pos2(inner.left(), y), g, color(s.text_3));
        y += ui_type::SMALL.line;
    }
    // Link lines under the words.
    let mut link_hit = None;
    for (li, parts) in t.links.iter().enumerate() {
        let mut x = inner.left();
        let ly = y + space::XS + li as f32 * (ui_type::BODY.line + space::XS);
        for (pi, part) in parts.iter().enumerate() {
            let ink = match (part.enabled, part.tone) {
                (false, Tone::Accent | Tone::Plain) => s.text_3,
                (_, Tone::Accent) => s.accent_text,
                (_, Tone::Warning) => s.warning,
                (_, Tone::Error) => s.error,
                (_, Tone::Plain) => s.text_2,
            };
            let g = cells::fitted(ui, &part.text, ui_type::BODY, color(ink), (inner.right() - x).max(0.0));
            let r = Rect::from_min_size(pos2(x, ly), g.size());
            x = r.right() + space::S;
            ui.painter().galley(r.min, g, color(ink));
            if part.tone == Tone::Plain && part.tip.is_none() {
                continue;
            }
            let lr = ui.interact(r, id.with(("link", li, pi)), if part.enabled { Sense::click() } else { Sense::hover() });
            lr.widget_info(|| WidgetInfo::labeled(Role::Link, part.enabled, &part.text));
            if !part.name.is_empty() {
                crate::prim::author_id(&lr, &part.name);
            }
            let lr = match &part.tip {
                Some(tip) => lr.on_hover_text(tip),
                None => lr,
            };
            if part.enabled && lr.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if part.enabled && lr.clicked() {
                link_hit = Some((li, pi));
            }
        }
    }
    // Marks at the tile's foot, a row of eight per byte, as wide as the tile. A tile with more marks
    // than fit ends in a count of the rest in place of its last mark.
    let mut mark_hit = None;
    let room = MARKS_PER_ROW * MARK_ROWS;
    // The count takes the room of the last two marks.
    let drawn = if t.marks.len() > room { room - 2 } else { t.marks.len() };
    let rows = mark_rows(t.marks.len()) as f32;
    let top = inner.bottom() - (rows * (MARK + MARK_GAP) - MARK_GAP);
    let mark_w = (w - (MARKS_PER_ROW as f32 - 1.0) * MARK_GAP) / MARKS_PER_ROW as f32;
    let cell = |k: usize| {
        let (row, col) = (k / MARKS_PER_ROW, k % MARKS_PER_ROW);
        Rect::from_min_size(pos2(inner.left() + col as f32 * (mark_w + MARK_GAP), top + row as f32 * (MARK + MARK_GAP)), vec2(mark_w, MARK))
    };
    if t.marks.len() > room {
        let r = cell(room - 2).union(cell(room - 1));
        let g = cells::fitted(ui, &format!("+{}", t.marks.len() - drawn), ui_type::SMALL, color(s.text_2), r.width());
        ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, color(s.text_2));
    }
    for (k, m) in t.marks.iter().enumerate().take(drawn) {
        let r = cell(k);
        let mr = ui.interact(r.expand(MARK_GAP / 2.0), id.with(("mark", k)), Sense::click());
        whole = whole.union(mr.clone());
        paint_mark(ui, r, *m);
        let tip = t.tips.get(k).filter(|x| !x.is_empty());
        mr.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip.cloned().unwrap_or_else(|| k.to_string())));
        crate::prim::author_id(&mr, &format!("{}{k}", t.mark_name));
        let mr = match tip {
            Some(tip) => mr.on_hover_text(tip),
            None => mr,
        };
        if mr.double_clicked() {
            mark_hit = Some((k, true));
        } else if mr.clicked() {
            mark_hit = Some((k, false));
        }
    }
    if go_hit {
        out.push(StripEvent::Go(i));
    } else if let Some((mark, double)) = mark_hit {
        out.push(StripEvent::Mark { tile: i, mark, double });
    } else if let Some((line, part)) = link_hit {
        out.push(StripEvent::Link { tile: i, line, part });
    } else if resp.clicked() {
        out.push(clicked(ui, i));
    }
    menu(&whole, i);
    rect
}
