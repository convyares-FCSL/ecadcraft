//! The shell's layout: pure arithmetic from the window's rect and the [`ShellState`] to the rect of every
//! slot. No egui context, so every size rule is a plain unit test.
//!
//! At the top, the title bar (34 px) and under it the ribbon with the workspace tile at its left
//! (100 px in two rows; 64 px in one row, in a window under [`TWO_ROW_MIN_H`] tall or when Preferences
//! ▸ Layout asks for one row). The bottom bar is one line (36 px) floating 10 px in from the window's
//! edges. The selection cards (Page, Device, Symbol, Checks; in Simulation Operate, Watch, Script and Check; 320 px) float at the top right under the
//! ribbon.
//!
//! On a page (Draw, and Panels' layout) the canvas runs under the ribbon, the bottom bar and the selection
//! cards to the window's edges, and they float over it; [`Slots::clear`] is the part no bar or panel covers,
//! where Fit puts the sheet. The open left card (Browser, Devices or History) floats over the canvas at the
//! left, which never moves for it. The table workspaces, Library and Publish keep clear of the bars and keep a
//! column for the inspector (340 px) or their own right column; they have no panel slot.

//! The symbol builder (Library) has a tool strip at the left edge, and a 380 px right panel. Its review
//! ("Before saving") and Compare take a drawer under the canvas while one is shown; there is no
//! drawer otherwise (Checks are the inspector's tab).

use ecad_widgets::tokens::size;
use eframe::egui::{Pos2, Rect, pos2, vec2};

use crate::shell::cards::{BarPlace, Card, CardPlaces, CardSize, Column, Drop, drop_at};
use crate::shell::state::{ShellState, Workspace};

/// The inspector's collapsed rail: the tool strip's width, its mirror image. Both grow past it when a
/// label in the language shown needs more ([`layout_with`]).
pub(crate) const RAIL_W: f32 = size::TOOL_STRIP;
/// The inspector's width in Draw, and in the other workspaces.
pub(crate) const RIGHT_W: f32 = 320.0;
pub const RIGHT_W_WIDE: f32 = 340.0;
/// The right panel's width in the symbol builder.
pub(crate) const RIGHT_W_BUILDER: f32 = 380.0;
/// Publish's print settings column.
pub const RIGHT_W_PUBLISH: f32 = 360.0;
/// The review drawer: its body and its header row.
pub(crate) const DRAWER_BODY: f32 = 150.0;
pub(crate) const DRAWER_HEADER: f32 = 36.0;
/// The drawer's body under the Library's symbol review.
pub(crate) const DRAWER_BODY_LIBRARY: f32 = 300.0;
/// Compare revisions: its header row over the canvas and its list of changes under it.
pub const COMPARE_HEADER: f32 = 44.0;
pub const COMPARE_LIST: f32 = 260.0;
/// The window height from which the ribbon shows two rows: that of a window that fills a 1080 px screen beside the system's bar.
pub const TWO_ROW_MIN_H: f32 = 1020.0;

/// Below this main-view width the shell collapses panels (the inspector, then the panel slot).
pub(crate) const MAIN_MIN_W: f32 = 760.0;
/// The companion split's handle, and the least width of each half.
pub const SPLIT_HANDLE: f32 = 6.0;
pub const HALF_MIN: f32 = 360.0;

