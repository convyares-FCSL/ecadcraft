//! A file as storage that is only read: what redb writes to it stays in memory and is gone with the handle. A write can
//! so be tried on a file without touching it ([`crate::db::Database::open_dry`]).
//!
//! Excludes keeping anything: a handle on it is for asking one question.

use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::sync::{Mutex, PoisonError};

use redb::{BackendError, StorageBackend};

/// The bytes redb reads and writes at a time, or a multiple of it: its page size.
const PAGE: usize = 4096;

/// How much of the file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    /// Every byte asked for.
    Whole,
    /// Of a row too large for a page, only the first page, which has its key and its place in the file. The rest is
    /// zeros.
    FirstPages,
}

/// The file `under`, and what was written on top of it.
#[derive(Debug)]
pub(crate) struct DryRun {
    under: Box<dyn StorageBackend>,
    reads: Reads,
    top: Mutex<Top>,
}

#[derive(Debug)]
struct Top {
    len: u64,
    /// The file ends here for what was not written: it may have been cut and made longer again.
    under_len: u64,
    pages: BTreeMap<u64, Box<[u8; PAGE]>>,
}

impl DryRun {
    pub(crate) fn new(under: Box<dyn StorageBackend>, reads: Reads) -> io::Result<Self> {
        let len = under.len()?;
        Ok(Self { under, reads, top: Mutex::new(Top { len, under_len: len, pages: BTreeMap::new() }) })
    }

    fn locks(&self) -> Result<&dyn StorageBackend, BackendError> {
        if self.reads == Reads::FirstPages { Ok(&*self.under) } else { Err(BackendError::Unsupported) }
    }

    /// What the file has at `offset`; zeros after its end.
    fn read_under(&self, offset: u64, out: &mut [u8], under_len: u64) -> io::Result<()> {
        let there = usize::try_from(under_len.saturating_sub(offset)).unwrap_or(usize::MAX).min(out.len());
        let wanted = if self.reads == Reads::FirstPages { there.min(PAGE) } else { there };
        out.fill(0);
        match out.get_mut(..wanted) {
            Some(part) if !part.is_empty() => self.under.read(offset, part),
            _ => Ok(()),
        }
    }
}

/// The pages that `len` bytes at `offset` touch: for each its number, where in it the bytes begin, and where in the bytes.
fn pages(offset: u64, len: usize) -> impl Iterator<Item = (u64, usize, std::ops::Range<usize>)> {
    let mut done = 0usize;
    std::iter::from_fn(move || {
        let left = len.checked_sub(done).filter(|n| *n > 0)?;
        let at = offset.checked_add(done as u64)?;
        let (page, within) = (at / PAGE as u64, usize::try_from(at % PAGE as u64).ok()?);
        let n = left.min(PAGE - within);
        let part = done..done + n;
        done += n;
        Some((page, within, part))
    })
}

impl StorageBackend for DryRun {
    fn len(&self) -> io::Result<u64> {
        Ok(self.top.lock().unwrap_or_else(PoisonError::into_inner).len)
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let top = self.top.lock().unwrap_or_else(PoisonError::into_inner);
        if offset.checked_add(out.len() as u64).is_none_or(|end| end > top.len) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.read_under(offset, out, top.under_len)?;
        if top.pages.is_empty() {
            return Ok(());
        }
        for (page, within, part) in pages(offset, out.len()) {
            if let Some(p) = top.pages.get(&page)
                && let (Some(from), Some(to)) = (p.get(within..within + part.len()), out.get_mut(part))
            {
                to.copy_from_slice(from);
            }
        }
        Ok(())
    }

    fn set_len(&self, len: u64) -> io::Result<()> {
        let mut top = self.top.lock().unwrap_or_else(PoisonError::into_inner);
        if len < top.len {
            top.under_len = top.under_len.min(len);
            top.pages.retain(|p, _| p.saturating_mul(PAGE as u64) < len);
            let within = usize::try_from(len % PAGE as u64).unwrap_or(0);
            if let Some(cut) = top.pages.get_mut(&(len / PAGE as u64)).and_then(|p| p.get_mut(within..)) {
                cut.fill(0);
            }
        }
        top.len = len;
        Ok(())
    }

    fn sync_data(&self) -> io::Result<()> {
        Ok(())
    }

    fn write(&self, offset: u64, data: &[u8]) -> io::Result<()> {
        let mut top = self.top.lock().unwrap_or_else(PoisonError::into_inner);
        for (page, within, part) in pages(offset, data.len()) {
            if !top.pages.contains_key(&page) {
                let mut fresh = Box::new([0u8; PAGE]);
                if part.len() < PAGE {
                    self.read_under(page * PAGE as u64, &mut fresh[..], top.under_len)?;
                }
                top.pages.insert(page, fresh);
            }
            if let Some(to) = top.pages.get_mut(&page).and_then(|p| p.get_mut(within..within + part.len()))
                && let Some(from) = data.get(part)
            {
                to.copy_from_slice(from);
            }
        }
        Ok(())
    }

    fn close(&self) -> io::Result<()> {
        self.under.close()
    }

    // Reading takes the locks any reader takes, so that a session writing the file is noticed. A write that is only tried
    // needs none: it writes nothing, and the locks of a writer would keep others out.
    fn try_lock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<bool, BackendError> {
        self.locks()?.try_lock_range(start, end)
    }

    fn try_lock_shared_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<bool, BackendError> {
        self.locks()?.try_lock_shared_range(start, end)
    }

    fn lock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<(), BackendError> {
        self.locks()?.lock_range(start, end)
    }

    fn lock_shared_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<(), BackendError> {
        self.locks()?.lock_shared_range(start, end)
    }

    fn unlock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<(), BackendError> {
        self.locks()?.unlock_range(start, end)
    }

    fn query_lock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<bool, BackendError> {
        self.locks()?.query_lock_range(start, end)
    }
}
