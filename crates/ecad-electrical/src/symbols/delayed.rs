//! The built-in symbols of a timer: which one draws a delayed contact of a kind, for what its timer does.
//!
//! Excludes: what the timer of a device does ([`crate::devices::timers`]).

use ecad_model::objects::behaviour::TimerFunction;
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::devices::contacts::DELAYED;

use super::{Kind, Starter, StarterKey as K};

/// Every delayed contact that has a symbol. A pulse has one for a contact that closes, and a timer that flashes has none.
const CONTACTS: [(K, PoleKind, TimerFunction); 7] = [
    (K::NoOnDelay, PoleKind::No, TimerFunction::OnDelay),
    (K::NcOnDelay, PoleKind::Nc, TimerFunction::OnDelay),
    (K::CoOnDelay, PoleKind::Co, TimerFunction::OnDelay),
    (K::NoOffDelay, PoleKind::No, TimerFunction::OffDelay),
    (K::NcOffDelay, PoleKind::Nc, TimerFunction::OffDelay),
    (K::CoOffDelay, PoleKind::Co, TimerFunction::OffDelay),
    (K::NoPulse, PoleKind::No, TimerFunction::Pulse),
];

/// The kind of contact that symbol `key` draws and the delay it is drawn with; `None` for one that is no delayed contact.
pub fn delayed_contact(key: K) -> Option<(PoleKind, TimerFunction)> {
    CONTACTS.iter().find(|(k, ..)| *k == key).map(|(_, kind, does)| (*kind, *does))
}

/// The symbol of a contact of `kind` that is delayed as `does` says; `None` where no built-in symbol draws it.
pub fn symbol_of(kind: PoleKind, does: TimerFunction) -> Option<K> {
    CONTACTS.iter().find(|(_, k, d)| (*k, *d) == (kind, does)).map(|(key, ..)| *key)
}

/// The symbols that draw a delayed contact of `kind`, one for each thing a timer can do that has one.
pub fn symbols_of(kind: PoleKind) -> impl Iterator<Item = K> {
    CONTACTS.iter().filter(move |(_, k, _)| *k == kind).map(|(key, ..)| *key)
}

/// The kind of contact that `s` draws, and whether it is delayed; `None` for a symbol that is no auxiliary contact.
pub fn contact_of(s: &Starter) -> Option<(PoleKind, bool)> {
    let kind = match s.kind {
        Kind::Contact { make: true } => PoleKind::No,
        Kind::Contact { make: false } => PoleKind::Nc,
        Kind::ChangeOver => PoleKind::Co,
        Kind::TerminalBlock
        | Kind::Channel(_)
        | Kind::SlotTerminal
        | Kind::Fixed { .. }
        | Kind::Tagless
        | Kind::ConnectorHalf { .. }
        | Kind::CableMark => return None,
    };
    Some((kind, delayed_contact(s.key).is_some()))
}

/// The timer coil that says `does`; `None` where no built-in coil says it.
pub(crate) fn coil_of(does: TimerFunction) -> Option<K> {
    match does {
        TimerFunction::OnDelay => Some(K::CoilOnDelay),
        TimerFunction::OffDelay => Some(K::CoilOffDelay),
        TimerFunction::Pulse | TimerFunction::Flashing => None,
    }
}

/// What sort of contact one is: a main pole or an auxiliary contact, how it is at rest, and whether it is delayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sort {
    pub power: bool,
    pub kind: PoleKind,
    pub delayed: bool,
}

impl Sort {
    /// The auxiliary contact that symbol `s` draws; `None` for a symbol that is none.
    pub fn of(s: &Starter) -> Option<Sort> {
        contact_of(s).map(|(kind, delayed)| Sort { power: false, kind, delayed })
    }

    /// `power`, `auxiliary` or `delayed`.
    pub(crate) fn class(self) -> &'static str {
        match self {
            Sort { power: true, .. } => "power",
            Sort { delayed: true, .. } => DELAYED,
            Sort { .. } => "auxiliary",
        }
    }

    /// `auxiliary NO`, `power NC`, `delayed CO`.
    pub(crate) fn words(self) -> String {
        format!("{} {}", self.class(), self.kind.upper())
    }
}
