//! Finding conflicts: per object and per property, the three-way pick.

use crate::objects::bom::BomOrders;
use crate::objects::checks::{CheckSwitches, Ignored};
use std::collections::{BTreeMap, BTreeSet};

use crate::naming::id::{DeviceId, LibraryId};
use crate::naming::tag::{self};
use crate::objects::library::{LayerCopy, Library, RowCells, RowKey, StandIn};
use crate::objects::panel::{PanelItem, PanelPlacement};
use crate::objects::styles::{StyleCatalogues, StyleLayer, StyleRecord, StyleRef};
use crate::{ConnectionPoint, Core, CoreId, CorePosition, Device, Document, Form, Item, Properties, Representation, Subject};

use super::fields::{Fields, Merge3, Shown};
use super::state::*;

/// Merge property maps: per key.
pub(super) fn merge_props(
    ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: &Properties, t: &Properties, s: &Properties, keep: &dyn Fn(&str) -> bool,
) -> Properties {
    let mut out = t.clone();
    let keys: BTreeSet<&String> = a.keys().chain(t.keys()).chain(s.keys()).collect();
    for k in keys {
        if !keep(k) {
            continue;
        }
        let v = match ctx.pick(a.get(k), t.get(k), s.get(k)) {
            Some(v) => v,
            None => {
                let c = Conflict {
                    id: format!("{}/prop.{k}", obj.hex()),
                    kind: ConflictKind::Value,
                    drop_unconnects: false,
                    object: obj,
                    what: format!("{what} · {}", key_words(k)),
                    // A value naming a component shows its tag.
                    target: shown(t.get(k).map(|v| value_words(&[ctx.inp.target, ctx.inp.source, ctx.inp.ancestor], v)).as_ref()),
                    source: shown(s.get(k).map(|v| value_words(&[ctx.inp.source, ctx.inp.target, ctx.inp.ancestor], v)).as_ref()),
                    choices: vec![Choice::Target, Choice::Source, Choice::Value(String::new())],
                    chosen: None,
                };
                match ctx.ask(c) {
                    Some(Choice::Source) => s.get(k).cloned(),
                    Some(Choice::Value(x)) => match (ctx.inp.edit_rule)(obj, k, &x) {
                        Ok(v) => Some(v),
                        Err(e) => {
                            ctx.problems.push(format!("{what} · {}: {e}", key_words(k)));
                            t.get(k).cloned()
                        }
                    },
                    _ => t.get(k).cloned(),
                }
            }
        };
        match v {
            Some(v) => out.insert(k.clone(), v),
            None => out.remove(k),
        };
    }
    out
}

/// Merge one field as a whole value.
#[allow(clippy::too_many_arguments)]
/// A tag slot as shown in a conflict: the tag as drawn, or `(none)`.
pub(super) fn tag_text(v: &tag::TagSlot) -> String {
    v.shown().unwrap_or_else(|| "(none)".into())
}

/// A location or function as shown in a conflict: its full designation, with `(proposed)` when it was.
pub(super) fn place_text<I: Copy>(v: &crate::document::book::Place<I>, text: impl Fn(I) -> String) -> String {
    match v {
        crate::document::book::Place::Unset => "(none)".to_string(),
        crate::document::book::Place::Manual(i) => text(*i),
        crate::document::book::Place::Proposed(i) => format!("{} (proposed)", text(*i)),
    }
}

/// The full designation of location `l`, from whichever state holds it.
pub(super) fn location_text(docs: &[&Document], l: crate::naming::id::LocationId) -> String {
    docs.iter().find_map(|d| crate::document::project::designation(&d.project.locations, l)).unwrap_or_else(|| "?".into())
}

/// The full designation of function `f`, from whichever state holds it.
pub(super) fn function_text(docs: &[&Document], f: crate::naming::id::FunctionId) -> String {
    docs.iter().find_map(|d| crate::document::project::designation(&d.project.functions, f)).unwrap_or_else(|| "?".into())
}

pub(super) fn field<T: PartialEq + Clone>(
    ctx: &mut Ctx<'_, '_>, obj: Obj, name: &str, what: String, a: &T, t: &T, s: &T, show: &dyn Fn(&T) -> String,
) -> T {
    match ctx.pick(Some(a), Some(t), Some(s)) {
        Some(Some(v)) => v,
        _ => ask_value(ctx, obj, name, what, t, s, show),
    }
}

/// Asks which of two values stays: the target's until it is answered.
fn ask_value<T: Clone>(ctx: &mut Ctx<'_, '_>, obj: Obj, name: &str, what: String, t: &T, s: &T, show: &dyn Fn(&T) -> String) -> T {
    let c = Conflict {
        id: format!("{}/{name}", obj.hex()),
        kind: ConflictKind::Value,
        drop_unconnects: false,
        object: obj,
        what,
        target: show(t),
        source: show(s),
        choices: vec![Choice::Target, Choice::Source],
        chosen: None,
    };
    match ctx.ask(c) {
        Some(Choice::Source) => s.clone(),
        _ => t.clone(),
    }
}

/// A value as shown in a conflict: `words` of it, or `(none)`.
fn opt_text<T>(v: &Option<T>, words: impl Fn(&T) -> String) -> String {
    v.as_ref().map_or_else(|| "(none)".into(), words)
}

/// Merge the project settings: each diversity group, each type letter's words and each potential's row on its own (a
/// row in all three versions field by field), the rest as one value.
fn merge_settings(
    ctx: &mut Ctx<'_, '_>, obj: Obj, a: &crate::ProjectSettings, t: &crate::ProjectSettings, s: &crate::ProjectSettings,
) -> crate::ProjectSettings {
    let rest = |x: &crate::ProjectSettings| {
        let mut x = x.clone();
        x.power = crate::objects::power::PowerSettings::default();
        x.wiring.potentials = Vec::new();
        x.fields = crate::objects::fields::FieldRules::new();
        x.checks = crate::objects::checks::CheckSwitches::new();
        x.letter_words = crate::naming::prefix::LetterWords::new();
        x
    };
    let mut out = field(ctx, obj, "settings", "Project settings · changed on both".into(), &rest(a), &rest(t), &rest(s), &|_| "its settings".into());
    // The names in order: the target's, then the source's, then the ancestor's.
    fn names<'x>(all: impl Iterator<Item = &'x str>) -> Vec<String> {
        let mut seen = BTreeSet::new();
        all.filter(|n| seen.insert(n.to_lowercase())).map(str::to_string).collect()
    }
    let sides = [t, s, a];
    for name in names(sides.iter().flat_map(|x| x.power.groups.iter().map(|g| g.name.as_str()))) {
        let get = |x: &crate::ProjectSettings| x.power.groups.iter().find(|g| g.name.as_str().eq_ignore_ascii_case(&name)).cloned();
        let what = format!("Project settings · diversity group {name}");
        let v = field(ctx, obj, &format!("power.group.{name}"), what, &get(a), &get(t), &get(s), &|g| {
            opt_text(g, |g| format!("{} on at once", g.on.shown()))
        });
        out.power.groups.extend(v);
    }
    // The potentials by id (a renamed row is the same row; two branches adding the same new potential made the same
    // id), the target's first, then the source's, then the ancestor's.
    let mut seen = BTreeSet::new();
    let ids: Vec<crate::naming::id::PotentialId> =
        sides.iter().flat_map(|x| x.wiring.potentials.iter().map(|p| p.id)).filter(|id| seen.insert(*id)).collect();
    for pid in ids {
        let get = |x: &crate::ProjectSettings| x.wiring.potentials.iter().find(|p| p.id == pid).cloned();
        let name = [t, s, a].iter().find_map(|x| get(x).map(|p| p.name.as_str().to_string())).unwrap_or_default();
        let id = |f: &str| format!("potential.{}.{f}", pid.hex());
        let v = match (get(a), get(t), get(s)) {
            (Some(a), Some(t), Some(s)) => {
                let what = format!("Project settings · potential {name}");
                Some(Merge3::merge3(&mut Fields::new(ctx, obj, &what, format!("potential.{}.", pid.hex())), &a, &t, &s))
            }
            (a, t, s) => {
                field(ctx, obj, &id("row"), format!("Project settings · potential {name}"), &a, &t, &s, &|x| opt_text(x, |_| "its row".into()))
            }
        };
        out.wiring.potentials.extend(v);
    }
    out.fields = merge_field_rules(ctx, obj, "Project settings", &a.fields, &t.fields, &s.fields);
    out.checks = merge_switches(ctx, obj, "Project settings", [&a.checks, &t.checks, &s.checks]);
    for letter in sides.iter().flat_map(|x| x.letter_words.keys()).collect::<BTreeSet<_>>() {
        let get = |x: &crate::ProjectSettings| x.letter_words.get(letter).cloned();
        let what = format!("Project settings · type letter {letter}");
        let v = field(ctx, obj, &format!("letter_words.{letter}"), what, &get(a), &get(t), &get(s), &|w| opt_text(w, ToString::to_string));
        out.letter_words.extend(v.map(|w| (letter.clone(), w)));
    }
    out
}

