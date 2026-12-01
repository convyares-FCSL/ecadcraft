//! Load current: where a subject's load comes from ([`LoadSource`]).
//!
//! [`TypedLoads`] reads a subject's own `load` property. A calculated load is another source
//! behind [`LoadSource`], composed so that a typed load wins.

use ecad_model::{Document, Op};

use crate::circuits::RatedSubject;

/// Where a load came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoadFrom {
    Typed,
    Power,
}

/// A running design current (Ib).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub amps: f64,
    pub from: LoadFrom,
}

/// A source of design currents.
pub trait LoadSource {
    /// The running design current of a rated subject, if known.
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load>;
    /// Which subjects' loads an op may change (for the update map).
    fn touched(&self, doc: &Document, op: &Op) -> Vec<RatedSubject>;
}

/// The subject's own `load` property (A).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TypedLoads;

impl LoadSource for TypedLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        let (_, load) = s.inputs(doc);
        load.map(|amps| Load { amps, from: LoadFrom::Typed })
    }

    fn touched(&self, _doc: &Document, op: &Op) -> Vec<RatedSubject> {
        match op {
            Op::ModifyWire { id, before, after } if before.load != after.load => vec![RatedSubject::Wire(*id)],
            Op::ModifyCable { id, before, after } if before.load != after.load => vec![RatedSubject::Cable(*id)],
            _ => Vec::new(),
        }
    }
}
