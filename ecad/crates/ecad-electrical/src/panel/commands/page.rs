//! The panel layout page of a location, as `newpage {location}` makes it, and what deleting an enclosure takes
//! with it. The engine's session commands commit these and open or close the page.
//!
//! # Semantics
//! - A location with its page: that page opens; nothing is recorded.
//! - A location with an enclosure and no page: the page is added at the type's scale.
//! - A location with no enclosure: the enclosure (the standard's sizes) and its page, in one transaction.
//! - Deleting an enclosure takes its footprints, its panel items and its page with it, in one transaction;
//!   the devices and their locations stay.

use ecad_model::objects::panel::{Crop, Face, PanelView, Scale, ViewFaces};
use ecad_model::objects::styles::StyleRef;
use ecad_model::{Document, EnclosureId, Form, IdAllocator, Noun, Op, PageId, PageKind, PanelItemId, Subject};

use super::enclosure::{location_of_code, new_enclosure};
use crate::error::CmdError;
use crate::panel::checks::code;
use crate::panel::{enclosure_at, page_of};

/// The built-in page type of a panel layout page.
pub const PANEL_TYPE: &str = "panel";

/// What `newpage {location}` does.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelPage {
    /// The location's page exists: open it.
    Open(PageId),
    /// Add the page: `ops` first (the enclosure, when it is new), then the page of `kind` and `page_type`.
    New { ops: Vec<Op>, kind: PageKind, page_type: StyleRef, title: String, scale: String },
}

/// The panel layout page of the location with code `location`, of page type `ty` (`panel` unless given): its
/// overview, or with `rail` that rail's detail page (its face cropped round it, at [`DETAIL_SCALE`]).
///
/// # Errors
/// A location not in the list; a page type that does not exist; a rail that is not one of the location's.
pub fn plan_panel_page(
    doc: &Document, ids: &mut IdAllocator, location: &str, ty: Option<&str>, rail: Option<PanelItemId>,
) -> Result<PanelPage, CmdError> {
    let loc = location_of_code(doc, location)?;
    if let Some(rail) = rail {
        return plan_detail_page(doc, loc, location, ty, rail);
    }
    let mut ops = Vec::new();
    let enclosure = match enclosure_at(doc, loc) {
        Some(e) => {
            if let Some(page) = page_of(doc, e) {
                return Ok(PanelPage::Open(page));
            }
            e
        }
        None => {
            let id: EnclosureId = ids.fresh();
            ops.push(Op::CreateEnclosure { id, enclosure: new_enclosure(doc, loc) });
            id
        }
    };
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let scale = crate::styles::page::scale_of(doc, &page_type);
    let shown = doc.project().location(loc).map_or_else(|| location.trim().to_string(), |l| l.code.to_string());
    Ok(PanelPage::New {
        ops,
        kind: PageKind::PanelLayout { enclosure, scale, view: Default::default() },
        page_type,
        title: format!("Panel layout {shown}"),
        scale: ecad_model::Word::word(scale).to_string(),
    })
}

/// A detail page is drawn at 1:2 unless its page's scale is changed.
pub const DETAIL_SCALE: Scale = Scale::S2;

/// The detail page of rail `rail` of the enclosure at `loc`.
fn plan_detail_page(doc: &Document, loc: ecad_model::LocationId, location: &str, ty: Option<&str>, rail: PanelItemId) -> Result<PanelPage, CmdError> {
    let not_one = || CmdError::refused(format!("That is not a rail of {}'s enclosure.", location.trim()));
    let enclosure = enclosure_at(doc, loc).ok_or_else(not_one)?;
    let item = doc.panel_items().get(&rail).filter(|it| it.enclosure == enclosure && it.is_rail()).ok_or_else(not_one)?;
    if let Some(page) = crate::panel::detail_page_of(doc, rail) {
        return Ok(PanelPage::Open(page));
    }
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let faces = match item.face {
        Face::Plate => ViewFaces::Plate,
        Face::Door => ViewFaces::Door,
    };
    let shown = doc.project().location(loc).map_or_else(|| location.trim().to_string(), |l| l.code.to_string());
    let name = crate::panel::checks::run_numbers(doc, enclosure).into_iter().find(|(r, _)| *r == rail).map_or_else(|| "Rail".to_string(), |(_, n)| n);
    Ok(PanelPage::New {
        ops: Vec::new(),
        kind: PageKind::PanelLayout {
            enclosure,
            scale: DETAIL_SCALE,
            view: PanelView { faces, crop: Crop::Rail(rail), cable_entry: ecad_model::objects::panel::CableEntry::Hidden },
        },
        page_type,
        title: format!("Panel layout {shown} {name}"),
        scale: ecad_model::Word::word(DETAIL_SCALE).to_string(),
    })
}

