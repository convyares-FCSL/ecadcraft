//! An older file made from one of today, and who can open it.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ecad_store::MemoryBackend;

use crate::FileError;
use crate::container::Holds;
use crate::store::Store;
use crate::update::{Row, Upgrade, Upgrades, Work, bring_up, carry_over, project_of, raw, rows_of};
use serde_json::Value;
use std::sync::Arc;

static KNOWN: Mutex<Vec<(PathBuf, Upgrades)>> = Mutex::new(Vec::new());

/// From here on the project files in `folder` are opened as if the program had `upgrades`.
pub fn know(folder: &Path, upgrades: Upgrades) {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner).push((folder.to_path_buf(), upgrades));
}

pub(super) fn of(path: &Path) -> Option<Upgrades> {
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.iter().rev().find(|(folder, _)| path.starts_with(folder)).map(|(_, u)| *u)
}

/// The file of `now` as a program of file version `version` would have written it: `change` turns each row back.
///
/// # Errors
/// `now` does not read, or a row cannot be turned back.
pub fn as_older(now: &Store, version: u64, change: fn(Row, &mut Value), writer: &str) -> Result<Vec<u8>, FileError> {
    let r = now.reader()?;
    let steps = |row: Row, v: &mut Value| {
        if row == Row::Step {
            change(row, v);
        }
        Ok(())
    };
    let work = Work { project: project_of(&r)?, change: &steps };
    let memory = MemoryBackend::new();
    let store = Store::with_backend(memory.clone())?;
    let mut w = store.writer()?;
    carry_over(&r, &mut w)?;
    let (_, chains) = work.history(&r, &mut w, rows_of(&work, &r)?)?;
    for (branch, v) in work.points(&r, &chains)? {
        w.put_version(branch, &v)?;
    }
    for (hash, _, _) in r.chunk_list()? {
        w.put_chunk(&hash, &r.chunk_body(&hash)?)?;
    }
    w.put_facts(Holds::Project, version, writer)?;
    if let Some(cache) = r.meta("cache")? {
        w.put_row("meta", b"cache", &cache)?;
    }
    w.commit()?;
    let r = store.reader()?;
    let mut w = store.writer()?;
    for (table, row) in [("branches", Row::Branch), ("versions", Row::Version)] {
        for (k, stored) in raw(&r, table)? {
            let mut v: Value = serde_json::from_slice(&stored).map_err(|e| FileError::json(&e))?;
            change(row, &mut v);
            w.put_row(table, &k, &serde_json::to_vec(&v).map_err(|e| FileError::json(&e))?)?;
        }
    }
    w.commit()?;
    drop((r, store));
    Ok(memory.bytes())
}

/// The file `old` brought up to date by `upgrades`, in memory.
///
/// # Errors
/// As opening it would say.
pub fn brought(old: &Store, upgrades: &[Upgrade], writer: &str) -> Result<Arc<Store>, FileError> {
    bring_up(old, upgrades, None, writer).map(|m| m.store)
}
