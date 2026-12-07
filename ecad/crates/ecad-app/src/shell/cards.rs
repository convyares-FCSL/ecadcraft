//! Where the six floating panel cards sit: Browser, Devices and History start in the left column, Page,
//! Layout and Checks in the right one. Each card drags by the grip in its header and drops into the left
//! column, the right column or anywhere over the page (free). A column stacks its cards from the top in
//! the order they were dropped; a free card keeps its spot. Double-clicking the grip sends a card home.
//!
//! Places are per person (with the [`crate::shell::ShellState`], never in the `.ecad` file) and apply on
//! a page; the table workspaces keep Page, Layout and Checks in their own right column.

use eframe::egui::{Pos2, Rect, Vec2, pos2};
use serde::{Deserialize, Serialize};

use crate::shell::state::{LeftTab, RightTab};

/// One of the six floating panel cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Card {
    Browser,
    Devices,
    History,
    Page,
    Layout,
    Checks,
}

impl Card {
    pub const ALL: [Card; 6] = [Card::Browser, Card::Devices, Card::History, Card::Page, Card::Layout, Card::Checks];

    pub fn index(self) -> usize {
        match self {
            Card::Browser => 0,
            Card::Devices => 1,
            Card::History => 2,
            Card::Page => 3,
            Card::Layout => 4,
            Card::Checks => 5,
        }
    }

    /// The left panel card for `tab`.
    pub fn of_left(tab: LeftTab) -> Card {
        match tab {
            LeftTab::Pages => Card::Browser,
            LeftTab::Devices => Card::Devices,
            LeftTab::History => Card::History,
        }
    }

    /// The inspector card for `tab` (the Agent tab opens in Page's card).
    pub fn of_right(tab: RightTab) -> Card {
        match tab {
            RightTab::Layout => Card::Layout,
            RightTab::Checks => Card::Checks,
            RightTab::Device | RightTab::Agent => Card::Page,
        }
    }

    /// Browser, Devices and History: the left panels (one open at a time); the others are the
    /// inspector's (one open at a time).
    pub fn is_left(self) -> bool {
        self.index() < 3
    }

    /// The column the card starts in.
    pub fn home(self) -> Column {
        if self.is_left() { Column::Left } else { Column::Right }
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
        CardPlaces { left: vec![Card::Browser, Card::Devices, Card::History], right: vec![Card::Page, Card::Layout, Card::Checks], free: Vec::new() }
    }
}

impl CardPlaces {
    /// Each card exactly once: a stored value missing one puts it home, a repeat is dropped.
    pub fn normalized(&self) -> CardPlaces {
        let mut seen = [false; 6];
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
