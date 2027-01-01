//! The merge of a terminal strip: item by item and jumper bar by jumper bar.
//!
//! # Semantics
//! - An item is merged by its id, a terminal block field by field. An item one side removed goes, whatever the other
//!   side changed on it (its symbol went with it), unless a jumper bar of the merge still joins it: then it stays,
//!   undrawn, as a block a bar joins does on a branch.
//! - The order on the rail is the side's that changed it; each side's new accessories go after the item they followed there,
//!   and the source's new terminal blocks to their place in label order.
//! - Two terminal blocks that end up with one label are one item: the target's, with what only the source's has.
//! - Two new jumper bars with one number are both kept, the source's with the next free number.
//!
//! This module excludes the strip's connection points, which merge as every device's do, and making the list agree with
//! the merged drawing: the pass every edit and merge ends with does that.

use std::collections::{BTreeMap, BTreeSet};

use crate::Word;
use crate::connectivity::jumper_bars::{BarEnd, JumperBar, MAX_JUMPER_BAR};
use crate::naming::id::StripItemId;
use crate::objects::devices::{BlockFunction, Fuse, StripItem, StripItemKind, TerminalBlock, TerminalStrip, TerminalTypeRef};
use crate::objects::parts::PartLine;

use super::conflicts::{field, merge_order};
use super::state::*;

/// What a terminal type is called in the project it is used in, else its number.
fn type_name(docs: [&crate::Document; 2], r: TerminalTypeRef) -> String {
    let named = |d: &&crate::Document| Some(d.terminal_type_record(r)?.name.as_ref()?.to_string());
    docs.iter().find_map(named).unwrap_or_else(|| r.to_string())
}

/// A strip's merge: the context, the device and its words.
struct Strip<'m, 'a, 'b> {
    ctx: &'m mut Ctx<'a, 'b>,
    obj: Obj,
    what: &'m str,
}

