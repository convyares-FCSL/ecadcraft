//! Text views of a version 2 file: its tables, branches, log, versions and chunks. Reads only; never changes the
//! file.

use ecad_file::chain;
use ecad_file::compact::{self, Names};
use ecad_file::pack;
use ecad_file::schema::{AssetRow, BranchId, RowKind, key_seq};
use ecad_file::steps::{BLOCK_RAW, BLOCK_ZSTD, Place, StepRow};
use ecad_file::{Reader, Store, StoreError};
use ecad_library::file::Shown;
use serde_json::{Value, json};

/// Lower-case hex of `b`.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The name of a stored compression flag.
pub fn flag_name(f: u8) -> &'static str {
    match f {
        pack::RAW => "raw",
        pack::ZSTD => "zstd",
        BLOCK_RAW => "block, raw",
        BLOCK_ZSTD => "block, zstd",
        _ => "unknown",
    }
}

/// Row counts and sizes of every table, one line each.
///
/// # Errors
/// The file cannot be read.
pub fn tables(store: &Store) -> Result<String, StoreError> {
    let r = store.reader()?;
    let stats = Shown::of(&r).map_or_else(|| r.stats(), |l| l.stats())?;
    let mut s = format!("{:<13} {:>10} {:>14} {:>12} {:>12}\n", "table", "rows", "stored bytes", "metadata", "fragmented");
    for t in stats {
        s.push_str(&format!("{:<13} {:>10} {:>14} {:>12} {:>12}\n", t.name, t.rows, t.stored_bytes, t.metadata_bytes, t.fragmented_bytes));
    }
    s.push_str("\nmeta:\n");
    for (k, v) in r.meta_all()? {
        s.push_str(&format!("  {k} = {}\n", String::from_utf8_lossy(&v)));
    }
    Ok(s)
}

/// The branch tree: each branch with its parent, fork point, head and status.
///
/// # Errors
/// The file cannot be read.
pub fn branches(store: &Store) -> Result<String, StoreError> {
    let r = store.reader()?;
    let mut s = String::new();
    for (id, b) in r.branches()? {
        let steps = r.step_count(id)?;
        s.push_str(&format!(
            "{} ({}) {:?}{}\n  head {} {}\n  {} steps{}\n",
            b.name,
            id.hex(),
            b.status,
            if b.release_line { ", release line" } else { "" },
            b.head.seq,
            b.head.chain,
            steps,
            match (&b.parent, &b.fork_point) {
                (Some(p), Some(f)) => format!(", forked from {} after {} ({})", p.hex(), f.seq, f.chain),
                _ => ", from the project root".into(),
            }
        ));
    }
    Ok(s)
}

/// The branch `text` names: its ID (32 hex digits), or its name. A name that more than one
/// branch has (an archived one and an open one may share it) is refused, listing their IDs:
/// never a guess.
pub fn branch_named(r: &Reader, text: &str) -> Result<BranchId, StoreError> {
    let all = r.branches()?;
    if let Some(id) = BranchId::parse(text)
        && all.iter().any(|(i, _)| *i == id)
    {
        return Ok(id);
    }
    let named: Vec<&(BranchId, ecad_file::schema::BranchRecord)> = all.iter().filter(|(_, b)| b.name == text).collect();
    match named.as_slice() {
        [(id, _)] => Ok(*id),
        [] => Err(StoreError::Damaged(format!("there is no branch named {text:?}"))),
        many => {
            let ids: Vec<String> = many.iter().map(|(id, b)| format!("{} ({:?})", id.hex(), b.status)).collect();
            Err(StoreError::Refused(format!("{} branches are named {text:?}; give one of their IDs: {}", many.len(), ids.join(", "))))
        }
    }
}

/// The row a step is stored in, in words.
fn place_text(p: &Place) -> String {
    match p.block {
        Some((first, last)) => format!("in the block of {first} to {last}, {} stored bytes ({})", p.bytes, flag_name(p.flag)),
        None => format!("{} stored bytes ({})", p.bytes, flag_name(p.flag)),
    }
}

/// The last `last` transactions of branch `name`, decompressed and readable (one JSON record a
/// line, with its stored size and compression).
///
/// # Errors
/// The file cannot be read, or there is no such branch.
pub fn log(store: &Store, name: &str, last: u64) -> Result<String, StoreError> {
    let r = store.reader()?;
    let id = branch_named(&r, name)?;
    let head = r.last_seq(id)?.unwrap_or(0);
    let from = head.saturating_sub(last.max(1)) + 1;
    let mut s = String::new();
    let names = r.names(id).unwrap_or_default();
    for step in r.stored_steps(id, from..=head)? {
        let step = step.map_err(|u| StoreError::Damaged(u.error.to_string()))?;
        let record = record_json(&step.record, &names);
        s.push_str(&format!(
            "# {}: {}, {} bytes of record, {} as JSON, chain {}\n{}\n",
            step.seq,
            place_text(&step.place),
            step.record.len(),
            crate::sizes::json_size(&record),
            chain::hex(&step.chain),
            record
        ));
    }
    Ok(s)
}

/// Every version row: kind, name, point, number of chunks, release data.
///
/// # Errors
/// The file cannot be read.
pub fn versions(store: &Store) -> Result<String, StoreError> {
    let r = store.reader()?;
    let mut s = String::new();
    for (id, b) in r.branches()? {
        for kind in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto, RowKind::Merge] {
            for v in r.versions(id, kind)? {
                if let Some(m) = &v.merge {
                    s.push_str(&format!("{} Merge at {} from {} at {}\n", b.name, v.point.seq, m.source, m.source_head.seq));
                    continue;
                }
                s.push_str(&format!(
                    "{} {} {:?} at {} ({} chunks, undo {} / redo {}){}\n",
                    b.name,
                    v.kind.name(),
                    v.name,
                    v.point.seq,
                    v.chunks.len(),
                    v.undo.len(),
                    v.redo.len(),
                    v.release.as_ref().map_or(String::new(), |rel| format!(" release {:?}", rel.revision))
                ));
            }
        }
    }
    Ok(s)
}

