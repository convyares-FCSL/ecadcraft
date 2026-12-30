//! The panel layout's click-based forms, on the canvas's prompt machine: drawing a rail or a trunking run, a
//! cut-out and a dimension; laying a busbar; giving something a note; placing a device's footprint from the list of what is still to place; moving,
//! copying, turning, removing and deleting what is on the page. Each commits through its command's JSON form, one
//! transaction per object; Esc at any step writes nothing.
//!
//! # Semantics
//! - A click is read on the face under it, in face millimetres from that face's bottom-left corner, snapped to
//!   the standard's step (`panel.snap`) while Snap is on. A typed point (`120,300`) is face millimetres on the
//!   face named last by the keyword **Door** or **Plate** or by any face's own word (`right-outside`); at first that is the
//!   plate, or the first view of a page without it, and the prompt names it. A point off every view is refused at the prompt.
//! - A click over a fitted plate puts what is placed on that plate, and the prompt says so before the click. The cut-out form's
//!   **Wall** cuts the wall itself. A device over a rail goes on the rail alone.
//! - Every form refuses to start on a page that is not a panel layout page.

mod array;
mod busbar;
mod footprints;
mod items;
mod plates;

pub(crate) use array::panelarray;
pub(crate) use busbar::{panelbusbar, panelnote};
pub use footprints::HELD;
pub(crate) use footprints::{deletepanelitem, panelcopy, panelmove, panelrotate, placefootprint, removefootprint};
pub(crate) use items::{cutout, dimension, rail, trunking};
pub use plates::GLAND;
pub(crate) use plates::fittedplate;

use ecad_canvas::Session;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_electrical::panel::geometry::Rect;
use ecad_electrical::panel::layout::FaceLayout;
use ecad_model::objects::panel::{Face, FacePt};
use ecad_model::{Document, Enclosure, EnclosureId, PageId, PageKind, PanelItemId, Primitive, Pt};

use crate::convert::kind_for_primitive;
use crate::pointer::pick::{from_cursor, pick_radius, pt, read};
use crate::pointer::preview::preview_entity;
use crate::properties::forms::{R, other};

/// Refusal of a point that is on no view.
pub(crate) const OFF_FACES: &str = "That point is on none of the page's views.";
/// Refusal of a panel form on another kind of page.
pub(crate) const NOT_PANEL_PAGE: &str = "Panel items go on a panel layout page.";
/// `ecad.check-warning`.
pub(crate) const WARNING_ACI: u8 = 2;

/// The panel layout page a form works on: its enclosure and where its faces are.
#[derive(Clone)]
pub(crate) struct PanelPage {
    pub(crate) page: PageId,
    pub(crate) id: EnclosureId,
    pub(crate) enclosure: Enclosure,
    pub(crate) layout: FaceLayout,
    /// The enclosure's location tag (`+CP1`), which the JSON forms name it by.
    pub(crate) code: String,
    /// The standard's snap step, face millimetres.
    pub(crate) snap: f64,
}

impl PanelPage {
    /// The open page, when it is a panel layout page; else the form's refusal `refusal`.
    pub(crate) fn open(s: &Session, refusal: &str) -> R<PanelPage> {
        read(s, |p, page| Ok(Self::of(p.ledger.document(), page))).map_err(other)?.ok_or_else(|| other(refusal))
    }

    fn of(doc: &Document, page: PageId) -> Option<PanelPage> {
        let PageKind::PanelLayout { enclosure: id, .. } = doc.pages().get(&page)?.kind else { return None };
        let enclosure = doc.enclosures().get(&id)?.clone();
        let layout = ecad_electrical::panel::layout::layout(doc, page, &enclosure)?;
        let code = ecad_electrical::panel::checks::code(doc, &enclosure);
        Some(PanelPage { page, id, enclosure, layout, code, snap: ecad_electrical::defaults::panel::snap(doc) })
    }

    /// `face`, when the enclosure has it; else the refusal `+CP1 has no door.`
    pub(crate) fn has(&self, face: Face) -> R<Face> {
        match self.enclosure.face(face) {
            Some(_) => Ok(face),
            // The walls follow from the size, so a door is all an enclosure can lack.
            None => Err(other(format!("{} has no door.", self.code))),
        }
    }

    /// The face typed points are on until one is named.
    pub(crate) fn first_face(&self) -> Face {
        self.layout.main_face().unwrap_or_default()
    }

