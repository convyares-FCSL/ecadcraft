//! A card type's channel points: which points one channel of a card has, as data.
//!
//! # Semantics
//! - A card type lists one channel's points (roles), in the order its cell draws them; it may list
//!   other points for a signal its channels carry (an RTD card's thermocouple channels are `+ -`).
//!   The built-in card types are `defaults/plc_cards.toml`, read as typed records.
//! - A card's points are its type's for the signal of its channels ([`card_points`]); a channel cell
//!   draws exactly the points of the card type and signal it declares ([`cell_points`]), 10 mm apart
//!   ([`POINT_PITCH`]).
//! - Not here: pins (the card's pin layout, [`crate::plc::channels::pins_for`]) and the cells'
//!   marks ([`crate::symbols`]).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::objects::plc::Signal;
use ecad_model::{ChannelRole, DeviceId, Document, Word};
use serde::Deserialize;

use crate::plc::rack::CardType;
use crate::symbols::StarterKey;

/// The distance between two points of one cell, mm.
pub const POINT_PITCH: f64 = 10.0;
/// The narrowest cell, mm (a one-point cell).
pub const MIN_CELL_WIDTH: f64 = 20.0;

/// The built-in data's text.
pub const DATA_TEXT: &str = include_str!("../../defaults/plc_cards.toml");

/// One card type as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CardData {
    points: Vec<String>,
    #[serde(default)]
    signals: BTreeMap<String, Vec<String>>,
}

/// The card types' channel points: by card type, and by card type and signal.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CardPoints {
    by: BTreeMap<(CardType, Option<Signal>), Vec<ChannelRole>>,
}

impl CardPoints {
    /// The points of one channel of a card of type `t` whose channels carry `signal`: the signal's
    /// own, else the type's; empty for a type without channels.
    pub fn of(&self, t: CardType, signal: Option<Signal>) -> &[ChannelRole] {
        signal.and_then(|s| self.by.get(&(t, Some(s)))).or_else(|| self.by.get(&(t, None))).map_or(&[], Vec::as_slice)
    }

    /// Every (card type, signal) the data lists, with its points.
    pub fn entries(&self) -> impl Iterator<Item = (CardType, Option<Signal>, &[ChannelRole])> {
        self.by.iter().map(|((t, s), v)| (*t, *s, v.as_slice()))
    }
}

/// Why the card types' data does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CardDataError {
    #[error("{0}")]
    Syntax(String),
    #[error("`{0}` is not a card type")]
    Card(String),
    #[error("{card}: `{word}` is not a signal")]
    Signal { card: String, word: String },
    #[error("{card}: `{word}` is not a channel point role")]
    Role { card: String, word: String },
    #[error("{card}: `{word}` is given twice")]
    Twice { card: String, word: String },
    #[error("{0}: a card type lists at least one point")]
    NoPoints(String),
}

/// Read the card types' data.
///
/// # Errors
/// The first problem: TOML syntax, an unknown field, card type, signal or role, a card with no points
/// or a point given twice.
pub fn read(text: &str) -> Result<CardPoints, CardDataError> {
    let raw: BTreeMap<String, CardData> = toml::from_str(text).map_err(|e| CardDataError::Syntax(e.to_string()))?;
    let roles = |card: &str, words: &[String]| -> Result<Vec<ChannelRole>, CardDataError> {
        let mut v: Vec<ChannelRole> = Vec::new();
        for w in words {
            let r = ChannelRole::exact(w).ok_or_else(|| CardDataError::Role { card: card.into(), word: w.clone() })?;
            if v.contains(&r) {
                return Err(CardDataError::Twice { card: card.into(), word: w.clone() });
            }
            v.push(r);
        }
        if v.is_empty() {
            return Err(CardDataError::NoPoints(card.into()));
        }
        Ok(v)
    };
    let mut by = BTreeMap::new();
    for (code, card) in &raw {
        let t = CardType::parse(code).filter(|t| t.code().eq_ignore_ascii_case(code)).ok_or_else(|| CardDataError::Card(code.clone()))?;
        by.insert((t, None), roles(code, &card.points)?);
        for (word, points) in &card.signals {
            let s =
                Signal::parse(word).filter(|s| s.word() == word).ok_or_else(|| CardDataError::Signal { card: code.clone(), word: word.clone() })?;
            by.insert((t, Some(s)), roles(code, points)?);
        }
    }
    Ok(CardPoints { by })
}

