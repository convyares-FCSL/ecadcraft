//! The one place where stored steps are read, and how they are laid out: a step in a row of its own, or up to
//! [`BLOCK_STEPS`] of them packed together in a block. Whoever reads steps gets the same records and chain values either way.
//!
//! # Semantics
//! - A **step row** is `flag ‖ chain value ‖ body`, under its own `seq`. It does not say the chain value before it, so it is
//!   checked against the row before ([`Reader::steps`]).
//! - A **block row** is `flag ‖ chain value after its last step ‖ number of steps ‖ chain value before its first step ‖
//!   body`, under its last step's `seq`. Its body is each step's length (`u32`, little endian) and record. It is unpacked
//!   whole, and its chain is worked out from its first value to its last: a block that does not fit is refused whole.
//! - Every length and count read is checked against the bytes that are there before anything is taken for it.
//!
//! Excludes what a record says ([`crate::record`]) and when steps are packed ([`crate::store::Writer::pack_steps`]).

use std::ops::RangeInclusive;

use crate::chain::{self, Hash};
use crate::compact::{self, Names};
use crate::schema::BranchId;
use crate::store::{Reader, StoreError};
use crate::{FileError, pack};

/// Flag of a block row whose body is stored as it is.
pub const BLOCK_RAW: u8 = 2;
/// Flag of a block row whose body is a Zstandard frame.
pub const BLOCK_ZSTD: u8 = 3;
/// Most steps in a block: what one damaged place can take.
pub const BLOCK_STEPS: usize = 64;
/// Most bytes of a block's body, unpacked. A step too large for it stays a row of its own.
pub const BLOCK_BYTES: usize = 4 << 20;
/// Bytes before a block's body.
const BLOCK_HEAD: usize = 1 + 32 + 1 + 32;
/// Bytes of a record's length in a block.
const LENGTH: usize = 4;

/// A `transactions` row, its body as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepRow<'a> {
    /// One step.
    Step { seq: u64, flag: u8, chain: Hash, body: &'a [u8] },
    /// The steps `first` to `last`, packed together.
    Block { first: u64, last: u64, flag: u8, before: Hash, chain: Hash, body: &'a [u8] },
}

/// A step as it is stored: its record, unpacked, and where it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub seq: u64,
    /// Its chain value: as its row says, or worked out through its block.
    pub chain: Hash,
    /// Its record, in the compact form.
    pub record: Vec<u8>,
    pub place: Place,
    /// The chain value before it that `chain` was worked out from, when its block gave it.
    linked: Option<Hash>,
}

/// The row a step is stored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The first byte of the row.
    pub flag: u8,
    /// The size of the row.
    pub bytes: usize,
    /// The first and last step of the block it is packed in; `None` for a row of its own.
    pub block: Option<(u64, u64)>,
}

/// Steps of a range of rows that do not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub first: u64,
    pub last: u64,
    pub error: FileError,
}

/// What reading a range of steps gave: the steps from its start up to the first that is missing or does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    /// The chain value before the first step asked for.
    pub before: Hash,
    pub steps: Vec<Step>,
    /// The step that ended the reading before the range's end, and why.
    pub stopped: Option<(u64, FileError)>,
}

impl Steps {
    /// The chain value after the last step read.
    pub fn after(&self) -> Hash {
        self.steps.last().map_or(self.before, |s| s.chain)
    }

    /// The steps, when all that were asked for are there.
    ///
    /// # Errors
    /// Why the reading stopped, naming the step.
    pub fn whole(self) -> Result<Vec<Step>, FileError> {
        match self.stopped {
            None => Ok(self.steps),
            Some((seq, error)) => Err(FileError::Step { seq, error: Box::new(error) }),
        }
    }
}

fn hash_at(v: &[u8], at: usize) -> Option<Hash> {
    v.get(at..)?.first_chunk::<32>().copied()
}

impl<'a> StepRow<'a> {
    /// The row under the key `seq`.
    ///
    /// # Errors
    /// Shorter than its fixed part, or a block of a number of steps no block has.
    pub fn read(seq: u64, value: &'a [u8]) -> Result<Self, FileError> {
        let short = || FileError::TxRowShort(value.len());
        let (flag, chain) = value.first().copied().zip(hash_at(value, 1)).ok_or_else(short)?;
        if !matches!(flag, BLOCK_RAW | BLOCK_ZSTD) {
            return Ok(StepRow::Step { seq, flag, chain, body: value.get(33..).ok_or_else(short)? });
        }
        let (count, before) = value.get(33).copied().zip(hash_at(value, 34)).ok_or_else(short)?;
        let body = value.get(BLOCK_HEAD..).ok_or_else(short)?;
        let first = (1..=BLOCK_STEPS).contains(&usize::from(count)).then(|| seq.checked_sub(u64::from(count) - 1)).flatten();
        let first = first.filter(|f| *f > 0).ok_or(FileError::BlockCount { last: seq, count })?;
        Ok(StepRow::Block { first, last: seq, flag, before, chain, body })
    }

