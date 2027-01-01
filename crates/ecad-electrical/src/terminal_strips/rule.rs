//! What a strip gets by rule: its end stops, end plates and partitions ([`Rule`]), where they belong on its rail
//! ([`Due`]). `placebyrule` places them ([`crate::terminal_strips::commands::by_rule`]).
//!
//! # Semantics
//! - The rule is four defaults (`terminal_block.rule.*`), each off until it is ticked: a company standard, the project or
//!   the strip sets them.
//! - **End stops**: one before the first terminal and one that closes the strip.
//! - **End plates**: one after the last terminal of each row of one type, where the block's side is open.
//! - **Partitions**: one between two neighbours on different potentials, or of different types. Potentials differ when both
//!   are known and the two terminals have none in common, so a fuse beside its own feed gets none. A partition is never put
//!   where a jumper bar passes, nor where an end plate stands or is placed: it closes that side already.
//! - Nothing is placed until a person asks. What the rule places is marked ([`Accessory::by_rule`]); asked again it goes
//!   where it belongs now and the rest is taken off. What a person placed is never moved or taken off, and where it is what
//!   the rule wants, no second one is added.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::{Accessory, GapItem, StripItem, StripItemKind, TerminalStrip};
use ecad_model::registry::{Entry, Scope, resolve};
use ecad_model::{DeviceId, Document, IdAllocator, StripItemId};

use super::accessories::{Acc, JumperBarInfo};
use super::strip_model::BlockRow;
use crate::checks::Sentence;
use crate::defaults::terminal_blocks::{RULE_END_PLATES, RULE_END_STOPS, RULE_POTENTIALS, RULE_TYPES};

pub use super::commands::by_rule::{Followed, Placebyrule, PlacebyruleParams, PlacebyruleReply};

/// Which accessories a strip gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Rule {
    end_stops: bool,
    end_plates: bool,
    between_potentials: bool,
    between_types: bool,
}

impl Rule {
    pub(super) fn of(doc: &Document, c: DeviceId) -> Rule {
        let on = |e: &Entry| resolve(doc, e, Scope::component(c)).flag();
        Rule {
            end_stops: on(&RULE_END_STOPS),
            end_plates: on(&RULE_END_PLATES),
            between_potentials: on(&RULE_POTENTIALS),
            between_types: on(&RULE_TYPES),
        }
    }

    pub(super) fn is_set(self) -> bool {
        self != Rule::default()
    }
}

/// A place on the rail: before the first terminal, after the one at an index, or where the strip closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Start,
    After(usize),
    End,
}

/// What the rule places on a strip: its positions in rail order, and each place's accessories.
pub(super) struct Due {
    order: BTreeMap<String, usize>,
    at: BTreeSet<(Place, GapItem)>,
}

/// What `rule` places on the strip whose plan is `rows`, with jumper bars `bars`.
pub(super) fn due(rule: Rule, rows: &[BlockRow], bars: &[JumperBarInfo]) -> Due {
    let positions: Vec<&[BlockRow]> = rows.chunk_by(|a, b| a.label == b.label).collect();
    let mut at = BTreeSet::new();
    if rule.end_stops && !positions.is_empty() {
        at.extend([(Place::Start, GapItem::EndStop), (Place::End, GapItem::EndStop)]);
    }
    // How many bars pass the gap after each position.
    let mut passing = vec![0i64; positions.len() + 1];
    for b in bars.iter().filter(|b| b.first < b.last && b.last < positions.len()) {
        passing[b.first] += 1;
        passing[b.last] -= 1;
    }
    let mut over = 0;
    for (i, here) in positions.iter().enumerate() {
        over += passing[i];
        let next = positions.get(i + 1);
        let another_type = next.is_some_and(|n| n[0].ty != here[0].ty);
        if rule.end_plates && (next.is_none() || another_type) {
            at.insert((Place::After(i), GapItem::EndPlate));
        }
        let parted = next.is_some_and(|n| rule.between_potentials && apart(here, n)) || rule.between_types && another_type;
        if parted && over == 0 && !at.contains(&(Place::After(i), GapItem::EndPlate)) {
            at.insert((Place::After(i), GapItem::Partition));
        }
    }
    let order = positions.iter().enumerate().map(|(i, p)| (p[0].label.clone(), i)).collect();
    Due { order, at }
}