impl Strip<'_, '_, '_> {
    fn field<T: PartialEq + Clone>(&mut self, key: &str, words: &str, v: [&T; 3], show: &dyn Fn(&T) -> String) -> T {
        let [a, t, s] = v;
        field(self.ctx, self.obj, &format!("strip.{key}"), format!("{} \u{b7} {words}", self.what), a, t, s, show)
    }

    /// Terminal block `t` with what `s` changed since `a`.
    fn block(&mut self, id: StripItemId, a: &TerminalBlock, t: &TerminalBlock, s: &TerminalBlock) -> TerminalBlock {
        let (key, at) = (|f: &str| format!("item.{}.{f}", id.hex()), |f: &str| format!("position {} {f}", t.label));
        let mut levels = BTreeMap::new();
        for n in a.levels.keys().chain(t.levels.keys()).chain(s.levels.keys()).collect::<BTreeSet<_>>() {
            let of = [a, t, s].map(|b| b.levels.get(n).cloned());
            let v = self.field(&key(&format!("level.{n}")), &at(&format!("level {n} label")), [&of[0], &of[1], &of[2]], &|v| none(v.as_ref()));
            if let Some(v) = v {
                levels.insert(*n, v);
            }
        }
        let mut user = BTreeMap::new();
        for n in a.user.keys().chain(t.user.keys()).chain(s.user.keys()).copied().collect::<BTreeSet<_>>() {
            let of = [a, t, s].map(|b| b.user.get(&n).cloned());
            let v = self.field(&key(&format!("user.{}", n.word())), &at(&format!("user field {}", n.word())), [&of[0], &of[1], &of[2]], &|v| {
                none(v.as_ref())
            });
            user.extend(v.map(|v| (n, v)));
        }
        // The type and what it does change together.
        let kind = [a, t, s].map(|b| (b.terminal_type, unrated(&b.function)));
        let docs = [self.ctx.inp.target, self.ctx.inp.source];
        let (terminal_type, function) = self.field(&key("type"), &at("type"), [&kind[0], &kind[1], &kind[2]], &|(r, f)| {
            let does = match f {
                BlockFunction::FeedThrough => "feed-through",
                BlockFunction::ProtectiveEarth => "PE",
                BlockFunction::Disconnect => "disconnect",
                BlockFunction::Fuse(_) => "fuse",
            };
            format!("{does} ({})", type_name(docs, *r))
        });
        let function = if let BlockFunction::Fuse(_) = function {
            let fuse = [a, t, s].map(|b| b.fuse().cloned());
            let f = self.field(&key("fuse"), &at("rating"), [&fuse[0], &fuse[1], &fuse[2]], &|v| none(v.as_ref()));
            BlockFunction::Fuse(f.unwrap_or_default())
        } else {
            function
        };
        TerminalBlock {
            label: self.field(&key("label"), &at("label"), [&a.label, &t.label, &s.label], &ToString::to_string),
            terminal_type,
            function,
            marker: self.field(&key("marker"), &at("marker"), [&a.marker, &t.marker, &s.marker], &|m| if *m { "yes" } else { "no" }.into()),
            new_sheet: self
                .field(&key("new_sheet"), &at("new sheet"), [&a.new_sheet, &t.new_sheet, &s.new_sheet], &|m| if *m { "yes" } else { "no" }.into()),
            part: self.field(&key("part"), &at("part"), [&a.part, &t.part, &s.part], &|p| part_words(p.as_deref())),
            numbering: self.field(&key("numbering"), &at("numbering"), [&a.numbering, &t.numbering, &s.numbering], &|n| {
                none(n.map(|n| n.word().replace('_', " ")))
            }),
            levels,
            user,
        }
    }

    /// The item with id `id` as the merge has it; `None` when a side removed it.
    fn item(&mut self, id: StripItemId, a: Option<&StripItem>, t: Option<&StripItem>, s: Option<&StripItem>) -> Option<StripItem> {
        let (Some(t), Some(s)) = (t, s) else { return if a.is_some() { None } else { t.or(s).cloned() } };
        let a = a.unwrap_or(t);
        if let (Some(a), Some(t), Some(s)) = (a.as_block(), t.as_block(), s.as_block()) {
            return Some(StripItem::block(id, self.block(id, a, t, s)));
        }
        Some(self.field(&format!("item.{}", id.hex()), "accessory", [a, t, s], &|i| match &i.kind {
            StripItemKind::TerminalBlock(b) => format!("position {}", b.label),
            StripItemKind::Accessory(x) => x.item.words(),
        }))
    }

    /// The jumper bars, by number, their ends naming the items as each side has them.
    fn bars(&mut self, a: &TerminalStrip, t: &TerminalStrip, s: &TerminalStrip) -> BTreeMap<u32, JumperBar> {
        let mut out = BTreeMap::new();
        let mut later: Vec<JumperBar> = Vec::new();
        let sides = [a, t, s];
        // A bar as text, by the side that has its items.
        let text = |ends: &Vec<BarEnd>| {
            sides.iter().map(|x| x.positions_of(&JumperBar::of(ends.clone()))).max_by_key(|p| p.0.len()).map(|p| p.text()).unwrap_or_default()
        };
        for n in sides.iter().flat_map(|x| x.jumper_bars.keys()).copied().collect::<BTreeSet<u32>>() {
            let [ja, jt, js] = sides.map(|x| x.jumper_bars.get(&n));
            let bar = match (ja, jt, js) {
                (Some(ja), Some(jt), Some(js)) => Some(JumperBar {
                    ends: self.field(&format!("bar.{n}"), &format!("jumper bar {n}"), [&ja.ends, &jt.ends, &js.ends], &text),
                    part: self.field(&format!("bar.{n}.part"), &format!("jumper bar {n} part"), [&ja.part, &jt.part, &js.part], &|p| {
                        part_words(p.as_ref())
                    }),
                    shown: self.field(&format!("bar.{n}.shown"), &format!("jumper bar {n} drawn"), [&ja.shown, &jt.shown, &js.shown], &|x| {
                        if *x { "yes" } else { "no" }.into()
                    }),
                }),
                (None, Some(jt), Some(js)) => {
                    if jt != js {
                        later.push(js.clone());
                    }
                    Some(jt.clone())
                }
                _ => {
                    let v = [ja, jt, js].map(|j| j.cloned());
                    self.field(&format!("bar.{n}.removed"), &format!("jumper bar {n}"), [&v[0], &v[1], &v[2]], &|j| {
                        j.as_ref().map_or_else(|| "removed".into(), |j| text(&j.ends))
                    })
                }
            };
            out.extend(bar.map(|b| (n, b)));
        }
        for bar in later {
            let next = out.keys().max().map_or(1, |n| n + 1);
            // The last number is taken only on a strip with 999 bars: then the first free one.
            let n = if next <= MAX_JUMPER_BAR { Some(next) } else { (1..=MAX_JUMPER_BAR).find(|n| !out.contains_key(n)) };
            out.extend(n.map(|n| (n, bar)));
        }
        out
    }
}

/// A value as a conflict shows it: unset is `(none)`.
fn none<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "(none)".into(), |v| v.to_string())
}

/// A part as a conflict shows it: its part number, else its description.
fn part_words(p: Option<&PartLine>) -> String {
    none(p.map(|p| {
        p.manufacturer_part_no()
            .map(str::to_string)
            .or_else(|| p.description.as_ref().map(ToString::to_string))
            .unwrap_or_else(|| "a part with no number".into())
    }))
}

/// `f` with a fuse's rating left out.
fn unrated(f: &BlockFunction) -> BlockFunction {
    match f {
        BlockFunction::Fuse(_) => BlockFunction::Fuse(Fuse::default()),
        BlockFunction::FeedThrough | BlockFunction::ProtectiveEarth | BlockFunction::Disconnect => f.clone(),
    }
}

