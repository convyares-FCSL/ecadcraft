//! Transaction records as values: the flat op form `{"op": name, "v": n, …}`, version
//! checks and input caps. The project file and the recovery journal store every
//! transaction as one such record, in the compact form ([`crate::compact`]).

use ecad_model as m;
use ecad_model::TxId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::FileError;
use crate::canonical::MAX_SAFE_INTEGER;
use crate::chain;
use crate::compact::{self, Names, Once};
use crate::records;

/// Meaning of record contents this build reads and writes, written to the file's `schema_version`
/// meta. **It moves once per release**: the first change of the file format after a release (a record's
/// fields or meaning, an op, a canonical form, a model type's shape as a snapshot chunk stores it) bumps
/// it, and later ones in that release keep the number. A file of any other number does not open as it is
/// ([`crate::project::OtherVersion`]). A test pins this number with two hashes of the golden fixture, its
/// last transaction and its snapshot's chunks (the crate doc says what they cover), so no change of the
/// format goes by unseen.
///
/// What the records hold, field by field, is in `docs/reference/file-format.md`.
pub const SCHEMA_VERSION: u64 = 21;

/// The file version of the first public release: the oldest one that later releases bring up to date. It never moves again once that
/// release is out.
pub const FIRST_VERSION: u64 = 21;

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
    let rec = records::Op::of(op).map_err(|e| FileError::json(&e))?;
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

/// Encode a transaction record.
///
/// # Errors
/// An integer outside the limits.
pub fn tx_value(tx: &m::Transaction) -> Result<Value, FileError> {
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
        ops: tx.ops.iter().map(op_value).collect::<Result<_, _>>()?,
    };
    serde_json::to_value(&raw).map_err(|e| FileError::json(&e))
}

/// The bytes of `tx`'s record. `names`, those of the steps before it, gets the ones it brings.
///
/// # Errors
/// As [`tx_value`]; `names` is then as it was.
pub fn bytes(tx: &m::Transaction, names: &mut Names) -> Result<Vec<u8>, FileError> {
    value_bytes(&tx_value(tx)?, names, tx.seq)
}

/// [`bytes`] of step `seq` whose record is `v`.
///
/// # Errors
/// A value the compact form cannot say; `names` is then as it was.
pub(crate) fn value_bytes(v: &Value, names: &mut Names, seq: u64) -> Result<Vec<u8>, FileError> {
    compact::write(&Step(v), names, seq).map_err(|e| FileError::Compact(e.to_string()))
}

/// A record as its step is written: the same value, each library in it a [`Once`].
struct Step<'a>(&'a Value);

impl Serialize for Step<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Value::Object(fields) = self.0 else { return self.0.serialize(s) };
        s.collect_map(fields.iter().map(|(name, v)| (name, StepField(v))))
    }
}

/// A field of a record: its ops, or a value as it is.
struct StepField<'a>(&'a Value);

impl Serialize for StepField<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Array(ops) => s.collect_seq(ops.iter().map(StepOp)),
            v => v.serialize(s),
        }
    }
}

struct StepOp<'a>(&'a Value);

impl Serialize for StepOp<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0.get("op").and_then(Value::as_str) {
            Some("SetLibrary") => Once(self.0).serialize(s),
            _ => self.0.serialize(s),
        }
    }
}

/// The record in `bytes` as a value, which says all that it holds, read with the `names` of its branch.
///
/// # Errors
/// The bytes are not a value, or use a name that is not known.
pub fn value(bytes: &[u8], names: &Names) -> Result<Value, FileError> {
    compact::read(bytes, names).map_err(|e| FileError::NotARecord(e.to_string()))
}

/// When the step in `bytes` was made; the rest of the record is passed over.
///
/// # Errors
/// The bytes are not a value, or use a name that is not known.
pub(crate) fn time_ms(bytes: &[u8], names: &Names) -> Result<Option<u64>, FileError> {
    #[derive(Deserialize)]
    struct Time {
        time_ms: Option<u64>,
    }
    compact::read::<Time>(bytes, names).map(|t| t.time_ms).map_err(|e| FileError::NotARecord(e.to_string()))
}

/// `tx` as the file records it: what [`decode_tx`] gives for its record.
///
/// # Errors
/// As [`tx_value`], and a value that does not read back.
pub fn recorded(tx: &m::Transaction) -> Result<m::RecordedTx, FileError> {
    let ops = tx.ops.iter().map(|op| {
        let rec = records::Op::of(op).map_err(|e| FileError::json(&e))?;
        rec.recorded().map_err(|e| FileError::Decode(DecodeError::Parse(e.to_string())))
    });
    let ops = ops.collect::<Result<_, FileError>>()?;
    Ok(m::RecordedTx { id: tx.id, seq: tx.seq, author: tx.author.clone(), label: tx.label.clone(), kind: tx.kind, time_ms: tx.time_ms, ops })
}

/// The `type` of a record value.
pub(crate) fn record_type(v: &Value) -> Option<&str> {
    v.get("type").and_then(Value::as_str)
}

/// The `seq` of a transaction value, read before full decoding.
pub(crate) fn seq_of(v: &Value) -> Option<u64> {
    v.get("seq").and_then(Value::as_u64)
}

/// Decode a transaction record that has passed the frame and chain checks: check op versions
/// and convert to the model. A change of an object stays the fields it changed: the state it applies to makes it whole
/// ([`m::RecordedOp::into_op`]).
///
/// # Errors
/// [`DecodeError`] naming the first problem.
pub fn decode_tx(v: &Value) -> Result<m::RecordedTx, DecodeError> {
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
    Ok(m::RecordedTx { id: raw.id, seq: raw.seq, author: raw.author.into(), label: raw.label, kind: raw.kind.into(), time_ms: raw.time_ms, ops })
}

fn decode_op(v: Value) -> Result<m::RecordedOp, DecodeError> {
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
    let op = rec.recorded().map_err(|e| DecodeError::Parse(e.to_string()))?;
    if let m::RecordedOp::Whole(op) = &op {
        check_content_hash(op)?;
    }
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

/// Refuse an op stored in any version but [`records::OP_VERSION`].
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
    content_hash(&rec)
}

/// The content hash of `value`: SHA-256 over its canonical form ([`crate::canonical`]), so the order of its fields and how it is
/// stored don't count.
///
/// # Errors
/// A number without canonical form, or a type that JSON cannot say.
pub fn content_hash<T: serde::Serialize>(value: &T) -> Result<m::ContentHash, FileError> {
    let v = serde_json::to_value(value).map_err(|e| FileError::json(&e))?;
    Ok(m::ContentHash(chain::content_hash(&crate::canonical::canonical(&v)?)))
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
