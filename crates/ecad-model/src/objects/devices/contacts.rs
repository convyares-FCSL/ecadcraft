//! The contacts a part offers and where its contact table goes: typed fields of the groups that
//! physically have contacts.
//!
//! # Semantics
//! - A [`ContactSet`] is the offer as its person wrote it, one [`ContactEntry`] per entry: a count
//!   of poles (`3P`, `1NO`) or one pole with its own labels (`13/14 NO`). An empty set offers
//!   nothing. [`fmt::Display`] writes it in the offer grammar (`3P+1NO+13/14 NC`).
//! - An auxiliary contact can be delayed (`17/18 NO delayed`): it moves after the time of its timer. Whether that is on-delay or off-delay
//!   is what the timer does, and is not said here ([`crate::objects::behaviour::TimerFunction`]).
//! - Switching ([`crate::objects::devices::Switching`]), protection with auxiliaries ([`crate::objects::devices::Breaker`],
//!   [`crate::objects::devices::Rcd`], [`crate::objects::devices::Rcbo`]) and sensors ([`crate::objects::devices::Sensor`]) carry one.
//! - A [`ContactTable`] says where a switching device's contact table goes; none takes the
//!   project's default.
//!
//! This module excludes reading the typed offer text and numbering the poles it offers
//! (`ecad-electrical`'s `reference`), and drawing the table.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

use super::protection::{Breaker, ElectronicProtector, MotorBreaker, Overload, Rcbo, Rcd};
use super::switching::Switching;

/// Most poles an offer lists.
pub const MAX_POLES: usize = 32;
/// Most characters of one explicit pole label.
pub const MAX_LABEL_CHARS: usize = 16;
/// The word after a contact that is delayed.
pub const DELAYED: &str = "delayed";
/// Most millimetres a moved table is from its coil, in each direction.
pub const MAX_OFFSET_MM: f64 = 2_000.0;

/// A device's parts bring more contacts together than one list holds ([`MAX_POLES`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("its parts have {0} contacts together; a device has at most {MAX_POLES}")]
pub struct TooManyContacts(pub u64);

/// One label of an explicit pole (`13`, `L1`).
pub type ContactLabel = crate::naming::text::Text<MAX_LABEL_CHARS>;

crate::word_enum! {
    /// Normally open, normally closed, or a change-over (a common point that switches between an NC and an NO).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PoleKind {
        No,
        Nc,
        Co,
    }
}

impl PoleKind {
    /// `NO`, `NC` or `CO`.
    pub fn upper(self) -> &'static str {
        match self {
            PoleKind::No => "NO",
            PoleKind::Nc => "NC",
            PoleKind::Co => "CO",
        }
    }
}

/// The poles of one entry: a count, numbered when read, one NO or NC pole with its two labels, or one
/// change-over with its three (common, NC side, NO side: `11/12/14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactPoles {
    Count(NonZeroU8),
    Labels([ContactLabel; 2]),
    Changeover([ContactLabel; 3]),
}

/// One entry of an offer: `3P`, `1NO`, `13/14 NC`, `1/2 PNC`, `17/18 NO delayed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactEntry {
    pub poles: ContactPoles,
    pub kind: PoleKind,
    /// Power (main) poles rather than auxiliary contacts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub power: bool,
    /// An auxiliary contact that moves after its timer's time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delayed: bool,
}

impl ContactEntry {
    /// How many poles it offers.
    pub fn len(&self) -> usize {
        match &self.poles {
            ContactPoles::Count(n) => usize::from(n.get()),
            ContactPoles::Labels(_) | ContactPoles::Changeover(_) => 1,
        }
    }

    /// Whether it offers no pole (never: a count is at least one).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn suffix(&self) -> &'static str {
        match (self.power, self.kind) {
            (true, PoleKind::No) => "P",
            (true, PoleKind::Nc) => "PNC",
            (false, PoleKind::No) => "NO",
            (false, PoleKind::Nc) => "NC",
            (_, PoleKind::Co) => "CO",
        }
    }
}

impl fmt::Display for ContactEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.poles {
            ContactPoles::Count(n) => write!(f, "{n}{}", self.suffix()),
            ContactPoles::Labels([a, b]) => write!(f, "{a}/{b} {}", self.suffix()),
            ContactPoles::Changeover([a, b, c]) => write!(f, "{a}/{b}/{c} {}", self.suffix()),
        }?;
        if self.delayed { write!(f, " {DELAYED}") } else { Ok(()) }
    }
}

/// The contacts a part offers, in written order; empty offers nothing.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{ContactEntry, ContactPoles, ContactSet, PoleKind};
/// let n = |n| ContactPoles::Count(std::num::NonZeroU8::new(n).unwrap());
/// let s = ContactSet::new(vec![
///     ContactEntry { poles: n(3), kind: PoleKind::No, power: true, delayed: false },
///     ContactEntry { poles: n(1), kind: PoleKind::Nc, power: false, delayed: false },
/// ]);
/// assert_eq!(s.to_string(), "3P+1NC");
/// assert_eq!(s.poles(), 4);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ContactSet(Vec<ContactEntry>);

