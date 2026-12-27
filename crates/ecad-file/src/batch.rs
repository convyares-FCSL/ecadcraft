//! What one save writes, as rows made before anything is written: the thread that owns the project makes them,
//! and any thread puts them in the file, in one write transaction.

use ecad_model::objects::underlay::Asset;

use crate::chain::Hash;
use crate::compact::Names;
use crate::project::{SaveError, Saved};
use crate::schema::{BranchId, BranchRecord, RowKind, VersionRecord};
use crate::store::Writer;

/// One row of a save.
#[derive(Debug)]
pub(crate) enum Row {
    /// A transaction's record, uncompressed, with its chain value.
    Tx {
        branch: BranchId,
        seq: u64,
        chain: Hash,
        record: Vec<u8>,
    },
    /// The names the branch's steps use, when the save's own steps brought new ones.
    Names {
        branch: BranchId,
        names: Names,
    },
    /// The steps up to `upto` that are rows of their own go into blocks. After the save's own steps.
    Pack {
        branch: BranchId,
        upto: u64,
        /// The chain value before the branch's first step.
        seed: Hash,
    },
    Asset {
        hash: Hash,
        asset: Asset,
    },
    Chunk {
        hash: Hash,
        body: Vec<u8>,
    },
    Version {
        branch: BranchId,
        record: Box<VersionRecord>,
    },
    /// The description of a version written before it in the same save.
    Describe {
        branch: BranchId,
        kind: RowKind,
        name: String,
        text: String,
    },
    RemoveVersion {
        branch: BranchId,
        kind: RowKind,
        name: String,
    },
    Branch {
        branch: BranchId,
        record: Box<BranchRecord>,
    },
    Meta {
        name: &'static str,
        value: serde_json::Value,
    },
}

impl Row {
    /// Put the row in `w`, counting what it wrote in `saved`.
    ///
    /// # Errors
    /// The row breaks an append-only rule, or the engine failed.
    fn put(self, w: &mut Writer, saved: &mut Saved) -> Result<(), SaveError> {
        match self {
            Row::Tx { branch, seq, chain, record } => saved.bytes += w.append_tx(branch, seq, &chain, &record)?,
            Row::Names { branch, names } => saved.bytes += w.put_names(branch, &names)?,
            Row::Pack { branch, upto, seed } => saved.bytes += w.pack_steps(branch, upto, &seed)?,
            Row::Asset { hash, asset } => {
                let (kept, n) = w.put_asset(&asset.media, &asset.bytes)?;
                if kept != hash {
                    return Err(SaveError::Encode(crate::FileError::MissingAsset(ecad_model::objects::underlay::AssetHash(hash).hex())));
                }
                saved.bytes += n;
            }
            Row::Chunk { hash, body } => {
                let n = w.put_chunk(&hash, &body)?;
                saved.bytes += n;
                saved.chunks_written += usize::from(n > 0);
            }
            Row::Version { branch, record } => w.put_version(branch, &record)?,
            Row::Describe { branch, kind, name, text } => w.describe_version(branch, kind, &name, &text)?,
            Row::RemoveVersion { branch, kind, name } => w.remove_version(branch, kind, &name)?,
            Row::Branch { branch, record } => w.put_branch(branch, &record)?,
            Row::Meta { name, value } => w.set_meta(name, &value)?,
        }
        Ok(())
    }
}

/// Put every row of `rows` in `w`, in order.
///
/// # Errors
/// As [`Row::put`]; nothing is committed.
pub(crate) fn put_all(rows: Vec<Row>, w: &mut Writer, saved: &mut Saved) -> Result<(), SaveError> {
    rows.into_iter().try_for_each(|r| r.put(w, saved))
}
