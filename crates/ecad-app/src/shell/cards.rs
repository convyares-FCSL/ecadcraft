//! Where the eight floating panel cards sit: Browser, Devices, Symbol library and History start in the left column; Page,
//! Device, Symbol and Checks (what is selected) in the right one, in that order. Each card drags by the grip in its header and drops into the left
//! column, the right column or anywhere over the page (free). A column stacks its cards from the top in
//! the order they were dropped; a free card keeps its spot. Double-clicking the grip sends a card home.
//!
//! Which cards are open, and which are pinned, is [`Cards`]. Page, Device, Symbol and Checks start closed unless
//! pinned. Opening a card with Auto-collapse on folds the other unpinned cards in the column it sits in now,
//! whichever cards those are; a free card folds nothing.
//! Nothing here decides by which side a card starts on: that is only its home.
//!
//! A card turned off (View ▸ Panels) is not drawn and takes no room; its place, size, pin and whether it was open are
//! kept for when it is turned on again.
//!
//! Places are per person (with the [`crate::shell::ShellState`], never in the `.ecadproj` file) and apply on
//! a page; the table workspaces keep the Device card (the selected row) in their own right column.

use ecad_text_macros::tr;
use eframe::egui::{Pos2, Rect, Vec2, pos2};
use serde::{Deserialize, Serialize};

use crate::shell::state::LeftTab;

/// One of the eight floating panel cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Card {
    Browser,
    Devices,
    History,
    /// The open page: its fields, defaults, blocks or enclosure.
    Page,
    /// The selected device: what is true of every symbol of it, or another selected object's fields (and the
    /// Agent panel, the Text panel, a table's selected row and the device about to be placed).
    Device,
    /// The selected symbol: this one drawing of the device.
    Symbol,
    /// The checks about what is selected, grouped Page, Device and Symbol.
    Checks,
    /// The Symbol library card: every symbol by type; a tile starts placing it.
    SymbolLibrary,
}

impl Card {
    /// How many cards there are.
    pub const N: usize = 8;
    pub const ALL: [Card; Card::N] =
        [Card::Browser, Card::Devices, Card::History, Card::Page, Card::Device, Card::Symbol, Card::Checks, Card::SymbolLibrary];
    /// The cards about what is selected, in their home order.
    pub const SELECTION: [Card; 4] = [Card::Page, Card::Device, Card::Symbol, Card::Checks];

    pub fn index(self) -> usize {
        match self {
            Card::Browser => 0,
            Card::Devices => 1,
            Card::History => 2,
            Card::Page => 3,
            Card::Device => 4,
            Card::Symbol => 5,
            Card::Checks => 6,
            Card::SymbolLibrary => 7,
        }
    }

    /// The navigation card for `tab`.
    pub fn of_left(tab: LeftTab) -> Card {
        match tab {
            LeftTab::Pages => Card::Browser,
            LeftTab::Devices => Card::Devices,
            LeftTab::History => Card::History,
            LeftTab::SymbolLibrary => Card::SymbolLibrary,
        }
    }

    /// The navigation tab a card shows (none for the selection cards).
    pub fn left_tab(self) -> Option<LeftTab> {
        match self {
            Card::Browser => Some(LeftTab::Pages),
            Card::Devices => Some(LeftTab::Devices),
            Card::History => Some(LeftTab::History),
            Card::SymbolLibrary => Some(LeftTab::SymbolLibrary),
            Card::Page | Card::Device | Card::Symbol | Card::Checks => None,
        }
    }

    /// Browser, Devices and History find things and take you there; Page, Device, Symbol and Checks describe what
    /// is selected. Their content and width differ; where they sit does not depend on it.
    pub fn is_navigation(self) -> bool {
        self.left_tab().is_some()
    }

    /// The card's name, in the language shown.
    pub fn name(self) -> &'static str {
        match self.left_tab() {
            Some(tab) => tab.label(),
            None => match self {
                Card::Page => tr!("cables.detail.page"),
                Card::Symbol => tr!("inspector.levels.symbol"),
                Card::Checks => tr!("cables.list.checks"),
                _ => tr!("inspector.levels.device"),
            },
        }
    }

    /// The column the card starts in.
    pub fn home(self) -> Column {
        if self.is_navigation() { Column::Left } else { Column::Right }
    }
}

/// Which cards are on, open and pinned, and whether opening one folds its neighbours. Per person, with
/// the [`crate::shell::ShellState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cards {
    /// Open, in [`Card::index`] order; kept as it was while the card is off.
    pub open: [bool; Card::N],
    /// Turned off: not on the screen at all.
    pub off: [bool; Card::N],
    /// The cards [`Cards::toggle_side`] folded, to open again. View state, never stored.
    #[serde(skip)]
    pub folded: [bool; Card::N],
    /// Pinned: never folded by opening another card, and open at the start.
    pub pinned: [bool; Card::N],
    /// Auto-collapse (`ui.autocollapse`): opening a card folds the other unpinned cards in its column.
    pub auto_collapse: bool,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { open: [false; Card::N], off: [false; Card::N], folded: [false; Card::N], pinned: [false; Card::N], auto_collapse: true }
    }
}

