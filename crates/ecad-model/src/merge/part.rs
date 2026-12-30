//! The merge of what is bought: a device's main part and its accessories, and a cable's part.
//!
//! # Semantics
//! - A part merges field by field. Values that mean something only together are one question where both sides changed
//!   them: the supplier with its part number, the quantity with its unit.
//! - A supplier, a pack or a web address belongs to the part it was typed for. Where one side chose another part and the
//!   other changed such a value of the old one, or each side chose its own, the whole part is one question: mixed, the two
//!   would order a part that neither side chose.
//! - Accessories have no ids. One is the same on two sides when it is equal on both, else when it has the same part
//!   number (or supplier part number, or description), else, where the same number of them is left on both sides, by its
//!   place in the list. The merge keeps, adds and removes them one by one; one removed on a side and changed on the
//!   other is a question.
//!
//! This module excludes a terminal strip's own parts, which are its items' (`strips`).

use std::collections::{BTreeMap, VecDeque};

use super::fields::{Fields, Merge3, Shown};
use crate::objects::parts::{Accessory, BEHAVIOUR, CONTACTS, PartField, PartLine};
use crate::{Document, Word};
use PartField as P;

/// A device's main part (`with`).
pub(crate) fn main_part(
    f: &mut Fields<'_, '_, '_>, a: &Option<Box<PartLine>>, t: &Option<Box<PartLine>>, s: &Option<Box<PartLine>>,
) -> Option<Box<PartLine>> {
    optional(f, "main.", [a, t, s])
}

/// A cable's part (`with`).
pub(crate) fn cable_part(
    f: &mut Fields<'_, '_, '_>, a: &Option<Box<PartLine>>, t: &Option<Box<PartLine>>, s: &Option<Box<PartLine>>,
) -> Option<Box<PartLine>> {
    optional(f, "part.", [a, t, s])
}

/// A part that may not be chosen yet: none is one with every field blank.
fn optional(f: &mut Fields<'_, '_, '_>, prefix: &str, sides: [&Option<Box<PartLine>>; 3]) -> Option<Box<PartLine>> {
    let blank = PartLine::default();
    let [a, t, s] = sides.map(|p| p.as_deref().unwrap_or(&blank));
    let line = f.nested(prefix, a, t, s);
    (!line.is_blank() || sides.iter().all(|p| p.is_some())).then(|| Box::new(line))
}

/// Whether `t` and `s` cannot both hold: they differ, and it is not one filling in what the other left blank.
fn clash<T: PartialEq>(a: &Option<T>, t: &Option<T>, s: &Option<T>) -> bool {
    t != s && (a.is_some() || (t.is_some() && s.is_some()))
}

/// Whether mixing the sides' changes would describe a part neither chose (module docs).
fn apart(a: &PartLine, t: &PartLine, s: &PartLine) -> bool {
    fn named(p: &PartLine) -> impl PartialEq + '_ {
        (&p.manufacturer, &p.manufacturer_part_no)
    }
    fn belongs(p: &PartLine) -> impl PartialEq + '_ {
        (
            &p.supplier,
            &p.supplier_part_no,
            &p.description,
            &p.datasheet,
            &p.link,
            &p.pack_size,
            &p.stock_length,
            &p.contacts,
            &p.wire_sizes,
            &p.behaviour,
        )
    }
    let clashes =
        clash(&a.manufacturer, &t.manufacturer, &s.manufacturer) || clash(&a.manufacturer_part_no, &t.manufacturer_part_no, &s.manufacturer_part_no);
    let one = |chose: &PartLine, other: &PartLine| named(other) == named(a) && (belongs(other) != belongs(a) || (chose.is_blank() && other != a));
    match (named(t) != named(a), named(s) != named(a)) {
        (true, true) => clashes,
        (true, false) => clashes && one(t, s),
        (false, true) => clashes && one(s, t),
        (false, false) => false,
    }
}

/// Every field a part has a value in, with its name: `Manufacturer Generic, Qty 2`.
fn in_full(p: &PartLine, _: &[&Document]) -> String {
    let field = |f: &PartField| p.text(f.word()).map(|v| format!("{} {v}", f.name()));
    let contacts = p.text("contacts").map(|v| format!("{CONTACTS} {v}"));
    let does = p.text("behaviour").map(|v| format!("{BEHAVIOUR} {v}"));
    let said: Vec<String> = <PartField as Word>::ALL.iter().filter_map(field).chain(contacts).chain(does).collect();
    if said.is_empty() { "(none)".into() } else { said.join(", ") }
}