/// `ops`' added page given the panel layout `kind` and `page_type`.
pub fn stamp_panel_page(ops: &mut [Op], kind: PageKind, page_type: &StyleRef) {
    for op in ops {
        if let Op::AddPage { page, .. } = op {
            page.kind = kind;
            page.page_type = Some(page_type.clone());
        }
    }
}

/// What deleting an enclosure does: its ops, the page to show when its page is the one shown, and the echo.
#[derive(Debug, Clone, PartialEq)]
pub struct EnclosureDeleted {
    pub ops: Vec<Op>,
    pub show: Option<PageId>,
    pub message: String,
}

/// Deleting the enclosure of the location with code `location`, with `active` the page shown.
///
/// # Errors
/// A location not in the list or with no enclosure; a panel layout page with drawing on it besides the footprints;
/// a project whose only page is the enclosure's.
pub fn plan_delete_enclosure(doc: &Document, location: &str, active: PageId) -> Result<EnclosureDeleted, CmdError> {
    let loc = location_of_code(doc, location)?;
    let e = enclosure_at(doc, loc).ok_or_else(|| CmdError::refused(format!("{} has no enclosure.", location.trim())))?;
    let enclosure = doc.enclosures().get(&e).cloned().ok_or(CmdError::NotFound(Noun::Object))?;
    let cp = code(doc, &enclosure);
    let page = page_of(doc, e);
    // Its overview and its detail pages.
    let pages: Vec<PageId> = crate::panel::pages_of(doc, e).collect();
    // Drawing on a page (text, lines, a drawn aid) is not the layout's: it is refused, never lost.
    if pages.iter().any(|&p| {
        doc.items_on(p).next().is_some()
            || doc.routes_on(p).next().is_some()
            || doc.representations_on(p).any(|(_, r)| !(matches!(r.form, Form::Footprint(_)) && matches!(r.subject, Subject::Device(_))))
    }) {
        return Err(CmdError::refused(format!("{cp}'s panel layout page has drawing on it. Delete that first, then the enclosure.")));
    }
    let mut ops = Vec::new();
    for (rep, r) in doc.representations() {
        if matches!(r.form, Form::Footprint(_)) && matches!(r.subject, Subject::Device(_)) && Some(r.page) == page {
            ops.push(Op::UnlinkRepresentation { id: *rep, rep: r.clone() });
        }
    }
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e) {
        ops.push(Op::DeletePanelItem { id: *id, item: it.clone() });
    }
    let mut show = None;
    if !pages.is_empty() {
        let order = doc.page_order();
        if order.iter().all(|p| pages.contains(p)) {
            return Err(CmdError::refused("A project keeps at least one page."));
        }
        // The shown page goes: the nearest page before it that stays, else after it.
        if let Some(index) = order.iter().position(|p| *p == active && pages.contains(p)) {
            let stays = |p: &&PageId| !pages.contains(p);
            show = order[..index].iter().rev().find(stays).or_else(|| order[index + 1..].iter().find(stays)).copied();
        }
        // Last first, so each index is the page's place when its op runs.
        for (index, p) in order.iter().enumerate().rev().filter(|(_, p)| pages.contains(p)) {
            if let Some(x) = doc.pages().get(p) {
                ops.push(Op::RemovePage { id: *p, page: x.clone(), index });
            }
        }
    }
    // A drawing from 3D of this enclosure stays on its page, no longer tied to it.
    for (id, u) in doc.underlays().iter().filter(|(_, u)| u.enclosure == Some(e)) {
        let after = ecad_model::Underlay { enclosure: None, ..u.clone() };
        ops.push(Op::ModifyUnderlay { id: *id, before: Box::new(u.clone()), after: Box::new(after) });
    }
    ops.push(Op::DeleteEnclosure { id: e, enclosure });
    let with = match pages.len() {
        0 => "",
        1 => " and its panel layout page",
        _ => " and its panel layout pages",
    };
    Ok(EnclosureDeleted { ops, show, message: format!("Deleted {cp}'s enclosure{with}. Press u to bring it back.") })
}
