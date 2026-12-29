//! Where the floating panel cards sit: Browser, Devices, Symbol library and History start in the left column; Page,
//! Device, Symbol and Checks (what is selected) in the right one, in that order, and in Simulation ▸ Live in place of those four
//! Operate, Watch, Script and Check ([`Card::is_in`]). Each card drags by the grip in its header and drops into the left
//! column, the right column or anywhere over the page (free). A column stacks its cards from the top in
//! the order they were dropped; a free card keeps its spot. Double-clicking the grip sends a card home.
//!
//! Which cards are open, and which are pinned, is [`Cards`]. Page, Device, Symbol and Checks start closed unless
//! pinned; the four of Simulation are as they were left, open at first. Opening a card with Auto-collapse on folds the other unpinned cards shown in the column it sits in now,
//! whichever cards those are; a free card folds nothing, and neither do the four of Simulation: they are used together, and stay as they were left.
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

use crate::shell::state::{LeftTab, Workspace};

/// One of the floating panel cards.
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
    /// What a person works of the circuit that is tried, from any page.
    Operate,
    /// What they look at of it.
    Watch,
    /// The test, step by step.
    Script,
    /// What goes wrong in it. The project's own checks are [`Card::Checks`].
    Check,
}

impl Card {
    /// How many cards there are.
    pub const N: usize = 12;
    pub const ALL: [Card; Card::N] = [
        Card::Browser,
        Card::Devices,
        Card::History,
        Card::Page,
        Card::Device,
        Card::Symbol,
        Card::Checks,
        Card::SymbolLibrary,
        Card::Operate,
        Card::Watch,
        Card::Script,
        Card::Check,
    ];
    /// The cards about what is selected, in their home order.
    pub const SELECTION: [Card; 4] = [Card::Page, Card::Device, Card::Symbol, Card::Checks];
    /// The cards about the circuit that is tried, in their home order.
    pub const SIMULATION: [Card; 4] = [Card::Operate, Card::Watch, Card::Script, Card::Check];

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
            Card::Operate => 8,
            Card::Watch => 9,
            Card::Script => 10,
            Card::Check => 11,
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
            Card::Page | Card::Device | Card::Symbol | Card::Checks | Card::Operate | Card::Watch | Card::Script | Card::Check => None,
        }
    }

    /// Browser, Devices and History find things and take you there; Page, Device, Symbol and Checks describe what
    /// is selected. Their content and width differ; where they sit does not depend on it.
    pub fn is_navigation(self) -> bool {
        self.left_tab().is_some()
    }

    /// Whether workspace `w` has the card: Simulation its own four in place of those about what is selected.
    pub fn is_in(self, w: Workspace) -> bool {
        self.is_navigation() || Card::SIMULATION.contains(&self) == (w == Workspace::Simulation)
    }

    /// The card's name, in the language shown.
    pub fn name(self) -> &'static str {
        match self.left_tab() {
            Some(tab) => tab.label(),
            None => match self {
                Card::Page => tr!("cables.detail.page"),
                Card::Symbol => tr!("inspector.levels.symbol"),
                Card::Checks => tr!("cables.list.checks"),
                Card::Operate => tr!("simulation.operate"),
                Card::Watch => tr!("simulation.watch"),
                Card::Script => tr!("simulation.script.title"),
                Card::Check => tr!("simulation.check"),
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
    #[serde(deserialize_with = "each::open")]
    pub open: [bool; Card::N],
    /// Turned off: not on the screen at all.
    #[serde(deserialize_with = "each::flag")]
    pub off: [bool; Card::N],
    /// The cards [`Cards::toggle_side`] folded, to open again. View state, never stored.
    #[serde(skip)]
    pub folded: [bool; Card::N],
    /// Pinned: never folded by opening another card, and open at the start.
    #[serde(deserialize_with = "each::flag")]
    pub pinned: [bool; Card::N],
    /// Auto-collapse (`ui.autocollapse`): opening a card folds the other unpinned cards in its column.
    pub auto_collapse: bool,
}

impl Default for Cards {
    fn default() -> Self {
        let open = std::array::from_fn(|i| Card::SIMULATION.iter().any(|c| c.index() == i));
        Cards { open, off: [false; Card::N], folded: [false; Card::N], pinned: [false; Card::N], auto_collapse: true }
    }
}

/// Something for each card, as it was stored: a card that was not there yet has it as at first.
pub(crate) mod each {
    use super::{Card, CardSize, Cards};
    use serde::{Deserialize, Deserializer};

    fn read<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D, mut first: [T; Card::N]) -> Result<[T; Card::N], D::Error> {
        for (place, stored) in first.iter_mut().zip(Vec::<T>::deserialize(d)?) {
            *place = stored;
        }
        Ok(first)
    }

    pub(super) fn open<'de, D: Deserializer<'de>>(d: D) -> Result<[bool; Card::N], D::Error> {
        read(d, Cards::default().open)
    }

    pub(super) fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<[bool; Card::N], D::Error> {
        read(d, [false; Card::N])
    }

    pub(crate) fn size<'de, D: Deserializer<'de>>(d: D) -> Result<[CardSize; Card::N], D::Error> {
        read(d, [CardSize::default(); Card::N])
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

    /// Fold every open card that stands in column `col` and is `shown`; with none open, open again those the last call folded (every
    /// card there when it folded none). A free card belongs to no side, and one that is off stays off.
    pub fn toggle_side(&mut self, col: Column, places: &CardPlaces, shown: impl Fn(Card) -> bool) {
        let places = places.normalized();
        let side: Vec<Card> = places.column(col).iter().copied().filter(|c| self.is_on(*c) && shown(*c)).collect();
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
        self.open_among(c, places, |_| true);
    }

    /// [`Cards::open`], where only some cards are `shown`: the others stay as they are.
    pub fn open_among(&mut self, c: Card, places: &CardPlaces, shown: impl Fn(Card) -> bool) {
        self.set_on(c, true);
        self.open[c.index()] = true;
        if !self.auto_collapse || Card::SIMULATION.contains(&c) {
            return;
        }
        let places = places.normalized();
        if let Some(col) = places.column_of(c) {
            for o in places.column(col) {
                if *o != c && shown(*o) && !Card::SIMULATION.contains(o) && !self.pinned[o.index()] && self.is_on(*o) {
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
        let right = Card::SELECTION.into_iter().chain(Card::SIMULATION).collect();
        CardPlaces { left: vec![Card::Browser, Card::Devices, Card::SymbolLibrary, Card::History], right, free: Vec::new() }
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
    /// `checks`, `symbol_library`, `operate`, `watch`, `script`, `check`.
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
            Card::Operate => "operate",
            Card::Watch => "watch",
            Card::Script => "script",
            Card::Check => "check",
        }
    }
}
