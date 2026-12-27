//! What a project file is made of: the bytes of its history by op and of its snapshots by kind of object.
//!
//! # Semantics
//! - **Uncompressed** is the record as it is hashed; **in the file** is what its row takes. A row that holds several ops,
//!   or a block of steps, is shared out between them by their uncompressed size.
//! - What a record holds besides its ops (its number, author, label and chain link) is the line `record`.

use std::collections::BTreeMap;
use std::path::Path;

use ecad_file::compact::{self, Names};
use ecad_file::schema::BranchId;
use serde_json::Value;

/// The bytes of one kind of record.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    pub count: u64,
    pub raw: u64,
    pub stored: f64,
}

/// The sizes of the project file at `path`, by `history <op>` and `snapshot <kind>`, as a table.
///
/// # Errors
/// The file cannot be read.
pub fn table(path: &Path) -> Result<String, String> {
    let store = ecad_file::Store::open(path, false).map_err(|e| e.to_string())?;
    let r = store.reader().map_err(|e| e.to_string())?;
    let engine = |e: ecad_file::FileError| ecad_file::StoreError::Engine(e.to_string());
    let mut sizes: BTreeMap<String, Size> = BTreeMap::new();
    let mut names: BTreeMap<[u8; 32], String> = BTreeMap::new();
    let mut chunks: Vec<(Vec<u8>, u64, u64)> = Vec::new();
    let mut known: Option<(BranchId, Names)> = None;
    r.raw_rows(|table, key, v| {
        match table {
            "transactions" => {
                let steps = ecad_file::steps::StepRow::read(seq_of(key)?, v).and_then(|r| r.steps()).map_err(engine)?;
                let share = v.len() as f64 / steps.iter().map(|s| s.record.len()).sum::<usize>().max(1) as f64;
                let branch = BranchId(*key.first_chunk().ok_or_else(|| ecad_file::StoreError::Engine("a key of the wrong length".into()))?);
                if known.as_ref().is_none_or(|(b, _)| *b != branch) {
                    known = Some((branch, r.names(branch)?));
                }
                let Some((_, words)) = known.as_mut() else { return Ok(()) };
                for step in steps {
                    let value = ecad_file::record::value(&step.record, words).map_err(engine)?;
                    let mut left = step.record.len() as u64;
                    for op in value.get("ops").and_then(Value::as_array).into_iter().flatten() {
                        // Every name in it is known, so this adds none.
                        let raw = compact::write(op, words, 0).map_err(|e| ecad_file::StoreError::Engine(e.to_string()))?.len() as u64;
                        let name = op.get("op").and_then(Value::as_str).unwrap_or("?");
                        add(&mut sizes, format!("history {name}"), raw, raw as f64 * share);
                        left = left.saturating_sub(raw);
                    }
                    add(&mut sizes, "history record".into(), left, left as f64 * share);
                }
            }
            "chunks" => {
                let flag = *v.first().ok_or_else(|| ecad_file::StoreError::Engine("empty chunk".into()))?;
                let raw = ecad_file::pack::unpack(flag, v.get(1..).unwrap_or_default()).map_err(engine)?.len() as u64;
                chunks.push((key.to_vec(), raw, v.len() as u64));
            }
            "versions" => {
                let value: Value = serde_json::from_slice(v).map_err(|e| ecad_file::StoreError::Engine(e.to_string()))?;
                for (name, hash) in value.get("chunks").and_then(Value::as_object).into_iter().flatten() {
                    let kind = name.split(':').take(2).collect::<Vec<_>>();
                    let kind = if kind.first() == Some(&"page") { "page".into() } else { kind.join(":") };
                    if let Some(h) = hash.as_str().and_then(ecad_file::chain::parse_hex) {
                        names.insert(h, kind);
                    }
                }
                add(&mut sizes, "snapshot list".into(), v.len() as u64, v.len() as f64);
            }
            "names" => add(&mut sizes, "history names".into(), v.len() as u64, v.len() as f64),
            _ => {}
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    for (key, raw, stored) in chunks {
        let kind = <[u8; 32]>::try_from(key.as_slice()).ok().and_then(|h| names.get(&h).cloned()).unwrap_or_else(|| "unnamed".into());
        add(&mut sizes, format!("snapshot {kind}"), raw, stored as f64);
    }
    let whole = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let mut out = format!("{:<40} {:>9} {:>14} {:>14}\n", "kind", "count", "uncompressed", "in the file");
    for (kind, s) in &sizes {
        out.push_str(&format!("{kind:<40} {:>9} {:>14} {:>14.0}\n", s.count, s.raw, s.stored));
    }
    for part in ["history", "snapshot"] {
        let of = sizes.iter().filter(|(k, _)| k.starts_with(part)).map(|(_, s)| s);
        let (raw, stored) = of.fold((0, 0.0), |(r, s), x| (r + x.raw, s + x.stored));
        out.push_str(&format!("{:<40} {:>9} {raw:>14} {stored:>14.0}\n", format!("all {part}"), ""));
    }
    out.push_str(&format!("{:<40} {:>9} {:>14} {whole:>14}\n", "the file", "", ""));
    Ok(out)
}

/// The step a `transactions` key names.
pub(crate) fn seq_of(key: &[u8]) -> Result<u64, ecad_file::StoreError> {
    let key = key.try_into().map_err(|_| ecad_file::StoreError::Engine("a key of the wrong length".into()))?;
    Ok(ecad_file::schema::key_seq(key))
}

fn add(sizes: &mut BTreeMap<String, Size>, kind: String, raw: u64, stored: f64) {
    let s = sizes.entry(kind).or_default();
    s.count += 1;
    s.raw += raw;
    s.stored += stored;
}
