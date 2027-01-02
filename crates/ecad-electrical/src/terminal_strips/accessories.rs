//! Terminal strip accessories and jumper bars: end stops, end plates, partitions, strip labels and markers placed by
//! the user, jumper bars (jumpers) owned by the strip, and their part data. All of it is the strip's typed data
//! ([`ecad_model::objects::devices::TerminalStrip`]); this module reads and checks it. What they come to in a strip's plan, its
//! jumper bars, BOM rows and checks, is in [`super::strip_acc`].
//!
//! # Semantics
//! - Places ([`Spot`]) are read off the strip's list of items: the accessories before the first position, after a position
//!   up to the next one, and those that close the strip; a marker is on its position. At most [`MAX_ITEMS`] items a
//!   place. Nothing is placed by a rule.
//! - Part data: each [`StripPart`]'s part is the strip's over the project's ([`PartLine::over`]: each blank field takes
//!   the project's). A bar is the strip's `bar_length`, else the project's, else [`usual_bar`].
//!
//! This module excludes drawing (`jumper_bar_lines`) and commands (`ecad_engine::terminal_strips::commands`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::Positions;
use ecad_model::objects::devices::{GapItem, StripDefaults, StripItem, StripItemKind, StripPart, TerminalStrip};
use ecad_model::objects::parts::PartLine;
use ecad_model::{DeviceId, Document, IdAllocator, Op};

use crate::CmdError;
use crate::checks::Sentence;
use crate::terminal_strips::items;
use crate::terminal_strips::terminal_blocks as tt;

pub(crate) use crate::terminal_strips::commands::follow::follow_ops;
pub(crate) use crate::terminal_strips::strip_acc::strip_acc;
pub use crate::terminal_strips::strip_acc::{AccBom, JumperBarInfo, StripAcc};

/// Most items one place holds.
pub const MAX_ITEMS: usize = ecad_model::objects::devices::MAX_PLACE_ITEMS;
/// Most characters of one accessory in a list of them: `custom:`, a name, and the space around it.
const MAX_WORD: usize = ecad_model::objects::styles::MAX_NAME_CHARS + 16;
/// Most characters of a position label.
pub const MAX_LABEL_CHARS: usize = 16;
/// The jumper bar size when neither the strip nor the project sets one.
pub fn usual_bar(doc: &Document) -> usize {
    match ecad_model::registry::default_of(doc, &crate::defaults::unlisted::JUMPER_BAR) {
        ecad_model::registry::Value::Number(n) => n as usize,
        _ => 1,
    }
}

/// An accessory placed on a strip; written as its word (`end_stop`), or `custom:` and its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Acc {
    /// One in a gap.
    Gap(GapItem),
    /// One on a position.
    Marker,
}

const MARKER: &str = "marker";

impl std::fmt::Display for Acc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Acc::Gap(g) => g.fmt(f),
            Acc::Marker => f.write_str(MARKER),
        }
    }
}

impl serde::Serialize for Acc {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Acc {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        Acc::parse(&t).ok_or_else(|| serde::de::Error::custom(format!("\"{}\" is not an accessory", shown(&t))))
    }
}

impl schemars::JsonSchema for Acc {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Acc".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": format!("{GAP_WORDS} or marker"),
        })
    }
}

/// The words of what goes in a gap.
const GAP_WORDS: &str = "end_stop, end_plate, partition, strip_label, test_plug, shield_clamp, custom:<name>";

impl Acc {
    /// In words: `end stop`; one of one's own by its name.
    pub fn words(&self) -> Sentence {
        let words = match self {
            Acc::Gap(GapItem::Custom(n)) => return Sentence::subject(n.as_str()),
            Acc::Gap(GapItem::EndStop) => "end stop",
            Acc::Gap(GapItem::EndPlate) => "end plate",
            Acc::Gap(GapItem::Partition) => "partition",
            Acc::Gap(GapItem::StripLabel) => "strip label",
            Acc::Gap(GapItem::TestPlug) => "test plug",
            Acc::Gap(GapItem::ShieldClamp) => "shield clamp",
            Acc::Marker => "marker",
        };
        Sentence::new(words)
    }