/// Merge one level's field rules: each field's rule on its own.
fn merge_field_rules(
    ctx: &mut Ctx<'_, '_>, obj: Obj, level: &str, a: &crate::objects::fields::FieldRules, t: &crate::objects::fields::FieldRules,
    s: &crate::objects::fields::FieldRules,
) -> crate::objects::fields::FieldRules {
    let mut out = crate::objects::fields::FieldRules::new();
    let ids: BTreeSet<crate::objects::fields::FieldId> = a.keys().chain(t.keys()).chain(s.keys()).copied().collect();
    for f in ids {
        let get = |x: &crate::objects::fields::FieldRules| x.get(&f).cloned();
        let what = format!("{level} · field {}", f.word());
        let v = field(ctx, obj, &format!("{}.field.{}", level.to_lowercase().replace(' ', "_"), f.word()), what, &get(a), &get(t), &get(s), &|r| {
            opt_text(r, |r| {
                let req = r.required.map(|b| if b { "required" } else { "not required" });
                let name = r.name.as_ref().map(|n| format!("shown as {n}"));
                let kind = r.kind.as_ref().map(|k| match k {
                    crate::UserFieldKind::Text => "text".to_string(),
                    crate::UserFieldKind::Number => "a number".to_string(),
                    crate::UserFieldKind::List(all) => format!("one of {}", all.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")),
                });
                let prints = r.prints.map(|p| if p { "prints" } else { "does not print" }.to_string());
                [req.map(str::to_string), name, kind, prints].into_iter().flatten().collect::<Vec<_>>().join(", ")
            })
        });
        if let Some(v) = v {
            out.insert(f, v);
        }
    }
    out
}

/// Merge one level's check switches (`[ancestor, target, source]`): each check's on its own.
fn merge_switches(ctx: &mut Ctx<'_, '_>, obj: Obj, level: &str, sides: [&CheckSwitches; 3]) -> CheckSwitches {
    let mut out = CheckSwitches::new();
    for check in sides.iter().flat_map(|x| x.keys()).copied().collect::<BTreeSet<_>>() {
        let [a, t, s] = sides.map(|x| x.get(&check).copied());
        let what = format!("{level} · check {}", check.words());
        let id = format!("{}.check.{}", level.to_lowercase().replace(' ', "_"), check.name());
        let v = field(ctx, obj, &id, what, &a, &t, &s, &|x| opt_text(x, |on| if *on { "on" } else { "off" }.into()));
        out.extend(v.map(|on| (check, on)));
    }
    out
}

/// Merge the ignored findings (`[ancestor, target, source]`), each on its own: the side that changed it, the target
/// when both did (a reason typed twice is no conflict worth a question).
fn merge_ignored([a, t, s]: [&Ignored; 3]) -> Ignored {
    let all: BTreeSet<_> = [a, t, s].iter().flat_map(|x| x.keys()).collect();
    all.into_iter().filter_map(|f| if t.get(f) == a.get(f) { s.get(f) } else { t.get(f) }.map(|i| (f.clone(), i.clone()))).collect()
}

/// Merge the BOM orders (`[ancestor, target, source]`), each row's on its own.
fn merge_orders(ctx: &mut Ctx<'_, '_>, obj: Obj, sides: [&BomOrders; 3]) -> BomOrders {
    let mut out = BomOrders::new();
    for row in sides.iter().flat_map(|x| x.keys()).collect::<BTreeSet<_>>() {
        let [a, t, s] = sides.map(|x| x.get(row).cloned());
        // The whole row names the conflict, so an answer finds it again.
        let id = format!("bom_order.{row:?}");
        let what = format!("BOM \u{b7} Order qty of {}", row.part.words());
        let v = field(ctx, obj, &id, what, &a, &t, &s, &|x| opt_text(x, |o| o.text(row.part.metres())));
        out.extend(v.map(|o| (row.clone(), o)));
    }
    out
}

/// Merge the groups of the parts list and the places in it (`[ancestor, target, source]`), each on its own. Names and orders
/// are a matter of taste, so where both sides changed one the target's stands and nothing is asked. A place in a group that is
/// gone after the merge waits again.
fn merge_item_order(m: &mut Document, sides: [&Document; 3]) {
    fn each<K: Ord + Clone, V: PartialEq + Clone>([a, t, s]: [&BTreeMap<K, V>; 3]) -> BTreeMap<K, V> {
        let all: BTreeSet<&K> = [a, t, s].iter().flat_map(|x| x.keys()).collect();
        all.into_iter().filter_map(|k| if t.get(k) == a.get(k) { s.get(k) } else { t.get(k) }.map(|v| (k.clone(), v.clone()))).collect()
    }
    m.bom_groups = each(sides.map(|d| &d.bom_groups));
    m.bom_places = each(sides.map(|d| &d.bom_places));
    let groups = &m.bom_groups;
    m.bom_places.retain(|_, p| p.group.is_none_or(|g| groups.contains_key(&g)));
}

/// What 3D last said of one object, when it needs no question: at most one side was updated from 3D, or both to the same.
fn settled<T: PartialEq + Clone>(a: &T, t: &T, s: &T) -> Option<T> {
    if t == s || s == a { Some(t.clone()) } else { (t == a).then(|| s.clone()) }
}

/// Merge an enclosure: its size and parts as one value, what 3D last said of it as another, its heat conditions and user
/// fields field by field.
fn merge_enclosure(
    ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: &crate::objects::panel::Enclosure, t: &crate::objects::panel::Enclosure,
    s: &crate::objects::panel::Enclosure,
) -> crate::objects::panel::Enclosure {
    use crate::objects::power::EnclosureHeat;
    let layout =
        |x: &crate::objects::panel::Enclosure| crate::objects::panel::Enclosure { heat: None, user: UserFields::new(), in_3d: None, ..x.clone() };
    let mut out = field(ctx, obj, "enclosure", format!("{what} · size and parts"), &layout(a), &layout(t), &layout(s), &|x| {
        format!("{} × {} × {}", x.size.width, x.size.height, x.size.depth)
    });
    out.user = merge_user(ctx, obj, what, &a.user, &t.user, &s.user);
    // One value: a drawing's fingerprint and the sizes, views and names it gave belong together.
    out.in_3d = field(ctx, obj, "in_3d", format!("{what} · the last update from 3D"), &a.in_3d, &t.in_3d, &s.in_3d, &|x| opt_text(x, |d| d.words()));
    if a.heat.is_none() && t.heat.is_none() && s.heat.is_none() {
        return out;
    }
    let (ha, ht, hs) = (a.heat.clone().unwrap_or_default(), t.heat.clone().unwrap_or_default(), s.heat.clone().unwrap_or_default());
    let heat = EnclosureHeat::merge3(&mut Fields::new(ctx, obj, what, "heat."), &ha, &ht, &hs);
    out.heat = (heat != EnclosureHeat::default() || t.heat.is_some()).then_some(heat);
    out
}

/// Merge an object's user fields, each number on its own.
pub(super) fn merge_user(ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: &UserFields, t: &UserFields, s: &UserFields) -> UserFields {
    let keys: BTreeSet<_> = a.keys().chain(t.keys()).chain(s.keys()).copied().collect();
    let mut out = UserFields::new();
    for k in keys {
        let v = field(
            ctx,
            obj,
            &format!("user.{}", crate::Word::word(k)),
            format!("{what} · user field {}", crate::Word::word(k)),
            &a.get(&k).cloned(),
            &t.get(&k).cloned(),
            &s.get(&k).cloned(),
            &|v| opt_text(v, |x| x.to_string()),
        );
        if let Some(v) = v {
            out.insert(k, v);
        }
    }
    out
}

/// An object's user fields.
pub(super) use crate::objects::user::UserValues as UserFields;

/// Merge a device's type: a PLC node's and slot's fields one by one, and a terminal strip's items and jumper bars
/// (`strips`), when all three keep the same group (a node is shown by its tag); otherwise the type whole, as one question that
/// names the values that differ. A comparison lists each value of a type by itself (`device_types`).
pub(super) fn merge_device_type(
    ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, docs: &[&Document], a: &crate::DeviceType, t: &crate::DeviceType, s: &crate::DeviceType,
) -> crate::DeviceType {
    use crate::DeviceType as T;
    let words = |v: &dyn Fn() -> Option<String>| v().unwrap_or_else(|| "(none)".into());
    match (a, t, s) {
        (T::PlcSlot(a), T::PlcSlot(t), T::PlcSlot(s)) => {
            let node_name = |r: &Option<DeviceId>| r.map_or_else(|| "no node".into(), |r| name_of(docs, Obj::Device(r)));
            T::PlcSlot(crate::objects::plc::PlcSlot {
                node: field(ctx, obj, "plc.node", format!("{what} · node"), &a.node, &t.node, &s.node, &node_name),
                slot_number: field(ctx, obj, "plc.slot_number", format!("{what} · slot"), &a.slot_number, &t.slot_number, &s.slot_number, &|x| {
                    words(&|| x.map(|n| n.to_string()))
                }),
                plc_type: field(ctx, obj, "plc.type", format!("{what} · PLC type"), &a.plc_type, &t.plc_type, &s.plc_type, &|x| {
                    x.word().replace('_', " ")
                }),
                groups: field(ctx, obj, "plc.channels", format!("{what} · channels"), &a.groups, &t.groups, &s.groups, &|x| {
                    x.iter().map(|g| format!("{} × {}", g.count, g.signal.label())).collect::<Vec<_>>().join(", ")
                }),
                attributes: field(ctx, obj, "plc.attributes", format!("{what} · attributes"), &a.attributes, &t.attributes, &s.attributes, &|x| {
                    format!("{x:?}")
                }),
                address: field(ctx, obj, "plc.addr", format!("{what} · pinned address"), &a.address, &t.address, &s.address, &|x| {
                    starts_words(&x.start)
                }),
                supply: field(ctx, obj, "plc.supply", format!("{what} · supply"), &a.supply, &t.supply, &s.supply, &|x| {
                    words(&|| x.map(|v| v.to_string()))
                }),
                backplane_capacity: field(
                    ctx,
                    obj,
                    "plc.backplane_capacity",
                    format!("{what} · backplane capacity"),
                    &a.backplane_capacity,
                    &t.backplane_capacity,
                    &s.backplane_capacity,
                    &|x| words(&|| x.map(|v| v.to_string())),
                ),
                power: field(ctx, obj, "plc.power", format!("{what} · power"), &a.power, &t.power, &s.power, &|x| {
                    words(&|| x.map(|v| v.to_string()))
                }),
                backplane_current_drawn: field(
                    ctx,
                    obj,
                    "plc.backplane_current_drawn",
                    format!("{what} · backplane current drawn"),
                    &a.backplane_current_drawn,
                    &t.backplane_current_drawn,
                    &s.backplane_current_drawn,
                    &|x| words(&|| x.map(|v| v.to_string())),
                ),
                first_channel: field(
                    ctx,
                    obj,
                    "plc.channel.first",
                    format!("{what} · first channel"),
                    &a.first_channel,
                    &t.first_channel,
                    &s.first_channel,
                    &|x| words(&|| x.map(|v| crate::Word::word(v).to_string())),
                ),
                pins: field(ctx, obj, "plc.pins", format!("{what} · pin layout"), &a.pins, &t.pins, &s.pins, &|x| {
                    words(&|| x.map(|v| crate::Word::word(v).to_string()))
                }),
                channel_bytes: field(
                    ctx,
                    obj,
                    "plc.channel_bytes",
                    format!("{what} · bytes a channel"),
                    &a.channel_bytes,
                    &t.channel_bytes,
                    &s.channel_bytes,
                    &|x| words(&|| x.map(|n| n.to_string())),
                ),
                address_style: field(
                    ctx,
                    obj,
                    "plc.slot.address.style",
                    format!("{what} · address style"),
                    &a.address_style,
                    &t.address_style,
                    &s.address_style,
                    &|x| words(&|| x.map(|v| crate::Word::word(v).to_string())),
                ),
                terminals: field(ctx, obj, "plc.terminals", format!("{what} · terminals"), &a.terminals, &t.terminals, &s.terminals, &|x| {
                    words(&|| x.as_ref().map(|v| v.terminals().iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")))
                }),
            })
        }
        (T::PlcNode(a), T::PlcNode(t), T::PlcNode(s)) => T::PlcNode(crate::objects::plc::PlcNode {
            cpu: field(ctx, obj, "plc.cpu", format!("{what} · CPU"), &a.cpu, &t.cpu, &s.cpu, &|x| {
                words(&|| x.map(|d| name_of(docs, Obj::Device(d))))
            }),
            address_style: field(
                ctx,
                obj,
                "plc.address.style",
                format!("{what} · address style"),
                &a.address_style,
                &t.address_style,
                &s.address_style,
                &|x| words(&|| x.map(|v| crate::Word::word(v).to_string())),
            ),
            slots: field(ctx, obj, "plc.slots", format!("{what} · slots"), &a.slots, &t.slots, &s.slots, &|x| words(&|| x.map(|n| n.to_string()))),
            first_slot: field(ctx, obj, "plc.slot.first", format!("{what} · first slot"), &a.first_slot, &t.first_slot, &s.first_slot, &|x| {
                words(&|| x.map(|v| crate::Word::word(v).to_string()))
            }),
            start: field(ctx, obj, "plc.address.start", format!("{what} · first input and output byte"), &a.start, &t.start, &s.start, &starts_words),
        }),
        (T::TerminalStrip(a), T::TerminalStrip(t), T::TerminalStrip(s)) => T::TerminalStrip(super::strips::merge_strip(ctx, obj, what, a, t, s)),
        (_, t, s) if ctx.comparing && t.group() == s.group() => {
            super::device_types::compare(ctx, obj, what, t, s);
            t.clone()
        }
        _ => match ctx.pick(Some(a), Some(t), Some(s)) {
            Some(Some(v)) => v,
            _ => {
                let asked = super::device_types::apart(t, s);
                let shown = |v: &T| if v == t { asked.target.clone() } else { asked.source.clone() };
                ask_value(ctx, obj, "device_type", format!("{what} · {}", asked.names), t, s, &shown)
            }
        },
    }
}

/// `4 / (none)`: a first input and output byte in words.
fn starts_words(x: &crate::objects::plc::IoStart) -> String {
    let word = |n: Option<u32>| n.map_or_else(|| "(none)".to_string(), |n| n.to_string());
    format!("{} / {}", word(x.input), word(x.output))
}

/// Merge one object: whole when it resolves, else by `fields` when both sides kept it, else a
/// removed conflict.
pub(super) fn object<T: PartialEq + Clone>(
    ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: Option<&T>, t: Option<&T>, s: Option<&T>, fields: impl FnOnce(&mut Ctx<'_, '_>, &T, &T, &T) -> T,
) -> Option<T> {
    if let Some(v) = ctx.pick(a, t, s) {
        return v;
    }
    match (t, s) {
        (Some(tv), Some(sv)) => Some(fields(ctx, a.unwrap_or(tv), tv, sv)),
        (None, Some(sv)) => {
            let c = Conflict {
                id: format!("{}/removed", obj.hex()),
                kind: ConflictKind::Removed,
                drop_unconnects: false,
                object: obj,
                what: format!("{what} · removed on {}; changed on {}", ctx.t(), ctx.s()),
                target: "removed".into(),
                source: "changed".into(),
                choices: vec![Choice::Target, Choice::Source],
                chosen: None,
            };
            match ctx.ask(c) {
                Some(Choice::Source) => Some(sv.clone()),
                _ => None,
            }
        }
        (Some(tv), None) => {
            let c = Conflict {
                id: format!("{}/removed", obj.hex()),
                kind: ConflictKind::Removed,
                drop_unconnects: false,
                object: obj,
                what: format!("{what} · changed on {}; removed on {}", ctx.t(), ctx.s()),
                target: "changed".into(),
                source: "removed".into(),
                choices: vec![Choice::Target, Choice::Source],
                chosen: None,
            };
            match ctx.ask(c) {
                Some(Choice::Source) => None,
                _ => Some(tv.clone()),
            }
        }
        (None, None) => None,
    }
}

/// A device's text fields as a bag keyed by their `setprop` keys, for the list of what changed.
pub(super) fn text_bag(d: &Device) -> Properties {
    crate::TextField::ALL.into_iter().filter_map(|f| d.text(f).map(|v| (f.key().to_string(), v.to_string()))).collect()
}

/// Merge every object of the scope into `m` (a copy of the target).
pub(super) fn merge_objects(ctx: &mut Ctx<'_, '_>, m: &mut Document, objects: &[Obj]) {
    let (a, t, s) = (ctx.inp.ancestor, ctx.inp.target, ctx.inp.source);
    let docs = [t, s, a];
    for &obj in objects {
        let what = name_of(&docs, obj);
        match obj {
            Obj::Device(id) => {
                let v = object(ctx, obj, &what, a.devices.get(&id), t.devices.get(&id), s.devices.get(&id), |ctx, a, t, s| {
                    let d = Device::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s);
                    // Each side's contacts fit one list; together they may not.
                    if let Err(why) = d.part_contacts() {
                        ctx.problems.push(format!("{what}: {why}. Take accessories off on one branch first."));
                    }
                    d
                });
                set(&mut m.devices, id, v);
            }
            Obj::Wire(id) => {
                let v = object(ctx, obj, &what, a.wires.get(&id), t.wires.get(&id), s.wires.get(&id), |ctx, a, t, s| {
                    Merge3::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s)
                });
                set(&mut m.wires, id, v);
            }
            Obj::Cable(id) => {
                let v = object(ctx, obj, &what, a.cables.get(&id), t.cables.get(&id), s.cables.get(&id), |ctx, a, t, s| {
                    Merge3::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s)
                });
                set(&mut m.cables, id, v);
            }
            Obj::Aid(id) => {
                let v = object(ctx, obj, &what, a.aids.get(&id), t.aids.get(&id), s.aids.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "aid", format!("{what} · changed on both"), a, t, s, &|x| format!("{x:?}"))
                });
                set(&mut m.aids, id, v);
            }
            Obj::LoosePart(id) => {
                let v = object(ctx, obj, &what, a.loose_parts.get(&id), t.loose_parts.get(&id), s.loose_parts.get(&id), |ctx, a, t, s| {
                    let bare =
                        |x: &crate::objects::loose_part::LoosePart| crate::objects::loose_part::LoosePart { user: UserFields::new(), ..x.clone() };
                    let mut out =
                        field(ctx, obj, "loose_part", format!("{what} · changed on both"), &bare(a), &bare(t), &bare(s), &|x| format!("{x:?}"));
                    out.user = merge_user(ctx, obj, &what, &a.user, &t.user, &s.user);
                    out
                });
                set(&mut m.loose_parts, id, v);
            }
            Obj::Enclosure(id) => {
                let v = object(ctx, obj, &what, a.enclosures.get(&id), t.enclosures.get(&id), s.enclosures.get(&id), |ctx, a, t, s| {
                    merge_enclosure(ctx, obj, &what, a, t, s)
                });
                set(&mut m.enclosures, id, v);
            }
            Obj::PanelItem(id) => {
                let v = object(ctx, obj, &what, a.panel_items.get(&id), t.panel_items.get(&id), s.panel_items.get(&id), |ctx, a, t, s| {
                    // Moved on one side and updated from 3D on the other: both are kept.
                    let in_3d = settled(&a.in_3d, &t.in_3d, &s.in_3d);
                    let with = |x: &PanelItem| PanelItem { in_3d: in_3d.clone().unwrap_or_else(|| x.in_3d.clone()), ..x.clone() };
                    let show = |x: &PanelItem| {
                        let own = format!("{:?}", PanelItem { in_3d: None, ..x.clone() });
                        x.in_3d.as_ref().map_or(own.clone(), |d| format!("{own}; in 3D {}", d.words()))
                    };
                    field(ctx, obj, "panel_item", format!("{what} · changed on both"), &with(a), &with(t), &with(s), &show)
                });
                set(&mut m.panel_items, id, v);
            }
            Obj::Underlay(id) => {
                let v = object(ctx, obj, &what, a.underlays.get(&id), t.underlays.get(&id), s.underlays.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "underlay", format!("{what} · changed on both"), a, t, s, &|x| format!("{x:?}"))
                });
                set(&mut m.underlays, id, v);
            }
            Obj::Attachment(id) => {
                let v = object(ctx, obj, &what, a.attachments.get(&id), t.attachments.get(&id), s.attachments.get(&id), |ctx, _, t, s| {
                    super::rules::one_of_two(ctx, id, t, s)
                });
                set(&mut m.attachments, id, v);
            }
            Obj::Image(id) => {
                let v = object(ctx, obj, &what, a.images.get(&id), t.images.get(&id), s.images.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "image", format!("{what} · changed on both"), a, t, s, &|x| format!("{x:?}"))
                });
                set(&mut m.images, id, v);
            }
            Obj::PlacedImage(id) => {
                let v = object(ctx, obj, &what, a.placed_images.get(&id), t.placed_images.get(&id), s.placed_images.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "placed_image", format!("{what} · changed on both"), a, t, s, &|x| format!("{x:?}"))
                });
                set(&mut m.placed_images, id, v);
            }
            Obj::Route(id) => {
                let v = object(ctx, obj, &what, a.routes.get(&id), t.routes.get(&id), s.routes.get(&id), |ctx, a, t, s| {
                    Merge3::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s)
                });
                set(&mut m.routes, id, v);
            }
            Obj::Page(id) => {
                let v = object(ctx, obj, &what, a.pages.get(&id), t.pages.get(&id), s.pages.get(&id), |ctx, a, t, s| {
                    Merge3::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s)
                });
                set(&mut m.pages, id, v);
            }
            Obj::Folder(id) => {
                let v = object(ctx, obj, &what, a.folders.get(&id), t.folders.get(&id), s.folders.get(&id), |ctx, a, t, s| {
                    Merge3::merge3(&mut Fields::new(ctx, obj, &what, ""), a, t, s)
                });
                set(&mut m.folders, id, v);
            }
            Obj::Representation(id) => {
                let added = !a.representations.contains_key(&id);
                let v =
                    object(ctx, obj, &what, a.representations.get(&id), t.representations.get(&id), s.representations.get(&id), |ctx, a, t, s| {
                        let show = |r: &Representation| {
                            let on = format!("on {}", name_of(&docs, Obj::Page(r.page)).to_lowercase());
                            r.form.footprint().map_or(on.clone(), |p| format!("{on}, {}", p.words()))
                        };
                        let what = format!("{what} · placed differently on both");
                        // A device each side placed: neither place is the earlier one.
                        if added {
                            return ask_value(ctx, obj, "placement", what, t, s, &show);
                        }
                        // The cores a slash shows are never a question: both sides' changes combine. Nor is a device moved
                        // on one side and updated from 3D on the other.
                        let with = |r: &Representation| match merge_shown(a, t, s).or_else(|| with_in_3d(r, a, t, s)) {
                            Some(form) => Representation { form, ..r.clone() },
                            None => r.clone(),
                        };
                        field(ctx, obj, "placement", what, &with(a), &with(t), &with(s), &show)
                    });
                set(&mut m.representations, id, v);
            }
            Obj::Item(id) => {
                let v = object(ctx, obj, &what, a.items.get(&id), t.items.get(&id), s.items.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "item", format!("{what} · changed on both"), a, t, s, &|_: &Item| "its drawing".into())
                });
                set(&mut m.items, id, v);
            }
            Obj::ConnectionPoint(id) => {
                let v = object(
                    ctx,
                    obj,
                    &what,
                    a.connection_points.get(&id),
                    t.connection_points.get(&id),
                    s.connection_points.get(&id),
                    |ctx, a, t, s| {
                        let show = |x: &ConnectionPoint| {
                            let name = x
                                .label
                                .as_ref()
                                .map(ToString::to_string)
                                .or_else(|| x.key.as_ref().map(ToString::to_string))
                                .unwrap_or_else(|| "(no label)".into());
                            let heading = x.heading.as_ref().map(|h| h.as_str());
                            let seat = x.seat.map(|s| format!("{} row {} place {}", crate::Word::word(s.edge()), s.row(), s.place()));
                            let said: Vec<&str> = x
                                .role
                                .map(crate::Word::word)
                                .into_iter()
                                .chain(x.not_used.then_some("not used"))
                                .chain(heading)
                                .chain(seat.as_deref())
                                .collect();
                            if said.is_empty() { name } else { format!("{name} ({})", said.join(", ")) }
                        };
                        field(ctx, obj, "record", format!("{what} · changed on both"), a, t, s, &show)
                    },
                );
                set(&mut m.connection_points, id, v);
            }
            Obj::Layer(id) => {
                let v = object(ctx, obj, &what, a.layers.get(&id), t.layers.get(&id), s.layers.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "layer", format!("{what} · changed on both"), a, t, s, &|l| format!("\"{}\"", l.name))
                });
                set(&mut m.layers, id, v);
            }
            Obj::Definition(id) => {
                let v = object(ctx, obj, &what, a.definitions.get(&id), t.definitions.get(&id), s.definitions.get(&id), |ctx, a, t, s| {
                    field(ctx, obj, "definition", format!("{what} · changed on both"), a, t, s, &|d| format!("\"{}\"", d.name))
                });
                set(&mut m.definitions, id, v);
            }
            Obj::Project => {
                m.display = merge_props(ctx, obj, "Project", &a.display, &t.display, &s.display, ctx.inp.keep_project_key);
                let clash = revision_clash(ctx, obj);
                m.project = merge_project(ctx, obj, &a.project, &t.project, &s.project, clash);
                m.device_links =
                    field(ctx, obj, "device_links", "Project · device links".into(), &a.device_links, &t.device_links, &s.device_links, &|x| {
                        format!("{} device links", x.len())
                    });
                m.ignored = merge_ignored([&a.ignored, &t.ignored, &s.ignored]);
                m.bom_orders = merge_orders(ctx, obj, [&a.bom_orders, &t.bom_orders, &s.bom_orders]);
                merge_item_order(m, [a, t, s]);
                m.output_sets = super::output_set::merge(ctx, obj, [&a.output_sets, &t.output_sets, &s.output_sets]);
                m.reports = super::report::merge(ctx, obj, [&a.reports, &t.reports, &s.reports]);
                m.settings = merge_settings(ctx, obj, &a.settings, &t.settings, &s.settings);
                merge_standard(ctx, m, obj);
            }
        }
    }
}