/// Two fields that mean something together: each on its own, or, where the two sides' changes clash, one value under the
/// first's key and name.
fn together<A: PartialEq + Clone + Shown, B: PartialEq + Clone + Shown>(
    f: &mut Fields<'_, '_, '_>, fields: [PartField; 2], [a, t, s]: [(&Option<A>, &Option<B>); 3], clash: bool,
) -> (Option<A>, Option<B>) {
    let [first, second] = fields;
    if t != a && s != a && t != s && clash {
        let own = |(x, y): (&Option<A>, &Option<B>)| (x.clone(), y.clone());
        return f.value(first.word(), first.name(), &own(a), &own(t), &own(s), |(x, y), docs| {
            let both: Vec<String> = [x.as_ref().map(|x| x.shown(docs)), y.as_ref().map(|y| y.shown(docs))].into_iter().flatten().collect();
            if both.is_empty() { "(none)".into() } else { both.join(" ") }
        });
    }
    (own(f, first, a.0, t.0, s.0), own(f, second, a.1, t.1, s.1))
}

/// One field merged as one value, under its own key and name.
fn own<T: PartialEq + Clone + Shown>(f: &mut Fields<'_, '_, '_>, field: PartField, a: &T, t: &T, s: &T) -> T {
    f.value(field.word(), field.name(), a, t, s, Shown::shown)
}

impl Merge3 for PartLine {
    fn merge3(f: &mut Fields<'_, '_, '_>, a: &Self, t: &Self, s: &Self) -> Self {
        if apart(a, t, s) {
            return f.value("line", "part", a, t, s, in_full);
        }
        let clashes = clash(&a.supplier, &t.supplier, &s.supplier) || clash(&a.supplier_part_no, &t.supplier_part_no, &s.supplier_part_no);
        let order = [a, t, s].map(|p| (&p.supplier, &p.supplier_part_no));
        let (supplier, supplier_part_no) = together(f, [P::Supplier, P::SupplierPartNo], order, clashes);
        let (qty, unit) = together(f, [P::Qty, P::Unit], [a, t, s].map(|p| (&p.qty, &p.unit)), true);
        PartLine {
            manufacturer: own(f, P::Manufacturer, &a.manufacturer, &t.manufacturer, &s.manufacturer),
            manufacturer_part_no: own(f, P::ManufacturerPartNo, &a.manufacturer_part_no, &t.manufacturer_part_no, &s.manufacturer_part_no),
            supplier,
            supplier_part_no,
            description: own(f, P::Description, &a.description, &t.description, &s.description),
            datasheet: own(f, P::Datasheet, &a.datasheet, &t.datasheet, &s.datasheet),
            link: own(f, P::Link, &a.link, &t.link, &s.link),
            qty,
            unit,
            pack_size: own(f, P::PackSize, &a.pack_size, &t.pack_size, &s.pack_size),
            on_bom: own(f, P::OnBom, &a.on_bom, &t.on_bom, &s.on_bom),
            stock_length: own(f, P::StockLength, &a.stock_length, &t.stock_length, &s.stock_length),
            wire_sizes: own(f, P::WireSizes, &a.wire_sizes, &t.wire_sizes, &s.wire_sizes),
            behaviour: f.value("behaviour", BEHAVIOUR, &a.behaviour, &t.behaviour, &s.behaviour, Shown::shown),
            contacts: f.value("contacts", CONTACTS, &a.contacts, &t.contacts, &s.contacts, Shown::shown),
        }
    }
}

/// An accessory in a few words: `2 × Generic AUX-1`.
fn accessory_words(a: &Accessory) -> String {
    let p = &a.line;
    let name: Vec<String> = [P::Manufacturer, P::ManufacturerPartNo, P::Description].into_iter().filter_map(|f| p.text(f.word())).collect();
    let qty = p.qty.map(|q| format!("{q} \u{d7} ")).unwrap_or_default();
    format!("{qty}{}", name.join(" "))
}