/// The merge of strip `obj`, named `what`: `a` the ancestor's, `t` the target's and `s` the source's.
pub(super) fn merge_strip(ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: &TerminalStrip, t: &TerminalStrip, s: &TerminalStrip) -> TerminalStrip {
    let mut m = Strip { ctx, obj, what };
    let of = |x: &TerminalStrip| -> BTreeMap<StripItemId, StripItem> { x.items.iter().map(|i| (i.id, i.clone())).collect() };
    let (ia, it, is) = (of(a), of(t), of(s));
    let mut jumper_bars = m.bars(a, t, s);
    let mut items: BTreeMap<StripItemId, StripItem> = BTreeMap::new();
    for id in ia.keys().chain(it.keys()).chain(is.keys()).cloned().collect::<BTreeSet<_>>() {
        items.extend(m.item(id, ia.get(&id), it.get(&id), is.get(&id)).map(|i| (id, i)));
    }
    for id in jumper_bars.values().flat_map(|j| &j.ends).map(|e| e.item) {
        if !items.contains_key(&id)
            && let Some(i) = it.get(&id).or(is.get(&id)).or(ia.get(&id))
        {
            items.insert(id, i.clone());
        }
    }
    let one = one_block_a_label(&mut items, &it);
    for j in jumper_bars.values_mut() {
        let mut seen = BTreeSet::new();
        for e in &mut j.ends {
            e.item = one.get(&e.item).copied().unwrap_or(e.item);
        }
        j.ends.retain(|e| items.contains_key(&e.item) && seen.insert(*e));
    }
    jumper_bars.retain(|_, j| !j.ends.is_empty());
    let ids = |x: &TerminalStrip| x.items.iter().map(|i| i.id).collect::<Vec<_>>();
    let id = format!("{}/strip.order", obj.hex());
    let mut order = merge_order(m.ctx, &id, &format!("{what} \u{b7} order on the rail"), &ids(a), &ids(t), &ids(s), &|i| items.contains_key(&i));
    // An item kept for a bar that neither side has any more.
    let rest: Vec<StripItemId> = items.keys().filter(|i| !order.contains(i)).copied().collect();
    order.extend(rest);
    let mut list: Vec<StripItem> = order.iter().filter_map(|i| items.remove(i)).collect();
    // What closes the strip is last on both sides, so in the merge.
    list.sort_by_key(StripItem::closes);
    let added = is.keys().filter(|i| !it.contains_key(i) && !ia.contains_key(i)).copied().collect();
    let words = |v: Option<u32>| none(v);
    let mut parts = BTreeMap::new();
    for k in a.parts.keys().chain(t.parts.keys()).chain(s.parts.keys()).cloned().collect::<BTreeSet<_>>() {
        let v = [a, t, s].map(|x| x.parts.get(&k).cloned());
        let name = k.words();
        let v: Option<PartLine> = m.field(&format!("part.{k}"), &format!("{name} part"), [&v[0], &v[1], &v[2]], &|p| part_words(p.as_ref()));
        parts.extend(v.map(|v| (k, v)));
    }
    let mut out = TerminalStrip {
        items: list,
        numbering: m.field("numbering", "numbering", [&a.numbering, &t.numbering, &s.numbering], &|n| n.word().replace('_', " ")),
        jumper_bars,
        bar_length: m.field("bar_length", "jumper bar length", [&a.bar_length, &t.bar_length, &s.bar_length], &|v| words(*v)),
        marker_card: m.field("marker_card", "markers per card", [&a.marker_card, &t.marker_card, &s.marker_card], &|v| words(*v)),
        parts,
        terminal_parts: m.field("terminal_parts", "terminal parts", [&a.terminal_parts, &t.terminal_parts, &s.terminal_parts], &|v| {
            v.iter().map(|p| part_words(Some(&p.part))).collect::<Vec<_>>().join("; ")
        }),
        offer: m.field("offer", "terminals offered", [&a.offer, &t.offer, &s.offer], &|v| {
            v.iter().map(|c| c.count).fold(0u32, u32::saturating_add).to_string()
        }),
    };
    out.place_by_label(&added);
    out
}

/// Make terminal blocks with one label one item: the target's (`target` has it), else the first, with what only the
/// other has. Which item each dropped one is now.
fn one_block_a_label(items: &mut BTreeMap<StripItemId, StripItem>, target: &BTreeMap<StripItemId, StripItem>) -> BTreeMap<StripItemId, StripItemId> {
    let mut by_label: BTreeMap<String, Vec<StripItemId>> = BTreeMap::new();
    for i in items.values() {
        if let Some(b) = i.as_block() {
            by_label.entry(b.label.to_string()).or_default().push(i.id);
        }
    }
    let mut now = BTreeMap::new();
    for mut ids in by_label.into_values().filter(|v| v.len() > 1) {
        ids.sort_by_key(|i| (!target.contains_key(i), *i));
        let mut ids = ids.into_iter();
        let Some(kept) = ids.next() else { continue };
        for gone in ids {
            let Some(other) = items.remove(&gone) else { continue };
            if let (Some(StripItemKind::TerminalBlock(b)), Some(o)) = (items.get_mut(&kept).map(|i| &mut i.kind), other.as_block()) {
                b.take(o);
            }
            now.insert(gone, kept);
        }
    }
    now
}