/// Every slot's rect, and the collapses the window size forced (view state, never saved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slots {
    pub title_bar: Rect,
    /// The floating cards' headers, in [`Card::index`] order, wherever they sit (`Rect::NOTHING`
    /// when not shown). Each open card's body is in [`Slots::bodies`], under its header; the Device card's
    /// is also [`Slots::right`].
    pub card_heads: [Rect; Card::N],
    /// The inner edge of the cards at each side, in [`Column`]'s order: dragged, it sets their width.
    pub edges: [Option<Edge>; 2],
    /// Where the card being dragged would land, and the gap it would take in a column.
    pub drop: Option<(Drop, Option<Rect>)>,
    /// The right column's left edge while a card stands in it, open or closed.
    pub right_cover: Option<f32>,
    /// The left column's right edge while a card stands in it, open or closed.
    pub left_cover: Option<f32>,
    /// The ribbon under the title bar, the workspace tile at its left.
    pub ribbon: Rect,
    /// The ribbon shows one row.
    pub one_row: bool,
    /// Each open card's body, in [`Card::index`] order.
    pub bodies: [Option<Rect>; Card::N],
    /// A navigation card is open: it floats over the drawing, which does not move for it.
    pub panel_floats: bool,
    /// The symbol builder's tool strip (Library only).
    pub tool_strip: Option<Rect>,
    pub main: Rect,
    pub companion: Option<Rect>,
    /// The review drawer under the canvas, while a review or Compare is shown.
    pub drawer: Option<Rect>,
    /// The companion split's drag handle, between `main` and `companion`.
    pub handle: Option<Rect>,
    /// Properties under its tabs while open (floating over the canvas on a page); a zero-size rect
    /// under the tabs while closed. Library's and Publish's own right column.
    pub right: Rect,
    /// The inspector's tabs, floating at the top right under the ribbon (none in Library and Publish).
    pub rail: Rect,
    /// The bottom bar.
    pub status: Rect,
    /// Where the bottom bar is (while dragged: where it would land), and the dock it would take.
    pub bar_place: BarPlace,
    pub bar_snap: Option<Rect>,
    /// Whether the inspector is closed (only its rail shows), after forced collapses.
    pub right_rail: bool,
    /// Compare revisions' header over the canvas and its list of changes
    /// under it, while Compare is open in Draw.
    pub compare: Option<(Rect, Rect)>,
    /// How high the line is that stands at the top of the page, under the ribbon (Simulation; else 0).
    pub over_page: f32,
}

/// The inner edge of a side's cards, which sets their width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Where the edge is taken hold of, half on the cards and half beside them.
    pub strip: Rect,
    /// The cards' other edge, which stays where it is.
    pub outer: f32,
}

/// How wide an edge is to the pointer.
const EDGE_W: f32 = 6.0;

impl Edge {
    /// The width of the cards with the edge under `x`: none beyond their outer side.
    pub fn width_at(&self, x: f32) -> f32 {
        let inwards = (self.strip.center().x - self.outer).signum();
        ((x - self.outer) * inwards).max(0.0)
    }

    /// Of `cards`, which stand from `outer`.
    fn of(cards: Rect, outer: f32) -> Self {
        let x = if outer <= cards.left() { cards.right() } else { cards.left() };
        Edge { strip: Rect::from_x_y_ranges(x - EDGE_W / 2.0..=x + EDGE_W / 2.0, cards.y_range()), outer }
    }
}

impl Slots {
    /// The part of `rect` (the canvas) that the floating ribbon, a line that stands over the page, bottom bar, and the cards at both sides leave
    /// clear.
    pub fn clear_of_ribbon(&self, rect: Rect) -> Rect {
        let left = self.left_cover.map_or(rect.left(), |r| rect.left().max(r + size::FLOAT_INSET));
        let right = self.right_cover.map_or(rect.right(), |l| rect.right().min(l - size::FLOAT_INSET));
        // The bar takes the foot when docked there, the head under the ribbon when docked there; left
        // anywhere else it floats over the page like a card.
        let bottom = if self.bar_place == BarPlace::Bottom { rect.bottom().min(self.status.top() - size::FLOAT_INSET) } else { rect.bottom() };
        let top = if self.bar_place == BarPlace::Top { self.status.bottom() + size::FLOAT_INSET } else { self.ribbon.bottom() };
        let top = top + self.over_page;
        Rect::from_min_max(pos2(left.min(right), rect.top().max(top)), pos2(right.max(left), bottom.max(rect.top())))
    }

    /// The part of the main view no bar covers: where Fit puts the sheet.
    pub fn clear(&self) -> Rect {
        self.clear_of_ribbon(self.main)
    }
}

/// A floating panel header's height, and the gap between floating cards.
pub const HEAD_H: f32 = 32.0;
pub const HEAD_GAP: f32 = 6.0;
/// The left panels' width (Browser, Devices, History).
pub const LEFT_FLOAT_W: f32 = 262.0;
/// The least width of the cards at a side. What does not fit in them is cut off: how narrow they are is the person's choice.
pub const SIDE_LEAST: f32 = 150.0;

