//! Transaction records as JSON values: the flat op form `{"op": name, "v": n, …}`, version
//! checks and input caps. The project file stores every
//! transaction as one such record, in canonical form ([`crate::canonical`]).

use ecad_model as m;
use ecad_model::TxId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::FileError;
use crate::canonical::MAX_SAFE_INTEGER;
use crate::chain::{self, Hash};
use crate::records;

/// Meaning of record contents this build reads and writes, written to the file's `schema_version`
/// meta. **Every change of the file format bumps it** (a record's fields or meaning, an op, a
/// canonical form, a model type's shape as a snapshot chunk stores it); a file of another number
/// opens read-only, named by its version and never as damaged. A test pins this number with two
/// hashes of the golden fixture, its last transaction and its snapshot's chunks (the crate doc
/// says what they cover), so a changed format with the old number fails there.
///
/// - 1: the first format.
/// - 2: typed revisions, point names.
/// - 3: a strip level's own label is the property `block_label.<p>.<n>` (was `term_label.`).
/// - 4: device data: a potential's supply, a motor's rated voltage and the new rating fields.
/// - 5: a version row has no `tag_rule`: a snapshot's `model:meta` tag marks are always counted as this build
///   counts them. Free text is bounded and strict: a folder, layer, linetype or definition name, a
///   connection point's label, a potential's name and a transaction's label are trimmed, non-empty
///   and within their length, with no hidden character; a potential's `prefix` and the
///   `unclassified_prefix` are left out when empty, and `label_rule` is `net` or `each`.
///   `tag_prefixes` are `{library, definition, prefix}` rows: a symbol by identity, never by word.
///   Panel layout: enclosures and panel items (their ops and their `model:enclosure:` and
///   `model:panel_item:` chunks), the panel layout page kind, the footprint form and role, and a device's
///   datasheet values. Power: a device's power values in its datasheet, an enclosure's `heat`, the
///   `heattransfer` style catalogue, the project's diversity groups (`power.groups`), a potential's
///   `kind` and `fed_by`, and a connection point's `role` with `ModifyConnectionPoint`.
///   datasheet values. Underlays: their ops and `model:underlay:` chunks, each naming its DXF in `assets`.
/// - 6: a cable's `cabinet_end` (`a` or `b`, left out when `a`): which end of its core wires is its cabinet end.
/// - 7: a route's `potential` (left out when none): the potential chosen for a line with a free end; a wire
///   number's `kind` (`fixed`, `{"auto_from": "24V"}`, left out when automatic from the plain sequence) in place of
///   its `fixed` flag.
/// - 8: two protection kinds, `motor_breaker` and `overload` (a current setting range `{low, high}`, a breaking
///   capacity or a trip class `class10`/`class20`/`class30`, and auxiliary contacts); a terminal's connection point
///   on one side of its circle, keyed `.edge.n`, `.edge.e`, `.edge.s` or `.edge.w`.
/// - 9: a cable's `offer` and a cable type's `cores` are typed core offers (counted, grouped or listed),
///   and a core has its own `size` and `group` (each left out when none); a terminal strip's `numbering`,
///   `numbering_at` (each left out when the default).
/// - 10: a device's datasheet `size` has a `depth` only when it is known (a front view gives width and height); the
///   project's `rev_scheme` is `{stages: [..]}`, each stage `{kind: numbers, prefix?, width, start}` or `{kind: letters,
///   prefix?, dash_first?, skip}` (default one stage of numbers from 1); a rev is `{stage, n}` and a revision point's
///   key is `stage:n`.
/// - 11: a symbol representation's `texts`: its tag's and its connection point labels' places, the labels by point key
///   (`{"tag": {"place": {"anchor": "n"}}, "labels": {"A1": {"place": {"at": {"x": 1, "y": 2}, "justify": "lt"}}}}`), with
///   `shown: false` for a hidden one. A terminal level's connection points are its clamps, keyed
///   `.n.c` (level n, clamp c, both from 1; a built-in level has two); the keys `.n`, `.ni` and `.no` are gone.
/// - 12: a device's `part_of` (left out when none): `{device, name}`, the device a sub-part belongs to and its name
///   there; a sub-part has no tag of its own. A wire type's `label_form` (`project`, `above` or `inline`, left out when not
///   set). A device's and an item's `supplier` (text, left out when none) and an item's `pack` (pieces per pack, 1 to
///   10000, left out when none; its quantity then counts packs). A representation's role `additional`: the device's
///   main symbol drawn again (an additional main symbol). A symbol representation's `description` (one line, at most
///   40 characters, left out when none; only on a device's symbol): what that drawn contact switches. A contact offer's pole kind
///   `co` (a change-over), with `changeover: [common, nc, no]` labels or a count. A switching device's
///   `contact_table_descriptions` (`shown` or `hidden`, left out for the project's default). A definition's text slot may
///   place `contact_label.1` to `.3` or `contact_place` (a contact table row's labels and place). A device type
///   `busbar` (`{"busbar": {poles?, rated_current?}}`), a wire's `busbar` (the busbar device it is a run of, left out when
///   none) and the settings' `busbar_prefix` (left out for the built-in `WB`). A terminal strip's typed
///   data: `jumper_bars`, `accessories`, `parts`, `terminal_parts`, `offer`, `bar_length`, `marker_card` and
///   `level_labels`; the project settings' `strips` defaults, replacing the free-text strip keys. What a fuse
///   supplies (`serves`, left out when none): a fuse bank's by output number, a single fuse's or fuse terminal's
///   beside its `rating` (`{rating, serves}`). A fuse bank's `marks` (by output number, left out when none): each output's own designation (`F01`, at most 16 characters). A part line's and a loose item's `description`: 1 to 255 characters. A polyline item's `bulges` (`{"<vertex>": <bulge>}`, left out while
///   every segment is straight): its arc segments, as a revision cloud has. A PLC channel point's role (in its key,
///   `.3.U+`) may be `U+`, `U-` or `Uv` (a voltage input, its return, a sensor supply) or `C`, `RES`, `US` or `M` (an IO-Link
///   port's communication point, reserved point, supply and ground). A PLC station's `slots`
///   (1 to 999), `first_slot` (`"0"` or `"1"`) and `start` (`{input?, output?}`, bytes 0 to 65535), and a PLC module's
///   `first_channel` (`"0"` or `"1"`), `pins` (`role` or `channel`) and `channel_bytes` (1 to 32), each left out when it
///   follows the project's, replacing the object-level `plc.*` property keys; a PLC module's own `address_style` (as a
///   station's, left out when it follows its station's). A cable's `type_text` (its type as written,
///   at most 64 characters) and `type_cores` (the core offer its notation names), replacing `type`. A wire's `length`
///   (metres, as a cable's). A cable's `form` (`slash` or `text`, left out when it follows the project's): how it is
///   drawn. A route's `label_at` (a list of millimetres along it from its first point, one per leg whose label was moved, left out for the automatic places): where
///   its wire labels sit. A cable's `cabinet_end` is renamed `from_end`: the device (an id, left out when none) at the cable's From end; every other core's end is placed by what it lands on, not by its own direction.
///   A device's `symbol_links` (left out while empty): `[{"symbols": [<representation id>, …]}]`, each a
///   mechanical link joining 2 to 32 of the device's own symbols, the leading one first; a symbol in two groups, a symbol
///   of another device or a group of one is a read error.
///   A representation's `role` may be `cable-mark`: a mark drawn on a cable's cores (a twist, a screen), a symbol
///   representation of the cable whose definition has no connection points; on anything else, or showing a definition
///   with connection points, a read error.
///   A `panel_layout` page's `view` may hold `cable_entry` (`hidden`; left out when shown). A panel item may be a
///   `busbar` (`{"rail", "from", "to", "part"}`): a bar across the devices on one rail between its two end devices,
///   its length read from their footprints.
///   A `panel_layout` page's `view` `crop` may be `{"rails": {"first", "last"}}`: the band of the face holding two
///   rails (and what lies between), worked out from where they are; one rail named twice is a read error.
/// - 13: checks switched on or off (`checks`, by check name, on the project's settings and its standard; the op
///   `SetCheckSwitch`), the ignored findings (`ignored`, a list of `{check, about, facts, reason}` in `model:project`,
///   each part but `check` left out when empty; the op `SetIgnore`) and a revision's `left_out` (`{ignored, off, potentials}`:
///   what its release's checks did not say). A connector's `ignored` is gone. A potential's `follows_incoming` and
///   `checked`, and a single-phase supply's `line_to_line`, each left out while it says nothing. A terminal
///   strip's `items` (its rail in order, each `{id, kind}` with `terminal_block` or `accessory`), in place of
///   `accessories`, `fuses`, `numbering_at` and `level_labels`; a jumper bar's `ends` (`{item, level?, clamp?}`), in place
///   of `positions`. What the BOM buys: a part line's `packs` (the sizes it is sold in, ascending; 1 is sold singly) and
///   `on_bom` (`listed`, `consumables` or `left_out`), in place of `pack` and `consumable`; a cable's `supplied` (`reel` or
///   `premade`); and the orders typed (`bom_orders`, a list of `{row, order, typed_for}` in `model:project`; the op
///   `SetBomOrder`).
///   A panel layout page's `panel_labels` (`{tag, bom_ref, own}`, left out while a new page's): a look
///   (`inline`, `leader`, `balloon`) or `null` for each, and `own`, a list of `{of, shows, label}`, each label once.
///   A connection point's and a symbol point's `polarity` (`plus` or `minus`, left out when none).
pub const SCHEMA_VERSION: u64 = 13;

