//! The sheets of the pages that are drawn from the lists, kept beside the rows they were laid out from.
//!
//! # Semantics
//! - [`ReportPages`] is what a page is drawn and counted from: the rows ([`ReportModels`]), which know nothing of a page, and their
//!   sheets ([`LaidOut`]). Both are of one state of the project, and a new state has new ones of both.
//! - The sheets every strip takes as a picture, and the Checks rows of sheets that took another page's number, are worked out with
//!   the rows. A report's page is laid out when it is first counted or drawn, and kept.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ecad_model::{Document, PageId};

use crate::checks::Check;
use crate::pages::generated::{Laid, continuation_checks};
use crate::reports::kept::{ReportModels, once};
use crate::terminal_strips::pages::StripPages;

/// The rows of every list, and the sheets of the pages drawn from them.
#[derive(Debug, Clone, Default)]
pub struct ReportPages {
    pub rows: ReportModels,
    pub sheets: LaidOut,
}

/// What is kept of the pages that are laid out from the rows.
#[derive(Debug, Clone, Default)]
pub struct LaidOut {
    /// The graphic strip pages' kept layout and indexes.
    pub strips: StripPages,
    /// The report pages laid out so far.
    pages: Arc<Mutex<HashMap<PageId, Arc<Laid>>>>,
    /// The Checks rows of sheets that took another page's number.
    clashes: Vec<Check>,
}

impl ReportPages {
    /// The rows and the sheets of `doc`, from scratch.
    pub fn build(doc: &Document) -> ReportPages {
        let rows = ReportModels::build(doc);
        let sheets = LaidOut { strips: StripPages::build(doc, &rows.strips), ..LaidOut::default() };
        let mut o = ReportPages { rows, sheets };
        o.sheets.clashes = continuation_checks(doc, Some(&o));
        o
    }

    /// The Checks rows about the lists themselves: a table that grew over another page's number, an order typed for
    /// another quantity. Every other row is about an object, and the Checks list reads it there ([`crate::checks::bought`]).
    pub fn checks(&self) -> impl Iterator<Item = &Check> {
        self.sheets.clashes.iter().chain(self.rows.order_checks())
    }
}

impl LaidOut {
    /// Page `page` as laid out, worked out by `make` the first time.
    pub(crate) fn page(&self, page: PageId, make: impl FnOnce() -> Laid) -> Arc<Laid> {
        once(&self.pages, page, || Arc::new(make()))
    }
}