    /// The first step in the row.
    pub fn first(&self) -> u64 {
        match self {
            StepRow::Step { seq, .. } => *seq,
            StepRow::Block { first, .. } => *first,
        }
    }

    /// The last step in the row, which is its key.
    pub fn last(&self) -> u64 {
        match self {
            StepRow::Step { seq, .. } => *seq,
            StepRow::Block { last, .. } => *last,
        }
    }

    /// The chain value after the last step in the row, as the row says.
    pub fn chain(&self) -> Hash {
        match self {
            StepRow::Step { chain, .. } | StepRow::Block { chain, .. } => *chain,
        }
    }

    /// How many steps the row holds.
    pub fn count(&self) -> u64 {
        self.last() - self.first() + 1
    }

    /// The unpacked bytes of the row's body: a record, or the lengths and records of a block.
    ///
    /// # Errors
    /// An unknown flag, a damaged frame, or more bytes than such a row holds.
    pub fn unpacked(&self) -> Result<Vec<u8>, FileError> {
        match self {
            StepRow::Step { flag, body, .. } => pack::unpack(*flag, body),
            StepRow::Block { flag, body, .. } => {
                let flag = if *flag == BLOCK_RAW { pack::RAW } else { pack::ZSTD };
                pack::unpack_up_to(flag, body, BLOCK_BYTES)
            }
        }
    }

    /// The steps of the row. Those of a block fit its chain values; one in a row of its own is not checked against its
    /// chain value, which needs the one before it.
    ///
    /// # Errors
    /// The row does not unpack, or a block's steps are not those its chain values say.
    pub fn steps(&self) -> Result<Vec<Step>, FileError> {
        let bytes = self.unpacked()?;
        match *self {
            StepRow::Step { seq, flag, chain, body } => {
                Ok(vec![Step { seq, chain, record: bytes, place: Place { flag, bytes: 33 + body.len(), block: None }, linked: None }])
            }
            StepRow::Block { first, last, flag, before, chain, body } => {
                let place = Place { flag, bytes: BLOCK_HEAD + body.len(), block: Some((first, last)) };
                let mut rest = bytes.as_slice();
                let mut prev = before;
                let mut out = Vec::with_capacity(BLOCK_STEPS);
                for seq in first..=last {
                    let (record, after) = split_record(rest).ok_or(FileError::BlockLengths)?;
                    rest = after;
                    let own = chain::tx_hash(&prev, record);
                    out.push(Step { seq, chain: own, record: record.to_vec(), place, linked: Some(prev) });
                    prev = own;
                }
                if !rest.is_empty() {
                    return Err(FileError::BlockLengths);
                }
                if prev != chain {
                    return Err(FileError::BlockChain);
                }
                Ok(out)
            }
        }
    }

    /// [`StepRow::steps`], or which steps are lost with the row.
    fn read_steps(&self) -> Result<Vec<Step>, Unread> {
        self.steps().map_err(|error| {
            let (first, last) = (self.first(), self.last());
            let error = match self {
                StepRow::Step { .. } => error,
                StepRow::Block { .. } => FileError::Block { first, last, error: Box::new(error) },
            };
            Unread { first, last, error }
        })
    }
}

/// The first record of a block's body, and what follows it.
fn split_record(body: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, rest) = body.split_first_chunk::<LENGTH>()?;
    rest.split_at_checked(usize::try_from(u32::from_le_bytes(*len)).ok()?)
}

/// Steps in a row that will be one block: from the chain value before the first, as long as the next one still fits.
#[derive(Debug)]
pub(crate) struct Run {
    before: Hash,
    steps: Vec<(u64, Hash, Vec<u8>)>,
    bytes: usize,
}

impl Run {
    pub(crate) fn new(before: Hash) -> Self {
        Self { before, steps: Vec::new(), bytes: 0 }
    }

    /// Whether one more step of `record` bytes fits.
    pub(crate) fn takes(&self, record: usize) -> bool {
        self.steps.len() < BLOCK_STEPS && self.bytes.saturating_add(record).saturating_add(LENGTH) <= BLOCK_BYTES
    }

    /// Whether it holds as many steps as a block may.
    pub(crate) fn is_full(&self) -> bool {
        self.steps.len() >= BLOCK_STEPS
    }

    /// Add the step after the last one. The caller asked [`Run::takes`], or the run is empty (it then stays one step).
    pub(crate) fn push(&mut self, seq: u64, chain: Hash, record: Vec<u8>) {
        self.bytes = self.bytes.saturating_add(record.len()).saturating_add(LENGTH);
        self.steps.push((seq, chain, record));
    }