/// Longest string in a record (1 MiB).
pub const MAX_STRING: usize = 1 << 20;
/// Most elements in one array (ops per transaction, vertices per polyline, …).
pub const MAX_ARRAY: usize = 1_000_000;
/// Most entries in one object (properties per object, …).
pub const MAX_OBJECT: usize = 100_000;
/// Deepest nesting of arrays and objects.
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TxTag {
    Tx,
}

/// A transaction record before its ops are decoded.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TxRaw {
    #[serde(rename = "type")]
    tag: TxTag,
    seq: u64,
    id: TxId,
    kind: records::TxKind,
    author: records::Author,
    time_ms: Option<u64>,
    label: m::TxLabel,
    prev: String,
    ops: Vec<Value>,
}

/// The op names this build reads: the variants of [`records::Op`], as serde names them. Taken
/// from the enum itself, so an op added there is known here without a second list.
pub(crate) fn op_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<&'static [&'static str]> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: &'static [&'static str] = &[];
        // Serde's derive hands its variant list to `deserialize_enum` before reading anything.
        let _ = records::Op::deserialize(VariantNames(&mut names));
        names
    })
}

/// A deserializer that reads nothing: it keeps the variant names an enum's derive passes to
/// `deserialize_enum` and stops.
struct VariantNames<'a>(&'a mut &'static [&'static str]);