/// The revisions both sides issued since the ancestor under one name: the same rev with a
/// different `at`. Asked as one conflict that names them, never picked; `Some(true)` when the
/// answer takes the source's revision rows, `Some(false)` for the target's, `None` when there is
/// no clash. Version names are branch-local history and never come across a merge, so two
/// branches may each have a version of one name; a revision is project data and does.
pub(super) fn revision_clash(ctx: &mut Ctx<'_, '_>, obj: Obj) -> Option<bool> {
    let (a, t, s) = (ctx.inp.ancestor, ctx.inp.target, ctx.inp.source);
    let new =
        |d: &Document, k: &crate::PointName| matches!(k, crate::PointName::Revision(_)) && d.versions.contains_key(k) && !a.versions.contains_key(k);
    let clashes: Vec<crate::Rev> =
        t.versions.iter().filter(|(k, at)| new(t, k) && new(s, k) && s.versions.get(*k) != Some(*at)).filter_map(|(k, _)| k.rev()).collect();
    if clashes.is_empty() {
        return None;
    }
    let scheme = &t.project.rev_scheme;
    let names = clashes.iter().map(|r| scheme.show(*r)).collect::<Vec<_>>().join(", ");
    let of = |d: &Document| {
        let at: Vec<String> = clashes.iter().filter_map(|r| d.versions.get(&crate::PointName::Revision(*r))).map(|n| format!("step {n}")).collect();
        format!("issued at {}", at.join(", "))
    };
    let c = Conflict {
        id: format!("{}/revision.issued", obj.hex()),
        kind: ConflictKind::Value,
        drop_unconnects: false,
        object: obj,
        what: format!("Revision {names} · issued on both branches"),
        target: of(t),
        source: of(s),
        choices: vec![Choice::Target, Choice::Source],
        chosen: None,
    };
    Some(matches!(ctx.ask(c), Some(Choice::Source)))
}

