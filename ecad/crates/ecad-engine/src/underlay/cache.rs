//! The session's read copies of kept DXFs, by hash: a DXF is read once, and drawing its page never reads it
//! again.
//!
//! # Semantics
//! - [`warm`] reads the DXF of the underlay on the page being drawn, when it is not read yet, from the bytes
//!   the ledger kept or its history's store; [`get`] gives what was read (or why it could not be). Opening a
//!   project reads none. The copies are shared by every project of the process, since a hash names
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

/// Read the DXF of the underlay on `page`, if it is not read yet.
pub fn warm(ledger: &Ledger, page: ecad_model::PageId) {
    let Some((_, u)) = ledger.document().underlay_on(page) else { return };
    let hash = u.dxf;
    let read_already = match CACHE.lock() {
        Ok(c) => c.contains_key(&hash),
        Err(_) => return,
    };
    if !read_already && let Some(asset) = ledger.asset(&hash) {
        put(hash, read(&asset.bytes, &Caps::UNDERLAY).map(Arc::new));
    }
    if let Ok(mut c) = CACHE.lock()
        && c.len() > MAX_KEPT
    {
        let wanted: Vec<AssetHash> = ledger.document().underlays().values().map(|u| u.dxf).collect();
        let spare: Vec<AssetHash> = c.keys().filter(|h| !wanted.contains(h)).copied().collect();
        let over = c.len() - MAX_KEPT;
        for h in spare.into_iter().take(over) {
            c.remove(&h);
        }
    }
}