    /// The face and face point an input point means: a click on the face under it (snapped while Snap is on),
    /// a typed point on `typed` face. `None` when it is on none.
    pub(crate) fn point(&self, s: &Session, p: Vec2, typed: Face) -> Option<(Face, FacePt)> {
        if from_cursor(s, p) {
            let (face, at) = self.layout.from_page(&self.enclosure, pt(p))?;
            Some((face, self.snapped(s, at)))
        } else {
            let size = self.enclosure.face(typed)?;
            let ok = p.x >= 0.0 && p.y >= 0.0 && p.x <= size.width.0 && p.y <= size.height.0;
            ok.then_some((typed, FacePt::new(p.x, p.y)))
        }
    }

    /// An input point on `face`, wherever it is: a click in that face's millimetres (past its edges too), a
    /// typed point as it is. `None` for a click in a depth view, where nothing is placed.
    pub(crate) fn on(&self, s: &Session, p: Vec2, face: Face) -> Option<FacePt> {
        if !from_cursor(s, p) {
            return Some(FacePt::new(p.x, p.y));
        }
        let at = if self.layout.is_over_depth(&self.enclosure, pt(p)) { None } else { self.layout.on_face(face, pt(p)) };
        at.map(|at| self.snapped(s, at))
    }

    /// The cursor on `face`, unsnapped (previews follow the snapped point the session gives).
    pub(crate) fn cursor_on(&self, cursor: Vec2, face: Face) -> Option<FacePt> {
        self.layout.on_face(face, pt(cursor))
    }

    fn snapped(&self, s: &Session, at: FacePt) -> FacePt {
        if s.settings.snapmode { ecad_electrical::panel::pick::snapped(at, self.snap) } else { at }
    }

    /// The fitted plate under `at` on `face`.
    pub(crate) fn plate_under(&self, s: &Session, face: Face, at: FacePt) -> Option<PanelItemId> {
        read(s, |p, _| Ok(ecad_electrical::panel::commands::plate_under(p.ledger.document(), self.id, face, at))).ok().flatten()
    }

    /// ` on gland plate 1`: what a click at `at` on `face` puts a thing on, for the prompt.
    pub(crate) fn on_words(&self, s: &Session, face: Face, at: FacePt) -> String {
        let Some(plate) = self.plate_under(s, face, at) else { return String::new() };
        let name = read(s, |p, _| Ok(ecad_electrical::panel::commands::plate_name(p.ledger.document(), plate)));
        name.map_or_else(|_| String::new(), |n| format!(" on {n}"))
    }

    /// [`Self::on_words`] where the cursor is.
    pub(crate) fn on_words_here(&self, s: &Session) -> String {
        self.layout.from_page(&self.enclosure, pt(s.cursor)).map_or_else(String::new, |(face, at)| self.on_words(s, face, self.snapped(s, at)))
    }

    /// The pick box's radius in face millimetres.
    pub(crate) fn tolerance(&self, s: &Session) -> f64 {
        let per_mm = self.layout.face(1.0);
        pick_radius(s).filter(|_| per_mm > 0.0).map_or(2.0, |r| r / per_mm)
    }

    /// The page position of `p` on `face`.
    pub(crate) fn page_pt(&self, face: Face, p: FacePt) -> Option<Pt> {
        self.layout.to_page(face, p)
    }

    /// Rectangle `r` on `face` as a closed outline on the page.
    pub(crate) fn outline(&self, face: Face, r: &Rect) -> Option<EntityKind> {
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
        let vertices: Option<Vec<Pt>> = corners.iter().map(|(x, y)| self.page_pt(face, FacePt::new(*x, *y))).collect();
        Some(kind_for_primitive(&Primitive::Polyline { vertices: vertices?, closed: true, bulges: ecad_model::Bulges::STRAIGHT }))
    }

    /// A circle of `diameter` millimetres centred at `c` on `face`.
    pub(crate) fn circle(&self, face: Face, c: FacePt, diameter: f64) -> Option<EntityKind> {
        Some(kind_for_primitive(&Primitive::Circle { center: self.page_pt(face, c)?, radius: self.layout.face(diameter / 2.0) }))
    }

    /// Outline `kind` drawn in ACI colour `aci`.
    pub(crate) fn coloured(s: &Session, kind: Option<EntityKind>, aci: u8) -> Option<Entity> {
        kind.map(|k| preview_entity(s, k, aci))
    }
}

/// The face a keyword names: `Door` (its outside), `Plate`, or any face by its own word (`right-outside`).
pub(crate) fn face_keyword(k: &str) -> Option<Face> {
    match k.trim().to_ascii_lowercase().as_str() {
        "d" | "door" => Some(Face::DoorOutside),
        "p" | "plate" => Some(Face::Plate),
        word => ecad_model::Word::parse(word),
    }
}

/// Millimetres as the intent line shows them (`412 mm`).
pub(crate) fn mm(v: f64) -> String {
    ecad_model::geometry::units::number_text(v.abs().round(), "mm")
}
