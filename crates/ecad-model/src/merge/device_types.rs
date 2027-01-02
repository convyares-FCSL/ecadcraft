//! Each value of a device's type by itself, for the list of what changed between two states and for the question a merge
//! asks about a type.
//!
//! # Semantics
//! - [`compare`] lists every value that differs: what the device is within its group, each rating field under the name the
//!   Properties panel gives it and the key `setprop` takes ([`crate::objects::devices::RatingField`]), and what its group
//!   keeps beside its ratings.
//! - [`apart`] names the values that differ in one question, with what each side has: a merge keeps one side's type whole.
//! - What is kept by output or by pin is one value: `1: Valves; 2: Lamps`.
//!
//! This module excludes a terminal strip, a PLC node and a PLC slot, whose values `conflicts` reads one by one, and
//! merging a type value by value.

use std::collections::BTreeMap;
use std::fmt::Display;

use super::conflicts::field;
use super::state::{Ctx, Obj};
use crate::Word;
use crate::objects::devices::{Connector, ConnectorFamily, ContactSet, ContactTable, DeviceType, OwnTable, Protection, RATING_OF_PREFIX, Switching};
use crate::objects::parts::{BEHAVIOUR, CONTACTS, PartField, PartLine};

/// One value of a type.
struct Value {
    key: String,
    name: String,
    /// As a person reads it; `None` where it is not set.
    text: Option<String>,
}

fn value(key: impl Into<String>, name: impl Into<String>, text: Option<String>) -> Value {
    Value { key: key.into(), name: name.into(), text }
}

/// Lists what differs between `t` and `s`, two types of one group, on the device `obj` called `what`.
pub(super) fn compare(ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, t: &DeviceType, s: &DeviceType) {
    let shown = |v: &Option<String>| v.clone().unwrap_or_else(|| "(none)".into());
    let pairs: Vec<(Value, Value)> = values(t).into_iter().zip(values(s)).collect();
    for (was, now) in &pairs {
        field(ctx, obj, &was.key, format!("{what} \u{b7} {}", was.name), &was.text, &was.text, &now.text, &shown);
    }
    // Two values that read alike are still a change.
    if pairs.iter().all(|(was, now)| was.text == now.text) {
        field(ctx, obj, "device_type", format!("{what} \u{b7} type"), t, t, s, &|d| d.group().label().into());
    }
}

/// What differs between two types, in the words of one question.
pub(super) struct Apart {
    /// The values that differ: `Rated current, Curve`; `type` where the two are of different groups.
    pub(super) names: String,
    /// The target's: `10 A`, or with their names where there are more: `Rated current 10 A, Curve (none)`.
    pub(super) target: String,
    /// The source's.
    pub(super) source: String,
}

/// What differs between `t` and `s`: value by value for two of one group, else the group.
pub(super) fn apart(t: &DeviceType, s: &DeviceType) -> Apart {
    let pairs: Vec<(Value, Value)> =
        if t.group() == s.group() { values(t).into_iter().zip(values(s)).filter(|(x, y)| x.text != y.text).collect() } else { Vec::new() };
    let text = |v: &Value| v.text.clone().unwrap_or_else(|| "(none)".into());
    let listed = |of: &dyn Fn(&(Value, Value)) -> String| pairs.iter().map(of).collect::<Vec<_>>().join(", ");
    match pairs.as_slice() {
        [] => Apart { names: "type".into(), target: t.group().label().into(), source: s.group().label().into() },
        [(x, y)] => Apart { names: x.name.clone(), target: text(x), source: text(y) },
        _ => Apart {
            names: listed(&|(x, _)| x.name.clone()),
            target: listed(&|(x, _)| format!("{} {}", x.name, text(x))),
            source: listed(&|(_, y)| format!("{} {}", y.name, text(y))),
        },
    }
}

