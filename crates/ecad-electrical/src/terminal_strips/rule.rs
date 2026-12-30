//! What a strip gets by rule: its end stops, end plates and partitions ([`Rule`]), where they belong on its rail
//! ([`Due`]), and `placebyrule`, which places them.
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
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::accessories::{Acc, JumperBarInfo};
use super::strip_model::BlockRow;
use crate::checks::Sentence;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::defaults::terminal_blocks::{RULE_END_PLATES, RULE_END_STOPS, RULE_POTENTIALS, RULE_TYPES};
use crate::error::CmdError;

/// Which accessories a strip gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Rule {
    end_stops: bool,
    end_plates: bool,
    between_potentials: bool,
    between_types: bool,
}

impl Rule {
    fn of(doc: &Document, c: DeviceId) -> Rule {
        let on = |e: &Entry| resolve(doc, e, Scope::component(c)).flag();
        Rule {
            end_stops: on(&RULE_END_STOPS),
            end_plates: on(&RULE_END_PLATES),
            between_potentials: on(&RULE_POTENTIALS),
            between_types: on(&RULE_TYPES),
        }
    }

    fn is_set(self) -> bool {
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
struct Due {
    order: BTreeMap<String, usize>,
    at: BTreeSet<(Place, GapItem)>,
}

/// What `rule` places on the strip whose plan is `rows`, with jumper bars `bars`.
fn due(rule: Rule, rows: &[BlockRow], bars: &[JumperBarInfo]) -> Due {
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
    fn placed(&self, strip: &TerminalStrip, ids: &mut IdAllocator) -> TerminalStrip {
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

fn counted(items: impl Iterator<Item = GapItem>) -> BTreeMap<Acc, usize> {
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

// ---------------------------------------------------------------- placebyrule

/// Places the end stops, end plates and partitions the strips' rule asks for. What the rule placed before goes where it
/// belongs now or is taken off; what a person placed stays. The rule is set in Settings (`setdefault` with
/// `terminal_block.rule.end_stops`, `.end_plates`, `.between_potentials` or `.between_types`). One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacebyruleParams {
    /// The strips.
    pub strips: Vec<DeviceId>,
}

/// What `placebyrule` did to one strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Followed {
    pub strip: DeviceId,
    /// The accessories put on, each by its word (`end_stop`).
    pub placed: BTreeMap<String, usize>,
    /// Those of the rule taken off.
    pub removed: BTreeMap<String, usize>,
}

/// `placebyrule`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacebyruleReply {
    /// One entry per strip, in the order asked.
    pub strips: Vec<Followed>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlacebyruleReply {}

/// `placebyrule`: the strips' end stops, end plates and partitions, as their rule says.
pub enum Placebyrule {}
impl Request for Placebyrule {
    const ID: &'static str = "placebyrule";
    type Params = PlacebyruleParams;
    type Reply = PlacebyruleReply;
}

impl Generic for Placebyrule {
    const TITLE: &'static str = "Place End Stops, End Plates and Partitions by Rule";

    fn run(p: PlacebyruleParams, cx: &mut Cx<'_>) -> Result<Outcome<PlacebyruleReply>, CmdError> {
        let doc = cx.doc;
        if p.strips.is_empty() {
            return Err(CmdError::input("Name the strips with `strips`."));
        }
        let pages = crate::reports::PageCx::of(doc);
        let (mut ops, mut out, mut lines, mut seen) = (Vec::new(), Vec::new(), Vec::new(), BTreeSet::new());
        for c in p.strips.into_iter().filter(|c| seen.insert(*c)) {
            let tag = crate::devices::tags::tag_words(doc, c);
            let strip = super::strip_of(doc, c).ok_or_else(|| CmdError::refused(format!("{tag} is not a terminal strip.")))?;
            let rule = Rule::of(doc, c);
            let has = strip.items.iter().any(|i| i.as_accessory().is_some_and(|a| a.by_rule));
            if !rule.is_set() && !has {
                return Err(CmdError::refused(format!(
                    "No rule is set for {tag}. Tick what a strip gets in Settings, Terminals and connectors, first."
                )));
            }
            let data = super::strip_model::strip_data(doc, c, &crate::reports::kept::ReportModels::default(), &pages);
            let after = due(rule, &data.rows, &data.acc.jumper_bars).placed(strip, cx.ids);
            let by_rule = |s: &TerminalStrip| -> BTreeMap<StripItemId, GapItem> {
                s.items.iter().filter_map(|i| Some((i.id, i.as_accessory().filter(|a| a.by_rule)?.item.clone()))).collect()
            };
            let (was, now) = (by_rule(strip), by_rule(&after));
            let placed = counted(now.iter().filter(|(id, _)| !was.contains_key(id)).map(|(_, i)| i.clone()));
            let removed = counted(was.iter().filter(|(id, _)| !now.contains_key(id)).map(|(_, i)| i.clone()));
            let words = |of: &BTreeMap<Acc, usize>| said(of).iter().map(Sentence::english).collect::<Vec<_>>().join(", ");
            lines.push(match (placed.is_empty(), removed.is_empty()) {
                (true, true) => format!("{tag} has all its rule asks for."),
                (false, true) => format!("Placed on {tag}: {}.", words(&placed)),
                (true, false) => format!("Taken off {tag}: {}.", words(&removed)),
                (false, false) => format!("Placed on {tag}: {}. Taken off: {}.", words(&placed), words(&removed)),
            });
            let keyed = |of: BTreeMap<Acc, usize>| of.into_iter().map(|(a, n)| (a.to_string(), n)).collect();
            out.push(Followed { strip: c, placed: keyed(placed), removed: keyed(removed) });
            ops.extend(super::commands::accessories::strip_op(doc, c, after));
        }
        let message = lines.join(" ");
        Ok(Outcome::edit_if_any(
            "Place end stops, end plates and partitions by rule",
            ops,
            PlacebyruleReply { strips: out, message: message.clone() },
        )
        .echo(Some(message)))
    }
}
