//! The symbols of a project's standard that this computer has, for what an edit draws for the first time.
//!
//! # Semantics
//! - A project names the symbols its standard draws ([`crate::StandIn`]) and keeps its own copy of each from its first use on. Until then the
//!   drawing of one is in the library's file, which only the computer has.
//! - This is no part of the project: it is not stored, not compared by `==`, and no transaction depends on it once it is made, as an op that
//!   brings a symbol in holds the whole symbol. Copies of a document share it.
//!
//! Excluded: reading a library and making a project's copy of a symbol (`ecad-engine`, `ecad-electrical`).

use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;

use crate::{Definition, DefinitionId, Document};

/// The opened libraries of a computer, as a document asks them.
pub trait SymbolsHere: Send + Sync + UnwindSafe + RefUnwindSafe {
    /// The symbol that a project knows by `symbol`, as the project copies it where it draws it in the place of one of the program's.
    fn symbol(&self, symbol: DefinitionId) -> Option<Arc<Definition>>;

    /// Whether a person turned ISO's symbols on for projects that do not stand on ISO.
    fn offers_iso(&self) -> bool;
}

/// What a document asks; none for one that no computer's libraries were given to.
#[derive(Clone, Default)]
pub(crate) struct Here(Option<Arc<dyn SymbolsHere>>);

impl std::fmt::Debug for Here {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Here" } else { "Nowhere" })
    }
}

impl Document {
    /// The libraries of this computer, where they were given.
    #[must_use]
    pub fn symbols_here(&self) -> Option<&dyn SymbolsHere> {
        self.here.0.as_deref()
    }

    /// Whether it asks `here` already.
    pub(crate) fn asks(&self, here: &Arc<dyn SymbolsHere>) -> bool {
        self.here.0.as_ref().is_some_and(|has| std::ptr::addr_eq(Arc::as_ptr(has), Arc::as_ptr(here)))
    }

    /// The document asks `here` for the symbols it has no copy of.
    pub fn ask_for_symbols(&mut self, here: Arc<dyn SymbolsHere>) {
        self.here = Here(Some(here));
    }
}