impl<'de> serde::Deserializer<'de> for VariantNames<'_> {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("only an enum's variant names are read"))
    }

    fn deserialize_enum<V: serde::de::Visitor<'de>>(
        self, _name: &'static str, variants: &'static [&'static str], _: V,
    ) -> Result<V::Value, Self::Error> {
        *self.0 = variants;
        Err(serde::de::Error::custom("only an enum's variant names are read"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit unit_struct
        newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// Why a record could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// Not the expected record type (including the reserved `checkpoint`).
    RecordType(String),
    /// Fields missing, unknown or of the wrong type, or values the model cannot hold.
    Parse(String),
    /// An op this build does not know.
    UnknownOp(String),
    /// An op stored in a version this build does not read.
    OpVersion(String),
    /// A size or integer limit.
    Limits(String),
    /// An embedded definition's recorded content hash does not match its content.
    ContentHash(String),
}

/// Encode a model op in the flat form.
///
/// # Errors
/// An integer outside the limits.
pub fn op_value(op: &m::Op) -> Result<Value, FileError> {
    let rec = records::Op::from(op);
    let tagged = serde_json::to_value(&rec).map_err(|e| FileError::json(&e))?;
    let Value::Object(outer) = tagged else { return Err(FileError::OpNotObject) };
    let Some((name, Value::Object(fields))) = outer.into_iter().next() else {
        return Err(FileError::OpNotTagged);
    };
    let mut flat = Map::new();
    flat.insert("op".into(), Value::String(name));
    flat.insert("v".into(), Value::from(records::OP_VERSION));
    flat.extend(fields);
    check_integers(&rec)?;
    Ok(Value::Object(flat))
}

/// Encode a transaction record chained to `prev`.
///
/// # Errors
/// An integer outside the limits.
pub fn tx_value(tx: &m::Transaction, prev: &Hash) -> Result<Value, FileError> {
    if tx.seq > MAX_SAFE_INTEGER || tx.time_ms.is_some_and(|t| t > MAX_SAFE_INTEGER) {
        return Err(FileError::TxLimits(tx.seq));
    }
    let raw = TxRaw {
        tag: TxTag::Tx,
        seq: tx.seq,
        id: tx.id,
        kind: (&tx.kind).into(),
        author: (&tx.author).into(),
        time_ms: tx.time_ms,
        label: tx.label.clone(),
        prev: chain::hex(prev),
        ops: tx.ops.iter().map(op_value).collect::<Result<_, _>>()?,
    };
    serde_json::to_value(&raw).map_err(|e| FileError::json(&e))
}

/// The `type` of a record value.
pub(crate) fn record_type(v: &Value) -> Option<&str> {
    v.get("type").and_then(Value::as_str)
}

/// The `seq` and `prev` of a transaction value, read before full decoding so the chain can be
/// checked on the stored form.
pub(crate) fn seq_and_prev(v: &Value) -> (Option<u64>, Option<&str>) {
    (v.get("seq").and_then(Value::as_u64), v.get("prev").and_then(Value::as_str))
}

/// Decode a transaction record that has passed the frame and chain checks: check op versions
/// and convert to the model.
///
/// # Errors
/// [`DecodeError`] naming the first problem.
pub fn decode_tx(v: &Value) -> Result<m::Transaction, DecodeError> {
    match record_type(v) {
        Some("tx") => {}
        Some("checkpoint") => {
            return Err(DecodeError::RecordType("this file holds a checkpoint record, which this version of ECAD does not read".into()));
        }
        Some(other) => return Err(DecodeError::RecordType(format!("unknown record type {other:?}"))),
        None => return Err(DecodeError::RecordType("record has no type".into())),
    }
    let raw: TxRaw = serde_json::from_value(v.clone()).map_err(|e| DecodeError::Parse(e.to_string()))?;
    if raw.seq > MAX_SAFE_INTEGER || raw.time_ms.is_some_and(|t| t > MAX_SAFE_INTEGER) {
        return Err(DecodeError::Limits("seq or time exceeds 2^53 - 1".into()));
    }
    let mut ops = Vec::with_capacity(raw.ops.len().min(MAX_ARRAY));
    for (i, op) in raw.ops.into_iter().enumerate() {
        ops.push(decode_op(op).map_err(|e| match e {
            DecodeError::Parse(m) => DecodeError::Parse(format!("op {}: {m}", i + 1)),
            other => other,
        })?);
    }
    Ok(m::Transaction { id: raw.id, seq: raw.seq, author: raw.author.into(), label: raw.label, kind: raw.kind.into(), time_ms: raw.time_ms, ops })
}

fn decode_op(v: Value) -> Result<m::Op, DecodeError> {
    let Value::Object(mut obj) = v else { return Err(DecodeError::Parse("an op is not an object".into())) };
    let name = match obj.remove("op") {
        Some(Value::String(s)) => s,
        _ => return Err(DecodeError::Parse("an op has no name".into())),
    };
    if !op_names().contains(&name.as_str()) {
        return Err(DecodeError::UnknownOp(format!("op {name:?} is not known to this build")));
    }
    let version = obj.remove("v").and_then(|v| v.as_u64()).ok_or_else(|| DecodeError::Parse(format!("op {name} has no version")))?;
    check_op_version(&name, version).map_err(|e| DecodeError::OpVersion(e.to_string()))?;
    let mut tagged = Map::new();
    tagged.insert(name, Value::Object(obj));
    let rec: records::Op = serde_json::from_value(Value::Object(tagged)).map_err(|e| DecodeError::Parse(e.to_string()))?;
    check_integers(&rec).map_err(|e| DecodeError::Limits(e.to_string()))?;
    let op = m::Op::try_from(rec).map_err(DecodeError::Parse)?;
    check_content_hash(&op)?;
    Ok(op)
}

/// A content hash is computed, never trusted from the file: an embedded definition's
/// recorded `origin.content_hash` must equal the hash of its content.
fn check_content_hash(op: &m::Op) -> Result<(), DecodeError> {
    let (m::Op::EmbedDefinition { id, definition } | m::Op::RemoveDefinition { id, definition }) = op else {
        return Ok(());
    };
    let Some(origin) = &definition.origin else { return Ok(()) };
    let computed = definition_hash(definition).map_err(|e| DecodeError::Parse(e.to_string()))?;
    if computed != origin.content_hash {
        return Err(DecodeError::ContentHash(format!(
            "definition {id}: recorded content hash {} does not match its content ({})",
            origin.content_hash.hex(),
            computed.hex()
        )));
    }
    Ok(())
}

/// Refuse an op stored in any version but [`records::OP_VERSION`] (pre-v1: no upcasts).
fn check_op_version(name: &str, version: u64) -> Result<(), FileError> {
    if version == records::OP_VERSION { Ok(()) } else { Err(FileError::OpVersion { name: name.to_string(), version }) }
}

/// Integer fields of ops must be exact as doubles.
fn check_integers(op: &records::Op) -> Result<(), FileError> {
    let n = match op {
        records::Op::AddPage { index, .. }
        | records::Op::RemovePage { index, .. }
        | records::Op::AddFolder { index, .. }
        | records::Op::RemoveFolder { index, .. } => *index,
        records::Op::NameVersion { at, .. } | records::Op::UnnameVersion { at, .. } => *at,
        records::Op::EmbedDefinition { definition, .. } | records::Op::RemoveDefinition { definition, .. } => {
            definition.origin.as_ref().map_or(0, |o| o.library_seq)
        }
        _ => 0,
    };
    if n > MAX_SAFE_INTEGER { Err(FileError::Integer(n)) } else { Ok(()) }
}

/// Refuse values beyond the caps before typed decoding.
///
/// # Errors
/// A message naming the cap.
pub(crate) fn check_limits(v: &Value) -> Result<(), FileError> {
    fn walk(v: &Value, depth: usize) -> Result<(), FileError> {
        if depth > MAX_DEPTH {
            return Err(FileError::Depth);
        }
        match v {
            Value::String(s) if s.len() > MAX_STRING => Err(FileError::LongString),
            Value::Array(a) if a.len() > MAX_ARRAY => Err(FileError::LongArray),
            Value::Array(a) => a.iter().try_for_each(|x| walk(x, depth + 1)),
            Value::Object(o) if o.len() > MAX_OBJECT => Err(FileError::BigObject),
            Value::Object(o) => o.iter().try_for_each(|(k, x)| {
                if k.len() > MAX_STRING {
                    return Err(FileError::LongKey);
                }
                walk(x, depth + 1)
            }),
            _ => Ok(()),
        }
    }
    walk(v, 0)
}

/// The content hash of a definition: SHA-256 over the canonical form of its record with
/// `origin` cleared, because the origin records the hash itself.
///
/// # Errors
/// A number without canonical form (not possible for a valid definition).
pub fn definition_hash(d: &m::Definition) -> Result<m::ContentHash, FileError> {
    let mut rec = records::Definition::from(d);
    rec.origin = None;
    let v = serde_json::to_value(&rec).map_err(|e| FileError::json(&e))?;
    let bytes = crate::canonical::canonical(&v)?;
    Ok(m::ContentHash(chain::content_hash(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_other_op_version_is_one_error() {
        assert!(check_op_version("AddPage", records::OP_VERSION).is_ok());
        for v in [0, records::OP_VERSION + 1] {
            assert_eq!(check_op_version("AddPage", v), Err(FileError::OpVersion { name: "AddPage".into(), version: v }));
        }
    }
}