    /// `n` of them: `1 end stop`, `2 end stops`; of one's own, `2 \u{d7} Cover`.
    pub(crate) fn counted(&self, n: usize) -> Sentence {
        let (one, many) = match self {
            Acc::Gap(GapItem::Custom(name)) => return Sentence::new("{n} \u{d7} {name}").with("n", n).with("name", name.as_str()),
            Acc::Gap(GapItem::EndStop) => ("1 end stop", "{n} end stops"),
            Acc::Gap(GapItem::EndPlate) => ("1 end plate", "{n} end plates"),
            Acc::Gap(GapItem::Partition) => ("1 partition", "{n} partitions"),
            Acc::Gap(GapItem::StripLabel) => ("1 strip label", "{n} strip labels"),
            Acc::Gap(GapItem::TestPlug) => ("1 test plug", "{n} test plugs"),
            Acc::Gap(GapItem::ShieldClamp) => ("1 shield clamp", "{n} shield clamps"),
            Acc::Marker => ("1 marker", "{n} markers"),
        };
        if n == 1 { Sentence::new(one) } else { Sentence::new(many).with("n", n) }
    }

    /// The BOM description when none is given.
    pub fn description(&self) -> Sentence {
        let words = match self {
            Acc::Gap(GapItem::Custom(_)) => return self.words(),
            Acc::Gap(GapItem::EndStop) => "End stop",
            Acc::Gap(GapItem::EndPlate) => "End plate",
            Acc::Gap(GapItem::Partition) => "Partition plate",
            Acc::Gap(GapItem::StripLabel) => "Strip label",
            Acc::Gap(GapItem::TestPlug) => "Test plug",
            Acc::Gap(GapItem::ShieldClamp) => "Shield clamp",
            Acc::Marker => "Marker",
        };
        Sentence::new(words)
    }

    /// The mark in a plan's Terminal cell (as text).
    pub fn mark(&self) -> &'static str {
        match self {
            Acc::Gap(GapItem::EndStop) => "\u{2016}",
            Acc::Gap(GapItem::EndPlate) => "\u{2502}",
            Acc::Gap(GapItem::Partition) => "\u{2501}",
            Acc::Gap(GapItem::StripLabel | GapItem::TestPlug | GapItem::ShieldClamp | GapItem::Custom(_)) => "\u{25a1}",
            Acc::Marker => "\u{25ad}",
        }
    }

    /// Read one accessory (its word in any case, spaces and `-` as `_`; `custom:` and a name).
    pub fn parse(word: &str) -> Option<Acc> {
        if word.trim().eq_ignore_ascii_case(MARKER) { Some(Acc::Marker) } else { GapItem::parse(word).map(Acc::Gap) }
    }

    /// The part it is bought as (`pe`: an end plate after a PE position).
    pub fn part(&self, pe: bool) -> StripPart {
        match self {
            Acc::Gap(g) => StripPart::of_gap(g, pe),
            Acc::Marker => StripPart::Marker,
        }
    }
}

/// A place of a strip: its start, its end, the gap after a position, or a position (its marker).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Spot {
    Start,
    End,
    After(String),
    On(String),
}

impl Spot {
    /// The `gap` value in JSON: `start`, `end` or the label.
    pub fn gap(&self) -> String {
        match self {
            Spot::Start => "start".into(),
            Spot::End => "end".into(),
            Spot::After(l) | Spot::On(l) => l.clone(),
        }
    }

    pub fn label(&self) -> Option<&str> {
        match self {
            Spot::After(l) | Spot::On(l) => Some(l),
            Spot::Start | Spot::End => None,
        }
    }

    pub fn is_on(&self) -> bool {
        matches!(self, Spot::On(_))
    }

    /// In words: `start`, `end`, `after 4`, `on 4`.
    pub fn words(&self) -> String {
        match self {
            Spot::Start => "start".into(),
            Spot::End => "end".into(),
            Spot::After(l) => format!("after {l}"),
            Spot::On(l) => format!("on {l}"),
        }
    }

    /// The accessories `strip`, whose positions are `order`, holds at this place (a marked position: one marker). A block
    /// that is no position (only a jumper bar names it) is no place: what follows it is after the position before it.
    pub fn items(&self, strip: &TerminalStrip, order: &[String]) -> Vec<Acc> {
        if let Spot::On(l) = self {
            return if strip.block(l).is_some_and(|b| b.marker) { vec![Acc::Marker] } else { Vec::new() };
        }
        self.held(strip, order).iter().filter_map(|i| strip.items.get(*i)?.as_accessory()).map(|a| Acc::Gap(a.item.clone())).collect()
    }

