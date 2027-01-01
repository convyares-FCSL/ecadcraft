//! Two terminal strips merged into one.
//!
//! # Semantics
//! - Every terminal of both stays, with what it holds: its part, rating, marker, numbering, level labels, the accessories
//!   after it and the jumper bars that join it. Those of the strip merged away come after the others, in their rail order;
//!   when the two have a label in common, their numbers go on from the highest number of the strip that stays.
//! - A strip buys one part per accessory and per terminal type. A part only one strip has is the merged strip's. Where the
//!   two differ, the strip that stays keeps its own; a terminal or jumper bar that moves keeps its part as one of its own,
//!   and an accessory that moves is bought as the others are, which the answer says.
//! - An accessory at the start of both strips, or closing both, is there once; so is a strip label.
//! - The positions offered are those of both; a strip that offers none counts the terminals it draws.
//!
//! This module excludes the parts of any other device and a strip's part lines (`parts`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::MAX_JUMPER_BAR;
use ecad_model::objects::devices::{GapItem, PositionLabel, StripItem, StripItemKind, StripPart, TerminalStrip};
use ecad_model::objects::parts::PartLine;
use ecad_model::{Device, DeviceId, DeviceType, Document, StripItemId};

use super::parts::{is_same, name, not_kept};
use crate::CmdError;
use crate::terminal_strips::parts::{self as slots, Owner, Slot};
use crate::terminal_strips::{MAX_POSITIONS, Offer, strip_of, terminal_blocks as tt};

/// A merge of strip `from` into strip `into`: what each label of `from` becomes.
pub(super) struct Join {
    from: DeviceId,
    into: DeviceId,
    labels: BTreeMap<String, String>,
}

/// Every label on strip `c`: its items' and its connection points'.
fn labels(doc: &Document, c: DeviceId, s: &TerminalStrip) -> BTreeSet<String> {
    let drawn = doc.connection_points_of(c).filter_map(|(_, x)| x.label.as_ref().map(ToString::to_string));
    s.blocks().map(|(_, b)| b.label.to_string()).chain(drawn).collect()
}

/// The merge of `from` into `into` when both are terminal strips.
pub(super) fn join(doc: &Document, from: DeviceId, into: DeviceId) -> Option<Join> {
    let (theirs, ours) = (labels(doc, from, strip_of(doc, from)?), labels(doc, into, strip_of(doc, into)?));
    let number = |l: &String| l.parse::<u32>().ok();
    let mut taken = ours.clone();
    let mut top = ours.iter().filter_map(number).max().unwrap_or(0);
    let clash = !ours.is_disjoint(&theirs);
    let mut map = BTreeMap::new();
    let (numbers, words): (Vec<&String>, Vec<&String>) = theirs.iter().partition(|l| number(l).is_some());
    let shift = if clash { top } else { 0 };
    for l in numbers {
        let n = number(l).unwrap_or(0).saturating_add(shift);
        top = top.max(n);
        taken.insert(n.to_string());
        map.insert(l.clone(), n.to_string());
    }
    // A label that is no number stays when it can.
    for l in words {
        let now = if taken.contains(l) {
            top = top.saturating_add(1);
            top.to_string()
        } else {
            l.clone()
        };
        taken.insert(now.clone());
        map.insert(l.clone(), now);
    }
    Some(Join { from, into, labels: map })
}

impl Join {
    /// What label `l` of the strip merged away becomes.
    pub(super) fn label(&self, l: &str) -> String {
        self.labels.get(l).cloned().unwrap_or_else(|| l.to_string())
    }

    /// The strip merged away with its part lines naming its terminals as they become.
    pub(super) fn renamed(&self, theirs: &Device) -> Device {
        let mut d = theirs.clone();
        for s in d.accessories.iter_mut().flat_map(|a| &mut a.applies_to) {
            if let Ok(now) = self.label(s.as_str()).parse() {
                *s = now;
            }
        }
        d
    }