    pub(crate) fn steps(&self) -> &[(u64, Hash, Vec<u8>)] {
        &self.steps
    }

    /// The first and last step and the row of the block; `None` for fewer than two steps, or when the row does not read
    /// back as these steps.
    pub(crate) fn row(&self) -> Option<(u64, u64, Vec<u8>)> {
        let (first, (last, chain, _)) = (self.steps.first()?.0, self.steps.last()?);
        if self.steps.len() < 2 || self.bytes > BLOCK_BYTES {
            return None;
        }
        let mut body = Vec::with_capacity(self.bytes);
        for (_, _, record) in &self.steps {
            body.extend_from_slice(&u32::try_from(record.len()).ok()?.to_le_bytes());
            body.extend_from_slice(record);
        }
        let (flag, packed) = pack::pack_block(&body);
        let mut row = Vec::with_capacity(BLOCK_HEAD + packed.len());
        row.push(if flag == pack::RAW { BLOCK_RAW } else { BLOCK_ZSTD });
        row.extend_from_slice(chain);
        row.push(u8::try_from(self.steps.len()).ok()?);
        row.extend_from_slice(&self.before);
        row.extend_from_slice(&packed);
        let back = StepRow::read(*last, &row).ok()?.steps().ok()?;
        let same = back.len() == self.steps.len()
            && back.first().is_some_and(|s| s.linked == Some(self.before))
            && back.iter().zip(&self.steps).all(|(b, (seq, chain, record))| b.seq == *seq && b.chain == *chain && b.record == *record);
        same.then_some((first, *last, row))
    }
}

impl Reader {
    /// The steps `seqs` of `branch` as their rows give them, in order, and in their places those that do not unpack. A step in
    /// a row of its own is not checked against its chain value, and one that is missing is left out: [`Reader::steps`]
    /// does both.
    ///
    /// # Errors
    /// The engine failed.
    pub fn stored_steps(&self, branch: BranchId, seqs: RangeInclusive<u64>) -> Result<Vec<Result<Step, Unread>>, StoreError> {
        let (from, to) = (*seqs.start(), *seqs.end());
        let mut out = Vec::new();
        for (key, value) in self.step_rows(branch, seqs)? {
            match StepRow::read(key, &value) {
                Err(error) => out.push(Err(Unread { first: key, last: key, error })),
                Ok(row) if row.first() > to => break,
                Ok(row) => match row.read_steps() {
                    Ok(steps) => out.extend(steps.into_iter().filter(|s| (from..=to).contains(&s.seq)).map(Ok)),
                    Err(e) => out.push(Err(e)),
                },
            }
        }
        Ok(out)
    }

    /// The steps `from..=to` of `branch`, each checked against its chain value and the one before it, up to the first that is
    /// missing or does not fit. `prev` is the chain value before `from`; without it, it is what the file says it is, and
    /// for the first step of a branch, whose file does not say it, it must be given.
    ///
    /// # Errors
    /// The engine failed.
    pub fn steps(&self, branch: BranchId, from: u64, to: u64, prev: Option<Hash>) -> Result<Steps, StoreError> {
        let stored = if from <= to { self.stored_steps(branch, from..=to)? } else { Vec::new() };
        let block_says = stored.first().and_then(|s| s.as_ref().ok()).filter(|s| s.seq == from).and_then(|s| s.linked);
        let known = match prev.or(block_says) {
            Some(p) => Some(p),
            None => match from.checked_sub(1).filter(|b| *b > 0) {
                Some(before) => self.chain(branch, before)?,
                None => None,
            },
        };
        let Some(before) = known else {
            let error = FileError::TxNotStored(from.saturating_sub(1));
            return Ok(Steps { before: [0; 32], steps: Vec::new(), stopped: Some((from, error)) });
        };
        let mut out = Steps { before, steps: Vec::with_capacity(stored.len()), stopped: None };
        let mut prev = before;
        // `None` once past `u64::MAX`: no step can follow.
        let mut expected = Some(from);
        for step in stored {
            let Some(want) = expected else { break };
            let (first, fits) = match step {
                Ok(s) => (s.seq, s.follows(&prev).map(|()| s)),
                // The range may start inside a block.
                Err(u) => (if (u.first..=u.last).contains(&want) { want } else { u.first }, Err(u.error)),
            };
            if first != want {
                break;
            }
            match fits {
                Ok(s) => {
                    prev = s.chain;
                    expected = s.seq.checked_add(1);
                    out.steps.push(s);
                }
                Err(error) => {
                    out.stopped = Some((want, error));
                    return Ok(out);
                }
            }
        }
        if let Some(want) = expected.filter(|w| *w <= to) {
            out.stopped = Some((want, FileError::Missing));
        }
        Ok(out)
    }