/// The project's own data: each tree merges entry by entry and field by field (an entry's tag, parent or
/// description in one language changed on both sides differently is a conflict), the defaults field by field, the revision rows whole.
pub(super) fn merge_project(
    ctx: &mut Ctx<'_, '_>, obj: Obj, a: &crate::Project, t: &crate::Project, s: &crate::Project, clash: Option<bool>,
) -> crate::Project {
    // The info merges field by field, like the project properties it was.
    let mut info = t.info.clone();
    for f in <crate::document::project::InfoField as crate::Word>::ALL {
        let get = |p: &crate::Project| p.info.get(*f).map(str::to_string);
        let what = format!("Project · {}", crate::Word::word(*f));
        let v = field(ctx, obj, crate::Word::word(*f), what, &get(a), &get(t), &get(s), &|x| shown_value(x.as_ref()));
        info = info.with(*f, v.as_deref()).unwrap_or(info);
    }
    crate::Project {
        info,
        locations: merge_list(ctx, obj, "location", &a.locations, &t.locations, &s.locations),
        functions: merge_list(ctx, obj, "function", &a.functions, &t.functions, &s.functions),
        location: field(ctx, obj, "location", "Project · location".into(), &a.location, &t.location, &s.location, &|x| {
            x.map_or_else(|| "(none)".to_string(), |x| location_text(&[ctx.inp.target, ctx.inp.source, ctx.inp.ancestor], x))
        }),
        function: field(ctx, obj, "function", "Project · function".into(), &a.function, &t.function, &s.function, &|x| {
            x.map_or_else(|| "(none)".to_string(), |x| function_text(&[ctx.inp.target, ctx.inp.source, ctx.inp.ancestor], x))
        }),
        rev_scheme: field(ctx, obj, "rev_scheme", "Project · revision scheme".into(), &a.rev_scheme, &t.rev_scheme, &s.rev_scheme, &|x| x.example()),
        // Revision rows are merged only where the filter allows (never into the release line; an
        // update brings them unchanged), as one unit.
        // The tag high-water resets are internal and never merged: the target's stay, so its marks are never lowered,
        // and the merge's own tag ops raise them to every tag brought in (no conflict row for them either).
        numbering_high: t.numbering_high.clone(),
        revisions: if let Some(take_source) = clash {
            if take_source { s.revisions.clone() } else { t.revisions.clone() }
        } else if (ctx.inp.keep_project_key)(crate::document::project::REVISIONS_KEY) {
            field(ctx, obj, "revisions", "Project · revisions".into(), &a.revisions, &t.revisions, &s.revisions, &|x| {
                format!("{} revisions", x.len())
            })
        } else {
            t.revisions.clone()
        },
    }
}