    /// Where in the list this gap's accessories are.
    fn held(&self, strip: &TerminalStrip, order: &[String]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut last: Option<&str> = None;
        for (i, item) in strip.items.iter().enumerate() {
            match &item.kind {
                StripItemKind::TerminalBlock(b) => last = order.iter().find(|o| **o == *b.label.as_str()).map(String::as_str).or(last),
                StripItemKind::Accessory(a) => {
                    let here = match self {
                        Spot::Start => !a.closes && last.is_none(),
                        Spot::End => a.closes,
                        Spot::After(l) => !a.closes && last == Some(l.as_str()),
                        Spot::On(_) => false,
                    };
                    if here {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// `strip`, whose positions are `order`, with `items` at this place (empty: none). An accessory that was there already
    /// keeps its identity; a new one takes its id from `ids`.
    ///
    /// # Errors
    /// A position the strip does not have.
    pub fn put(&self, strip: &mut TerminalStrip, order: &[String], items: &[Acc], ids: &mut IdAllocator) -> Result<(), CmdError> {
        if let Spot::On(l) = self {
            strip.block_mut(l).ok_or_else(|| label_refusal(l))?.marker = items.contains(&Acc::Marker);
            return Ok(());
        }
        let held = self.held(strip, order);
        let mut was: Vec<StripItem> = held.iter().filter_map(|i| strip.items.get(*i).cloned()).collect();
        let mut i = 0;
        strip.items.retain(|_| {
            i += 1;
            !held.contains(&(i - 1))
        });
        let at = match self {
            Spot::Start => 0,
            Spot::End => strip.items.len(),
            Spot::After(l) | Spot::On(l) => {
                strip.items.iter().position(|i| i.as_block().is_some_and(|b| b.label.as_str() == l)).ok_or_else(|| label_refusal(l))? + 1
            }
        };
        let closes = *self == Spot::End;
        let new: Vec<StripItem> = items
            .iter()
            .filter_map(|a| if let Acc::Gap(g) = a { Some(g) } else { None })
            .map(|g| match was.iter().position(|i| i.as_accessory().is_some_and(|a| a.item == *g)) {
                Some(k) => was.remove(k),
                None => StripItem::accessory(ids.fresh(), g.clone(), closes),
            })
            .collect();
        strip.items.splice(at..at, new);
        Ok(())
    }
}

fn shown(text: &str) -> String {
    let s: String = text.chars().take(24).collect();
    if text.chars().count() > 24 { format!("{s}\u{2026}") } else { s }
}

fn label_refusal(l: &str) -> CmdError {
    CmdError::refused(format!("\"{}\" is not a position label. A label has 1 to {MAX_LABEL_CHARS} characters, no spaces or commas.", shown(l)))
}

/// Check a position label used in an `at`.
///
/// # Errors
/// Empty, longer than [`MAX_LABEL_CHARS`], or with spaces, control characters or `,`.
pub fn check_label(l: &str) -> Result<(), CmdError> {
    if l.is_empty() || l.chars().count() > MAX_LABEL_CHARS || l.chars().any(|c| c.is_whitespace() || c.is_control() || c == ',') {
        return Err(label_refusal(l));
    }
    Ok(())
}

/// Read the items of a place (`on`: a position's, else a gap's).
///
/// # Errors
/// More than [`MAX_ITEMS`], or a word not allowed at that place, in words with the way forward.
pub fn parse_items(text: &str, on: bool) -> Result<Vec<Acc>, CmdError> {
    if text.chars().count() > MAX_ITEMS * MAX_WORD {
        return Err(CmdError::refused(format!("A place holds at most {MAX_ITEMS} accessories.")));
    }
    let mut out = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        if out.len() >= MAX_ITEMS {
            return Err(CmdError::refused(format!("A place holds at most {MAX_ITEMS} accessories.")));
        }
        let a = Acc::parse(w);
        match (a, on) {
            (Some(Acc::Marker), true) => out.push(Acc::Marker),
            (Some(Acc::Marker), false) => {
                return Err(CmdError::refused(format!("A marker goes on a position, not in a gap. Write one of {GAP_WORDS}.")));
            }
            (Some(a), true) => {
                return Err(CmdError::refused(format!(
                    "{} goes in a gap, not on a position. Only marker goes on a position.",
                    a.description().english()
                )));
            }
            (Some(a), false) => out.push(a),
            (None, false) => {
                return Err(CmdError::refused(format!("\"{}\" is not an accessory. Write one of {GAP_WORDS}.", shown(w))));
            }
            (None, true) => return Err(CmdError::refused(format!("\"{}\" is not an accessory. Only marker goes on a position.", shown(w)))),
        }
    }
    Ok(out)
}

/// Every position label of strip `c` in rail order: its drawn terminals and its spares.
pub fn positions(doc: &Document, c: DeviceId) -> Vec<String> {
    let drawn = tt::positions(doc, c);
    let mut labels: BTreeSet<String> = drawn.iter().map(|p| p.label.clone()).collect();
    if let Some((s, o)) = crate::terminal_strips::strip_of(doc, c).and_then(|s| Some((s, crate::terminal_strips::Offer::of_entries(doc, &s.offer)?)))
    {
        let listed = crate::terminal_strips::strip_model::listed(doc, s);
        let at: Vec<(&str, &'static tt::BlockType)> = drawn.iter().map(|p| (p.label.as_str(), p.ty)).collect();
        labels.extend(crate::terminal_strips::strip_model::spare_positions(&o, &at, &listed).into_iter().map(|(l, _)| l));
    }
    let rail = items::rail(doc, c);
    let mut out: Vec<String> = labels.into_iter().collect();
    out.sort_by_cached_key(|l| rail.key(l));
    out
}

/// A jumper bar's positions without the items written as `drop` (**Drop missing levels**); empty when nothing is
/// left.
pub(crate) fn drop_items(p: &Positions, drop: &[String]) -> Positions {
    Positions(p.0.iter().filter(|i| !drop.contains(&i.text())).cloned().collect())
}

/// The side of a terminal's break a jumper bar is on: clamp 1's, or that of clamp 2 and any after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarSide {
    Clamp1,
    Clamp2,
}

/// A strip part's line: the strip's over the project's, field by field ([`PartLine::over`]).
pub fn strip_part(strip: &TerminalStrip, defaults: &StripDefaults, p: &StripPart) -> PartLine {
    let own = strip.parts.get(p).cloned().unwrap_or_default();
    match defaults.parts.get(p) {
        Some(d) => own.over(d),
        None => own,
    }
}

/// The bar size strip `strip` of `doc` uses: its own, else the project's, else [`usual_bar`].
pub fn bar_of(doc: &Document, strip: &TerminalStrip, defaults: &StripDefaults) -> usize {
    strip.bar_length.or(defaults.bar_length).and_then(|n| usize::try_from(n).ok()).unwrap_or_else(|| usual_bar(doc))
}

/// The marker card size strip `strip` uses, when it or the project sets one.
pub fn marker_card_of(strip: &TerminalStrip, defaults: &StripDefaults) -> Option<usize> {
    strip.marker_card.or(defaults.marker_card).and_then(|n| usize::try_from(n).ok())
}

// ---------------------------------------------------------------- renumbering

/// The labels a renumber plan `ops` (`RemoveConnectionPoint` + `AddConnectionPoint` of one ID) changes, per
/// component: old label → new label.
pub fn relabels(ops: &[Op]) -> BTreeMap<DeviceId, BTreeMap<String, String>> {
    let mut removed: BTreeMap<ecad_model::ConnectionPointId, (DeviceId, Option<String>)> = BTreeMap::new();
    let mut maps: BTreeMap<DeviceId, BTreeMap<String, String>> = BTreeMap::new();
    for op in ops {
        match op {
            Op::RemoveConnectionPoint { id, connection_point } => {
                if let Some(c) = connection_point.device() {
                    removed.insert(*id, (c, connection_point.label.as_ref().map(ToString::to_string)));
                }
            }
            Op::AddConnectionPoint { id, connection_point } => {
                if let Some((c, Some(old))) = removed.get(id)
                    && Some(*c) == connection_point.device()
                    && let Some(new) = &connection_point.label
                    && old.as_str() != new.as_str()
                {
                    maps.entry(*c).or_default().insert(old.clone(), new.to_string());
                }
            }
            _ => {}
        }
    }
    maps
}
