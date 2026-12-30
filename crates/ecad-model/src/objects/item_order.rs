//! The order a person gives the parts list and the purchase list: groups they name, and a place for each part.
//!
//! # Semantics
//! - The rows are worked out ([`crate::objects::bom`]); what is stored is where a part stands. A part is known by its
//!   [`RowPart`] alone, whichever of the BOM's sections it is in and however the list is grouped, so it keeps its place when a
//!   location is renamed or the part becomes a consumable.
//! - A place is a [`Place`]: a text that sorts, with room between any two of them. To move one part is to write its one place;
//!   no other part's is touched.
//! - A part with no place waits: under Consumables when it is one, else under Not grouped. Nothing is stored for it.
//! - A place in a group the project does not have reads as waiting.
//! - `Document.bom_groups` and `Document.bom_places` hold them; the ops `SetBomGroup` and `SetBomPlace` write them.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::id::BomGroupId;
use crate::naming::text::Text;
use crate::objects::bom::RowPart;

/// The most characters a group's name has.
pub const MAX_GROUP_NAME: usize = 80;
/// The most groups a project has.
pub const MAX_GROUPS: usize = 500;
/// The most characters a place has.
const MAX_PLACE: usize = 255;
/// A place longer than this is a sign to space its neighbours out again.
const LONG: usize = 64;

const LOW: u8 = b'!';
const HIGH: u8 = b'~';
const BASE: u32 = (HIGH - LOW) as u32 + 1;
/// How far apart two places are when one is put after the last: thousands follow before a place gets longer.
const STEP: u32 = 997;
/// The digits a step counts in.
const HEAD: usize = 4;

/// Where something stands among others of its kind: a text of the characters `!` to `~`, compared as it is written. It never
/// ends in `!`, so there is always room before it.
///
/// # Example
/// ```
/// use ecad_model::objects::item_order::Place;
/// let a = Place::between(None, None).unwrap();
/// let c = Place::between(Some(&a), None).unwrap();
/// let b = Place::between(Some(&a), Some(&c)).unwrap();
/// assert!(a < b && b < c);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(String);