/// One tree of the project, merged by entry id: an entry on all three sides field by field, one that a side added or
/// took out whole.
pub(super) fn merge_list<I: Copy + Ord + std::fmt::Display>(
    ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, a: &[crate::ListEntry<I>], t: &[crate::ListEntry<I>], s: &[crate::ListEntry<I>],
) -> Vec<crate::ListEntry<I>> {
    let find = |l: &[crate::ListEntry<I>], id: I| l.iter().find(|e| e.id == id).cloned();
    let ids: BTreeSet<I> = a.iter().chain(t).chain(s).map(|e| e.id).collect();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let (x, y, z) = (find(a, id), find(t, id), find(s, id));
        let (key, name) =
            (format!("{what}.{id}"), format!("Project · {what} {}", y.as_ref().or(z.as_ref()).or(x.as_ref()).map_or("", |e| e.tag.as_str())));
        // Added on both sides ([`super::one_place`]): the same place, described on each.
        let x = x.or_else(|| {
            y.clone().zip(z.as_ref()).filter(|(y, z)| y.tag == z.tag && y.parent == z.parent).map(|(y, _)| crate::ListEntry {
                descriptions: crate::Descriptions::new(),
                user: UserFields::new(),
                ..y
            })
        });
        let (Some(x), Some(y), Some(z)) = (&x, &y, &z) else {
            out.extend(field(ctx, obj, &key, name, &x, &y, &z, &|e| {
                e.as_ref().map_or_else(|| "(removed)".to_string(), |e| format!("\"{}\"", e.tag))
            }));
            continue;
        };
        // A parent is shown by its full designation on the side that has it.
        let under = |p: &Option<I>| {
            p.map_or_else(
                || "(top level)".to_string(),
                |p| [t, s, a].into_iter().find_map(|l| crate::document::project::designation(l, p)).unwrap_or_else(|| p.to_string()),
            )
        };
        let tag = field(ctx, obj, &format!("{key}.tag"), format!("{name} · tag"), &x.tag, &y.tag, &z.tag, &|c| format!("\"{c}\""));
        let parent = field(ctx, obj, &format!("{key}.parent"), format!("{name} · parent"), &x.parent, &y.parent, &z.parent, &under);
        // Each language on its own: two branches that describe it in two languages keep both.
        let mut descriptions = crate::Descriptions::new();
        for l in <crate::Language as crate::Word>::ALL {
            let word = crate::Word::word(*l);
            let of = |e: &crate::ListEntry<I>| e.descriptions.get(l).cloned();
            let what = format!("{name} \u{b7} description ({word})");
            let v = field(ctx, obj, &format!("{key}.descriptions.{word}"), what, &of(x), &of(y), &of(z), &|d| shown_value(d.as_ref()));
            descriptions.extend(v.map(|d| (*l, d)));
        }
        let mut user = UserFields::new();
        for n in [x, y, z].iter().flat_map(|e| e.user.keys()).copied().collect::<BTreeSet<_>>() {
            let word = crate::Word::word(n);
            let of = |e: &crate::ListEntry<I>| e.user.get(&n).cloned();
            let what = format!("{name} \u{b7} user field {word}");
            let v = field(ctx, obj, &format!("{key}.user.{word}"), what, &of(x), &of(y), &of(z), &|v| shown_value(v.as_ref()));
            user.extend(v.map(|v| (n, v)));
        }
        out.push(crate::ListEntry { id, parent, tag, descriptions, user });
    }
    super::one_place::ask_whose_tag(ctx, obj, what, [a, t, s], &mut out);
    out
}