/// How near either end a dragged bottom bar docks there.
pub const BAR_SNAP: f32 = 48.0;
/// An open card's least body height.
pub const MIN_BODY: f32 = 120.0;
/// A free card's open body, at most.
pub const FREE_BODY_H: f32 = 480.0;

/// Stack one header per entry from `top` at `x0..x1`; the open ones (`Some`: the body height each
/// wants) share what is left down to `bottom` as their bodies, each under its header and no taller
/// than it wants. With `is_filled` the others have what one leaves of its part. Returns each header and body.
fn stack(opens: &[Option<f32>], is_filled: bool, [x0, x1]: [f32; 2], [top, bottom]: [f32; 2]) -> Vec<(Rect, Option<Rect>)> {
    let n = opens.len() as f32;
    let heads = n * HEAD_H + (n - 1.0).max(0.0) * HEAD_GAP;
    let k = opens.iter().filter(|o| o.is_some()).count();
    let mut left = (bottom - top - heads).max(0.0);
    let mut share = if k > 0 { left / k as f32 } else { 0.0 };
    let mut wants: Vec<f32> = opens.iter().flatten().copied().filter(|_| is_filled).collect();
    wants.sort_by(f32::total_cmp);
    // From the one that wants least up, each has at most an even part of what is left.
    for (i, want) in wants.iter().enumerate() {
        share = left / (k - i) as f32;
        left -= share.min(*want);
    }
    let mut y = top;
    opens
        .iter()
        .map(|open| {
            let h = Rect::from_min_max(pos2(x0, y), pos2(x1, (y + HEAD_H).min(bottom.max(y))));
            let body = open.map(|want| Rect::from_min_max(pos2(x0, h.bottom()), pos2(x1, h.bottom() + share.min(want))));
            y = body.map_or(h.bottom(), |b| b.bottom()) + HEAD_GAP;
            (h, body)
        })
        .collect()
}

/// The inspector's open width in `workspace` (`builder`: the symbol builder is shown).
pub(crate) fn right_width(workspace: Workspace, builder: bool) -> f32 {
    match workspace {
        Workspace::Draw | Workspace::Panels | Workspace::Simulation => RIGHT_W,
        Workspace::Library if builder => RIGHT_W_BUILDER,
        Workspace::Release => RIGHT_W_PUBLISH,
        _ => RIGHT_W_WIDE,
    }
}

/// The width of the cards at `side` in a window `window` wide: the one its edge was dragged to, never less than
/// [`SIDE_LEAST`] or what the view's content needs, nor more than a third of the window, or the view's own until then.
pub(crate) fn side_width(state: &ShellState, side: Column, window: f32) -> f32 {
    if side == Column::Right && state.no_right() {
        return 0.0;
    }
    // The symbol builder and Publish have content of a fixed width.
    let (own, content) = match side {
        Column::Left => (LEFT_FLOAT_W, 0.0),
        Column::Right => {
            let own = right_width(state.workspace, state.builder);
            (own, if state.own_right() { own } else { 0.0 })
        }
    };
    let least = content.max(SIDE_LEAST);
    state.side_width[side as usize].filter(|w| w.is_finite()).map_or(own, |w| w.min(window / 3.0).max(least))
}

