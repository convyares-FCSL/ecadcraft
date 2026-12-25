//! What a reference under the pointer shows: the other place a double-click goes to and hovering pictures.
//!
//! # Semantics
//! - A cable reference, by its point, its flag or its text, shows the cable's other reference; a continuation arrow, by its
//!   symbol or its texts, the arrow it goes on at; the place printed under a contact, its coil; a row of a contact table,
//!   that row's contact. The same place `refgoto` goes to.
//! - A symbol, a tag or a wire is no reference: a double-click on it stays what it was.

use ecad_canvas::doc::Handle;
use ecad_canvas::geom::Vec2;
use ecad_electrical::references::commands::devices::goto;
use ecad_model::{Document, PageId, Pt, RepresentationId, Subject};

use super::pick::{in_range, pt};
use crate::project::{Mapped, Project};

/// A reference and the place it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shows {
    /// The reference pointed at.
    pub source: RepresentationId,
    /// What it shows.
    pub target: RepresentationId,
    pub page: PageId,
    pub at: Pt,
}

/// What the reference at `cursor` on page drawing `uid` shows; `picked` is the drawing object there, `radius` how near a
/// cable reference's point counts. `None` for anything that is no reference, and for one with no other end. Read only.
pub fn shows(p: &Project, uid: u64, cursor: Vec2, radius: f64, picked: Option<Handle>) -> Option<Shows> {
    let page = p.page_of(uid)?;
    let view = p.pages.get(&page).filter(|v| !v.unavailable)?;
    let doc = p.ledger.document();
    let near = || in_range(cursor).then(|| crate::references::draw::cables::reference_at(doc, page, pt(cursor), radius)).flatten();
    let (source, row) = match near() {
        Some(r) => (r, None),
        None => {
            let h = picked?;
            match view.map.get(h)? {
                Mapped::RefText(r) => (r, None),
                Mapped::Fan(_) => (view.map.reference_of(h)?, None),
                Mapped::DeviceReference(r) => match doc.representations().get(&r)?.subject {
                    Subject::Aid(_) => (r, None),
                    Subject::Device(c) => {
                        let dev = ecad_electrical::references::devices::classify::device(doc, c);
                        if dev.head == Some(r) { (r, Some(row_of(doc, view.map.device_reference_part(h)?.1, &dev)?)) } else { (r, None) }
                    }
                    _ => return None,
                },
                Mapped::Item(i) => {
                    let (r, _) = doc.representation_of_item(i)?;
                    ecad_electrical::continuations::arrow(doc, r)?;
                    (r, None)
                }
                _ => return None,
            }
        }
    };
    let jump = goto(doc, p.reference(), source, row, None).ok()?;
    Some(Shows { source, target: jump.target, page: jump.page, at: jump.at })
}

/// The contact of the row that part `index` of `dev`'s table belongs to; `None` for its header, and for a contact not
/// drawn.
fn row_of(doc: &Document, index: u32, dev: &ecad_electrical::references::devices::classify::Device) -> Option<RepresentationId> {
    let mut places = ecad_electrical::references::devices::places::Places::new(doc);
    let table = crate::references::draw::devices::table(doc, &mut places, dev)?;
    table.rows.get(table.parts.get(usize::try_from(index).ok()?)?.row?)?.rep
}