/// The libraries, the standard and the style records. Each library is one unit, its copy with it: changed on one side it is taken, and on
/// both it is one question. So is which library is the standard, and each style record of the project.
pub(super) fn merge_standard(ctx: &mut Ctx<'_, '_>, m: &mut Document, obj: Obj) {
    let (a, t, s) = (ctx.inp.ancestor, ctx.inp.target, ctx.inp.source);
    m.styles = merge_style_layer(ctx, StyleLayer::Project, &a.styles, &t.styles, &s.styles);
    m.terminal_types_changed();
    if [t, s].iter().all(|d| d.libraries == a.libraries && d.standard == a.standard) {
        return;
    }
    let ids: BTreeSet<LibraryId> = [a, t, s].iter().flat_map(|d| d.libraries.keys()).copied().collect();
    m.libraries = ids.into_iter().filter_map(|id| merge_library(ctx, obj, id).map(|l| (id, l))).collect();
    // A standard that one side took out and the answer keeps is the standard still.
    let kept = a.standard.filter(|id| m.libraries.contains_key(id) && [t, s].iter().any(|d| !d.libraries.contains_key(id)));
    m.standard = match kept {
        Some(id) => Some(id),
        None => {
            let show = |id: &Option<LibraryId>| {
                let of = |id: LibraryId| [t, s, a].iter().find_map(|d| d.libraries.get(&id));
                id.and_then(of).map_or_else(|| "(none)".into(), |l| format!("\"{}\"", l.named()))
            };
            field(ctx, obj, "standard", "Project · standard".into(), &a.standard, &t.standard, &s.standard, &show)
        }
    };
    // What is no layer of the standard that stays has nothing to say.
    let layers: BTreeSet<LibraryId> = m.standard_layers().map(|(id, _)| id).collect();
    m.libraries.retain(|id, l| l.copy.is_none() || layers.contains(id));
    m.libraries_changed();
}

/// Library `id` merged: `None` when it goes.
fn merge_library(ctx: &mut Ctx<'_, '_>, obj: Obj, id: LibraryId) -> Option<Library> {
    let docs = [ctx.inp.ancestor, ctx.inp.target, ctx.inp.source];
    let [a, t, s] = docs.map(|d| d.libraries.get(&id));
    if let Some(v) = ctx.pick(a, t, s) {
        return v;
    }
    let is_company = docs.iter().any(|d| d.company_library().is_some_and(|(c, _)| c == id));
    let kind = if is_company { "Standard" } else { "Library" };
    if ctx.comparing
        && let (Some(t), Some(s)) = (t, s)
    {
        list_differences(ctx, obj, if is_company { kind } else { t.name.as_str() }, t, s);
        return None;
    }
    let name = a.or(t).or(s).map_or("", |l| l.name.as_str());
    let (on_t, on_s) = (ctx.t(), ctx.s());
    let (what, is, target, source) = match (t, s) {
        (Some(t), Some(s)) => {
            let [target, source] = shown_apart(t, s);
            (format!("{kind} \"{name}\" · changed on both"), ConflictKind::Value, target, source)
        }
        (None, _) => (format!("{kind} \"{name}\" · removed on {on_t}; changed on {on_s}"), ConflictKind::Removed, "removed".into(), "changed".into()),
        (_, None) => (format!("{kind} \"{name}\" · removed on {on_s}; changed on {on_t}"), ConflictKind::Removed, "changed".into(), "removed".into()),
    };
    let c = Conflict {
        id: format!("{}/library.{}", obj.hex(), id.hex()),
        kind: is,
        drop_unconnects: false,
        object: obj,
        what,
        target,
        source,
        choices: vec![Choice::Target, Choice::Source],
        chosen: None,
    };
    match ctx.ask(c) {
        Some(Choice::Source) => s.cloned(),
        _ => t.cloned(),
    }
}

/// Lists each thing in which library `t` is another than `s`, for a comparison of two states.
fn list_differences(ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, t: &Library, s: &Library) {
    field(ctx, obj, "library", format!("{what} · library"), &t.named(), &t.named(), &s.named(), &|n| format!("\"{n}\""));
    let none = LayerCopy::default();
    let [t, s] = [t, s].map(|l| l.copy.as_ref().unwrap_or(&none));
    merge_props(ctx, obj, what, &t.values, &t.values, &s.values, &|_| true);
    for c in t.field_values.keys().chain(s.field_values.keys()).copied().collect::<BTreeSet<_>>() {
        let [x, y] = [t, s].map(|l| l.field_values.get(&c).cloned().unwrap_or_default());
        merge_props(ctx, obj, &format!("{what} · {c}"), &x, &x, &y, &|_| true);
    }
    merge_style_layer(ctx, StyleLayer::Standard, &t.styles, &t.styles, &s.styles);
    merge_field_rules(ctx, obj, what, &t.fields, &t.fields, &s.fields);
    merge_switches(ctx, obj, what, [&t.checks, &t.checks, &s.checks]);
    for l in t.lists.keys().chain(s.lists.keys()).copied().collect::<BTreeSet<_>>() {
        let of = |c: &LayerCopy| c.lists.get(&l).cloned().unwrap_or_default();
        let words = crate::Word::word(l).replace('_', " ");
        let show = |rows: &BTreeMap<RowKey, RowCells>| format!("{} rows", rows.len());
        field(ctx, obj, &format!("library.{}", crate::Word::word(l)), format!("{what} · {words}"), &of(t), &of(t), &of(s), &show);
    }
    for (key, words, of) in [("library.logo", "logo", [t.logo, s.logo]), ("library.logo_black", "logo in black", [t.logo_black, s.logo_black])] {
        field(ctx, obj, key, format!("{what} · {words}"), &of[0], &of[0], &of[1], &|i: &Option<crate::ImageId>| {
            i.map_or_else(|| "none".into(), |i| i.hex())
        });
    }
    let show = |of: &BTreeMap<RowKey, StandIn>| of.iter().map(|(k, by)| format!("{k} drawn as {}", by.key)).collect::<Vec<_>>().join(", ");
    field(ctx, obj, "library.replaces", format!("{what} · symbols"), &t.replaces, &t.replaces, &s.replaces, &show);
}

