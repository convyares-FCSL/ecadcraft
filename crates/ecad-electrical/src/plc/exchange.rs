//! Tag tables in and out:
//! **Export PLC variables** writes the channels with a PLC variable of a CPU (or of every CPU) as a tag table;
//! **Import PLC variables** fills channels' PLC variables and descriptions from one, one way.
//!
//! # Semantics
//! - Files only: nothing is kept of an imported table, and nothing is compared with a PLC
//!   project afterwards (no sync with an outside PLC).
//! - Import matches a table's rows to channels by normalised address
//!   ([`crate::plc::tagtable::normalise`]); each matched channel takes the row's name as its PLC variable and,
//!   when the row has a comment, the comment as its description. A channel that goes both ways is at two addresses: a row
//!   at either fills it, and where a table has both, the input's counts; another name at the output is said. Rows at an address no channel has
//!   are counted, never placed. Import never adds slots, channels or addresses. A row at an address more than one
//!   CPU has is refused until the CPU is named.
//! - Tags stay unique per PLC (without case): an import that would give two channels of one PLC
//!   the same PLC variable is refused whole, in words.
//! - One import is one transaction, `Import PLC variables`; `dry_run` says what it would do and
//!   writes nothing. Export changes nothing.
//! - Exported fields that a spreadsheet would run as a formula are written with a leading `'`
//!   ([`crate::plc::tagtable::neutral`]), which the reader takes off again.

use crate::CmdError;
use std::collections::BTreeMap;

use ecad_model::objects::plc::{ChannelKind, Direction, Signal};
use ecad_model::{DeviceId, Document, Op};

use crate::plc::address::{Place, shows_output};
use crate::plc::tagtable::{self, Caps, Read, TagFormat, TagRow};
use crate::plc::{SlotData, iolist, kept::Plc, signals};

/// The transaction label of an import.
pub(crate) const IMPORT_LABEL: &str = "Import PLC variables";
/// Longest `name` given with `text`.
pub(crate) const MAX_NAME: usize = 255;

/// The normalised addresses of slot `slot`'s channel `i`, and whether each is its output's: the one it shows, and the
/// output's of a channel that goes both ways.
fn addresses(plc: &Plc, slot: &SlotData, i: u32) -> impl Iterator<Item = (String, bool)> {
    let signal = slot.signal(i);
    let first = plc.address_of(slot.id, i).0.map(|a| (a, signal.is_some_and(shows_output)));
    let both = signal.is_some_and(|s| s.direction() == Direction::Both);
    let second = if both { plc.automatic(slot.id, i, true).map(|a| (a, true)) } else { None };
    first.into_iter().chain(second).filter_map(|(a, output)| Some((tagtable::key_of(&a)?, output)))
}

/// The data type of what is at `address` (normalised) on export: `Bool` at a bit, else by the width its letter says, as
/// a number for an analogue value and as bits for an IO-Link port. A port of a width that has no letter is `bytes`
/// bytes from its first.
pub(crate) fn data_type(signal: Option<&Signal>, address: &str, bytes: u32) -> String {
    let port = signal.is_some_and(|s| s.kind() == ChannelKind::IoLink);
    match address.chars().nth(1) {
        Some('B') if bytes != 1 => format!("Array[0..{}] of Byte", bytes.saturating_sub(1)),
        Some('B') => if port { "Byte" } else { "SInt" }.into(),
        Some('W') => if port { "Word" } else { "Int" }.into(),
        Some('D') => if port { "DWord" } else { "DInt" }.into(),
        _ => "Bool".into(),
    }
}

/// How many bytes slot `slot`'s channel `i` takes: 1 for a bit, and at an address typed by hand, which says it itself.
fn width(plc: &Plc, slot: &SlotData, i: u32) -> u32 {
    if plc.address_of(slot.id, i).1 {
        return 1;
    }
    match usize::try_from(i).ok().and_then(|i| slot.places.get(i)) {
        Some((Some(Place::Bytes { size, .. }), _) | (_, Some(Place::Bytes { size, .. }))) => *size,
        _ => 1,
    }
}

/// What an export wrote and left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Export {
    pub rows: Vec<TagRow>,
    pub no_plc_variable: usize,
    pub no_address: usize,
    pub refused: usize,
}

impl Export {
    /// `left out 3 without a PLC variable` (and the other counts), or empty.
    pub(crate) fn left_out_words(&self) -> String {
        let mut parts = Vec::new();
        if self.no_plc_variable > 0 {
            parts.push(format!("{} without a PLC variable", self.no_plc_variable));
        }
        if self.no_address > 0 {
            parts.push(format!("{} without an address", self.no_address));
        }
        if self.refused > 0 {
            parts.push(format!("{} with a name the format cannot hold", self.refused));
        }
        if parts.is_empty() { String::new() } else { format!("left out {}", parts.join(", ")) }
    }
}

