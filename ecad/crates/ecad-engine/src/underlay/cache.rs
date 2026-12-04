//! The session's read copies of kept DXFs, by hash: a DXF is read once, and drawing its page never reads it
//! again.
//!
//! # Semantics
//! - [`warm`] reads, from the ledger's kept bytes, every underlay's DXF not read yet; [`get`] gives what was
//!   read (or why it could not be). The copies are shared by every project of the process, since a hash names
//!   the same bytes everywhere.
//! - At most [`MAX_KEPT`] copies are kept; past that the copies no underlay of the warming project names go first.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex};

use ecad_model::Ledger;
use ecad_model::objects::underlay::AssetHash;

use crate::ProjectError;
use crate::import::dxf::{Caps, Read, read};

/// Most read copies kept at once.
pub const MAX_KEPT: usize = 16;

/// A DXF as read, or why it could not be.
pub type Copy = Result<Arc<Read>, ProjectError>;

static CACHE: LazyLock<Mutex<BTreeMap<AssetHash, Copy>>> = LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// The read copy of the DXF with `hash`, when it was read.
pub fn get(hash: &AssetHash) -> Option<Copy> {
    CACHE.lock().ok().and_then(|c| c.get(hash).cloned())
}

/// Keep `copy` as the read copy of `hash`.
pub fn put(hash: AssetHash, copy: Copy) {
    if let Ok(mut c) = CACHE.lock() {
        c.insert(hash, copy);
    }
}

/// Read every DXF the ledger's underlays name that is not read yet, from its kept bytes.
pub fn warm(ledger: &Ledger) {
    let wanted: Vec<AssetHash> = ledger.document().underlays().values().map(|u| u.dxf).collect();
    if wanted.is_empty() {
        return;
    }
    let missing: Vec<AssetHash> = match CACHE.lock() {
        Ok(c) => wanted.iter().filter(|h| !c.contains_key(h)).copied().collect(),
        Err(_) => return,
    };
    for hash in missing {
        let Some(asset) = ledger.kept_asset(&hash) else { continue };
        let copy = read(&asset.bytes, &Caps::UNDERLAY).map(Arc::new);
        put(hash, copy);
    }
    if let Ok(mut c) = CACHE.lock()
        && c.len() > MAX_KEPT
    {
        let spare: Vec<AssetHash> = c.keys().filter(|h| !wanted.contains(h)).copied().collect();
        let over = c.len() - MAX_KEPT;
        for h in spare.into_iter().take(over) {
            c.remove(&h);
        }
    }
}