    /// Gives `after`, the strip that stays, what is on the rail of the other and what it buys; what a person should know of
    /// it, in sentences. `from` and `who` are what the two are called.
    ///
    /// # Errors
    /// More positions or jumper bars together than a strip has.
    pub(super) fn take(&self, doc: &Document, after: &mut Device, from: &str, who: &str) -> Result<Vec<String>, CmdError> {
        let (Some(mut ours), Some(mut theirs)) = (after.device_type.as_strip().cloned(), strip_of(doc, self.from).cloned()) else {
            return Ok(Vec::new());
        };
        let mut said: Vec<String> = self.renumbered(&theirs, from).into_iter().collect();
        let offer = self.offer(doc, who, from)?;
        if theirs.numbering != ours.numbering {
            for i in &mut theirs.items {
                if let StripItemKind::TerminalBlock(b) = &mut i.kind {
                    b.numbering = b.numbering.or(Some(theirs.numbering));
                }
            }
        }
        said.extend(self.types(doc, after, &mut ours, &mut theirs, (from, who)));
        said.extend(self.accessory_parts(doc, &mut ours, &mut theirs, (from, who)));
        for (what, own, other) in
            [("positions per jumper bar", &mut ours.bar_length, theirs.bar_length), ("markers per card", &mut ours.marker_card, theirs.marker_card)]
        {
            match (*own, other) {
                (None, Some(n)) => *own = Some(n),
                (Some(a), Some(b)) if a != b => said.push(format!("Not kept from {from}: {b} {what}.")),
                _ => {}
            }
        }
        self.rail(&mut ours, theirs, who, from)?;
        ours.offer = offer;
        after.device_type = DeviceType::TerminalStrip(ours);
        Ok(said)
    }

    /// Which of its terminals have another number now, in words.
    fn renumbered(&self, theirs: &TerminalStrip, from: &str) -> Option<String> {
        let moved: Vec<(&str, String)> =
            theirs.blocks().map(|(_, b)| (b.label.as_str(), self.label(b.label.as_str()))).filter(|(was, now)| was != now).collect();
        let ((a, a_now), (b, b_now)) = (moved.first()?, moved.last()?);
        let last = if moved.len() > 1 { format!(", its {b} is {b_now}") } else { String::new() };
        Some(format!("{from}'s terminals are numbered on from the others: its {a} is now {a_now}{last}."))
    }

    /// The positions the two offer together; none when neither offers any.
    fn offer(&self, doc: &Document, who: &str, from: &str) -> Result<Vec<ecad_model::objects::devices::TypeCount>, CmdError> {
        let of = |c: DeviceId| strip_of(doc, c).and_then(|s| Offer::of_entries(&s.offer));
        let (ours, theirs) = (of(self.into), of(self.from));
        if ours.is_none() && theirs.is_none() {
            return Ok(Vec::new());
        }
        let counts = |c: DeviceId, offer: Option<Offer>| match offer {
            Some(o) => o.counts,
            None => {
                let mut n = [0; tt::TYPE_COUNT];
                for p in tt::positions(doc, c) {
                    if let Some(n) = n.get_mut(tt::index_of(p.ty)) {
                        *n += 1;
                    }
                }
                n
            }
        };
        let mut all = counts(self.into, ours);
        for (n, more) in all.iter_mut().zip(counts(self.from, theirs)) {
            *n = n.saturating_add(more);
        }
        let total = all.iter().fold(0u32, |a, n| a.saturating_add(*n));
        if total > MAX_POSITIONS {
            return Err(CmdError::refused(format!("{who} and {from} offer {total} positions together; a strip has at most {MAX_POSITIONS}.")));
        }
        Ok(tt::count_entries(&all))
    }

    /// The two strips' own lines for `slot`, and what each buys it as: ours, theirs.
    fn lines(&self, doc: &Document, slot: &Slot<'_>) -> ([PartLine; 2], [PartLine; 2]) {
        let c = [self.into, self.from];
        (c.map(|c| slots::own(doc, Owner::Strip(c), slot)), c.map(|c| slots::resolved(doc, c, slot)))
    }

