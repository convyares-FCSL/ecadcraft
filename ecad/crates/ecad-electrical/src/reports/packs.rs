//! What to order of a part that is sold in packs.
//!
//! # Semantics
//! - [`propose`] fills the need with the most whole packs that fit in it. What is left is bought singly when the part is
//!   sold singly too (a size of 1) and it is less than half the smallest pack; otherwise the order is the packs that
//!   cover the need with least left over, and of those the fewest packs.
//! - [`choices`] are the other orders a person is likely to want: exactly what is needed, and packs only.
//! - It is a proposal: the Order qty typed on the row wins ([`ecad_model::objects::bom`]).
//! - A length is ordered in whole metres.

use ecad_model::objects::bom::{PackOrder, PackSizes, Packs};
use ecad_model::objects::loose_part::Pack;

/// Units worked out pack by pack; what a larger need has over it is filled with the largest pack.
const EXACT: u64 = 20_000;

/// The order for `need` units of a part sold in `sizes`; `None` when it comes in no pack, or there is nothing to order.
///
/// # Example
/// ```
/// use ecad_electrical::reports::packs::propose;
/// use ecad_model::objects::bom::PackSizes;
/// let order = |need, sizes: &str| propose(need, &PackSizes::parse(sizes).unwrap()).map(|o| o.text(false));
/// assert_eq!(order(8, "1, 5, 10").as_deref(), Some("1 pack of 10"), "3 more is over half a pack of 5");
/// assert_eq!(order(12, "1, 5, 10").as_deref(), Some("1 pack of 10 + 2 each"));
/// assert_eq!(order(8, ""), None);
/// ```
pub fn propose(need: u64, sizes: &PackSizes) -> Option<PackOrder> {
    let packs = Fewest::of(need, sizes)?;
    let (filled, rest) = packs.fill();
    if sizes.sizes().next() == Some(1) && rest * 2 < packs.smallest {
        return u32::try_from(rest).ok().map(|single| packs.order(filled, single));
    }
    Some(packs.order(packs.cover(), 0))
}

/// The orders in packs to offer for `need` units, each once and [`propose`]'s first. The need bought singly is its Qty, and
/// is not among them.
pub fn choices(need: u64, sizes: &PackSizes) -> Vec<PackOrder> {
    let Some(packs) = Fewest::of(need, sizes) else { return Vec::new() };
    let mut out: Vec<PackOrder> = propose(need, sizes).into_iter().collect();
    let (filled, rest) = packs.fill();
    if let (Some(1), Ok(single)) = (sizes.sizes().next(), u32::try_from(rest)) {
        out.push(packs.order(filled, single));
    }
    out.push(packs.order(packs.cover(), 0));
    let mut seen: Vec<PackOrder> = Vec::new();
    for o in out {
        if !o.packs.is_empty() && !seen.contains(&o) {
            seen.push(o);
        }
    }
    seen
}

/// For each number of units up to a pack past the need, the fewest packs that make it.
struct Fewest {
    /// The need less what [`Fewest::large`] packs of the largest size fill.
    need: usize,
    large: u64,
    largest: u64,
    smallest: u64,
    /// By units: how many packs, and the size of the last.
    best: Vec<Option<(u32, u32)>>,
}

impl Fewest {
    /// `None` with no pack larger than one piece, or nothing needed.
    fn of(need: u64, sizes: &PackSizes) -> Option<Fewest> {
        let packs: Vec<u32> = sizes.sizes().filter(|s| *s > 1).collect();
        let (smallest, largest) = (u64::from(*packs.first()?), u64::from(*packs.last()?));
        if need == 0 {
            return None;
        }
        let large = need.saturating_sub(EXACT).div_ceil(largest).min(need / largest);
        let need = usize::try_from(need - large * largest).ok()?;
        let mut best: Vec<Option<(u32, u32)>> = vec![None; need + usize::try_from(smallest).ok()?];
        if let Some(none) = best.first_mut() {
            *none = Some((0, 0));
        }
        for units in 1..best.len() {
            // Of equal counts, the larger pack.
            let found = packs.iter().rev().filter_map(|s| {
                let before = units.checked_sub(usize::try_from(*s).ok()?)?;
                best.get(before).copied().flatten().map(|(n, _)| (n + 1, *s))
            });
            let least = found.min_by_key(|(n, _)| *n);
            if let Some(slot) = best.get_mut(units) {
                *slot = least;
            }
        }
        Some(Fewest { need, large, largest, smallest, best })
    }

    fn made(&self, units: usize) -> bool {
        self.best.get(units).is_some_and(Option::is_some)
    }

    /// The most units packs make within the need, and what is left of it.
    fn fill(&self) -> (usize, u64) {
        let units = (0..=self.need).rev().find(|u| self.made(*u)).unwrap_or(0);
        (units, (self.need - units) as u64)
    }

    /// The fewest units packs make that cover the need: some, as one more of the smallest always covers the rest.
    fn cover(&self) -> usize {
        (self.need..self.best.len()).find(|u| self.made(*u)).unwrap_or(0)
    }

    /// The packs that make `units`, with `single` bought beside them.
    fn order(&self, mut units: usize, single: u32) -> PackOrder {
        let mut count: std::collections::BTreeMap<u32, u64> = std::collections::BTreeMap::new();
        if self.large > 0 {
            count.insert(u32::try_from(self.largest).unwrap_or(u32::MAX), self.large);
        }
        while let Some((_, size)) = self.best.get(units).copied().flatten().filter(|(n, _)| *n > 0) {
            *count.entry(size).or_default() += 1;
            units = units.saturating_sub(size as usize);
        }
        let packs = count.into_iter().rev().filter_map(|(size, n)| {
            let count = Pack::new(u32::try_from(n).unwrap_or(u32::MAX))?;
            Some(Packs { count, size: Pack::new(size)? })
        });
        PackOrder { packs: packs.collect(), single }
    }
}
