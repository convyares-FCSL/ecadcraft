//! The base symbols a contact table is built from: a header and one row symbol per kind of contact (normally open,
//! normally closed, change-over). The table under a coil is the header followed by one row symbol per drawn
//! contact, generated, never stored ([`crate::references::devices::table`]).
//!
//! # Semantics
//! - They are library content, like the starter symbols, with fixed origins in [`BUILTIN_LIBRARY`]; nobody places
//!   them by hand.
//! - A project symbol keyed `contact_header`, `contact_no`, `contact_nc` or `contact_co` replaces the built-in one
//!   ([`table_symbol`]), so a company's own symbols change every table's look.
//! - A row symbol says where its texts go with its text slots: `contact_label.1` to `.3` (a change-over's common,
//!   NC side and NO side), `contact_place` and `description`. Millimetres, the row's insertion point on its
//!   centre line.
//!
//! Excluded: laying the rows out and filling the texts (the table).

use ecad_model::objects::devices::PoleKind;
use ecad_model::{Definition, DefinitionId, Document, Origin, Primitive, Pt, SlotText, TextHAlign, TextSlot, TextVAlign};

use super::builtin::BUILTIN_LIBRARY;
use crate::CmdError;

/// Which base symbol of a contact table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TablePart {
    /// The bar the rows hang under.
    Header,
    /// A row of this kind of contact.
    Row(PoleKind),
}

impl TablePart {
    /// The key a project symbol replacing it has.
    pub fn key(self) -> &'static str {
        match self {
            TablePart::Header => "contact_header",
            TablePart::Row(PoleKind::No) => "contact_no",
            TablePart::Row(PoleKind::Nc) => "contact_nc",
            TablePart::Row(PoleKind::Co) => "contact_co",
        }
    }

    fn id(self) -> DefinitionId {
        DefinitionId(match self {
            TablePart::Header => 2,
            TablePart::Row(PoleKind::No) => 3,
            TablePart::Row(PoleKind::Nc) => 4,
            TablePart::Row(PoleKind::Co) => 5,
        })
    }

    fn name(self) -> &'static str {
        match self {
            TablePart::Header => "Contact table header",
            TablePart::Row(PoleKind::No) => "Contact table row, NO",
            TablePart::Row(PoleKind::Nc) => "Contact table row, NC",
            TablePart::Row(PoleKind::Co) => "Contact table row, change-over",
        }
    }
}

/// Where the built-in rows put the place: clear of a change-over's two right-hand labels (`22  24`).
const PLACE_X: f64 = 14.0;

fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) }
}

fn slot(text: SlotText, x: f64, h: TextHAlign) -> TextSlot {
    TextSlot { text, at: Pt::new(x, 0.0), h, v: TextVAlign::Middle, rotation: Default::default() }
}

/// The built-in base symbol `part`, with its fixed origin.
///
/// # Errors
/// Its content hash could not be computed (not for this fixed content).
pub fn builtin(part: TablePart) -> Result<Definition, CmdError> {
    let (graphics, texts) = match part {
        TablePart::Header => (vec![line((-10.0, 0.0), (10.0, 0.0))], Vec::new()),
        TablePart::Row(kind) => {
            let blade = match kind {
                PoleKind::No => vec![line((-1.5, 0.0), (1.5, 1.5))],
                PoleKind::Nc => vec![line((-1.5, 0.0), (2.0, -1.2)), line((1.5, 0.0), (1.5, -1.2))],
                PoleKind::Co => vec![line((-1.5, 0.0), (1.5, 1.5)), line((1.5, -1.2), (1.5, 0.0))],
            };
            let mut g = vec![line((-4.0, 0.0), (-1.5, 0.0))];
            g.extend(blade);
            g.push(line((1.5, 0.0), (4.0, 0.0)));
            let mut t = vec![slot(SlotText::ContactLabel(1), -5.0, TextHAlign::Right), slot(SlotText::ContactLabel(2), 5.0, TextHAlign::Left)];
            if kind == PoleKind::Co {
                // The NO side after the NC side: `12  14`.
                t.push(slot(SlotText::ContactLabel(3), 9.0, TextHAlign::Left));
            }
            t.push(slot(SlotText::ContactPlace, PLACE_X, TextHAlign::Left));
            t.push(slot(SlotText::Description, PLACE_X, TextHAlign::Left));
            (g, t)
        }
    };
    let name =
        ecad_model::DefinitionName::new(part.name()).map_err(|e| CmdError::refused(format!("{} could not be prepared ({e}).", part.name())))?;
    let mut d = Definition { graphics, texts, ..Definition::new(name) };
    let content_hash = ecad_file::definition_hash(&d).map_err(|e| CmdError::refused(format!("{} could not be prepared ({e}).", part.name())))?;
    d.origin = Some(Origin { library: BUILTIN_LIBRARY, definition: part.id(), library_seq: 1, content_hash });
    Ok(d)
}

/// The base symbol `part` the tables of `doc` use: the project's own symbol keyed [`TablePart::key`], else the
/// built-in one.
pub fn table_symbol(doc: &Document, part: TablePart) -> Option<std::borrow::Cow<'_, Definition>> {
    if let Some(v) = super::project::project_by_key(doc, part.key()) {
        return doc.definitions().get(&v.id).map(std::borrow::Cow::Borrowed);
    }
    static BUILT: std::sync::OnceLock<Vec<(TablePart, Definition)>> = std::sync::OnceLock::new();
    let built = BUILT.get_or_init(|| {
        [TablePart::Header, TablePart::Row(PoleKind::No), TablePart::Row(PoleKind::Nc), TablePart::Row(PoleKind::Co)]
            .into_iter()
            .filter_map(|p| builtin(p).ok().map(|d| (p, d)))
            .collect()
    });
    built.iter().find(|(p, _)| *p == part).map(|(_, d)| std::borrow::Cow::Borrowed(d))
}

/// Whether `key` is the key of a contact table's base symbol (`contact_header`, `contact_no`, `contact_nc`,
/// `contact_co`), whatever its case.
pub fn is_table_key(key: &str) -> bool {
    [TablePart::Header, TablePart::Row(PoleKind::No), TablePart::Row(PoleKind::Nc), TablePart::Row(PoleKind::Co)]
        .iter()
        .any(|p| p.key().eq_ignore_ascii_case(key.trim()))
}