/// The built-in card types' data, read once (empty if it does not read; the
/// `card_points_data_reads` test keeps it reading).
pub fn table() -> &'static CardPoints {
    static TABLE: OnceLock<CardPoints> = OnceLock::new();
    TABLE.get_or_init(|| read(DATA_TEXT).unwrap_or_default())
}

/// The signal card `c`'s channels carry (its first channel group's); `None` for a device with none.
pub fn card_signal(doc: &Document, c: DeviceId) -> Option<Signal> {
    let m = crate::plc::edit::module_of(doc, c)?;
    m.function.groups().first().map(|g| g.signal)
}

/// The points of one channel of card `c`; empty for a device that is not a card with channels.
pub fn card_points(doc: &Document, c: DeviceId) -> &'static [ChannelRole] {
    match crate::plc::card_type_of(doc, c) {
        Some(t) => table().of(t, card_signal(doc, c)),
        None => &[],
    }
}

/// The channel cells: each with the card type and the signal it declares (`None`: the card type's
/// own points).
const CELLS: [(StarterKey, CardType, Option<Signal>); 7] = [
    (StarterKey::Chdi, CardType::Di, None),
    (StarterKey::Chdq, CardType::Dq, None),
    (StarterKey::Chai, CardType::Ai, None),
    (StarterKey::Chao, CardType::Ao, None),
    (StarterKey::Chrtd, CardType::Rtd, None),
    (StarterKey::Chtc, CardType::Rtd, Some(Signal::Thermocouple)),
    (StarterKey::Chiol, CardType::Iol, None),
];

/// The card type and signal channel cell `key` declares; `None` for a symbol that is not a cell.
pub fn cell_of(key: StarterKey) -> Option<(CardType, Option<Signal>)> {
    CELLS.iter().find(|(k, _, _)| *k == key).map(|(_, t, s)| (*t, *s))
}

/// The points cell `key` draws, in order.
pub fn cell_points(key: StarterKey) -> &'static [ChannelRole] {
    cell_of(key).map_or(&[], |(t, s)| table().of(t, s))
}

/// The cell that draws the channels of a card of type `t` whose channels carry `signal`: the one
/// declaring that signal, else the type's own; `None` for a type without channels.
pub fn cell_for(t: CardType, signal: Option<Signal>) -> Option<StarterKey> {
    let pick = |s: Option<Signal>| CELLS.iter().find(|(_, ct, cs)| *ct == t && *cs == s).map(|(k, _, _)| *k);
    signal.and_then(|s| pick(Some(s))).or_else(|| pick(None))
}

/// The cell that draws card `c`'s channels.
pub fn cell_of_card(doc: &Document, c: DeviceId, t: CardType) -> Option<StarterKey> {
    cell_for(t, card_signal(doc, c))
}

/// A cell's width and its points' places along it (role, x from its centre): [`POINT_PITCH`] apart,
/// [`POINT_PITCH`] per point and [`MIN_CELL_WIDTH`] at least.
pub fn cell_shape(key: StarterKey) -> Option<(f64, Vec<(ChannelRole, f64)>)> {
    let points = cell_points(key);
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let w = (n * POINT_PITCH).max(MIN_CELL_WIDTH);
    let x0 = -(n - 1.0) * POINT_PITCH / 2.0;
    Some((w, points.iter().enumerate().map(|(i, r)| (*r, x0 + i as f64 * POINT_PITCH)).collect()))
}