/// For each of `a`, which of `x` it is (module docs); `by_place` pairs what is left by its place.
fn matched(a: &[Accessory], x: &[Accessory], by_place: bool) -> Vec<Option<usize>> {
    let equal = |v: &Accessory| Some(format!("{v:?}"));
    let named = |v: &Accessory| {
        let of = |f: PartField| v.line.text(f.word()).map(|t| format!("{} {t}", f.word()));
        of(P::ManufacturerPartNo).or_else(|| of(P::SupplierPartNo)).or_else(|| of(P::Description))
    };
    let mut out = vec![None; a.len()];
    let mut taken = vec![false; x.len()];
    for key in [&equal as &dyn Fn(&Accessory) -> Option<String>, &named] {
        let mut free: BTreeMap<String, VecDeque<usize>> = BTreeMap::new();
        for (i, v) in x.iter().enumerate().filter(|(i, _)| taken.get(*i) == Some(&false)) {
            if let Some(k) = key(v) {
                free.entry(k).or_default().push_back(i);
            }
        }
        for (v, at) in a.iter().zip(&mut out).filter(|(_, at)| at.is_none()) {
            *at = key(v).and_then(|k| free.get_mut(&k)?.pop_front());
            if let Some(taken) = at.and_then(|i| taken.get_mut(i)) {
                *taken = true;
            }
        }
    }
    let left: Vec<usize> = taken.iter().enumerate().filter(|(_, t)| !**t).map(|(i, _)| i).collect();
    if by_place && left.len() == out.iter().filter(|i| i.is_none()).count() {
        for (at, i) in out.iter_mut().filter(|i| i.is_none()).zip(left) {
            *at = Some(i);
        }
    }
    out
}

/// One accessory as each side has it, by its place in that side's list.
#[derive(Clone, Copy, Default)]
struct Places {
    a: Option<usize>,
    t: Option<usize>,
    s: Option<usize>,
}

/// Those of `x` that none of `known` is, in order, with their places in `x`.
fn added(x: &[Accessory], known: &[Option<usize>]) -> (Vec<usize>, Vec<Accessory>) {
    let known: std::collections::BTreeSet<usize> = known.iter().flatten().copied().collect();
    x.iter().enumerate().filter(|(i, _)| !known.contains(i)).map(|(i, v)| (i, v.clone())).unzip()
}

/// A device's accessories (`with`): each on its own, then their order.
pub(crate) fn accessories(f: &mut Fields<'_, '_, '_>, a: &[Accessory], t: &[Accessory], s: &[Accessory]) -> Vec<Accessory> {
    if t == s {
        return t.to_vec();
    }
    let (in_t, in_s) = (matched(a, t, true), matched(a, s, true));
    let mut all: Vec<Places> = in_t.iter().zip(&in_s).enumerate().map(|(i, (t, s))| Places { a: Some(i), t: *t, s: *s }).collect();
    let ((at_t, new_t), (at_s, new_s)) = (added(t, &in_t), added(s, &in_s));
    let both = matched(&new_t, &new_s, false);
    all.extend(at_t.iter().zip(&both).map(|(i, s)| Places { a: None, t: Some(*i), s: s.and_then(|s| at_s.get(s).copied()) }));
    let (rest, _) = added(&new_s, &both);
    all.extend(rest.iter().filter_map(|i| at_s.get(*i)).map(|i| Places { s: Some(*i), ..Places::default() }));

    let mut held: BTreeMap<usize, Accessory> = BTreeMap::new();
    for (n, at) in all.iter().enumerate() {
        let of = |x: &[Accessory], i: Option<usize>| i.and_then(|i| x.get(i)).cloned();
        let [x, y, z] = [of(a, at.a), of(t, at.t), of(s, at.s)];
        let merged = if let (Some(y), Some(z)) = (&y, &z) {
            // One each side added starts from a blank one, so what only one of them says is kept.
            let x = x.unwrap_or_else(|| Accessory::of(PartLine::default()));
            Some(f.named(&format!("accessories.{n}."), &format!("accessory {}", accessory_words(if x == *y { z } else { y })), &x, y, z))
        } else {
            f.value(&format!("accessories.{n}"), "accessory", &x, &y, &z, |v, _| v.as_ref().map_or_else(|| "(none)".into(), accessory_words))
        };
        held.extend(merged.map(|v| (n, v)));
    }

    let order = |of: fn(&Places) -> Option<usize>| {
        let mut l: Vec<(usize, usize)> = all.iter().enumerate().filter_map(|(n, p)| of(p).map(|i| (i, n))).collect();
        l.sort_unstable();
        l.into_iter().map(|(_, n)| n).collect::<Vec<usize>>()
    };
    let (oa, ot, os) = (order(|p| p.a), order(|p| p.t), order(|p| p.s));
    let (id, what) = (format!("{}/accessories.order", f.obj().hex()), format!("{} \u{b7} order of its accessories", f.what()));
    // A comparison lists what differs: an accessory in another place is the same one.
    let os = if f.ctx().comparing { ot.clone() } else { os };
    let order = super::conflicts::merge_order(f.ctx(), &id, &what, &oa, &ot, &os, &|n| held.contains_key(&n));
    order.into_iter().filter_map(|n| held.remove(&n)).collect()
}
