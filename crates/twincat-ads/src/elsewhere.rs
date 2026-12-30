//! In place of TwinCAT's library on every system but Windows: there is none.

use std::sync::Arc;

use crate::NotFound;
use crate::connection::{Fault, Wire};

/// A library that can't be.
pub(crate) enum Dll {}

pub(crate) fn library() -> Result<Arc<Dll>, NotFound> {
    Err(NotFound::NotWindows)
}

pub(crate) fn local_net_id(dll: &Arc<Dll>, _limit_ms: i32) -> Result<[u8; 6], Fault> {
    match **dll {}
}

pub(crate) fn open(dll: &Arc<Dll>, _net_id: [u8; 6], _limit_ms: i32) -> Result<Box<dyn Wire>, Fault> {
    match **dll {}
}