/// How many things in which two libraries differ are named in a question.
const NAMED_IN_A_QUESTION: usize = 3;

/// Two states of a library as a question shows them: each by its name and version, and what it says where the other says something else.
fn shown_apart(t: &Library, s: &Library) -> [String; 2] {
    let (x, y) = (t.things(), s.things());
    let differ: Vec<&String> = x.keys().chain(y.keys()).filter(|k| x.get(*k) != y.get(*k)).collect::<BTreeSet<_>>().into_iter().collect();
    [(t, &x), (s, &y)].map(|(l, of)| {
        let one = |k: &&String| format!("{k} {}", of.get(*k).map_or("not set", String::as_str));
        let mut said: Vec<String> = differ.iter().take(NAMED_IN_A_QUESTION).map(one).collect();
        said.extend(differ.len().checked_sub(NAMED_IN_A_QUESTION).filter(|n| *n > 0).map(|n| format!("and {n} more")));
        if said.is_empty() { l.named() } else { format!("{}: {}", l.named(), said.join(", ")) }
    })
}

/// A style record's name in texts: `Text style "Tag large"` (`Wire type "Panel wire"`).
pub(crate) fn style_words(catalogue: crate::objects::styles::StyleCatalogue, id: &StyleRef, record: Option<&StyleRecord>) -> String {
    use crate::objects::styles::StyleCatalogue as C;
    let kind = match catalogue {
        C::Text => "Text style",
        C::Location => "Location box style",
        C::Frame => "Frame style",
        C::Wire => "Wire type",
        C::Connector => "Connector type",
        C::Part => "Part",
        C::PartType => "Part type",
        C::PlcPart => "PLC part",
        C::TerminalType => "Terminal type",
        C::Page | C::Cable | C::Gland | C::RatingTable | C::HeatTransfer => "Style",
    };
    match record.and_then(|r| r.name.as_ref()).map(|n| n.as_str()) {
        Some(n) => format!("{kind} \"{n}\""),
        None if record.is_some_and(|r| !r.kind.is_listed()) => format!("{kind} {}", crate::registry::styles::CUSTOM),
        None => format!("{kind} {id}"),
    }
}

/// Merge one layer's style records, each record whole.
pub(super) fn merge_style_layer(
    ctx: &mut Ctx<'_, '_>, layer: StyleLayer, a: &StyleCatalogues, t: &StyleCatalogues, s: &StyleCatalogues,
) -> StyleCatalogues {
    let mut out = t.clone();
    let cats: BTreeSet<crate::objects::styles::StyleCatalogue> = a.keys().chain(t.keys()).chain(s.keys()).copied().collect();
    for cat in cats {
        let get = |c: &'_ StyleCatalogues| c.get(&cat).cloned().unwrap_or_default();
        let (ra, rt, rs) = (get(a), get(t), get(s));
        let ids: BTreeSet<&StyleRef> = ra.keys().chain(rt.keys()).chain(rs.keys()).collect();
        for id in ids {
            let (x, y, z) = (ra.get(id), rt.get(id), rs.get(id));
            let v = match ctx.pick(x, y, z) {
                Some(v) => v,
                None => {
                    let what = style_words(cat, id, y.or(z).or(x));
                    let show = |r: Option<&StyleRecord>| match r {
                        None => "removed".to_string(),
                        Some(r) => {
                            let f: Vec<String> = r.body.entries().iter().map(|(k, v)| format!("{k} {v}")).collect();
                            if f.is_empty() { "no changes".into() } else { f.join(", ") }
                        }
                    };
                    let c = Conflict {
                        id: format!("project/style.{}.{cat}.{id}", layer.word()),
                        kind: ConflictKind::Value,
                        drop_unconnects: false,
                        object: Obj::Project,
                        what: format!("{what} · changed on both"),
                        target: show(y),
                        source: show(z),
                        choices: vec![Choice::Target, Choice::Source],
                        chosen: None,
                    };
                    match ctx.ask(c) {
                        Some(Choice::Source) => z.cloned(),
                        _ => y.cloned(),
                    }
                }
            };
            crate::objects::styles::put(&mut out, cat, id, v.as_ref());
        }
    }
    out
}

/// The object with ID `hex` in any of `docs`.
pub(super) fn obj_by_hex(docs: &[&Document], hex: &str) -> Option<Obj> {
    let id = crate::naming::id::hex_id(hex)?;
    docs.iter().find_map(|d| {
        use crate::naming::id::*;
        [
            Obj::Device(DeviceId(id)),
            Obj::ConnectionPoint(ConnectionPointId(id)),
            Obj::Wire(WireId(id)),
            Obj::Cable(CableId(id)),
            Obj::Page(PageId(id)),
            Obj::Representation(RepresentationId(id)),
            Obj::Item(ItemId(id)),
            Obj::Folder(FolderId(id)),
            Obj::Layer(LayerId(id)),
            Obj::Definition(DefinitionId(id)),
        ]
        .into_iter()
        .find(|o| holds(d, *o))
    })
}

/// What a device kept from the source brings back with it (it is re-added with the
/// branch's values and whatever it needs): its connection points and its symbols (with their
/// drawing items) that the source has and the result lacks.
pub(super) fn device_needs(m: &Document, s: &Document, c: DeviceId) -> Vec<Obj> {
    let mut out: Vec<Obj> = s
        .connection_points
        .iter()
        .filter(|(k, t)| t.device() == Some(c) && !m.connection_points.contains_key(k))
        .map(|(k, _)| Obj::ConnectionPoint(*k))
        .collect();
    for (r, rep) in s.representations.iter().filter(|(_, r)| r.subject == Subject::Device(c)) {
        if !m.representations.contains_key(r) {
            out.push(Obj::Representation(*r));
            out.extend(rep.items.iter().filter(|i| !m.items.contains_key(i)).map(|i| Obj::Item(*i)));
        }
    }
    out
}

/// Devices kept from the source by a removed conflict's answer bring back what they need, listed
/// in the conflict's row. A connection point or symbol another answer
/// removes is a problem with a choice, never a device merged silently without it. Returns what
/// was brought back.
pub(super) fn keep_devices(ctx: &mut Ctx<'_, '_>, m: &mut Document) -> BTreeSet<Obj> {
    let (t, s) = (ctx.inp.target, ctx.inp.source);
    let docs = [s, t, ctx.inp.ancestor];
    let mut out = BTreeSet::new();
    let removed: Vec<(usize, DeviceId)> = ctx
        .conflicts
        .iter()
        .enumerate()
        .filter_map(|(i, k)| match k.object {
            Obj::Device(c) if k.kind == ConflictKind::Removed && !t.devices.contains_key(&c) && s.devices.contains_key(&c) => Some((i, c)),
            _ => None,
        })
        .collect();
    for (i, c) in removed {
        // What keeping it brings back, listed in the row whatever the answer.
        let needs = device_needs(t, s, c);
        let connection_points = needs.iter().filter(|o| matches!(o, Obj::ConnectionPoint(_))).count();
        let symbols = needs.iter().filter(|o| matches!(o, Obj::Representation(_))).count();
        if let Some(k) = ctx.conflicts.get_mut(i) {
            let mut parts = Vec::new();
            if connection_points > 0 {
                let names: Vec<String> = needs.iter().filter(|o| matches!(o, Obj::ConnectionPoint(_))).take(4).map(|o| name_of(&docs, *o)).collect();
                parts.push(format!("connection point{} {}", if connection_points == 1 { "" } else { "s" }, names.join(", ")));
            }
            if symbols > 0 {
                parts.push(format!("{symbols} symbol{}", if symbols == 1 { "" } else { "s" }));
            }
            if !parts.is_empty() {
                k.source = format!("{} (brings back {})", k.source, parts.join(" and "));
            }
        }
        if !m.devices.contains_key(&c) {
            continue;
        }
        for o in device_needs(m, s, c) {
            // Another answer removed it: say so with the way through.
            let answered_out = ctx.conflicts.iter().any(|k| k.object == o && k.kind == ConflictKind::Removed && k.chosen == Some(Choice::Target));
            if answered_out {
                ctx.problems.push(format!(
                    "Keeping {} needs {}: keep {} too, or keep {} removed, first.",
                    name_of(&docs, Obj::Device(c)),
                    name_of(&docs, o),
                    name_of(&docs, o),
                    name_of(&docs, Obj::Device(c))
                ));
                continue;
            }
            copy(m, s, o);
            out.insert(o);
        }
    }
    out
}

