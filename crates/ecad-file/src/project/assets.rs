//! The files kept beside the history (`assets`): whether one is there, putting a lost one back, and removing those
//! nothing names.
//!
//! # Semantics
//! - An asset is needed while any stored row names its hash: a transaction of any branch (so every undo, redo, point
//!   of History, issued revision and merge), a snapshot, a version. The rows' own text is searched, so a new record
//!   that names an asset is counted without a change here.
//! - Nothing is removed unless every row was read. The steps not saved yet are not in the file: they are saved first.

use std::collections::BTreeSet;

use super::{Project, SaveError};
use crate::chain::Hash;
use crate::schema::key_seq;
use crate::steps::StepRow;
use crate::store::StoreError;
use ecad_model::objects::underlay::{Asset, AssetHash};

/// What removing the unused assets removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Freed {
    /// How many files.
    pub count: usize,
    /// Their size in the file together, which is less than the files' own when they are stored packed.
    pub bytes: u64,
    /// How many are left.
    pub left: usize,
}

/// Characters of a hash as records write it.
const HEX: usize = 64;

/// Take each hash that `text` names out of `unnamed`.
fn cross_off(text: &[u8], unnamed: &mut BTreeSet<Hash>) {
    for run in text.split(|c| !c.is_ascii_hexdigit()).filter(|r| r.len() >= HEX) {
        for part in run.windows(HEX) {
            let hash = std::str::from_utf8(part).ok().map(str::to_ascii_lowercase).and_then(|t| crate::chain::parse_hex(&t));
            if let Some(hash) = hash {
                unnamed.remove(&hash);
            }
        }
    }
}

impl Project {
    /// Whether the file holds the asset `hash`; its bytes are not read.
    ///
    /// # Errors
    /// The engine failed.
    pub fn has_asset(&self, hash: &AssetHash) -> Result<bool, StoreError> {
        self.store.reader()?.has_asset(&hash.0)
    }

    /// Put `asset` in the file when its copy there is lost or damaged. The history is not touched.
    ///
    /// # Errors
    /// The file is read-only; the engine failed.
    pub fn mend_asset(&mut self, asset: &Asset) -> Result<(), SaveError> {
        if let Some(r) = &self.read_only {
            return Err(SaveError::ReadOnly(r.clone()));
        }
        let mut w = self.store.writer()?;
        w.put_asset(&asset.media, &asset.bytes)?;
        w.commit()?;
        Ok(())
    }

    /// Remove the assets no stored row names (see the module docs).
    ///
    /// # Errors
    /// The file is read-only, a row could not be read, or the engine failed: nothing is removed.
    pub fn remove_unused_assets(&mut self) -> Result<Freed, SaveError> {
        if let Some(r) = &self.read_only {
            return Err(SaveError::ReadOnly(r.clone()));
        }
        let r = self.store.reader()?;
        let mut sizes = std::collections::BTreeMap::new();
        let mut unnamed = BTreeSet::new();
        let damaged = |e: crate::FileError| StoreError::Damaged(e.to_string());
        r.raw_rows(|table, key, value| {
            if table == "assets"
                && let Ok(hash) = Hash::try_from(key)
            {
                sizes.insert(hash, value.len() as u64);
                unnamed.insert(hash);
            }
            Ok(())
        })?;
        let all = sizes.len();
        if all > 0 {
            r.raw_rows(|table, key, value| {
                match table {
                    "transactions" => {
                        let key = key.try_into().map_err(|_| StoreError::Damaged("a key of the wrong length".into()))?;
                        for step in StepRow::read(key_seq(key), value).and_then(|r| r.steps()).map_err(damaged)? {
                            cross_off(&step.record, &mut unnamed);
                        }
                    }
                    "chunks" => {
                        let (flag, body) = value.split_first().ok_or_else(|| StoreError::Damaged("an empty chunk row".into()))?;
                        cross_off(&crate::pack::unpack(*flag, body).map_err(damaged)?, &mut unnamed);
                    }
                    "assets" => {}
                    _ => cross_off(value, &mut unnamed),
                }
                Ok(())
            })?;
        }
        drop(r);
        let freed = Freed { count: unnamed.len(), bytes: unnamed.iter().filter_map(|h| sizes.get(h)).sum(), left: all - unnamed.len() };
        if !unnamed.is_empty() {
            let mut w = self.store.writer()?;
            for hash in &unnamed {
                w.remove_asset(hash)?;
            }
            w.commit()?;
        }
        Ok(freed)
    }
}
