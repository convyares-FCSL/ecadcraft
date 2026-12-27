//! The names and sessions known at a point of a history.

use std::collections::HashMap;
use std::sync::Arc;

use super::{CompactError, MAX_NAME};

/// A name or a session that a value uses for the first time, as the value carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewName {
    /// The text of an object's key or of a type's word.
    Name(Arc<str>),
    /// The number a session of IDs was made with.
    Session(u64),
}

/// What a value carries for later ones: each new name or session with its number, in the order of their first use.
pub type Carried = Vec<(u64, NewName)>;

/// The names and sessions known at a point, by number, and the step each came with.
///
/// # Semantics
/// They only grow. Those of a branch go on from the names its parent has at the fork point, so a number stands for the same
/// name all along a line of history, and two branches may give one number to different names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    texts: Vec<(Arc<str>, u64)>,
    sessions: Vec<(u64, u64)>,
    text_at: HashMap<Arc<str>, u64>,
    session_at: HashMap<u64, u64>,
    /// How many texts and sessions came before the branch's own first step.
    inherited: (usize, usize),
}

/// Bytes of the check value before a stored list.
const CHECK: usize = 4;

impl Names {
    /// How many names and how many sessions are known.
    pub fn len(&self) -> (usize, usize) {
        (self.texts.len(), self.sessions.len())
    }

    /// Whether nothing is known.
    pub fn is_empty(&self) -> bool {
        self.len() == (0, 0)
    }

    /// The names in the order of their numbers, each with the step it came with.
    pub fn texts(&self) -> impl Iterator<Item = (&str, u64)> {
        self.texts.iter().map(|(t, seq)| (t.as_ref(), *seq))
    }

    /// The sessions in the order of their numbers, each with the step it came with.
    pub fn sessions(&self) -> impl Iterator<Item = (u64, u64)> {
        self.sessions.iter().copied()
    }

    pub(super) fn text(&self, n: u64) -> Option<&Arc<str>> {
        self.texts.get(usize::try_from(n).ok()?).map(|(t, _)| t)
    }

    pub(super) fn session(&self, n: u64) -> Option<u64> {
        self.sessions.get(usize::try_from(n).ok()?).map(|(s, _)| *s)
    }

    pub(super) fn number_of(&self, text: &str) -> Option<u64> {
        self.text_at.get(text).copied()
    }

    pub(super) fn number_of_session(&self, session: u64) -> Option<u64> {
        self.session_at.get(&session).copied()
    }

    /// Give `new`, first used in step `seq`, the next number.
    pub(super) fn add(&mut self, new: NewName, seq: u64) -> u64 {
        match new {
            NewName::Name(text) => {
                let n = self.texts.len() as u64;
                self.text_at.insert(text.clone(), n);
                self.texts.push((text, seq));
                n
            }
            NewName::Session(s) => {
                let n = self.sessions.len() as u64;
                self.session_at.insert(s, n);
                self.sessions.push((s, seq));
                n
            }
        }
    }

    /// Take in what step `seq` carries.
    ///
    /// # Errors
    /// A number that is not the next one: a step before it is not taken in.
    pub fn take_in(&mut self, carried: Carried, seq: u64) -> Result<(), CompactError> {
        for (n, new) in carried {
            let next = match new {
                NewName::Name(_) => self.texts.len(),
                NewName::Session(_) => self.sessions.len(),
            };
            if n != next as u64 {
                return Err(CompactError::new("the names of a step before it are lost"));
            }
            self.add(new, seq);
        }
        Ok(())
    }

    /// Go back to `len` names and sessions.
    pub(crate) fn truncate(&mut self, len: (usize, usize)) {
        for (text, _) in self.texts.drain(len.0.min(self.texts.len())..) {
            self.text_at.remove(&text);
        }
        for (session, _) in self.sessions.drain(len.1.min(self.sessions.len())..) {
            self.session_at.remove(&session);
        }
    }

    /// The names as they were after step `seq` of the branch.
    pub fn at(mut self, seq: u64) -> Self {
        let own = |inherited: usize, seqs: &mut dyn Iterator<Item = u64>| inherited + seqs.skip(inherited).take_while(|s| *s <= seq).count();
        let len = (own(self.inherited.0, &mut self.texts.iter().map(|(_, s)| *s)), own(self.inherited.1, &mut self.sessions.iter().map(|(_, s)| *s)));
        self.truncate(len);
        self
    }

    /// The names a branch starts with that forks where these are known.
    pub fn forked(mut self) -> Self {
        self.inherited = self.len();
        self
    }

    /// The `names` row of the branch, all numbers little endian: CRC-32C of the rest (`u32`); how many names there are, and how
    /// many of them it started with (`u32` each); each name's step (`u64`), length (1 byte) and text; how many sessions it
    /// started with (`u32`); each session's step and number (`u64` each).
    pub fn row(&self) -> Vec<u8> {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
        let mut out = vec![0; CHECK];
        out.extend_from_slice(&count(self.texts.len()));
        out.extend_from_slice(&count(self.inherited.0));
        for (text, seq) in &self.texts {
            out.extend_from_slice(&seq.to_le_bytes());
            // No name is longer than `MAX_NAME`.
            out.push(text.len() as u8);
            out.extend_from_slice(text.as_bytes());
        }
        out.extend_from_slice(&count(self.inherited.1));
        for (session, seq) in &self.sessions {
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&session.to_le_bytes());
        }
        let check = crate::crc32c(out.get(CHECK..).unwrap_or_default());
        for (slot, b) in out.iter_mut().zip(check.to_le_bytes()) {
            *slot = b;
        }
        out
    }

    /// The names of a `names` row.
    ///
    /// # Errors
    /// The row is damaged.
    pub fn of_row(row: &[u8]) -> Result<Self, CompactError> {
        Self::read_row(row).ok_or_else(|| CompactError::new("the list of names is damaged"))
    }

    fn read_row(row: &[u8]) -> Option<Self> {
        fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
            let (bytes, after) = rest.split_first_chunk::<N>()?;
            *rest = after;
            Some(*bytes)
        }
        let mut rest = row;
        let check = u32::from_le_bytes(take(&mut rest)?);
        if crate::crc32c(rest) != check {
            return None;
        }
        let mut names = Self::default();
        let count = u32::from_le_bytes(take(&mut rest)?);
        names.inherited.0 = usize::try_from(u32::from_le_bytes(take(&mut rest)?)).ok()?;
        for _ in 0..count {
            let seq = u64::from_le_bytes(take(&mut rest)?);
            let [len] = take(&mut rest)?;
            let (text, after) = rest.split_at_checked(usize::from(len)).filter(|_| usize::from(len) <= MAX_NAME)?;
            names.add(NewName::Name(std::str::from_utf8(text).ok()?.into()), seq);
            rest = after;
        }
        names.inherited.1 = usize::try_from(u32::from_le_bytes(take(&mut rest)?)).ok()?;
        while !rest.is_empty() {
            let seq = u64::from_le_bytes(take(&mut rest)?);
            names.add(NewName::Session(u64::from_le_bytes(take(&mut rest)?)), seq);
        }
        (names.inherited.0 <= names.texts.len() && names.inherited.1 <= names.sessions.len()).then_some(names)
    }
}
