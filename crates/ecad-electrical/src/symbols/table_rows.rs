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
//!   centre line. The header's `tag` slot is the table's title: the device's tag in its text style, shown unless the table hides it
//!   (`showtext {kind: "table_header"}`).
//!
//! - A delayed contact has the row symbol of its kind with the mark of its delay over it ([`delay_mark`]).
//!
//! Excluded: laying the rows out and filling the texts (the table).

use ecad_model::objects::behaviour::TimerFunction;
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

/// How far above the bar the built-in header puts the middle of its title (mm).
const TITLE_Y: f64 = 2.0;

/// Where the built-in rows put the place.
const PLACE_X: f64 = 12.0;

fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) }
}

fn slot(text: SlotText, x: f64, h: TextHAlign) -> TextSlot {
    TextSlot { text, at: Pt::new(x, 0.0), h, v: TextVAlign::Middle, rotation: Default::default() }
}

fn slot_at(text: SlotText, x: f64, y: f64, h: TextHAlign) -> TextSlot {
    TextSlot { text, at: Pt::new(x, y), h, v: TextVAlign::Middle, rotation: Default::default() }
}

/// The mark of a delay over a row's blade, as the symbol of a delayed contact has it, turned as the row is: two lines from the blade to an
/// arc, which for `delay` on-delay opens towards the blade and for off-delay away from it. A pulse has the short stroke at its fixed contact
/// instead. While nothing says what the timer does, and for one that flashes, the two lines stand alone. It lies within the row's height, and
/// moves no text.
pub(crate) fn delay_mark(kind: PoleKind, delay: Option<TimerFunction>) -> Vec<(Pt, Pt)> {
    /// The middle of the mark along the row, how far its two lines are from it, and the height of the arc's ends and top.
    const MIDDLE: f64 = -0.3;
    const APART: f64 = 0.25;
    const LOW: f64 = 1.55;
    const RADIUS: f64 = 0.7;
    let line = |a: (f64, f64), b: (f64, f64)| (Pt::new(a.0, a.1), Pt::new(b.0, b.1));
    if delay == Some(TimerFunction::Pulse) {
        return vec![line((1.5, 0.0), (2.4, 0.9))];
    }
    // How steeply the built-in row's blade leaves its pivot at (-1.5, 0).
    let slope = match kind {
        PoleKind::No => 0.5,
        PoleKind::Nc => -1.2 / 3.5,
        PoleKind::Co => 1.0 / 3.5,
    };
    let inner = (RADIUS * RADIUS - APART * APART).sqrt();
    let (top, arc): (f64, Option<(f64, f64)>) = match delay {
        Some(TimerFunction::OnDelay) => (LOW + inner, Some((LOW, 1.0))),
        Some(TimerFunction::OffDelay) => (LOW + RADIUS - inner, Some((LOW + RADIUS, -1.0))),
        Some(TimerFunction::Pulse | TimerFunction::Flashing) | None => (LOW + RADIUS / 2.0, None),
    };
    let mut out: Vec<(Pt, Pt)> = [MIDDLE - APART, MIDDLE + APART].map(|x| line((x, slope * (x + 1.5)), (x, top))).to_vec();
    if let Some((centre, up)) = arc {
        let on_arc = |i: u32| {
            let turn = std::f64::consts::PI * f64::from(i) / 8.0;
            (MIDDLE - RADIUS * turn.cos(), centre + up * RADIUS * turn.sin())
        };
        out.extend((0..8).map(|i| line(on_arc(i), on_arc(i + 1))));
    }
    out
}

/// The built-in base symbol `part`, with its fixed origin.
///
/// # Errors
/// Its content hash could not be computed (not for this fixed content).
pub fn builtin(part: TablePart) -> Result<Definition, CmdError> {
    let (graphics, texts) = match part {
        // The bar, with the device's tag above its left end: the table's title.
        TablePart::Header => (vec![line((-10.0, 0.0), (10.0, 0.0))], vec![slot_at(SlotText::Tag, -10.0, TITLE_Y, TextHAlign::Left)]),
        TablePart::Row(kind) => {
            // The common on the left, the fixed contact(s) on the right; an NC fixed contact ends in its hook, which the
            // blade touches; an NO blade stands apart from its fixed contact.
            let mut g = vec![line((-4.0, 0.0), (-1.5, 0.0))];
            let mut t = vec![slot(SlotText::ContactLabel(1), -5.0, TextHAlign::Right)];
            match kind {
                PoleKind::No => {
                    g.extend([line((-1.5, 0.0), (1.5, 1.5)), line((1.5, 0.0), (4.0, 0.0))]);
                    t.push(slot(SlotText::ContactLabel(2), 5.0, TextHAlign::Left));
                }
                PoleKind::Nc => {
                    g.extend([line((-1.5, 0.0), (2.0, -1.2)), line((1.5, 0.0), (1.5, -1.2)), line((1.5, 0.0), (4.0, 0.0))]);
                    t.push(slot(SlotText::ContactLabel(2), 5.0, TextHAlign::Left));
                }
                // One blade from the common: the NC fixed contact above with its hook, touched by the blade; the NO
                // fixed contact below, apart. Each label at its own fixed contact's end.
                PoleKind::Co => {
                    g.extend([
                        line((-1.5, 0.0), (2.0, 1.0)),
                        line((1.5, 1.6), (1.5, 0.7)),
                        line((1.5, 1.6), (4.0, 1.6)),
                        line((2.6, -1.0), (4.0, -1.0)),
                    ]);
                    t.push(slot_at(SlotText::ContactLabel(2), 5.0, 1.6, TextHAlign::Left));
                    t.push(slot_at(SlotText::ContactLabel(3), 5.0, -1.0, TextHAlign::Left));
                }
            }
            t.push(slot(SlotText::ContactPlace, PLACE_X, TextHAlign::Left));
            t.push(slot(SlotText::Description, PLACE_X, TextHAlign::Left));
            (g, t)
        }
    };
    let name =
        ecad_model::DefinitionName::new(part.name()).map_err(|e| CmdError::refused(format!("{} could not be prepared ({e}).", part.name())))?;
    let mut d = Definition { graphics: graphics.into_iter().map(Into::into).collect(), texts, ..Definition::new(name) };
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
