//! The panel layout page of a location, as `newpage {location}` makes it, and what deleting an enclosure takes
//! with it. The engine's session commands commit these and open or close the page.
//!
//! # Semantics
//! - A location with its page: that page opens; nothing is recorded.
//! - A location with an enclosure and no page: the page is added at the type's scale.
//! - A location with no enclosure: the enclosure (the standard's sizes) and its page, in one transaction.
//! - Deleting an enclosure takes its footprints, its panel items and its page with it, in one transaction;
//!   the devices and their locations stay.

use ecad_model::objects::styles::StyleRef;
use ecad_model::{Document, EnclosureId, Form, IdAllocator, Noun, Op, PageId, PageKind, Subject};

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

/// The panel layout page of the location with code `location`, of page type `ty` (`panel` unless given).
///
/// # Errors
/// A location not in the list; a page type that does not exist.
pub fn plan_panel_page(doc: &Document, ids: &mut IdAllocator, location: &str, ty: Option<&str>) -> Result<PanelPage, CmdError> {
    let loc = location_of_code(doc, location)?;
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
    // Drawing on the page (text, lines, a drawn aid) is not the layout's: it is refused, never lost.
    if let Some(p) = page
        && (doc.items_on(p).next().is_some()
            || doc.routes_on(p).next().is_some()
            || doc.representations_on(p).any(|(_, r)| !(matches!(r.form, Form::Footprint(_)) && matches!(r.subject, Subject::Device(_)))))
    {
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
    if let Some(page) = page {
        let index = doc.page_order().iter().position(|p| *p == page).unwrap_or(0);
        if doc.page_order().len() <= 1 {
            return Err(CmdError::refused("A project keeps at least one page."));
        }
        if page == active {
            show = doc.page_order().get(..index).and_then(|b| b.last()).or_else(|| doc.page_order().get(index + 1)).copied();
        }
        if let Some(x) = doc.pages().get(&page) {
            ops.push(Op::RemovePage { id: page, page: x.clone(), index });
        }
    }
    // A drawing from 3D of this enclosure stays on its page, no longer tied to it.
    for (id, u) in doc.underlays().iter().filter(|(_, u)| u.enclosure == Some(e)) {
        let after = ecad_model::Underlay { enclosure: None, ..u.clone() };
        ops.push(Op::ModifyUnderlay { id: *id, before: Box::new(u.clone()), after: Box::new(after) });
    }
    ops.push(Op::DeleteEnclosure { id: e, enclosure });
    let with = if page.is_some() { " and its panel layout page" } else { "" };
    Ok(EnclosureDeleted { ops, show, message: format!("Deleted {cp}'s enclosure{with}. Press u to bring it back.") })
}
