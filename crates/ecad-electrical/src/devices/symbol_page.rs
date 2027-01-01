//! The type of page a device's symbol is drawn on.

use ecad_model::{Document, PageId};

/// The type of page a device's symbol is drawn on, from the page's kind and its stored page type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SymbolPage {
    #[default]
    Schematic,
    SingleLine,
    Panel,
    Generated,
}

impl SymbolPage {
    /// The type of page `page`.
    pub fn of(doc: &Document, page: PageId) -> SymbolPage {
        match doc.pages().get(&page).map(|x| &x.kind) {
            Some(ecad_model::PageKind::PanelLayout { .. }) => SymbolPage::Panel,
            Some(ecad_model::PageKind::Generated(_) | ecad_model::PageKind::TerminalStrip { .. } | ecad_model::PageKind::Report { .. }) => {
                SymbolPage::Generated
            }
            _ => match crate::styles::page::type_of(doc, page) {
                ecad_model::StyleRef::Builtin(w) if w == "singleline" => SymbolPage::SingleLine,
                _ => SymbolPage::Schematic,
            },
        }
    }
}