impl Cards {
    /// The app starts: of the cards about what is selected only the pinned ones are open, however they were left.
    pub fn start(&mut self) {
        for c in Card::SELECTION {
            self.open[c.index()] = self.is_pinned(c);
        }
    }

    /// Whether `c` is on the screen and open.
    pub fn is_open(&self, c: Card) -> bool {
        self.open[c.index()] && self.is_on(c)
    }

    /// Whether `c` is on the screen, open or folded to its header.
    pub fn is_on(&self, c: Card) -> bool {
        !self.off[c.index()]
    }

    /// Turn `c` on, as it was left, or off.
    pub fn set_on(&mut self, c: Card, on: bool) {
        self.off[c.index()] = !on;
    }

    /// Fold every open card that stands in column `col`; with none open, open again those the last call folded (every
    /// card there when it folded none). A free card belongs to no side, and one that is off stays off.
    pub fn toggle_side(&mut self, col: Column, places: &CardPlaces) {
        let places = places.normalized();
        let side: Vec<Card> = places.column(col).iter().copied().filter(|c| self.is_on(*c)).collect();
        if side.iter().any(|c| self.is_open(*c)) {
            for c in side {
                self.folded[c.index()] = std::mem::take(&mut self.open[c.index()]);
            }
            return;
        }
        let none = !side.iter().any(|c| self.folded[c.index()]);
        for c in side {
            self.open[c.index()] = std::mem::take(&mut self.folded[c.index()]) || none;
        }
    }

    pub fn is_pinned(&self, c: Card) -> bool {
        self.pinned[c.index()]
    }

    /// Open `c` where `places` put it, turning it on when it is off: with Auto-collapse on, the other unpinned cards in
    /// its column fold.
    pub fn open(&mut self, c: Card, places: &CardPlaces) {
        self.set_on(c, true);
        self.open[c.index()] = true;
        if !self.auto_collapse {
            return;
        }
        let places = places.normalized();
        if let Some(col) = places.column_of(c) {
            for o in places.column(col) {
                if *o != c && !self.pinned[o.index()] && self.is_on(*o) {
                    self.open[o.index()] = false;
                }
            }
        }
    }

    pub fn close(&mut self, c: Card) {
        self.open[c.index()] = false;
    }

    /// Open `c` (folding its neighbours) or close it.
    pub fn toggle(&mut self, c: Card, places: &CardPlaces) {
        if self.is_open(c) { self.close(c) } else { self.open(c, places) }
    }

    pub fn set_pinned(&mut self, c: Card, on: bool) {
        self.pinned[c.index()] = on;
    }
}

/// The cards a tool opens for as long as it runs: what was open and on before, kept up with what the person opens and
/// closes meanwhile.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lent {
    before: Cards,
    /// As the tool left them.
    set: Cards,
}

impl Lent {
    pub(crate) fn new(now: Cards) -> Lent {
        Lent { before: now, set: now }
    }

    /// What the person changed since the tool last did is how it stays.
    pub(crate) fn follow(&mut self, now: Cards) {
        for i in 0..Card::N {
            if now.open[i] != self.set.open[i] {
                self.before.open[i] = now.open[i];
            }
            if now.off[i] != self.set.off[i] {
                self.before.off[i] = now.off[i];
            }
        }
        self.set = now;
    }

    /// The tool opened cards: they stand as `now`.
    pub(crate) fn set(&mut self, now: Cards) {
        self.set = now;
    }

    /// The tool has ended: `cards` as they were, but for what the person changed.
    pub(crate) fn put_back(mut self, cards: &mut Cards) {
        self.follow(*cards);
        cards.open = self.before.open;
        cards.off = self.before.off;
    }
}

/// How tall an open card is: as its content needs (up to the room there is), all the room, the
/// least, or what its resize bar was dragged to. Kept per card.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum CardSize {
    #[default]
    Auto,
    Max,
    Min,
    Set(f32),
}

/// Where the bottom bar sits: docked at the bottom (its home), docked under the ribbon, or where it
/// was left (its top, from the window's top).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum BarPlace {
    #[default]
    Bottom,
    Top,
    At(f32),
}

/// The bottom bar being dragged by its grip (view state, never stored).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarDrag {
    /// The pointer's height in the window.
    pub pointer: f32,
    /// From the bar's top to the pointer when the drag began.
    pub grab: f32,
}

/// A column the cards snap to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Left,
    Right,
}

/// A card off the columns, its header's top-left from the window's top-left.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreeCard {
    pub card: Card,
    pub at: [f32; 2],
}