impl ContactSet {
    /// The set of `entries`, in written order.
    pub fn new(entries: Vec<ContactEntry>) -> ContactSet {
        ContactSet(entries)
    }

    /// Its entries, in written order.
    pub fn entries(&self) -> &[ContactEntry] {
        &self.0
    }

    /// Whether it offers nothing.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The set with its counts of one kind of contact added up, each where the first of its kind stood: `1NO+1NC+1NO` as
    /// `2NO+1NC`. For reading only: poles take their numbers from the order written.
    pub fn added_up(&self) -> ContactSet {
        let mut all: Vec<ContactEntry> = Vec::new();
        for e in &self.0 {
            let same =
                |o: &&mut ContactEntry| (o.kind, o.power, o.delayed) == (e.kind, e.power, e.delayed) && matches!(o.poles, ContactPoles::Count(_));
            match (&e.poles, all.iter_mut().find(same)) {
                (ContactPoles::Count(n), Some(ContactEntry { poles: ContactPoles::Count(sum), .. })) => *sum = sum.saturating_add(n.get()),
                _ => all.push(e.clone()),
            }
        }
        ContactSet(all)
    }

    /// How many poles it offers.
    pub fn poles(&self) -> usize {
        self.0.iter().map(ContactEntry::len).sum()
    }

    /// Why it is not well formed, if it is not: more than [`MAX_POLES`] poles, a label that is
    /// not letters, digits and dots, or a main pole that is delayed.
    pub fn problem(&self) -> Option<String> {
        if self.poles() > MAX_POLES {
            return Some(format!("a part offers at most {MAX_POLES} contacts"));
        }
        let ok = |l: &ContactLabel| !l.as_str().is_empty() && l.as_str().chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
        self.0
            .iter()
            .find(|e| {
                (e.power && e.delayed)
                    || match &e.poles {
                        ContactPoles::Labels(ls) => !ls.iter().all(ok) || e.kind == PoleKind::Co,
                        ContactPoles::Changeover(ls) => !ls.iter().all(ok) || e.kind != PoleKind::Co,
                        // A change-over is an auxiliary contact.
                        ContactPoles::Count(_) => e.kind == PoleKind::Co && e.power,
                    }
            })
            .map(|e| format!("\"{e}\" is not a contact"))
    }
}

impl fmt::Display for ContactSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, e) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("+")?;
            }
            write!(f, "{e}")?;
        }
        Ok(())
    }
}

/// Where a device's contact table goes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactTable {
    Below,
    Right,
    Off,
    /// Millimetres from the head symbol's insertion point (Move Mirror Table).
    At {
        dx: f64,
        dy: f64,
    },
}

impl ContactTable {
    /// Why it is not well formed, if it is not: an offset not finite or beyond [`MAX_OFFSET_MM`].
    pub fn problem(&self) -> Option<String> {
        match *self {
            ContactTable::At { dx, dy } if !(dx.is_finite() && dy.is_finite() && dx.abs() <= MAX_OFFSET_MM && dy.abs() <= MAX_OFFSET_MM) => {
                Some(format!("a contact table is at most {MAX_OFFSET_MM} mm from its coil"))
            }
            ContactTable::At { .. } | ContactTable::Below | ContactTable::Right | ContactTable::Off => None,
        }
    }
}

crate::word_enum! {
    /// Whether a contact table prints its device's description beside each contact.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TableDescriptions {
        Shown,
        Hidden,
    }
}

crate::word_enum! {
    /// Which contacts a contact table lists: the drawn ones, or every one the device has.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TableRows {
        Used,
        All,
    }
}

/// What a device says of its own contact table; whatever it does not say is the project's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OwnTable {
    /// Where it goes.
    pub place: Option<ContactTable>,
    /// Whether it prints the contacts' descriptions.
    pub descriptions: Option<TableDescriptions>,
    /// Which contacts it lists.
    pub rows: Option<TableRows>,
}

impl OwnTable {
    /// Why it is not well formed, if it is not.
    pub fn problem(&self) -> Option<String> {
        self.place.and_then(|t| t.problem())
    }
}

/// The device types that say something of their own contact table. Each stores it under the same three names, `contact_table`,
/// `contact_table_descriptions` and `contact_table_rows`, and answers it as an [`OwnTable`].
macro_rules! say_their_table {
    ($($t:ty),*) => {$(
        impl $t {
            /// What it says of its contact table.
            pub fn table(&self) -> OwnTable {
                OwnTable { place: self.contact_table, descriptions: self.contact_table_descriptions, rows: self.contact_table_rows }
            }

            /// Have it say `table`.
            pub fn set_table(&mut self, table: OwnTable) {
                (self.contact_table, self.contact_table_descriptions, self.contact_table_rows) = (table.place, table.descriptions, table.rows);
            }
        }
    )*};
}
say_their_table!(Switching, Breaker, Rcd, Rcbo, MotorBreaker, Overload, ElectronicProtector);