/// Every value of `t`, set or not: the same ones in the same order for every type of its group.
fn values(t: &DeviceType) -> Vec<Value> {
    let mut out = vec![value("device_type", "type", kind(t))];
    out.extend(t.group().rating_fields().iter().map(|f| value(format!("{RATING_OF_PREFIX}{}", f.word), f.label, (f.get)(t))));
    match t {
        DeviceType::Protection(p) => out.extend(of_protection(p)),
        DeviceType::Switching(s) => out.extend(of_switching(s)),
        DeviceType::Sensor(s) => out.push(contacts(Some(&s.contacts))),
        DeviceType::Connector(c) => out.extend(of_connector(c)),
        DeviceType::PowerSupply(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Busbar(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::General => {}
    }
    out
}

/// What it is within its group, where the group has more than one kind that no rating field says.
fn kind(t: &DeviceType) -> Option<String> {
    match t {
        DeviceType::Protection(p) => Some(p.kind().label().into()),
        DeviceType::Switching(s) => Some(s.operator_kind().label().into()),
        DeviceType::PowerSupply(p) => Some(p.label().into()),
        DeviceType::Motor(m) => Some(m.kind.word().replace('_', " ")),
        DeviceType::Sensor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Connector(_)
        | DeviceType::Busbar(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::General => None,
    }
}

fn contacts(c: Option<&ContactSet>) -> Value {
    value("contacts", "Contacts offered", c.filter(|c| !c.is_empty()).map(ToString::to_string))
}

/// What is kept by output or pin, as one text: `1: Valves; 2: Lamps`.
fn numbered<K: Display, V: Display>(m: &BTreeMap<K, V>) -> Option<String> {
    (!m.is_empty()).then(|| m.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; "))
}

fn of_protection(p: &Protection) -> Vec<Value> {
    let bank = if let Protection::FuseBank(b) = p { Some(b) } else { None };
    let serves = match p {
        Protection::Fuse(f) | Protection::FuseTerminalBlock(f) => f.serves.as_ref().map(ToString::to_string),
        _ => bank.and_then(|b| numbered(&b.serves)),
    };
    let own = [
        contacts(p.contacts()),
        value("serves", "Supplies", serves),
        value("ways", "Number of outputs", bank.map(|b| b.ways.to_string())),
        value("marks", "Output designations", bank.and_then(|b| numbered(&b.marks))),
    ];
    own.into_iter().chain(of_table(p.table().unwrap_or_default())).collect()
}

/// What a device says of its contact table.
fn of_table(t: OwnTable) -> [Value; 3] {
    let place = t.place.map(|t| match t {
        ContactTable::Below => "Below".to_string(),
        ContactTable::Right => "Right".to_string(),
        ContactTable::Off => "Off".to_string(),
        ContactTable::At { dx, dy } => format!("Moved ({dx}, {dy} mm)"),
    });
    [
        value("contact_table", "Contact table", place),
        value("contact_table_descriptions", "Contact descriptions", t.descriptions.map(|d| d.word().to_string())),
        value("contact_table_rows", "Contact table rows", t.rows.map(|r| r.word().to_string())),
    ]
}

fn of_switching(s: &Switching) -> Vec<Value> {
    std::iter::once(contacts(Some(&s.contacts))).chain(of_table(s.table())).collect()
}

fn of_connector(c: &Connector) -> Vec<Value> {
    let family = (c.family != ConnectorFamily::Plain).then(|| c.family.word().to_string());
    let mut out = vec![
        value("family", "Connector type", family),
        value("pins", "Pins", c.value("pins")),
        value("pin_names", "Pin names", c.value("pin_names")),
        value("pin_descriptions", "Pin descriptions", numbered(&c.pin_descriptions)),
        value("mating", "Mating halves", Some(if c.mating { "yes" } else { "no" }.into())),
    ];
    out.extend(half("s", "Socket", &c.socket));
    out.extend(half("p", "Plug", &c.plug));
    out
}

/// The part of one half of a connector, field by field: `Socket: Manufacturer`.
fn half(side: &str, name: &str, p: &PartLine) -> Vec<Value> {
    let fields = <PartField as Word>::ALL.iter().map(|f| (f.word(), f.name())).chain([("contacts", CONTACTS), ("behaviour", BEHAVIOUR)]);
    fields.map(|(word, label)| value(format!("half.{side}.{word}"), format!("{name}: {label}"), p.text(word))).collect()
}