    /// The step `seq` of `branch` as its row gives it; `None` when it is not stored.
    ///
    /// # Errors
    /// The engine failed, or its row does not read ([`StoreError::Damaged`]).
    pub fn step(&self, branch: BranchId, seq: u64) -> Result<Option<Step>, StoreError> {
        self.stored_steps(branch, seq..=seq)?.pop().transpose().map_err(|u| StoreError::Damaged(u.error.to_string()))
    }

    /// The chain value of step `seq` of `branch`: as its row says, or worked out through its block. `None` when the step is not
    /// stored.
    ///
    /// # Errors
    /// The engine failed, or its row does not read ([`StoreError::Damaged`]).
    pub fn chain(&self, branch: BranchId, seq: u64) -> Result<Option<Hash>, StoreError> {
        let damaged = |e: FileError| StoreError::Damaged(e.to_string());
        let Some((key, value)) = self.step_rows(branch, seq..=seq)?.into_iter().next() else { return Ok(None) };
        let row = StepRow::read(key, &value).map_err(damaged)?;
        if row.last() == seq {
            return Ok(Some(row.chain()));
        }
        if row.first() > seq {
            return Ok(None);
        }
        let steps = row.read_steps().map_err(|u| damaged(u.error))?;
        Ok(steps.into_iter().find(|s| s.seq == seq).map(|s| s.chain))
    }

    /// `names`, those a branch starts with, and what its steps carry, up to the first step that is lost with new ones.
    ///
    /// # Errors
    /// The engine failed.
    pub(crate) fn names_carried(&self, branch: BranchId, mut names: Names) -> Result<Names, StoreError> {
        const SLICE: u64 = 4_096;
        let last = self.last_seq(branch)?.unwrap_or(0);
        let mut from = 1u64;
        while from <= last {
            let to = last.min(from.saturating_add(SLICE - 1));
            for step in self.stored_steps(branch, from..=to)?.into_iter().flatten() {
                if compact::carried(&step.record).and_then(|c| names.take_in(c, step.seq)).is_err() {
                    return Ok(names);
                }
            }
            let Some(next) = to.checked_add(1) else { break };
            from = next;
        }
        Ok(names)
    }

    /// The number of steps stored for `branch`. A row that does not say how many it holds counts as one.
    ///
    /// # Errors
    /// The engine failed.
    pub fn step_count(&self, branch: BranchId) -> Result<u64, StoreError> {
        let mut n = 0u64;
        self.each_step_row(branch, 0..=u64::MAX, &mut |key, value| {
            n = n.saturating_add(StepRow::read(key, value).map_or(1, |r| r.count()));
            Ok(true)
        })?;
        Ok(n)
    }
}

impl Step {
    /// Whether it follows the chain value `prev`.
    ///
    /// # Errors
    /// It does not match its chain value, or does not link to `prev`.
    pub(crate) fn follows(&self, prev: &Hash) -> Result<(), FileError> {
        match self.linked {
            Some(l) if l == *prev => Ok(()),
            Some(_) => Err(FileError::PrevLink),
            None if chain::tx_hash(prev, &self.record) == self.chain => Ok(()),
            None => Err(FileError::RecordChain),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    /// A run of steps of these record sizes, and the chain value after each.
    fn run(sizes: &[usize]) -> Run {
        let mut prev = [9; 32];
        let mut run = Run::new(prev);
        for (i, n) in sizes.iter().enumerate() {
            let record = vec![b'a' + (i % 26) as u8; *n];
            prev = chain::tx_hash(&prev, &record);
            run.push(i as u64 + 1, prev, record);
        }
        run
    }

    #[test]
    fn a_block_ends_at_its_most_steps_or_its_most_bytes() {
        assert!(run(&[10; BLOCK_STEPS - 1]).takes(10) && !run(&[10; BLOCK_STEPS]).takes(10));
        let half = BLOCK_BYTES / 2 - LENGTH;
        assert!(run(&[half]).takes(half) && !run(&[half]).takes(half + 1));
        assert!(!run(&[]).takes(BLOCK_BYTES));
        // As full as one may be, it reads back; a step by itself and a run with a step too large make no block.
        let (first, last, row) = run(&[half, half]).row().unwrap();
        assert_eq!((first, last, StepRow::read(2, &row).unwrap().steps().unwrap().len()), (1, 2, 2));
        assert!(run(&[10]).row().is_none() && run(&[half, half + 1]).row().is_none());
    }

    #[test]
    fn a_run_whose_steps_do_not_follow_each_other_makes_no_block() {
        for i in 0..3 {
            let mut wrong = run(&[10, 10, 10]);
            wrong.steps[i].1[0] ^= 1;
            assert!(wrong.row().is_none(), "the chain value of step {i}");
        }
        let mut wrong = run(&[10, 10, 10]);
        wrong.steps[1].2[0] ^= 1;
        assert!(wrong.row().is_none());
    }
}
