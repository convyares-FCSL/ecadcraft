//! Page places worked out once per page (grid, shown number, whether it is in the book).

use ecad_model::{Document, PageId, Pt};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- places

/// Page places worked out once per page (grid, shown number, whether it is in the book).
pub struct Places<'a> {
    doc: &'a Document,
    pages: BTreeMap<PageId, (ecad_model::document::sheet::Grid, String, bool)>,
    /// What the texts beside the symbols read once.
    pub(crate) beside: crate::devices::beside::Read,
}

impl<'a> Places<'a> {
    pub fn new(doc: &'a Document) -> Self {
        Places { doc, pages: BTreeMap::new(), beside: Default::default() }
    }

    /// The document it reads.
    pub(super) fn doc(&self) -> &'a Document {
        self.doc
    }

    fn page(&mut self, page: PageId) -> &(ecad_model::document::sheet::Grid, String, bool) {
        let doc = self.doc;
        self.pages.entry(page).or_insert_with(|| {
            let number = ecad_model::document::book::page_number(doc, page);
            (ecad_model::document::sheet::Grid::of(doc, page), number, doc.page_order().contains(&page))
        })
    }

    /// `100-B-3` (or `/100.B`) for `at` on `page`, the page alone where it has no zone; `?` (`/?`) for a page not in the book.
    pub fn text(&mut self, page: PageId, at: Option<Pt>) -> String {
        let style = self.doc.settings().reference_style();
        let (grid, number, located) = self.page(page);
        if !*located {
            return ecad_model::connectivity::derive::unlocated(style).to_string();
        }
        let place = at.and_then(|at| ecad_model::connectivity::derive::place_on(grid, number, at));
        place.map_or_else(|| ecad_model::connectivity::derive::page_place(style, number), |p| p.text(style))
    }

    /// The page's shown number.
    pub fn number(&mut self, page: PageId) -> String {
        self.page(page).1.clone()
    }

    /// Where `at` on `page` sorts, by book position, then column,
    /// then row, and its text; `None` (shown `?`, sorted last) when it cannot be located.
    pub fn sorted(&mut self, page: PageId, at: Option<Pt>) -> Option<((usize, u32, u32), String)> {
        let at = at?;
        let style = self.doc.settings().reference_style();
        let doc = self.doc;
        let position = ecad_model::document::book::Book::of(doc).position(page)?;
        let (grid, number, located) = self.page(page);
        if !*located {
            return None;
        }
        let p = ecad_model::connectivity::derive::place_on(grid, number, at)?;
        Some(((position, p.column, p.row), p.text(style)))
    }
}