/// One chunk, decompressed and pretty-printed, with its stored size and compression.
///
/// # Errors
/// The file cannot be read, the hash is malformed, or no such chunk is stored.
pub fn chunk(store: &Store, hash: &str) -> Result<String, StoreError> {
    let h = chain::parse_hex(hash).ok_or_else(|| StoreError::Damaged(format!("{hash:?} is not a chunk hash")))?;
    let r = store.reader()?;
    let (flag, stored) = r.chunk(&h)?.ok_or_else(|| StoreError::Damaged(format!("no chunk {hash}")))?;
    let body = r.chunk_body(&h)?;
    let value = record_json(&body, &Names::default());
    let (json, pretty) = (crate::sizes::json_size(&value), serde_json::to_string_pretty(&value).unwrap_or_default());
    let (stored, flag, plain) = (stored.len() + 1, flag_name(flag), body.len());
    Ok(format!("chunk {hash}: {stored} stored bytes ({flag}), {plain} bytes uncompressed, {json} as JSON, hash verified\n{pretty}\n"))
}

/// How much of a text asset the readable form shows.
pub const ASSET_TEXT: usize = 4096;

/// A step's record or a chunk's body as JSON, which says all it holds; why not, as text, when it does not read.
pub fn record_json(bytes: &[u8], names: &Names) -> Value {
    compact::read(bytes, names).unwrap_or_else(|e| Value::String(format!("does not read: {e}")))
}

/// The names that the steps under the `transactions` key `key` are read with; none for another table's row.
pub fn names_of(r: &Reader, table: &str, key: &[u8]) -> Names {
    let branch = key.first_chunk::<16>().filter(|_| table == "transactions");
    branch.and_then(|b| r.names(BranchId(*b)).ok()).unwrap_or_default()
}

/// The flag and readable form of the value stored under `key`, by table; `names` as [`names_of`] gives them. A block of steps
/// shows every step in it.
///
/// # Errors
/// The value does not decode as its table's rows do.
pub fn decode_raw(table: &str, key: &[u8], value: &[u8], names: &Names) -> Result<(Option<u8>, Value), String> {
    let json_of = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(b).into()));
    Ok(match table {
        "meta" | "branches" | "versions" => (None, json_of(value)),
        "names" => {
            let list = Names::of_row(value).map_err(|e| e.to_string())?;
            let texts: Vec<Value> = list.texts().enumerate().map(|(n, (text, seq))| json!({"number": n, "name": text, "from_step": seq})).collect();
            let sessions: Vec<Value> =
                list.sessions().enumerate().map(|(n, (s, seq))| json!({"number": n, "session": format!("{s:016x}"), "from_step": seq})).collect();
            (None, json!({"names": texts, "sessions": sessions}))
        }
        "transactions" => {
            let seq = key_seq(key.try_into().map_err(|_| "a key of the wrong length")?);
            let row = StepRow::read(seq, value).map_err(|e| e.to_string())?;
            let steps = row.steps().map_err(|e| e.to_string())?;
            match row {
                StepRow::Step { flag, chain, .. } => {
                    let record = steps.first().map(|s| record_json(&s.record, names));
                    (Some(flag), json!({"chain": chain::hex(&chain), "record": record}))
                }
                StepRow::Block { first, last, flag, before, chain, .. } => {
                    let steps: Vec<Value> =
                        steps.iter().map(|s| json!({"seq": s.seq, "chain": chain::hex(&s.chain), "record": record_json(&s.record, names)})).collect();
                    let block =
                        json!({"first": first, "last": last, "chain_before": chain::hex(&before), "chain": chain::hex(&chain), "steps": steps});
                    (Some(flag), block)
                }
            }
        }
        "chunks" => {
            let flag = *value.first().ok_or("an empty chunk row")?;
            let body = pack::unpack(flag, value.get(1..).unwrap_or_default()).map_err(|e| e.to_string())?;
            (Some(flag), record_json(&body, &Names::default()))
        }
        "assets" => {
            let row = AssetRow::read(value).map_err(|e| e.to_string())?;
            let (media, bytes) = (row.media, row.bytes().map_err(|e| e.to_string())?);
            // A text file (a DXF, a part view, a test) shows its first 4 kB, so the kept copy is never a black box.
            let texts = [
                ecad_model::objects::underlay::DXF_MEDIA,
                ecad_model::objects::panel::in_3d::PART_VIEW_MEDIA,
                ecad_model::objects::attachment::MEDIA,
            ];
            let is_text = texts.contains(&media);
            let text = (media.starts_with("text/") || is_text)
                .then(|| String::from_utf8_lossy(bytes.get(..bytes.len().min(ASSET_TEXT)).unwrap_or_default()).into_owned());
            match text {
                Some(t) => (Some(row.flag), json!({"media_type": media, "bytes": bytes.len(), "text": t})),
                None => (Some(row.flag), json!({"media_type": media, "bytes": bytes.len()})),
            }
        }
        other => {
            let read = Shown::readable(other, value).ok_or_else(|| format!("unknown table {other}"))?.map_err(|e| e.to_string())?;
            (Shown::flag(other, value), read)
        }
    })
}