/// Where a dragged card would land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drop {
    /// Into a column, before the card now at this place in it (its length: at the foot).
    Column(Column, usize),
    /// Off the columns, its header's top-left at this point (window coordinates).
    Free(Pos2),
}

/// Every card's place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPlaces {
    pub left: Vec<Card>,
    pub right: Vec<Card>,
    pub free: Vec<FreeCard>,
}

impl Default for CardPlaces {
    fn default() -> Self {
        CardPlaces { left: vec![Card::Browser, Card::Devices, Card::SymbolLibrary, Card::History], right: Card::SELECTION.to_vec(), free: Vec::new() }
    }
}

impl CardPlaces {
    /// Each card exactly once: a stored value missing one puts it home, a repeat is dropped.
    pub fn normalized(&self) -> CardPlaces {
        let mut seen = [false; Card::N];
        let mut keep = |c: &Card| !std::mem::replace(&mut seen[c.index()], true);
        let mut out = CardPlaces {
            left: self.left.iter().copied().filter(&mut keep).collect(),
            right: self.right.iter().copied().filter(&mut keep).collect(),
            free: self.free.iter().copied().filter(|f| f.at.iter().all(|v| v.is_finite()) && keep(&f.card)).collect(),
        };
        for c in Card::ALL {
            if !seen[c.index()] {
                match c.home() {
                    Column::Left => out.left.push(c),
                    Column::Right => out.right.push(c),
                }
            }
        }
        out
    }

    /// Every card in the order it stands on the screen: the left column, the right one, then the free cards.
    pub fn in_order(&self) -> Vec<Card> {
        let p = self.normalized();
        p.left.iter().chain(&p.right).copied().chain(p.free.iter().map(|f| f.card)).collect()
    }

    /// Take `card` out of its place.
    pub fn remove(&mut self, card: Card) {
        self.left.retain(|c| *c != card);
        self.right.retain(|c| *c != card);
        self.free.retain(|f| f.card != card);
    }

    /// Put `card` at `drop`; `origin` is the window's top-left.
    pub fn place(&mut self, card: Card, drop: Drop, origin: Pos2) {
        self.remove(card);
        match drop {
            Drop::Column(col, i) => {
                let list = self.column_mut(col);
                list.insert(i.min(list.len()), card);
            }
            Drop::Free(p) => self.free.push(FreeCard { card, at: [p.x - origin.x, p.y - origin.y] }),
        }
    }

    /// Send `card` back to the foot of its home column.
    pub fn send_home(&mut self, card: Card) {
        self.remove(card);
        self.column_mut(card.home()).push(card);
    }

    /// The column `card` is in (none: free).
    pub fn column_of(&self, card: Card) -> Option<Column> {
        [Column::Left, Column::Right].into_iter().find(|c| self.column(*c).contains(&card))
    }

    pub fn column(&self, col: Column) -> &[Card] {
        match col {
            Column::Left => &self.left,
            Column::Right => &self.right,
        }
    }

    fn column_mut(&mut self, col: Column) -> &mut Vec<Card> {
        match col {
            Column::Left => &mut self.left,
            Column::Right => &mut self.right,
        }
    }
}

/// A card being dragged by its grip (view state, never stored).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardDrag {
    pub card: Card,
    /// The pointer, in window coordinates.
    pub pointer: Pos2,
    /// From the header's top-left to the pointer when the drag began.
    pub grab: Vec2,
}

impl CardDrag {
    /// The dragged header's top-left.
    pub fn top_left(&self) -> Pos2 {
        self.pointer - self.grab
    }
}

/// Where `drag` lands: in a column when the pointer is over it (`left` and `right` are the columns'
/// spans, `heads` the headers already in that column), else free.
pub fn drop_at(drag: &CardDrag, left: Option<Rect>, right: Option<Rect>, heads: impl Fn(Column) -> Vec<Rect>) -> Drop {
    let p = drag.pointer;
    let over = |r: Option<Rect>| r.is_some_and(|r| p.x >= r.left() && p.x <= r.right());
    let col = if over(left) {
        Some(Column::Left)
    } else if over(right) {
        Some(Column::Right)
    } else {
        None
    };
    match col {
        Some(c) => Drop::Column(c, heads(c).iter().filter(|h| h.center().y < p.y).count()),
        None => Drop::Free(pos2(drag.top_left().x, drag.top_left().y)),
    }
}

impl Card {
    /// The card's name in the `ui.pin` command: `browser`, `devices`, `history`, `page`, `device`, `symbol`,
    /// `checks`, `symbol_library`.
    pub fn word(self) -> &'static str {
        match self {
            Card::Browser => "browser",
            Card::Devices => "devices",
            Card::History => "history",
            Card::Page => "page",
            Card::Device => "device",
            Card::Symbol => "symbol",
            Card::Checks => "checks",
            Card::SymbolLibrary => "symbol_library",
        }
    }
}
