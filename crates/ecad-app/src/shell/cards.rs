//! Where the floating panel cards sit. [`PANELS`] is the one list of them, with their names, their order and the column
//! each starts in: those that find things at the left; the page's, the device's and the symbol's properties, Check and Agent
//! at the right, and in Simulation ▸ Live the trial's four in place of those about what is selected ([`Card::is_in`]). Each card drags by the grip in its header and drops into the left
//! column, the right column or anywhere over the page (free). A column stacks its cards from the top in
//! the order they were dropped; one sent to a column (View ▸ Panels, its "…" menu) takes its place there by the order of
//! [`PANELS`]; a free card keeps its spot. Double-clicking the grip sends a card home.
//!
//! Which cards are open, and which are pinned, is [`Cards`]. Those that start at the right start closed unless
//! pinned; the four of Simulation are as they were left, open at first. Opening a card with Auto-collapse on folds the other unpinned cards shown in the column it sits in now,
//! whichever cards those are; a free card folds nothing, and neither do the four of Simulation: they are used together, and stay as they were left.
//! Nothing here decides by which side a card starts on: that is only its home.
//!
//! A card turned off (View ▸ Panels) is not drawn and takes no room; its place, size, pin and whether it was open are
//! kept for when it is turned on again.
//!
//! Places are per person (with the [`crate::shell::ShellState`], never in the `.ecadproj` file) and apply on
//! a page; the table workspaces keep the Device card (the selected row) in their own right column.

use eframe::egui::{Pos2, Rect, Vec2, pos2};
use serde::{Deserialize, Serialize};

use crate::shell::state::{LeftTab, Workspace};

/// One of the floating panel cards, in the order of [`PANELS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Card {
    Browser,
    Devices,
    /// Every symbol by type; a tile starts placing it.
    SymbolLibrary,
    History,
    /// The open page: its fields, defaults, blocks or enclosure.
    Page,
    /// The selected device: what is true of every symbol of it, or another selected object's fields (and the
    /// Text panel, a table's selected row and the device about to be placed).
    Device,
    /// The selected symbol: this one drawing of the device.
    Symbol,
    /// The checks about what is selected, grouped Page, Device and Symbol.
    Checks,
    /// What a person works of the circuit that is tried, from any page.
    Operate,
    /// What they look at of it.
    Watch,
    /// The test, step by step.
    Script,
    /// What goes wrong in it. The project's own checks are [`Card::Checks`].
    Check,
    /// The agent's session and what an agent may do.
    Agent,
}

/// What a panel is called and where it starts.
#[derive(Debug, Clone, Copy)]
pub struct Panel {
    pub card: Card,
    /// Its name, by message id.
    pub name: &'static str,
    /// Its name in the `ui.pin` command.
    pub word: &'static str,
    /// The column it starts in.
    pub home: Column,
}

const fn panel(card: Card, name: &'static str, word: &'static str, home: Column) -> Panel {
    Panel { card, name, word, home }
}

/// Every panel, in the order View ▸ Panels lists them and the columns stack them.
pub const PANELS: [Panel; Card::N] = [
    panel(Card::Browser, "shell.panels.page_browser", "page_browser", Column::Left),
    panel(Card::Devices, "shell.panels.device_browser", "device_browser", Column::Left),
    panel(Card::SymbolLibrary, "shell.symbol_library.name", "symbol_library", Column::Left),
    panel(Card::History, "developer.debugger.history", "history", Column::Left),
    panel(Card::Page, "commands.actions.page_properties", "page_properties", Column::Right),
    panel(Card::Device, "commands.actions.device_properties_2", "device_properties", Column::Right),
    panel(Card::Symbol, "shell.panels.symbol_properties", "symbol_properties", Column::Right),
    panel(Card::Checks, "settings.checks.check", "check", Column::Right),
    panel(Card::Operate, "simulation.operate", "operate", Column::Right),
    panel(Card::Watch, "simulation.watch", "watch", Column::Right),
    panel(Card::Script, "simulation.script.title", "script", Column::Right),
    panel(Card::Check, "simulation.check", "simulation_check", Column::Right),
    panel(Card::Agent, "widgets.tokens.icon.agent", "agent", Column::Right),
];

impl Card {
    /// How many cards there are.
    pub const N: usize = 13;
    /// Every card, in the order of [`PANELS`].
    pub const ALL: [Card; Card::N] = {
        let mut all = [Card::Browser; Card::N];
        let mut i = 0;
        while i < Card::N {
            all[i] = PANELS[i].card;
            i += 1;
        }
        all
    };
    /// The cards about what is selected, in their home order.
    pub const SELECTION: [Card; 4] = [Card::Page, Card::Device, Card::Symbol, Card::Checks];
    /// The cards about the circuit that is tried, in their home order.
    pub const SIMULATION: [Card; 4] = [Card::Operate, Card::Watch, Card::Script, Card::Check];

    /// Its place in [`PANELS`].
    pub fn index(self) -> usize {
        self as usize
    }

    fn panel(self) -> &'static Panel {
        &PANELS[self.index()]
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

    /// The navigation tab a card shows (none for the others).
    pub fn left_tab(self) -> Option<LeftTab> {
        match self {
            Card::Browser => Some(LeftTab::Pages),
            Card::Devices => Some(LeftTab::Devices),
            Card::History => Some(LeftTab::History),
            Card::SymbolLibrary => Some(LeftTab::SymbolLibrary),
            Card::Page | Card::Device | Card::Symbol | Card::Checks => None,
            Card::Operate | Card::Watch | Card::Script | Card::Check | Card::Agent => None,
        }
    }

    /// The page browser, the device browser, the symbol library and History find things and take you there; the others
    /// describe what is selected, or the agent. Their content and width differ; where they sit does not depend on it.
    pub fn is_navigation(self) -> bool {
        self.left_tab().is_some()
    }

    /// Whether workspace `w` has the card: Simulation its own four in place of those about what is selected.
    pub fn is_in(self, w: Workspace) -> bool {
        let is_simulation = w == Workspace::Simulation;
        !(if is_simulation { Card::SELECTION } else { Card::SIMULATION }).contains(&self)
    }

    /// The card's name, in the language shown.
    pub fn name(self) -> &'static str {
        crate::text::by_id(self.panel().name)
    }

    /// The card's name in the `ui.pin` command.
    pub fn word(self) -> &'static str {
        self.panel().word
    }

    /// The column the card starts in.
    pub fn home(self) -> Column {
        self.panel().home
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
        let open = std::array::from_fn(|i| Card::SIMULATION.iter().any(|c| c.index() == i));
        Cards { open, off: [false; Card::N], folded: [false; Card::N], pinned: [false; Card::N], auto_collapse: true }
    }
}

impl Cards {
    /// The app starts: of the cards about what is selected, and Agent, only the pinned ones are open, however they were left.
    pub fn start(&mut self) {
        for c in Card::SELECTION.into_iter().chain([Card::Agent]) {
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
        CardPlaces { left: Vec::new(), right: Vec::new(), free: Vec::new() }.normalized()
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
                out.put(c, c.home());
            }
        }
        out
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

    /// Put `card` in column `col`, before the first card there that comes after it in [`PANELS`].
    pub fn put(&mut self, card: Card, col: Column) {
        self.remove(card);
        let list = self.column_mut(col);
        let at = list.iter().position(|c| c.index() > card.index()).unwrap_or(list.len());
        list.insert(at, card);
    }

    /// Send `card` back to its home column.
    pub fn send_home(&mut self, card: Card) {
        self.put(card, card.home());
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