/// The cores on a line that went: each stays unplaced or goes ([`Core::off_line`]), in place.
pub(super) fn off_line(cores: &mut Vec<Core>, gone: impl Fn(&Core) -> bool) {
    let mut out: Vec<Core> = Vec::with_capacity(cores.len());
    for c in cores.drain(..) {
        if !gone(&c) {
            out.push(c);
        } else if let Some(k) = c.off_line(&out) {
            out.push(k);
        }
    }
    *cores = out;
}

/// Whether two cores are at the same place: on the same line, or, unplaced, with the same label.
pub(super) fn same_place(a: &Core, b: &Core) -> bool {
    a.position == b.position && (a.position != CorePosition::Unplaced || a.label == b.label)
}

/// Cable cores: adds and removes from both sides combine. A core is the same core
/// on both sides when it has the same id, or is at the same place ([`same_place`]). Each of its fields
/// is the side that changed it. Where both did, what a person sets (its label, colours, purpose, size and group) is a
/// question; where it runs follows the lines drawn, which merge on their own, so it is the target's. Of two cores the sides put on one line, the first stays.
pub(super) fn merge_members(f: &mut Fields<'_, '_, '_>, a: &[Core], t: &[Core], s: &[Core]) -> Vec<Core> {
    fn has<'a>(l: &'a [Core], c: &Core) -> Option<&'a Core> {
        l.iter().find(|m| m.id == c.id).or_else(|| l.iter().find(|m| same_place(m, c)))
    }
    fn field<T: PartialEq + Clone>(am: Option<&Core>, m: &Core, sm: Option<&Core>, f: fn(&Core) -> &T) -> T {
        pick(am.map(f), Some(f(m)), sm.map(f)).flatten().unwrap_or_else(|| f(m).clone())
    }
    /// What a person sets. A comparison lists the cores itself.
    fn set<T: PartialEq + Clone + Default + Shown>(
        f: &mut Fields<'_, '_, '_>, key: &str, am: Option<&Core>, m: &Core, sm: Option<&Core>, of: fn(&Core) -> &T,
    ) -> T {
        let Some(sm) = sm.filter(|_| !f.ctx().comparing) else { return field(am, m, sm, of) };
        let name = m.label.as_ref().map(|l| format!("core {l} · {key}")).unwrap_or_else(|| format!("core · {key}"));
        f.value(&format!("core.{}.{key}", m.id.hex()), &name, &am.map(of).cloned().unwrap_or_default(), of(m), of(sm), Shown::shown)
    }
    let mut out: Vec<Core> = Vec::new();
    for m in t {
        let (am, sm) = (has(a, m), has(s, m));
        if am.is_some() && sm.is_none() {
            continue; // removed by the source
        }
        let position = field(am, m, sm, |x| &x.position);
        let line = field(am, m, sm, |x| &x.line).filter(|_| position.wire().is_some());
        out.push(Core {
            id: m.id,
            label: set(f, "label", am, m, sm, |x| &x.label),
            colours: set(f, "colours", am, m, sm, |x| &x.colours),
            purpose: set(f, "purpose", am, m, sm, |x| &x.purpose),
            position,
            line,
            through: field(am, m, sm, |x| &x.through),
            size: set(f, "size", am, m, sm, |x| &x.size),
            group: set(f, "group", am, m, sm, |x| &x.group),
        });
    }
    for m in s {
        if has(t, m).is_none() && has(a, m).is_none() {
            out.push(m.clone()); // added by the source
        }
    }
    let mut held: Vec<Core> = Vec::with_capacity(out.len());
    for m in out {
        if m.position == CorePosition::Unplaced || !held.iter().any(|h| h.position == m.position) {
            held.push(m);
        } else if let Some(k) = m.off_line(&held) {
            held.push(k);
        }
    }
    held
}

/// `r`'s placement with what 3D last said of the device as the merge settles it; `None` when both sides differ in it.
fn with_in_3d(r: &Representation, a: &Representation, t: &Representation, s: &Representation) -> Option<Form> {
    let [a, t, s] = [a, t, s].map(|x| x.form.footprint().map(|p| &p.in_3d));
    let in_3d = settled(a?, t?, s?)?;
    Some(Form::Footprint(PanelPlacement { in_3d, ..r.form.footprint()?.clone() }))
}

/// The cores a slash shows: what each side added and took off combine.
fn merge_shown(a: &Representation, t: &Representation, s: &Representation) -> Option<Form> {
    let (a, t, s) = (a.form.slash()?, t.form.slash()?, s.form.slash()?);
    let gone = |c: &&CoreId| a.contains(c) && !(t.contains(c) && s.contains(c));
    Some(Form::Slash { cores: t.union(s).filter(|c| !gone(c)).copied().collect() })
}

/// The slashes of the cables in `all` name the cores the merge kept: a core both sides put at one place is one core now,
/// and a core that went leaves them. The slashes changed.
pub(super) fn slash_cores(m: &mut Document, source: &Document, all: &BTreeSet<Obj>) -> Vec<Obj> {
    let mut out = Vec::new();
    let cables = &m.cables;
    for (id, r) in &mut m.representations {
        let (Subject::Cable(k), Form::Slash { cores }) = (r.subject, &mut r.form) else { continue };
        if !all.contains(&Obj::Cable(k)) && !all.contains(&Obj::Representation(*id)) {
            continue;
        }
        let Some(c) = cables.get(&k) else { continue };
        let now = |x: CoreId| {
            let theirs = || source.cables.get(&k)?.core(x);
            c.core(x).or_else(|| theirs().and_then(|t| c.cores.iter().find(|m| same_place(m, t)))).map(|m| m.id)
        };
        let after: BTreeSet<CoreId> = cores.iter().filter_map(|x| now(*x)).collect();
        if after != *cores {
            *cores = after;
            out.push(Obj::Representation(*id));
        }
    }
    out
}

/// A three-way merge of an order (pages or folders) over the objects `keep` holds.
pub(super) fn merge_order<T: Copy + Ord>(ctx: &mut Ctx<'_, '_>, id: &str, what: &str, a: &[T], t: &[T], s: &[T], keep: &dyn Fn(T) -> bool) -> Vec<T> {
    let (sa, st, ss): (BTreeSet<T>, BTreeSet<T>, BTreeSet<T>) =
        (a.iter().copied().collect(), t.iter().copied().collect(), s.iter().copied().collect());
    let common = |l: &[T]| -> Vec<T> { l.iter().copied().filter(|x| sa.contains(x) && st.contains(x) && ss.contains(x)).collect() };
    let (fa, ft, fs) = (common(a), common(t), common(s));
    let base: &[T] = if ft == fa && (fs == fa || !ctx.comparing) {
        s
    } else if fs == fa || fs == ft {
        t
    } else {
        let c = Conflict {
            id: id.into(),
            kind: ConflictKind::Order,
            drop_unconnects: false,
            object: Obj::Project,
            what: what.into(),
            target: format!("as on {}", ctx.t()),
            source: format!("as on {}", ctx.s()),
            choices: vec![Choice::Target, Choice::Source],
            chosen: None,
        };
        match ctx.ask(c) {
            Some(Choice::Source) => s,
            _ => t,
        }
    };
    let mut out: Vec<T> = base.iter().copied().filter(|x| keep(*x)).collect();
    let mut placed: BTreeSet<T> = out.iter().copied().collect();
    for list in [t, s] {
        for (i, x) in list.iter().enumerate() {
            if placed.contains(x) || !keep(*x) {
                continue;
            }
            // After its nearest predecessor already placed, else first.
            let at = list.get(..i).unwrap_or_default().iter().rev().find_map(|p| out.iter().position(|q| q == p)).map_or(0, |p| p + 1);
            out.insert(at, *x);
            placed.insert(*x);
        }
    }
    out
}
