//! The typed document and how it changes: pages, sheets, ops, effects, the ledger.

pub mod book;
pub mod diff;
pub mod doc;
pub mod effect;
pub(crate) mod index;
pub mod invariant;
pub mod ledger;
pub mod op;
pub mod page;
pub mod project;
pub(crate) mod rebase;
pub mod rev;
pub mod sheet;
pub mod strict;
pub mod view;
