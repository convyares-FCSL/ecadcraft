//! A transaction as a store holds it: an op that changes an object is recorded by the fields it changed, so what the
//! whole object was, before and after, is read from the document the op applies to.
//!
//! This module excludes the recorded form itself: a store has its own, behind [`RecordedChange`].

use std::sync::Arc;

use crate::Document;
use crate::document::op::Op;
use crate::error::Result;
use crate::naming::id::TxId;

use super::*;

/// Which state of its object the document holds when a [`RecordedChange`] is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpSide {
    /// The one before the op.
    Before,
    /// The one after it.
    After,
}

/// An op recorded by the fields it changed.
pub trait RecordedChange: std::fmt::Debug + Send + Sync + std::any::Any {
    /// The op, whole: `doc` holds its object as `side` says.
    ///
    /// # Errors
    /// The document does not hold the object, or not with the recorded values, or the change gives no value the model
    /// holds.
    fn op(&self, doc: &Document, side: OpSide) -> Result<Op>;

    /// Whether `other` records the same change.
    fn same(&self, other: &dyn RecordedChange) -> bool;
}

/// One op of a [`RecordedTx`].
#[derive(Debug, Clone)]
pub enum RecordedOp {
    /// An op that says all of itself: an object made or removed, or one value.
    Whole(Box<Op>),
    /// A change of an object.
    Change(Arc<dyn RecordedChange>),
}

impl PartialEq for RecordedOp {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (RecordedOp::Whole(a), RecordedOp::Whole(b)) => a == b,
            (RecordedOp::Change(a), RecordedOp::Change(b)) => a.same(b.as_ref()),
            _ => false,
        }
    }
}

impl RecordedOp {
    /// The op, whole: `doc` holds its object as `side` says.
    ///
    /// # Errors
    /// As [`RecordedChange::op`].
    pub fn into_op(self, doc: &Document, side: OpSide) -> Result<Op> {
        match self {
            RecordedOp::Whole(op) => Ok(*op),
            RecordedOp::Change(c) => c.op(doc, side),
        }
    }
}

/// A [`Transaction`] as a store holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedTx {
    pub id: TxId,
    pub seq: u64,
    pub author: Author,
    pub label: TxLabel,
    pub kind: TxKind,
    pub time_ms: Option<u64>,
    pub ops: Vec<RecordedOp>,
}

impl From<Transaction> for RecordedTx {
    fn from(t: Transaction) -> Self {
        let Transaction { id, seq, author, label, kind, time_ms, ops } = t;
        RecordedTx { id, seq, author, label, kind, time_ms, ops: ops.into_iter().map(|op| RecordedOp::Whole(Box::new(op))).collect() }
    }
}

impl RecordedTx {
    /// The transaction, whole, its ops made by `read` from the recorded ones.
    pub(super) fn read(self, read: impl FnOnce(Vec<RecordedOp>) -> Result<Vec<Op>>) -> Result<Transaction> {
        let RecordedTx { id, seq, author, label, kind, time_ms, ops } = self;
        Ok(Transaction { id, seq, author, label, kind, time_ms, ops: read(ops)? })
    }

    /// The transaction, whole, and `doc` moved on by it: `doc` is the state just before it. Nothing is checked but what
    /// each op needs, so it is for a history that was checked, on a document of its own.
    ///
    /// # Errors
    /// An op that does not fit the document; `doc` then holds the ops before it.
    pub fn apply(self, doc: &mut Document) -> Result<Transaction> {
        self.read(|recorded| {
            let mut ops = Vec::with_capacity(recorded.len());
            for r in recorded {
                let op = r.into_op(doc, OpSide::Before)?;
                op.apply(doc)?;
                ops.push(op);
            }
            Ok(ops)
        })
    }
}

/// `log`, whole, from the state `doc` just before its first transaction.
///
/// # Errors
/// As [`RecordedTx::apply`].
pub(super) fn whole(mut doc: Document, log: Vec<RecordedTx>) -> Result<Vec<Transaction>> {
    log.into_iter().map(|t| t.apply(&mut doc)).collect()
}