    /// The parts of the terminal types.
    fn types(
        &self, doc: &Document, after: &mut Device, ours: &mut TerminalStrip, theirs: &mut TerminalStrip, (from, who): (&str, &str),
    ) -> Vec<String> {
        let mut said = Vec::new();
        for ty in tt::TYPES.iter() {
            let slot = Slot::Type(ty);
            let ([own, their_own], [bought, their_bought]) = self.lines(doc, &slot);
            let line = match shared(&bought, &their_bought, &own, &their_own) {
                Shared::Nothing => continue,
                Shared::One(line, lost) => {
                    said.extend(taken((&bought, &their_bought, lost), &slot.words(), from, who));
                    line
                }
                Shared::Two => {
                    let mut any = false;
                    for i in &mut theirs.items {
                        if let StripItemKind::TerminalBlock(b) = &mut i.kind
                            && b.terminal_type == tt::type_ref(ty)
                        {
                            any = true;
                            b.part = Some(Box::new(b.part.take().map_or_else(|| their_bought.clone(), |p| p.over(&their_bought))));
                        }
                    }
                    said.push(if any {
                        format!("Each {} of {from} keeps {}, now a part of its own.", slot.words(), name(&their_bought))
                    } else {
                        format!("Not kept from {from}: {} for a {}, which it has none of.", name(&their_bought), slot.words())
                    });
                    continue;
                }
            };
            if *ty == *tt::feedthrough() {
                after.main = (!line.is_blank()).then_some(line);
            } else {
                slots::put(ours, &slot, *line);
            }
        }
        said
    }

    /// The parts of the accessories and the jumper bars.
    fn accessory_parts(&self, doc: &Document, ours: &mut TerminalStrip, theirs: &mut TerminalStrip, (from, who): (&str, &str)) -> Vec<String> {
        let mut said = Vec::new();
        let mut parts: Vec<StripPart> = StripPart::BUILT_IN.into_iter().map(|(p, _)| p).collect();
        parts.extend(slots::own_kinds(ours).union(&slots::own_kinds(theirs)).cloned());
        for part in parts {
            let slot = Slot::Part(part.clone());
            let ([own, their_own], [bought, their_bought]) = self.lines(doc, &slot);
            match shared(&bought, &their_bought, &own, &their_own) {
                Shared::Nothing => {}
                Shared::One(line, lost) => {
                    said.extend(taken((&bought, &their_bought, lost), &slot.words(), from, who));
                    slots::put(ours, &slot, *line);
                }
                Shared::Two if part == StripPart::JumperBar => {
                    for j in theirs.jumper_bars.values_mut() {
                        j.part = Some(j.part.take().map_or_else(|| their_bought.clone(), |p| p.over(&their_bought)));
                    }
                    if !theirs.jumper_bars.is_empty() {
                        said.push(format!("Each jumper bar of {from} keeps {}, now a part of its own.", name(&their_bought)));
                    }
                }
                Shared::Two => said.push(format!(
                    "Not kept from {from}: {} for its {}, which {who} buys as {}.",
                    name(&their_bought),
                    slot.words(),
                    name(&bought)
                )),
            }
        }
        said
    }

