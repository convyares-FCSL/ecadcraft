//! Reading the project behind the active drawing, and picking on it: the object under the pick
//! box, the connection point captured under the cursor (within the APERTURE) and the drawn
//! component an outline belongs to.
//!
//! The project is read with `try_lock` for prompts and previews, and released before any commit:
//! a busy project gives a plain prompt and no preview, never a deadlock. Typed points are taken
//! literally (the JSON form's own end resolution still applies to them).

use crate::ProjectError;
use ecad_canvas::doc::{Drawing, EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{EngineError, Session};
use ecad_electrical::commands::input::MAX_COORD;
use ecad_electrical::panel::pick::{PanelHit, object_at};
use ecad_electrical::terminal_strips::terminal_blocks::connection_point_name;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::panel_labels::Labelled;
use ecad_model::{ConnectionPointId, DeviceId, Form, ItemKind, PageId, Primitive, Pt, Subject};

use crate::access::{owner_of_active, try_lock};
use crate::panel::draw::PanelObject;
use crate::project::{Mapped, Project};
use crate::translate::connection_point_at;

/// Refusal on a drawing that is not an ECAD page.
pub const NOT_OWNED: &str = "this page is not owned by an ECAD project";

pub(crate) fn pt(v: Vec2) -> Pt {
    Pt::new(v.x, v.y)
}

pub(crate) fn v2(p: Pt) -> Vec2 {
    Vec2::new(p.x, p.y)
}

/// Whether a point may be used: finite and within [`MAX_COORD`].
pub(crate) fn in_range(p: Vec2) -> bool {
    p.is_finite() && p.x.abs() <= MAX_COORD && p.y.abs() <= MAX_COORD
}

/// Read the project owning the active drawing, with the page shown there. Refuses (with the
/// the usual wording) off an ECAD page, on an unavailable page and when the project is busy.
pub(crate) fn read<R>(s: &Session, f: impl FnOnce(&Project, PageId) -> Result<R, ProjectError>) -> Result<R, ProjectError> {
    let owner = owner_of_active(s).map_err(|_| NOT_OWNED.to_string()).map_err(ProjectError::refused)?;
    let uid = s.state().map_err(|e| ProjectError::refused(e.to_string()))?.uid;
    let mut guard = try_lock(&owner)?;
    let p = guard.as_any_mut().downcast_mut::<Project>().ok_or(ProjectError::refused(NOT_OWNED))?;
    let page = p.page_of(uid).ok_or(ProjectError::refused(NOT_OWNED))?;
    if p.pages.get(&page).is_some_and(|v| v.unavailable) {
        return Err(ProjectError::refused(crate::commands::UNAVAILABLE));
    }
    f(p, page)
}

/// The check every interactive form makes before its first prompt.
pub(crate) fn can_start(s: &Session) -> ecad_canvas::Result<()> {
    read(s, |_, _| Ok(())).map_err(|e| EngineError::Other(e.to_string()))
}

/// Drawing units per screen pixel, when usable.
pub(crate) fn pixel(s: &Session) -> Option<f64> {
    let px = s.pixel_size();
    (px.is_finite() && px > 0.0).then_some(px)
}

/// Whether `p` is the cursor's own position (a click), rather than a typed point.
pub(crate) fn from_cursor(s: &Session, p: Vec2) -> bool {
    let tol = pixel(s).map_or(1e-9, |px| px * 1e-3);
    p.is_finite() && s.cursor.is_finite() && p.near(s.cursor, tol)
}

/// How near a wire of the page shown a place counts as on it, in its units.
pub(crate) fn near_wire(s: &Session) -> f64 {
    read(s, |p, _| Ok(ecad_electrical::wires::on_wire(p.ledger.document()))).unwrap_or(0.0)
}

/// The pick box's radius in drawing units (as the canvas's single-object prompts pick).
pub(crate) fn pick_radius(s: &Session) -> Option<f64> {
    Some(pixel(s)? * s.settings.pickbox.max(1.0) * 1.5)
}

/// The object under the pick box at `p` (as the canvas's single-object prompts pick).
pub(crate) fn pick(s: &Session, p: Vec2) -> Option<Handle> {
    let r = pick_radius(s)?;
    if !in_range(p) {
        return None;
    }
    let h = s.pick_object(p, r).ok().flatten()?;
    // The sheet frame is not an object to pick. It is drawn behind everything else, so
    // it is only picked where nothing else is.
    let d = s.doc().ok()?;
    let frame = |h: Handle| d.entity(h).is_some_and(|e| e.common.layer == ecad_electrical::pages::frames::LAYER);
    if !frame(h) {
        return Some(h);
    }
    (!frame(h)).then_some(h)
}

/// A terminal under the cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub connection_point: ConnectionPointId,
    /// The terminal's position: the point used instead of the cursor.
    pub at: Pt,
    /// Its name as the preview shows it.
    pub name: String,
}