/// Whether two terminals' potentials are known and none is on both.
fn apart(a: &[BlockRow], b: &[BlockRow]) -> bool {
    let on = |rows: &[BlockRow]| -> BTreeSet<String> { rows.iter().flat_map(|r| r.potentials.iter().flatten().cloned()).collect() };
    let (a, b) = (on(a), on(b));
    !a.is_empty() && !b.is_empty() && a.is_disjoint(&b)
}

impl Due {
    /// Each item of `strip` with the place it is at.
    fn places<'a>(&'a self, strip: &'a TerminalStrip) -> impl Iterator<Item = (Place, &'a StripItem)> {
        let mut last = Place::Start;
        strip.items.iter().map(move |i| {
            if let Some(n) = i.as_block().and_then(|b| self.order.get(b.label.as_str())) {
                last = Place::After(*n);
            }
            // An end plate at the end closes the side of the last terminal.
            let plate = i.as_accessory().is_some_and(|a| a.item == GapItem::EndPlate);
            (if i.closes() && !plate { Place::End } else { last }, i)
        })
    }

    /// `strip` with what the rule placed before taken off, and what it places now put on.
    pub(super) fn placed(&self, strip: &TerminalStrip, ids: &mut IdAllocator) -> TerminalStrip {
        let mut own: BTreeSet<(Place, GapItem)> = BTreeSet::new();
        let mut before: BTreeMap<(Place, GapItem), StripItemId> = BTreeMap::new();
        for (place, i) in self.places(strip) {
            match i.as_accessory() {
                Some(a) if a.by_rule => {
                    before.insert((place, a.item.clone()), i.id);
                }
                Some(a) => {
                    own.insert((place, a.item.clone()));
                }
                None => {}
            }
        }
        let mut new = |place: Place| -> Vec<StripItem> {
            let here = self.at.range((place, GapItem::EndStop)..).take_while(|(p, _)| *p == place);
            let here = here.filter(|x| !own.contains(x) && !closed(&own, x));
            here.map(|(p, item)| StripItem {
                // One that stays where it was is the same item.
                id: before.get(&(*p, item.clone())).copied().unwrap_or_else(|| ids.fresh()),
                kind: StripItemKind::Accessory(Accessory { item: item.clone(), closes: *p == Place::End, by_rule: true }),
            })
            .collect()
        };
        let mut items = new(Place::Start);
        for (place, i) in self.places(strip).filter(|(_, i)| !i.as_accessory().is_some_and(|a| a.by_rule)) {
            items.push(i.clone());
            if i.as_block().is_some_and(|b| self.order.contains_key(b.label.as_str())) {
                items.extend(new(place));
            }
        }
        items.extend(new(Place::End));
        TerminalStrip { items, ..strip.clone() }
    }

    /// How many of each the strip does not have where the rule wants it.
    fn lacking(&self, strip: &TerminalStrip) -> BTreeMap<Acc, usize> {
        let have: BTreeSet<(Place, GapItem)> = self.places(strip).filter_map(|(p, i)| Some((p, i.as_accessory()?.item.clone()))).collect();
        counted(self.at.difference(&have).filter(|x| !closed(&have, x)).map(|(_, item)| item.clone()))
    }
}

/// Whether `wanted` is a partition where one of `there` is an end plate.
fn closed(there: &BTreeSet<(Place, GapItem)>, (place, item): &(Place, GapItem)) -> bool {
    *item == GapItem::Partition && there.contains(&(*place, GapItem::EndPlate))
}

pub(super) fn counted(items: impl Iterator<Item = GapItem>) -> BTreeMap<Acc, usize> {
    let mut out = BTreeMap::new();
    for i in items {
        *out.entry(Acc::Gap(i)).or_default() += 1;
    }
    out
}

/// `2 end stops, 1 partition`.
pub(crate) fn said(of: &BTreeMap<Acc, usize>) -> Vec<Sentence> {
    of.iter().map(|(a, n)| a.counted(*n)).collect()
}

/// What the rule of strip `c` places that the strip does not have; nothing while no rule is set.
pub(super) fn lacking(doc: &Document, c: DeviceId, strip: &TerminalStrip, rows: &[BlockRow], bars: &[JumperBarInfo]) -> BTreeMap<Acc, usize> {
    let rule = Rule::of(doc, c);
    if !rule.is_set() {
        return BTreeMap::new();
    }
    due(rule, rows, bars).lacking(strip)
}