/// The export rows of the CPU of node `cpu` (every CPU and the slots in no node when `None`):
/// used and reserved channels with a PLC variable and an address, one row each (IO-Link: one per
/// direction).
pub(crate) fn export_rows(doc: &Document, plc: &Plc, cpu: Option<DeviceId>, f: &dyn TagFormat) -> Export {
    let mut out = Export::default();
    for slot in iolist::slots_in_order(plc) {
        if cpu.is_some() && plc.cpu_of(slot) != cpu {
            continue;
        }
        for row in iolist::rows_of(doc, plc, slot) {
            if row.is_free() || (row.not_used && row.plc_variable.is_none()) {
                continue;
            }
            let Some(name) = row.plc_variable.clone() else {
                out.no_plc_variable += 1;
                continue;
            };
            if !f.name_ok(&name) {
                out.refused += 1;
                continue;
            }
            let mut addrs: Vec<String> = row.address.iter().filter_map(|a| tagtable::key_of(a)).collect();
            if let Some(o) = row.address_out.as_deref().and_then(tagtable::key_of) {
                addrs.push(o);
            }
            addrs.dedup();
            if addrs.is_empty() {
                out.no_address += 1;
                continue;
            }
            let bytes = width(plc, slot, row.index);
            for a in addrs {
                out.rows.push(TagRow {
                    name: name.clone(),
                    data_type: data_type(row.signal.as_ref(), &a, bytes),
                    address: a,
                    comment: row.text.clone().unwrap_or_default(),
                    extra: Some(tagtable::Extra {
                        slot: row.slot_tag.clone(),
                        channel: row.channel.to_string(),
                        safe: row.safe_shown().map(|(s, _)| signals::safe_words(s)).unwrap_or_default(),
                        drives: signals::drives_words(&row.targets),
                        page: row.place.clone().unwrap_or_default(),
                        range: row.range.as_ref().map(ToString::to_string).unwrap_or_default(),
                        safety: row.safety.map(ecad_model::objects::plc::ChannelSafety::label).unwrap_or_default().into(),
                    }),
                });
            }
        }
    }
    out
}

// ---------------------------------------------------------------- commands

/// Read a tag table's bytes (the format given, else the one that sniffs it).
///
/// # Errors
/// No format reads it, or the format's own refusal; in words.
pub(crate) fn read_tags(bytes: &[u8], format: Option<&'static dyn TagFormat>) -> Result<Read, CmdError> {
    let f = match format {
        Some(f) => f,
        None => tagtable::sniff(bytes).ok_or(CmdError::refused(tagtable::UNKNOWN))?,
    };
    if !f.sniff(bytes) {
        return Err(CmdError::refused(tagtable::UNKNOWN));
    }
    f.read(bytes, &Caps::default())
}

/// What an import would set.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Fill {
    pub ops: Vec<Op>,
    pub plc_variables: usize,
    pub descriptions: usize,
    /// Rows whose channel already has that PLC variable and description.
    pub unchanged: usize,
    /// Rows at a port's output that name it otherwise than the table's row at its input, which counts (normalised).
    pub other_name: Vec<String>,
    /// Rows at an address no channel has (normalised).
    pub no_slot: Vec<String>,
    /// The slots that change, by tag.
    pub slots: Vec<String>,
}

impl Fill {
    /// `9 PLC variables and 9 descriptions set on -N01S02; 1 row at an address no slot has (%I8.0).`
    pub(crate) fn words(&self) -> String {
        let n = |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
        let mut s = if self.plc_variables + self.descriptions == 0 {
            "Nothing to change".to_string()
        } else {
            format!(
                "{} and {} set on {}",
                n(self.plc_variables, "PLC variable", "PLC variables"),
                n(self.descriptions, "description", "descriptions"),
                self.slots.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
            )
        };
        if self.unchanged > 0 {
            s.push_str(&format!("; {} already so", n(self.unchanged, "channel", "channels")));
        }
        for (rows, what) in
            [(&self.other_name, "at an output whose input has another name in the table"), (&self.no_slot, "at an address no slot has")]
        {
            if rows.is_empty() {
                continue;
            }
            let at: Vec<String> = rows.iter().take(3).map(|a| tagtable::percent(a)).collect();
            let more = if rows.len() > 3 { ", …" } else { "" };
            s.push_str(&format!("; {} {what} ({}{more})", n(rows.len(), "row", "rows"), at.join(", ")));
        }
        s.push('.');
        s
    }
}

