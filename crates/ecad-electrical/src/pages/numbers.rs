//! The number a page is shown with, and the page's words in a sentence.

use ecad_model::{Document, PageId};

/// The number a page is shown with: its `number` property, else its position in book
/// order (`1` first), else `?`. Every place that shows a page's number (the Project panel, the
/// page window's title, reference texts' words) asks here.
pub fn page_number(doc: &Document, page: PageId) -> String {
    ecad_model::document::book::page_number(doc, page)
}

/// `page 2 "Field"` (or `page ? "Field"` for a page in no order).
pub fn page_words(doc: &Document, page: PageId) -> String {
    let n = page_number(doc, page);
    let title = doc.pages().get(&page).map(|p| p.title.as_str()).unwrap_or_default();
    format!("page {n} \"{title}\"")
}

/// `page 2` (or `page ?`).
pub fn page_number_words(doc: &Document, page: PageId) -> String {
    format!("page {}", page_number(doc, page))
}