/// The slots for `window`.
pub fn layout(window: Rect, state: &ShellState) -> Slots {
    layout_with(window, state, RAIL_W)
}
/// [`layout`] with the builder's tool strip and the rail `bar_w` wide (at least [`RAIL_W`]), so their
/// labels fit in the language shown.
pub fn layout_with(window: Rect, state: &ShellState, bar_w: f32) -> Slots {
    let bar_w = bar_w.max(RAIL_W);
    let draw = state.workspace.shows_page(state.tab());
    let builder = state.workspace == Workspace::Library && state.builder;
    let right_w = side_width(state, Column::Right, window.width());
    let left_w = side_width(state, Column::Left, window.width());
    let inset = size::FLOAT_INSET;
    // Navigation cards show on a page only.
    let mut panel_open = draw;
    // Library and Publish keep their own right column, with no inspector.
    let own_right = state.own_right();
    // A table workspace: the table is a card, the Device card beside it (at the left when swapped).
    let table = !draw && !own_right;
    let swapped = table && state.table_swapped;
    // Beside a table the Device card is always open (it says to select a row when none is).
    // Turned off, it leaves its column to the table.
    let beside = table && state.card_open.is_on(Card::Device);
    // The window is too narrow for the cards about what is selected: on a page they fold to their headers. Beside a table
    // the Device card keeps its column, so it stays open there.
    let mut narrow = false;
    let strip_w = if builder { bar_w } else { 0.0 };
    // On a page the selection cards float over the canvas; a table keeps the inspector's column clear.
    let column = if beside { right_w + 2.0 * inset } else { 0.0 };
    // The left card floats over the drawing and takes no width from it.
    let main_w = window.width() - strip_w - column;
    // Collapse order: the inspector to its tabs, then the left card closes. The Text panel keeps
    // the inspector open (it is drawn over it).
    if main_w < MAIN_MIN_W {
        narrow = draw && !state.text_panel;
        panel_open = false;
    }
    let title_bar = Rect::from_min_size(window.min, vec2(window.width(), size::TITLE_BAR));
    let one_row = state.ribbon_one_row || window.height() < TWO_ROW_MIN_H;
    let ribbon_h = if one_row { size::RIBBON_ONE_ROW } else { size::RIBBON };
    let ribbon = Rect::from_min_size(pos2(window.left(), title_bar.bottom()), vec2(window.width(), ribbon_h));
    let y = ribbon.bottom().min(window.bottom());
    // The bottom bar floats on one line, in from the window's edges: docked at the bottom, docked under
    // the ribbon, or where it was left. Dragged, it follows the pointer and docks within BAR_SNAP of
    // either end.
    let at_bottom = (window.bottom() - inset - size::STATUS_BAR).max(y);
    let at_top = (y + inset).min(at_bottom);
    let (bar_top, bar_place) = match state.bar_drag {
        Some(d) => {
            let t = (d.pointer - d.grab).clamp(at_top, at_bottom);
            let place = if at_bottom - t < BAR_SNAP {
                BarPlace::Bottom
            } else if t - at_top < BAR_SNAP {
                BarPlace::Top
            } else {
                BarPlace::At(t - window.top())
            };
            (t, place)
        }
        None => match state.bar_place {
            BarPlace::Bottom => (at_bottom, BarPlace::Bottom),
            BarPlace::Top => (at_top, BarPlace::Top),
            BarPlace::At(v) if v.is_finite() => ((window.top() + v).clamp(at_top, at_bottom), state.bar_place),
            BarPlace::At(_) => (at_bottom, BarPlace::Bottom),
        },
    };
    let bar_x = (window.left() + inset, (window.right() - inset).max(window.left() + inset));
    let status = Rect::from_min_max(pos2(bar_x.0, bar_top), pos2(bar_x.1, bar_top + size::STATUS_BAR));
    let bar_snap = state.bar_drag.and_then(|_| match bar_place {
        BarPlace::Bottom => Some(Rect::from_min_max(pos2(bar_x.0, at_bottom), pos2(bar_x.1, at_bottom + size::STATUS_BAR))),
        BarPlace::Top => Some(Rect::from_min_max(pos2(bar_x.0, at_top), pos2(bar_x.1, at_top + size::STATUS_BAR))),
        BarPlace::At(_) => None,
    });
    // What the floating bars leave: a panel's and a table's bottom, and the top under the ribbon.
    let bottom = if bar_place == BarPlace::Bottom { (status.top() - inset).max(y) } else { (window.bottom() - inset).max(y) };
    let top0 = if bar_place == BarPlace::Top { status.bottom() + inset } else { y + inset };
    // Where a view that is no card starts: right under the ribbon, or clear of the bar docked there.
    let own_top = if bar_place == BarPlace::Top { top0 } else { y };
    // The inspector's tabs float at the top right under the ribbon, Properties under them.
    let rail = if own_right {
        Rect::from_min_size(pos2(window.right(), y), vec2(0.0, 0.0))
    } else {
        let left = if swapped { window.left() + inset } else { (window.right() - inset - right_w).max(window.left()) };
        Rect::from_min_max(pos2(left, top0), pos2(left + right_w.min(window.width() - 2.0 * inset), (top0 + size::PANEL_HEADER).min(bottom)))
    };
    // Over Simulation's page the Agent panel stands as the cards do.
    let floats = own_right && draw;
    let over_page = if state.workspace == Workspace::Simulation && draw { crate::simulation::bar::HEIGHT } else { 0.0 };
    // Library and Publish draw their own right column.
    let own_column = if floats {
        let left = (window.right() - inset - right_w).max(window.left());
        Rect::from_min_max(pos2(left, top0), pos2(window.right() - inset, bottom.max(top0)))
    } else {
        Rect::from_min_max(pos2((window.right() - right_w).max(window.left()), own_top), pos2(window.right(), bottom.max(own_top)))
    };
    // A table sits as a card in from the edges; Properties beside it, at the right, or at the left
    // when the table was dragged to the right.
    let view_right = if floats {
        window.right()
    } else if own_right {
        own_column.left()
    } else if table && (swapped || !beside) {
        window.right() - inset
    } else {
        window.right() - column
    };
    let tool_strip =
        builder.then(|| Rect::from_min_max(pos2(window.left(), own_top), pos2((window.left() + strip_w).min(view_right), bottom.max(own_top))));
    let x = tool_strip.map_or(window.left(), |s| s.right());
    let x = if swapped && beside {
        window.left() + column
    } else if table {
        x + inset
    } else {
        x
    };
    // The cards: Browser, Devices, Symbol library and History on a page only, the selection cards wherever the
    // inspector shows. On a page each sits where it was dropped (a column or free); elsewhere at home.
    let left_col = draw.then(|| {
        let x0 = window.left() + inset;
        Rect::from_min_max(pos2(x0, top0), pos2((x0 + left_w).min(view_right).max(x0), bottom))
    });
    let right_col = (!own_right).then(|| Rect::from_min_max(pos2(rail.left(), top0), pos2(rail.right(), bottom)));
    let col_rect = |c: Column| match c {
        Column::Left => left_col,
        Column::Right => right_col,
    };
    let is_open = |c: Card| {
        if c.is_navigation() {
            panel_open && state.card_open.is_open(c)
        } else if narrow || own_right {
            false
        } else if table {
            // Beside a table the Device card (the selected row) is always open.
            c == Card::Device
        } else {
            // The Text panel opens over the Device card.
            state.card_open.is_open(c) || (state.text_panel && c == Card::Device)
        }
    };
    // The body height a card wants: all there is, the least, what its resize bar set, or what its
    // content asks for (all there is when it does not say).
    let want = |c: Card| match if draw { state.card_size[c.index()] } else { CardSize::Max } {
        CardSize::Max => f32::INFINITY,
        CardSize::Min => MIN_BODY,
        CardSize::Set(h) if h.is_finite() => h.max(MIN_BODY),
        _ => {
            let asked = state.card_want[c.index()];
            // Those of a trial say one line while they are empty, and leave the room to the others.
            let least = if Card::SIMULATION.contains(&c) { 0.0 } else { MIN_BODY };
            if asked > 0.0 { asked.max(least) } else { f32::INFINITY }
        }
    };
    // A table shows only the Device card (its selected row) beside it, as tall as there is room.
    let has = |c: Card| c.is_in(state.workspace) || (state.text_panel && c == Card::Device);
    let shown = |c: Card| state.card_open.is_on(c) && has(c) && if c.is_navigation() { draw } else { !own_right && (!table || c == Card::Device) };
    let mut places = if draw { state.cards.normalized() } else { CardPlaces::default() };
    let drag = state.card_drag.filter(|d| draw && shown(d.card));
    if let Some(d) = drag {
        places.remove(d.card);
    }
    // A column's entries (None: the gap a dragged card would take) stacked in its span.
    let stack_col = |col: Column, entries: &[Option<Card>]| -> Vec<(Rect, Option<Rect>)> {
        let opens: Vec<Option<f32>> = entries.iter().map(|e| e.filter(|c| is_open(*c)).map(want)).collect();
        match col_rect(col) {
            // The test of a trial takes the height the other cards leave.
            Some(r) => stack(&opens, state.workspace == Workspace::Simulation, [r.left(), r.right()], [r.top(), r.bottom()]),
            None => vec![(Rect::NOTHING, None); entries.len()],
        }
    };
    let entries = |col: Column| -> Vec<Option<Card>> { places.column(col).iter().copied().filter(|c| shown(*c)).map(Some).collect() };
    let drop = drag.map(|d| drop_at(&d, left_col, right_col, |c| stack_col(c, &entries(c)).into_iter().map(|(h, _)| h).collect()));
    let mut card_heads = [Rect::NOTHING; Card::N];
    let mut bodies: [Option<Rect>; Card::N] = [None; Card::N];
    let mut gap = None;
    let mut right_cover = None;
    let mut left_cover = None;
    let mut edges = [None; 2];
    for col in [Column::Left, Column::Right] {
        let mut list = entries(col);
        if let Some(Drop::Column(c, i)) = drop
            && c == col
        {
            list.insert(i.min(list.len()), None);
        }
        for (e, (h, b)) in list.iter().zip(stack_col(col, &list)) {
            match e {
                Some(c) => {
                    card_heads[c.index()] = h;
                    bodies[c.index()] = b;
                    if col == Column::Right {
                        right_cover = Some(h.left());
                    }
                    if col == Column::Left {
                        left_cover = Some(h.right());
                    }
                }
                None => gap = Some(h),
            }
        }
        // Every card of the column has its width, so one edge runs down them all.
        let cards = entries(col).into_iter().flatten().flat_map(|c| [Some(card_heads[c.index()]), bodies[c.index()]]).flatten();
        let all = cards.filter(|r| r.is_positive()).reduce(|a, b| a.union(b));
        let at_left = col == Column::Left || swapped;
        edges[col as usize] = all.filter(|_| drag.is_none()).map(|all| Edge::of(all, if at_left { all.left() } else { all.right() }));
    }
    if floats {
        right_cover = Some(own_column.left());
    }
    if own_right && !state.no_right() {
        edges[Column::Right as usize] = Some(Edge::of(own_column, own_column.right()));
    }
    // A free card keeps its spot, kept inside the window; the dragged one follows the pointer.
    let width = |c: Card| if c.is_navigation() { left_w } else { right_w };
    let free_at = |c: Card, at: Pos2| {
        let w = width(c);
        let x = at.x.clamp(window.left() + inset, (window.right() - inset - w).max(window.left() + inset));
        let yy = at.y.clamp(top0, (bottom - HEAD_H).max(top0));
        let h = Rect::from_min_size(pos2(x, yy), vec2(w, HEAD_H));
        let b = is_open(c)
            .then(|| Rect::from_min_max(pos2(x, h.bottom()), pos2(x + w, (h.bottom() + want(c).min(FREE_BODY_H)).min(bottom).max(h.bottom()))));
        (h, b)
    };
    let free: Vec<(Card, Pos2)> = places
        .free
        .iter()
        .filter(|f| shown(f.card))
        .map(|f| (f.card, window.min + vec2(f.at[0], f.at[1])))
        .chain(drag.map(|d| (d.card, d.top_left())))
        .collect();
    for (c, at) in free {
        let (mut h, mut b) = free_at(c, at);
        // Over a column the dragged card takes the column's width, as it will when dropped.
        if drag.is_some_and(|d| d.card == c)
            && let Some(Drop::Column(col, _)) = drop
            && let Some(r) = col_rect(col)
        {
            let w = r.width();
            h = Rect::from_min_size(h.min, vec2(w, h.height()));
            b = b.map(|b| Rect::from_min_size(b.min, vec2(w, b.height())));
        }
        card_heads[c.index()] = h;
        bodies[c.index()] = b;
    }
    let column_heads: Vec<Rect> =
        places.column(Column::Right).iter().filter(|c| shown(**c)).map(|c| card_heads[c.index()]).filter(|h| h.width() > 0.0).collect();
    let rail = if own_right {
        rail
    } else {
        column_heads
            .iter()
            .fold(None, |a: Option<Rect>, b| Some(a.map_or(*b, |a| a.union(*b))))
            .unwrap_or(Rect::from_min_size(pos2(rail.right(), rail.top()), vec2(0.0, 0.0)))
    };
    let right = match bodies[Card::Device.index()] {
        Some(b) if !own_right => b,
        _ if own_right => own_column,
        _ => Rect::from_min_max(pos2(rail.left(), rail.bottom()), pos2(rail.left(), rail.bottom())),
    };
    let right_rail = narrow || !own_right && !table && !places.right.iter().any(|c| bodies[c.index()].is_some());
    // The gap is counted among the cards drawn; the drop, among all of the column's.
    let drop = drop.map(|d| match d {
        Drop::Column(col, i) => {
            let all = places.column(col);
            let before = all.iter().enumerate().filter(|(_, c)| shown(**c)).nth(i).map_or(all.len(), |(n, _)| n);
            (Drop::Column(col, before), gap)
        }
        free => (free, gap),
    });
    // On a page the canvas runs under the ribbon and the bottom bar to the window's edges; a table, the
    // Library and Publish keep clear of them.
    let view_bottom = if draw { window.bottom() } else { bottom };
    // The Library's symbol review is taller.
    let drawer_body = if state.workspace == Workspace::Library { DRAWER_BODY_LIBRARY } else { DRAWER_BODY };
    let drawer_top = if state.review { (bottom - DRAWER_HEADER - drawer_body).max(y) } else { view_bottom };
    let drawer = state.review.then(|| Rect::from_min_max(pos2(x, drawer_top), pos2(view_right.max(x), bottom)));
    let view_top = if draw {
        title_bar.bottom()
    } else if table {
        top0
    } else {
        own_top
    };
    let mut view = Rect::from_min_max(pos2(x, view_top), pos2(view_right.max(x), drawer_top));
    let compare = (draw && state.compare).then(|| {
        // Compare's header sits under the floating ribbon, between the left column's cards and Properties' tabs, its list
        // over the bottom bar.
        let top = view.top().max(y);
        let right_end = if own_right { view.right() } else { view.right().min(rail.left() - inset) }.max(view.left());
        let in_left = card_heads.iter().filter(|r| r.is_positive() && r.left() < view.left() + 2.0 * inset);
        let left_end = in_left.map(|r| r.right() + inset).fold(view.left(), f32::max).min(right_end);
        let head = Rect::from_min_max(pos2(left_end, top), pos2(right_end, (top + COMPARE_HEADER).min(view.bottom())));
        let list = Rect::from_min_max(pos2(left_end, (bottom - COMPARE_LIST).max(head.bottom())), pos2(right_end, bottom));
        view = Rect::from_min_max(pos2(view.left(), head.bottom()), pos2(view.right(), list.top()));
        (head, list)
    });
    let (main, handle, companion) = split(view, state);
    let panel_floats = Card::ALL.iter().any(|c| c.is_navigation() && bodies[c.index()].is_some());
    Slots {
        card_heads,
        edges,
        drop,
        right_cover,
        left_cover,
        title_bar,
        ribbon,
        one_row,
        bodies,
        panel_floats,
        tool_strip,
        main,
        companion,
        handle,
        drawer,
        right,
        rail,
        status,
        bar_place,
        bar_snap,
        right_rail,
        compare,
        over_page,
    }
}

/// The main view split for the companion: each half at least [`HALF_MIN`] wide, or no split.
fn split(view: Rect, state: &ShellState) -> (Rect, Option<Rect>, Option<Rect>) {
    let Some(c) = &state.companion else { return (view, None, None) };
    let room = view.width() - SPLIT_HANDLE;
    if room < 2.0 * HALF_MIN {
        return (view, None, None);
    }
    let ratio = if c.ratio.is_finite() { c.ratio } else { crate::shell::state::COMPANION_RATIO };
    let first = (room * ratio).clamp(HALF_MIN, room - HALF_MIN);
    let main = Rect::from_min_size(view.min, vec2(first, view.height()));
    let handle = Rect::from_min_size(pos2(main.right(), view.top()), vec2(SPLIT_HANDLE, view.height()));
    let companion = Rect::from_min_max(pos2(handle.right(), view.top()), view.max);
    (main, Some(handle), Some(companion))
}