impl Place {
    /// `text` as a place; `None` when it is none.
    pub fn new(text: &str) -> Option<Place> {
        let fits = !text.is_empty() && text.len() <= MAX_PLACE && text.bytes().all(|b| (LOW..=HIGH).contains(&b));
        (fits && !text.ends_with(char::from(LOW))).then(|| Place(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A place after `a` and before `b` (`None`: no limit on that side). `None` when there is none to give: the two are the same
    /// place or the wrong way round, or it would get long. The places are then spaced out again ([`Place::spread`]).
    pub fn between(a: Option<&Place>, b: Option<&Place>) -> Option<Place> {
        let digits = |p: Option<&Place>| p.map(|p| p.0.bytes().map(|c| u32::from(c - LOW)).collect::<Vec<u32>>());
        let (a, b) = (digits(a), digits(b));
        if let (Some(a), Some(b)) = (&a, &b)
            && a >= b
        {
            return None;
        }
        let stepped = match (&a, &b) {
            (None, None) => Some(BASE.pow(HEAD as u32) / 2),
            (Some(a), None) => head(a).checked_add(STEP),
            (None, Some(b)) => head(b).checked_sub(STEP),
            (Some(_), Some(_)) => None,
        };
        let out = stepped.and_then(of_head).unwrap_or_else(|| middle(a.as_deref().unwrap_or_default(), b.as_deref()));
        (out.len() <= LONG).then(|| Place(out.into_iter().map(|d| char::from(LOW + d as u8)).collect()))
    }

    /// `n` places in order after `a` and before `b`, as [`Place::between`] gives one.
    pub fn several(a: Option<&Place>, b: Option<&Place>, n: usize) -> Option<Vec<Place>> {
        let mut out: Vec<Place> = Vec::with_capacity(n);
        match (n, a, b) {
            (0, ..) => {}
            // One after the other, away from the one they are beside.
            (_, a, None) => {
                for _ in 0..n {
                    let next = Place::between(out.last().or(a), None)?;
                    out.push(next);
                }
            }
            (_, None, b) => {
                for _ in 0..n {
                    let next = Place::between(None, out.last().or(b))?;
                    out.push(next);
                }
                out.reverse();
            }
            (_, a, b) => {
                let half = n / 2;
                let mid = Place::between(a, b)?;
                out.extend(Place::several(a, Some(&mid), half)?);
                out.push(mid.clone());
                out.extend(Place::several(Some(&mid), b, n - half - 1)?);
            }
        }
        Some(out)
    }

    /// `n` places in order, with room between them.
    pub fn spread(n: usize) -> Vec<Place> {
        let mut out: Vec<Place> = Vec::with_capacity(n);
        let all = BASE.pow(HEAD as u32);
        let step = (all / (u32::try_from(n).unwrap_or(all) + 1)).max(2);
        for i in 0..n {
            let at = u32::try_from(i + 1).ok().and_then(|i| i.checked_mul(step)).and_then(of_head);
            let place = at.map(|d| Place(d.into_iter().map(|d| char::from(LOW + d as u8)).collect()));
            out.extend(place.or_else(|| Place::between(out.last(), None)));
        }
        out
    }

    /// The place of something no one has placed, from `words` that say what it is and `own`, which tells it from another of
    /// the same words: numbers in the words count as numbers (`-K2` before `-K10`). It is worked out, never stored.
    pub fn natural(words: &str, own: u64) -> Place {
        let mut out = String::new();
        let mut digits = String::new();
        let flush = |digits: &mut String, out: &mut String| {
            let bare = digits.trim_start_matches('0');
            if !digits.is_empty() {
                // How many digits, then the digits: the longer number is the larger.
                out.push(char::from(b'0' + bare.len().min(9) as u8));
                out.push_str(bare);
                digits.clear();
            }
        };
        for c in words.to_lowercase().chars().take(48) {
            if c.is_ascii_digit() {
                digits.push(c);
                continue;
            }
            flush(&mut digits, &mut out);
            if c.is_ascii_graphic() {
                out.push(c);
            } else if c.is_whitespace() {
                out.push('"');
            } else {
                out.push('~');
            }
        }
        flush(&mut digits, &mut out);
        // What follows the words sorts before any more words.
        out.push('!');
        let mut n = own;
        for _ in 0..8 {
            out.push(char::from(b'#' + (n % 90) as u8));
            n /= 90;
        }
        Place(out)
    }
}

/// The first digits of `d` as a number.
fn head(d: &[u32]) -> u32 {
    (0..HEAD).fold(0, |n, i| n * BASE + d.get(i).copied().unwrap_or(0))
}

/// The digits of `n`, the last one never 0; `None` past the ends.
fn of_head(n: u32) -> Option<Vec<u32>> {
    let n = if n.is_multiple_of(BASE) { n + 1 } else { n };
    (n > 1 && n < BASE.pow(HEAD as u32)).then(|| (0..HEAD as u32).rev().map(|i| n / BASE.pow(i) % BASE).collect())
}

/// Digits halfway between `a` and `b` (`None`: the end), which come after `a`.
fn middle(a: &[u32], b: Option<&[u32]>) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut a, mut b) = (a, b);
    loop {
        let da = a.first().copied().unwrap_or(0);
        let db = b.map_or(BASE, |b| b.first().copied().unwrap_or(BASE));
        let rest = |d: &[u32]| d.get(1..).unwrap_or_default().len();
        if da == db {
            out.push(da);
            b = b.map(|b| b.get(1..).unwrap_or_default());
        } else if db - da > 1 {
            out.push((da + db) / 2);
            return out;
        } else if b.is_some_and(|b| rest(b) > 0) {
            out.push(db);
            return out;
        } else {
            out.push(da);
            b = None;
        }
        a = a.get(1..).unwrap_or_default();
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Place {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Place::new(&text).ok_or_else(|| serde::de::Error::custom("a place is 1 to 255 of the characters ! to ~, and does not end in !"))
    }
}

/// A group a person named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemGroup {
    pub name: Text<MAX_GROUP_NAME>,
    /// Where it stands among the groups.
    pub at: Place,
}

/// Where a part stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemPlace {
    /// The group it is in; left out where it waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<BomGroupId>,
    /// Where it stands in its group.
    pub at: Place,
}

/// The groups a person named, by id.
pub type BomGroups = BTreeMap<BomGroupId, ItemGroup>;
/// The place of each part that has one.
pub type BomPlaces = BTreeMap<RowPart, ItemPlace>;

/// [`BomPlaces`] as a list of `{part, place}`.
pub mod as_list {
    use super::{BomPlaces, ItemPlace, RowPart};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize)]
    struct PlacedRef<'a> {
        part: &'a RowPart,
        place: &'a ItemPlace,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Placed {
        part: RowPart,
        place: ItemPlace,
    }

    /// # Errors
    /// The serializer's own.
    pub fn serialize<S: Serializer>(v: &BomPlaces, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|(part, place)| PlacedRef { part, place }))
    }

    /// # Errors
    /// A part that does not read, or one listed twice.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BomPlaces, D::Error> {
        let mut out = BomPlaces::new();
        for r in Vec::<Placed>::deserialize(d)? {
            if out.insert(r.part, r.place).is_some() {
                return Err(D::Error::custom("one part has two places"));
            }
        }
        Ok(out)
    }
}