/// The terminal shown on `page` nearest to `cursor` within `aperture` drawing units, if any. At
/// equal distance the one the JSON form resolves at that point wins, so preview and transaction
/// agree.
pub fn capture(p: &Project, page: PageId, cursor: Vec2, aperture: f64) -> Option<Capture> {
    if !in_range(cursor) || !(aperture.is_finite() && aperture > 0.0) {
        return None;
    }
    let c = pt(cursor);
    let doc = p.ledger.document();
    let mut best: Option<(f64, Pt)> = None;
    for (_, _, at) in connection_point_positions(doc, page) {
        let d = at.dist(c);
        if d <= aperture && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, at));
        }
    }
    let (_, at) = best?;
    let connection_point = connection_point_at(doc, page, at, p.tolerance)?;
    Some(Capture { connection_point, at, name: connection_point_name(doc, connection_point) })
}

/// The capture at the cursor, with the session's aperture (APERTURE pixels). A point off the grid, which the cursor cannot
/// come to, is taken where the pointer is on it.
pub(crate) fn capture_at(s: &Session, cursor: Vec2) -> Option<Capture> {
    let aperture = pixel(s)? * s.settings.aperture.max(1.0);
    let pointed = s.pointed_at().filter(|_| from_cursor(s, cursor));
    read(s, |p, page| Ok(pointed.and_then(|at| capture(p, page, at, aperture)).or_else(|| capture(p, page, cursor, aperture)))).ok().flatten()
}

/// The terminal a point resolves to: captured when it is the cursor's, else only a terminal
/// exactly there (the JSON form's own resolution; typed points are literal).
pub(crate) fn connection_point_for(s: &Session, p: Vec2) -> Option<(ConnectionPointId, Pt, String)> {
    if from_cursor(s, p) {
        return capture_at(s, p).map(|c| (c.connection_point, c.at, c.name));
    }
    read(s, |proj, page| {
        let doc = proj.ledger.document();
        Ok(connection_point_at(doc, page, pt(p), proj.tolerance).map(|t| (t, pt(p), connection_point_name(doc, t))))
    })
    .ok()
    .flatten()
}

/// The drawn component `h` is an outline item of, with the item's primitive, or the reason it is
/// not one.
pub(crate) fn drawn_component(p: &Project, page: PageId, h: Handle) -> Result<(DeviceId, Primitive), ProjectError> {
    let map = &p.pages.get(&page).ok_or(ProjectError::refused("page view not found"))?.map;
    let doc = p.ledger.document();
    let item = match map.get(h) {
        Some(Mapped::Item(i)) => i,
        Some(Mapped::Marker(..) | Mapped::Tag(_) | Mapped::Label(_) | Mapped::DeviceReference(_)) => return Err(ProjectError::refused(NOT_OUTLINE)),
        Some(Mapped::Fan(k)) => return Err(ProjectError::refused(crate::cables::views::refusal(map, k))),
        Some(Mapped::Frame(_)) => return Err(ProjectError::refused(ecad_electrical::pages::frames::DERIVED)),
        Some(Mapped::JumperBar(..)) => return Err(ProjectError::refused(ecad_electrical::terminal_strips::jumper_bars::JUMPER_BAR_DERIVED)),
        Some(Mapped::SymbolLink(..)) => return Err(ProjectError::refused(ecad_electrical::devices::commands::symbol_links::LINK_DERIVED)),
        Some(Mapped::Tee(_)) => return Err(ProjectError::refused(ecad_electrical::wires::TEE_DERIVED)),
        Some(Mapped::EndName(_)) => return Err(ProjectError::refused(ecad_electrical::wires::END_NAME_DERIVED)),
        Some(Mapped::WireOrder(_)) => return Err(ProjectError::refused(ecad_electrical::wires::ORDER_DERIVED)),
        Some(Mapped::Panel(_)) => return Err(ProjectError::refused(ecad_electrical::panel::PANEL_DERIVED)),
        Some(Mapped::RefText(_) | Mapped::Image(_)) | None => return Err(ProjectError::refused(NOT_COMPONENT)),
    };
    let Some((_, rep)) = doc.representation_of_item(item) else { return Err(ProjectError::refused(NOT_COMPONENT)) };
    let Subject::Device(c) = rep.subject else { return Err(ProjectError::refused(NOT_OUTLINE)) };
    if rep.form != Form::Drawn {
        return Err(ProjectError::refused("connection points of placed symbols come from their definition"));
    }
    match doc.items().get(&item).map(|i| &i.kind) {
        Some(ItemKind::Primitive(prim)) => Ok((c, prim.clone())),
        _ => Err(ProjectError::refused(NOT_OUTLINE)),
    }
}