    /// Puts the items and jumper bars of `theirs` on the rail of `ours`.
    fn rail(&self, ours: &mut TerminalStrip, theirs: TerminalStrip, who: &str, from: &str) -> Result<(), CmdError> {
        let has_block = ours.blocks().next().is_some();
        let first = ours.items.iter().position(|i| i.as_block().is_some()).unwrap_or(ours.items.len());
        let mut start: Vec<GapItem> =
            ours.items.iter().take(first).filter(|i| !i.closes()).filter_map(|i| Some(i.as_accessory()?.item.clone())).collect();
        let mut end: Vec<GapItem> = ours.items.iter().filter(|i| i.closes()).filter_map(|i| Some(i.as_accessory()?.item.clone())).collect();
        let mut labelled = ours.items.iter().any(|i| i.as_accessory().is_some_and(|a| a.item == GapItem::StripLabel));
        let mut ids: BTreeSet<StripItemId> = ours.items.iter().map(|i| i.id).collect();
        let mut now: BTreeMap<StripItemId, StripItemId> = BTreeMap::new();
        let (mut head, mut run, mut tail): (Vec<StripItem>, Vec<StripItem>, Vec<StripItem>) = Default::default();
        for mut i in theirs.items {
            if let Some(a) = i.as_accessory() {
                let both = if i.closes() { &mut end } else { &mut start };
                let at = both.iter().position(|x| *x == a.item).filter(|_| i.closes() || run.is_empty());
                if let Some(at) = at {
                    both.remove(at);
                    continue;
                }
                if a.item == GapItem::StripLabel && std::mem::replace(&mut labelled, true) {
                    continue;
                }
            }
            let mut id = i.id;
            while !ids.insert(id) {
                id = StripItemId(id.0.wrapping_add(1));
            }
            now.insert(i.id, id);
            i.id = id;
            if let StripItemKind::TerminalBlock(b) = &mut i.kind {
                b.label = PositionLabel::new(&self.label(b.label.as_str())).map_err(|e| CmdError::refused(e.to_string()))?;
                run.push(i);
            } else if i.closes() {
                tail.push(i);
            } else if run.is_empty() {
                head.push(i);
            } else {
                run.push(i);
            }
        }
        let closing = ours.items.iter().position(StripItem::closes).unwrap_or(ours.items.len());
        let last = ours.items.split_off(closing);
        ours.items.splice(if has_block { first..first } else { closing..closing }, head);
        ours.items.extend(run);
        ours.items.extend(last);
        ours.items.extend(tail);
        for (_, mut j) in theirs.jumper_bars {
            for e in &mut j.ends {
                e.item = now.get(&e.item).copied().unwrap_or(e.item);
            }
            let next = (1..=MAX_JUMPER_BAR).find(|n| !ours.jumper_bars.contains_key(n));
            let next = next.ok_or_else(|| CmdError::refused(format!("{who} and {from} have more than {MAX_JUMPER_BAR} jumper bars together.")))?;
            ours.jumper_bars.insert(next, j);
        }
        Ok(())
    }
}

/// What the one line of a slot becomes when two strips are one.
enum Shared {
    /// Neither says anything of its own the other does not.
    Nothing,
    /// One line for both, and what the other gave differently, in words.
    One(Box<PartLine>, Vec<String>),
    /// They are bought as two different parts.
    Two,
}

/// One slot of the two strips: what each buys it as, and each one's own line.
fn shared(bought: &PartLine, their_bought: &PartLine, own: &PartLine, their_own: &PartLine) -> Shared {
    if bought == their_bought || their_bought.is_blank() {
        return Shared::Nothing;
    }
    if bought.is_bought() && !their_bought.is_bought() {
        return Shared::Nothing;
    }
    if bought.is_bought() && !is_same(bought, their_bought) {
        return Shared::Two;
    }
    let line = own.over(their_own);
    Shared::One(Box::new(line), not_kept(bought, their_bought))
}

/// What to say of a slot that is one line for both: that the strip that stays takes a part it had none of, or what of the
/// other's is not kept.
fn taken((bought, their_bought, lost): (&PartLine, &PartLine, Vec<String>), slot: &str, from: &str, who: &str) -> Option<String> {
    if !bought.is_bought() && their_bought.is_bought() {
        return Some(format!("{who} had no part for its {slot} and takes {}.", name(their_bought)));
    }
    (!lost.is_empty()).then(|| format!("Not kept from {from} for the {slot}: {}.", lost.join(", ")))
}