/// Plan the import of `rows` into the project, or into the CPU of node `cpu` alone (`names`, `texts`: what is set).
///
/// # Errors
/// A row's address is one of more than one CPU, or two channels of one PLC would share a PLC variable; in words, naming both.
pub(crate) fn plan_fill(doc: &Document, plc: &Plc, rows: &[TagRow], cpu: Option<DeviceId>, names: bool, texts: bool) -> Result<Fill, CmdError> {
    // Every channel by its normalised address, per slot in list order, and the CPU of another channel at it.
    let mut at: BTreeMap<String, (DeviceId, u32, bool)> = BTreeMap::new();
    let mut shared: BTreeMap<String, [DeviceId; 2]> = BTreeMap::new();
    for slot in iolist::slots_in_order(plc) {
        let of = plc.cpu_of(slot);
        if cpu.is_some() && of != cpu {
            continue;
        }
        let idx = iolist::indexes(slot);
        for i in idx {
            for (a, output) in addresses(plc, slot, i) {
                match at.get(&a).and_then(|(c, ..)| plc.slots.get(c)).and_then(|c| plc.cpu_of(c)).zip(of) {
                    Some((x, y)) if x != y => {
                        shared.entry(a).or_insert([x, y]);
                    }
                    _ => {
                        at.entry(a).or_insert((slot.id, i, output));
                    }
                }
            }
        }
    }
    if let Some((a, [x, y])) = rows.iter().find_map(|r| shared.get_key_value(&r.address)) {
        let tag = |c: &DeviceId| crate::devices::tags::tag_words(doc, *c);
        return Err(CmdError::refused(format!(
            "{} is an address on {} and on {}: say which one the table is for (`cpu`).",
            tagtable::percent(a),
            tag(x),
            tag(y)
        )));
    }
    let mut fill = Fill::default();
    // The PLC variable each changed channel gets.
    let mut new_names: BTreeMap<(DeviceId, u32), String> = BTreeMap::new();
    let mut slots: Vec<DeviceId> = Vec::new();
    // The name the table has at each channel's input.
    let inputs: BTreeMap<(DeviceId, u32), &str> =
        rows.iter().filter_map(|r| at.get(&r.address).filter(|(_, _, output)| !output).map(|(c, i, _)| ((*c, *i), r.name.as_str()))).collect();
    for r in rows {
        let Some((c, i, output)) = at.get(&r.address).copied() else {
            fill.no_slot.push(r.address.clone());
            continue;
        };
        if let Some(name) = inputs.get(&(c, i)).filter(|_| output) {
            if signals::name_key(name) != signals::name_key(&r.name) {
                fill.other_name.push(r.address.clone());
            }
            continue;
        }
        let Some(slot) = plc.slots.get(&c) else { continue };
        let ch = slot.chans.get(&i);
        let mut changed = false;
        if names && ch.and_then(|x| x.plc_variable.as_deref()) != Some(r.name.as_str()) {
            let name = signals::variable_value(Some(&r.name))?.unwrap_or_default();
            new_names.insert((c, i), name.clone());
            crate::plc::channels::set_field(doc, &mut fill.ops, c, i, signals::PLC_VARIABLE, Some(&name))?;
            fill.plc_variables += 1;
            changed = true;
        }
        let comment = r.comment.trim();
        if texts && !comment.is_empty() && ch.and_then(|x| x.text.as_deref()) != Some(comment) {
            let text = crate::plc::channels::ch_value("text", Some(comment))?;
            crate::plc::channels::set_field(doc, &mut fill.ops, c, i, "text", text.as_deref())?;
            fill.descriptions += 1;
            changed = true;
        }
        if changed {
            if !slots.contains(&c) {
                slots.push(c);
            }
        } else {
            fill.unchanged += 1;
        }
    }
    // PLC variables stay unique per PLC: the channels' after the import, compared without case.
    if !new_names.is_empty() {
        let mut seen: BTreeMap<(Option<DeviceId>, String), (DeviceId, u32)> = BTreeMap::new();
        for slot in iolist::slots_in_order(plc) {
            let of = plc.cpu_of(slot);
            for i in iolist::indexes(slot) {
                let name = match new_names.get(&(slot.id, i)) {
                    Some(t) => Some(t.clone()),
                    None => slot.chans.get(&i).and_then(|x| x.plc_variable.clone()),
                };
                let Some(name) = name else { continue };
                if let Some(first) = seen.insert((of, signals::name_key(&name)), (slot.id, i)) {
                    let words = |(c, j): (DeviceId, u32)| {
                        let (auto, _) = crate::plc::address::of_channel(doc, c, j, Some(plc), &mut BTreeMap::new());
                        let (a, _) = crate::plc::address::shown(doc, c, j, auto);
                        let a = a.map(|a| format!(" ({a})")).unwrap_or_default();
                        format!("{}{a}", crate::plc::channels::channel_words(doc, c, j))
                    };
                    return Err(CmdError::refused(format!(
                        "The import would give two channels the PLC variable \"{name}\": {} and {}. Nothing was imported.",
                        words(first),
                        words((slot.id, i))
                    )));
                }
            }
        }
    }
    fill.slots = slots.iter().filter_map(|c| plc.slots.get(c)).map(|c| c.tag.clone()).collect();
    Ok(fill)
}