pub(crate) const NO_OUTLINE: &str = "No component outline there. Click on a component's outline.";
pub(crate) const NOT_COMPONENT: &str = "That object is not part of a component. Convert it to a component first.";
pub(crate) const NOT_OUTLINE: &str = "That is not a component outline.";

/// Every part of the device or item of a panel layout page that a click at `at` means, on `drawing` of page `uid`: the one
/// whose blank area is on top there, or the rail or cut-out round it, whose insides are not drawn. `taken` is what the page view
/// picked. `None`: what was taken is right as it is. That is something drawn over the area, or a label beside its thing.
pub fn panel_thing_at(p: &Project, uid: u64, drawing: &Drawing, at: Vec2, taken: Option<Handle>) -> Option<Vec<Handle>> {
    /// How closely curves are followed, on the page.
    const CURVES: f64 = 0.05;
    let page = p.page_of(uid)?;
    let map = &p.pages.get(&page)?.map;
    let doc = p.ledger.document();
    let id = doc.pages().get(&page)?.kind.enclosure()?;
    let taken_of = taken.and_then(|h| map.get(h));
    let labelled = match taken_of {
        Some(Mapped::Panel(PanelObject::Label(k))) => match k.of {
            Labelled::Footprint(r) => Some(PanelObject::Footprint(r)),
            Labelled::Item(i) => Some(PanelObject::Item(i)),
            _ => return None,
        },
        None if taken.is_none() => None,
        Some(Mapped::Panel(PanelObject::Footprint(_) | PanelObject::Item(_))) => None,
        _ => return None,
    };
    // From the top down: what was taken, or an area that covers all below it.
    let mut covering = None;
    for e in drawing.model.iter_rev() {
        if Some(e.handle) == taken && labelled.is_none() {
            return None;
        }
        if let (EntityKind::Wipeout(area), Some(Mapped::Panel(of))) = (&e.kind, map.get(e.handle))
            && area.contains(at, CURVES)
        {
            covering = Some(of);
            break;
        }
    }
    let thing = covering.or_else(|| {
        let enclosure = doc.enclosures().get(&id)?;
        let (face, at) = ecad_electrical::panel::layout::layout(doc, page, enclosure)?.from_page(enclosure, pt(at))?;
        let Some(PanelHit::Item(item)) = object_at(doc, id, face, at, 0.0) else { return None };
        let hollow = matches!(
            doc.panel_items().get(&item)?.kind,
            PanelItemKind::Rail { .. } | PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. }
        );
        hollow.then_some(PanelObject::Item(item))
    })?;
    (labelled.is_none() || labelled == Some(thing)).then(|| map.panel_handles(thing))
}

/// Every part of the device or item that a drag from `at` on a panel layout page moves: what a click there means
/// ([`panel_thing_at`]), on the side it stands on. `None` in a depth view and on the other side of a hole, where nothing is moved.
pub fn panel_thing_dragged(p: &Project, uid: u64, drawing: &Drawing, at: Vec2, taken: Option<Handle>) -> Option<Vec<Handle>> {
    let page = p.page_of(uid)?;
    let map = &p.pages.get(&page)?.map;
    let doc = p.ledger.document();
    let id = doc.pages().get(&page)?.kind.enclosure()?;
    let parts = panel_thing_at(p, uid, drawing, at, taken).or_else(|| Some(vec![taken?]))?;
    let Some(Mapped::Panel(thing)) = parts.first().and_then(|h| map.get(*h)) else { return None };
    let own = match thing {
        PanelObject::Footprint(rep) => doc.representations().get(&rep)?.form.footprint()?.face,
        PanelObject::Item(item) => doc.panel_items().get(&item)?.face,
        _ => return None,
    };
    let enclosure = doc.enclosures().get(&id)?;
    let layout = ecad_electrical::panel::layout::layout(doc, page, enclosure)?;
    let elsewhere = layout.is_over_depth(enclosure, pt(at)) || layout.from_page(enclosure, pt(at)).is_some_and(|(face, _)| face != own);
    (!elsewhere).then(|| map.panel_handles(thing))
}

/// Of `under` (objects of drawing `uid`, in the order to prefer them), the first one that is a
/// symbol drawn on its page: a click inside a symbol's body picks the symbol, not only a click on
/// its lines. Only reads.
pub fn first_symbol(p: &Project, uid: u64, under: &[Handle]) -> Option<Handle> {
    let page = p.page_of(uid)?;
    let map = &p.pages.get(&page)?.map;
    let doc = p.ledger.document();
    let is_symbol = |h: Handle| match map.get(h) {
        Some(Mapped::Item(id)) => doc.items().get(&id).is_some_and(|i| matches!(i.kind, ItemKind::Symbol(_))),
        _ => false,
    };
    under.iter().copied().find(|h| is_symbol(*h))
}
