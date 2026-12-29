//! The panel layout page of a location, as `newpage {location}` makes it, and what deleting an enclosure takes
//! with it. The engine's session commands commit these and open or close the page.
//!
//! # Semantics
//! - A location with its page: that page opens; nothing is recorded.
//! - A location with an enclosure and no page: the page is added at the type's scale.
//! - With views asked for: a page of those views is added, whatever pages there are, at the first scale from the type's down at which
//!   they fit. It is the enclosure's overview only when that has none.
//! - A fitted plate: its drilling drawing opens, or is added at the first scale, from 1:1 down, at which it fits.
//! - A location with no enclosure: the enclosure (the standard's sizes) and its page, in one transaction.
//! - Deleting an enclosure takes its footprints, its panel items and its page with it, in one transaction;
//!   the devices and their locations stay.

use ecad_model::objects::panel::{Crop, Face, FaceCorner, FacePt, PanelItemKind, PanelView, Scale, Shows, ViewSet};
use ecad_model::objects::styles::StyleRef;
use ecad_model::{Document, EnclosureId, Form, IdAllocator, Noun, Op, PageId, PageKind, PanelItemId, Subject};

use super::enclosure::{location_of_code, new_enclosure};
use crate::checks::Sentence;
use crate::error::CmdError;
use crate::language::{Language, Prints};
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

/// What a page other than the overview shows.
#[derive(Debug, Clone, PartialEq)]
pub enum DetailOf {
    /// One rail and the devices on it.
    Rail(PanelItemId),
    /// A band of the face across its whole width holding these rails: from halfway to what the next rail above holds
    /// (or the face's top) to halfway to what the next rail below holds (or its bottom), so pages of neighbouring rails tile the face.
    /// Everything mounted in the band prints (trunking, cut-outs, plate-mounted devices).
    Rails(Vec<PanelItemId>),
    /// A rectangle of the mounting plate, face millimetres from its bottom-left corner.
    Area { lo: FacePt, hi: FacePt },
    /// Not a part: these faces, whole.
    Views(ViewSet),
    /// The drilling drawing of one fitted plate by itself.
    Plate(PanelItemId),
}

/// The panel layout page of the location with tag `location`, of page type `ty` (`panel` unless given): its
/// overview, or with `detail` a detail page of part of a face (at [`DETAIL_SCALE`]).
///
/// # Errors
/// A location not in the list; a page type that does not exist; a rail that is not one of the location's; rails on
/// different faces; an area that is not a rectangle within the plate; a fitted plate that is not one of the location's.
pub fn plan_panel_page(
    doc: &Document, ids: &mut IdAllocator, location: &str, ty: Option<&str>, detail: Option<DetailOf>,
) -> Result<PanelPage, CmdError> {
    let loc = location_of_code(doc, location)?;
    // One rail named in `rails` is that rail's detail page.
    let detail = match detail {
        Some(DetailOf::Rails(r)) if r.len() == 1 => r.first().copied().map(DetailOf::Rail),
        d => d,
    };
    match detail {
        Some(DetailOf::Rail(rail)) => return plan_detail_page(doc, loc, location, ty, rail),
        Some(DetailOf::Plate(plate)) => return plan_plate_page(doc, loc, location, ty, plate),
        Some(DetailOf::Views(views)) => return plan_views_page(doc, loc, location, ty, views),
        Some(d) => return plan_window_page(doc, loc, location, ty, &d),
        None => {}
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
    let shown = doc.project().location_designation(loc).unwrap_or_else(|| location.trim().to_string());
    Ok(PanelPage::New {
        ops,
        kind: PageKind::PanelLayout { enclosure, scale, view: Default::default() },
        page_type,
        title: overview_title(doc, &shown),
        scale: ecad_model::Word::word(scale).to_string(),
    })
}

/// A page of the views `views` of the enclosure at `loc`.
fn plan_views_page(doc: &Document, loc: ecad_model::LocationId, location: &str, ty: Option<&str>, views: ViewSet) -> Result<PanelPage, CmdError> {
    let code = location.trim();
    let enclosure = enclosure_at(doc, loc).ok_or_else(|| CmdError::refused(format!("{code} has no enclosure.")))?;
    let enc = doc.enclosures().get(&enclosure).ok_or(CmdError::NotFound(Noun::Object))?;
    for face in views.iter().filter_map(ecad_model::objects::panel::View::face) {
        super::has_face(doc, enclosure, face)?;
    }
    let overview = page_of(doc, enclosure).is_none();
    let view = PanelView { shows: Shows::Whole { views, overview }, ..Default::default() };
    if let Some(why) = view.problem() {
        return Err(CmdError::refused(format!("That is not a view a page can show: {why}.")));
    }
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let own = crate::styles::page::scale_of(doc, &page_type);
    let scale = scale_from(doc, enclosure, enc, view, own).unwrap_or(own);
    let shown = doc.project().location_designation(loc).unwrap_or_else(|| code.to_string());
    let what = (!overview).then(|| Sentence::new(crate::language::VIEWS));
    Ok(PanelPage::New {
        ops: Vec::new(),
        kind: PageKind::PanelLayout { enclosure, scale, view },
        page_type,
        title: title_in(doc, &shown, what),
        scale: ecad_model::Word::word(scale).to_string(),
    })
}

/// The first scale from `first` down at which what `view` shows of enclosure `e` fits a new page of it.
fn scale_from(doc: &Document, e: EnclosureId, enc: &ecad_model::objects::panel::Enclosure, view: PanelView, first: Scale) -> Option<Scale> {
    // It gets the sheet of a page that has none of its own.
    let like = crate::panel::pages_of(doc, e).find(|p| doc.pages().get(p).is_some_and(|x| x.sheet.is_none())).unwrap_or(PageId(0));
    let area = crate::panel::layout::drawing_area(doc, like);
    let mut scales = <Scale as ecad_model::Word>::ALL.iter().copied().skip_while(|s| s.n() < first.n());
    scales.find(|s| crate::panel::layout::fits_area(doc, area, enc, *s, view))
}

/// The drilling drawing of fitted plate `plate` of the enclosure at `loc`.
fn plan_plate_page(doc: &Document, loc: ecad_model::LocationId, location: &str, ty: Option<&str>, plate: PanelItemId) -> Result<PanelPage, CmdError> {
    let not_one = || CmdError::refused(format!("That is not a fitted plate of {}'s enclosure.", location.trim()));
    let enclosure = enclosure_at(doc, loc).ok_or_else(not_one)?;
    let enc = doc.enclosures().get(&enclosure).ok_or_else(not_one)?;
    doc.panel_items().get(&plate).filter(|it| it.enclosure == enclosure && it.is_fitted_plate()).ok_or_else(not_one)?;
    if let Some(page) = crate::panel::drilling_page_of(doc, plate) {
        return Ok(PanelPage::Open(page));
    }
    let view = PanelView::of_plate(plate, FaceCorner::BottomLeft);
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let scale = scale_from(doc, enclosure, enc, view, Scale::S1).unwrap_or(Scale::S1);
    let shown = doc.project().location_designation(loc).unwrap_or_else(|| location.trim().to_string());
    Ok(PanelPage::New {
        ops: Vec::new(),
        kind: PageKind::PanelLayout { enclosure, scale, view },
        page_type,
        title: title_in(doc, &shown, Some(crate::language::rails_shown(doc, enclosure, &[plate]))),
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
    // Its own detail page (a page of several rails that holds it is another view).
    let own = crate::panel::pages_of(doc, enclosure)
        .find(|p| matches!(doc.pages().get(p).map(|x| x.kind), Some(PageKind::PanelLayout { view, .. }) if view.crop() == Some(Crop::Rail(rail))));
    if let Some(page) = own {
        return Ok(PanelPage::Open(page));
    }
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let shown = doc.project().location_designation(loc).unwrap_or_else(|| location.trim().to_string());
    let name = crate::language::rails_shown(doc, enclosure, &[rail]);
    Ok(PanelPage::New {
        ops: Vec::new(),
        kind: PageKind::PanelLayout { enclosure, scale: DETAIL_SCALE, view: PanelView::part(item.face, Crop::Rail(rail)) },
        page_type,
        title: title_in(doc, &shown, Some(name)),
        scale: ecad_model::Word::word(DETAIL_SCALE).to_string(),
    })
}

/// A detail page of a band of rails or of an area of the plate, at [`DETAIL_SCALE`]: a band stores its top and bottom
/// rails, so it follows them; an area stores its rectangle.
fn plan_window_page(doc: &Document, loc: ecad_model::LocationId, location: &str, ty: Option<&str>, detail: &DetailOf) -> Result<PanelPage, CmdError> {
    let code = location.trim();
    let enclosure = enclosure_at(doc, loc).ok_or_else(|| CmdError::refused(format!("{code} has no enclosure.")))?;
    let enc = doc.enclosures().get(&enclosure).ok_or(CmdError::NotFound(Noun::Object))?;
    let (face, crop, what) = match detail {
        DetailOf::Rails(rails) => rails_crop(doc, enclosure, rails, code)?,
        DetailOf::Area { lo, hi } => {
            let size = enc.face(Face::Plate).ok_or(CmdError::NotFound(Noun::Object))?;
            if hi.x.0 > size.width.0 + 1e-6 || hi.y.0 > size.height.0 + 1e-6 {
                let (w, h) =
                    (ecad_model::geometry::units::number_text(size.width.0, ""), ecad_model::geometry::units::number_text(size.height.0, ""));
                return Err(CmdError::refused(format!("That area runs off {code}'s mounting plate, {w} \u{d7} {h} mm. Give corners within it.")));
            }
            (Face::Plate, Crop::Rect { lo: *lo, hi: *hi }, Sentence::new(crate::language::DETAIL))
        }
        DetailOf::Rail(_) | DetailOf::Views(_) | DetailOf::Plate(_) => return Err(CmdError::input("this page shows a part of a face")),
    };
    let view = PanelView::part(face, crop);
    if let Some(why) = view.problem() {
        return Err(CmdError::refused(format!("That is not a view a page can show: {why}.")));
    }
    // The same view again: its page opens.
    if let Some(page) = crate::panel::pages_of(doc, enclosure)
        .find(|p| matches!(doc.pages().get(p).map(|x| x.kind), Some(PageKind::PanelLayout { view: v, .. }) if v == view))
    {
        return Ok(PanelPage::Open(page));
    }
    let page_type = crate::styles::find(doc, &crate::styles::page::CATALOGUE, ty.unwrap_or(PANEL_TYPE))?;
    let shown = doc.project().location_designation(loc).unwrap_or_else(|| code.to_string());
    Ok(PanelPage::New {
        ops: Vec::new(),
        kind: PageKind::PanelLayout { enclosure, scale: DETAIL_SCALE, view },
        page_type,
        title: title_in(doc, &shown, Some(what)),
        scale: ecad_model::Word::word(DETAIL_SCALE).to_string(),
    })
}

/// The band crop of rails `rails` of enclosure `e` ([`DetailOf::Rails`]): their face, the crop naming the top and
/// bottom rail of them as they lie now (the band holds what is between), and their names for the page's title.
fn rails_crop(doc: &Document, e: EnclosureId, rails: &[PanelItemId], code: &str) -> Result<(Face, Crop, Sentence), CmdError> {
    let not_one = || CmdError::refused(format!("That is not a rail of {code}'s enclosure."));
    let mut face = None;
    let mut by_height: Vec<(f64, PanelItemId)> = Vec::new();
    for r in rails {
        let item = doc.panel_items().get(r).filter(|it| it.enclosure == e && it.is_rail()).ok_or_else(not_one)?;
        if face.is_some_and(|f| f != item.face) {
            return Err(CmdError::refused("Those rails are on different faces; a page shows rails of one face."));
        }
        face = Some(item.face);
        let rect = crate::panel::geometry::item_rect(&item.kind).ok_or_else(not_one)?;
        by_height.push((rect.y1, *r));
    }
    let face = face.ok_or_else(|| CmdError::input("`rails` names no rail"))?;
    // Top first, as the rails are numbered.
    by_height.sort_by(|a, b| b.0.total_cmp(&a.0));
    by_height.dedup_by_key(|x| x.1);
    let (Some((_, first)), Some((_, last))) = (by_height.first(), by_height.last()) else { return Err(not_one()) };
    let shown: Vec<PanelItemId> = by_height.iter().map(|(_, r)| *r).collect();
    Ok((face, Crop::Rails { first: *first, last: *last }, crate::language::rails_shown(doc, e, &shown)))
}

/// The title a new overview of the location shown as `code` gets, in the drawing language.
pub fn overview_title(doc: &Document, code: &str) -> String {
    title_in(doc, code, None)
}

/// The title of a new page of the location shown as `code`, in the drawing language.
fn title_in(doc: &Document, code: &str, what: Option<Sentence>) -> String {
    Language::of(doc).said(&crate::language::panel_title(code, what))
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
    /// The enclosure's location tag (`+CP1`).
    pub code: String,
    pub ops: Vec<Op>,
    pub show: Option<PageId>,
    pub message: String,
}

/// How many of each thing go with an enclosure, and how many devices come off its panel and stay in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GoesWithEnclosure {
    pub pages: usize,
    pub devices: usize,
    pub rails: usize,
    pub trunking: usize,
    pub cut_outs: usize,
    pub dimensions: usize,
    pub fitted_plates: usize,
    pub backgrounds: usize,
    pub images: usize,
    /// It has a link to 3D, with the pictures that came from there.
    pub in_3d: bool,
}

impl EnclosureDeleted {
    /// What goes, counted from the ops themselves.
    pub fn goes(&self) -> GoesWithEnclosure {
        let mut g = GoesWithEnclosure::default();
        for op in &self.ops {
            match op {
                Op::RemovePage { .. } => g.pages += 1,
                Op::UnlinkRepresentation { .. } => g.devices += 1,
                Op::DeletePanelItem { item, .. } => match item.kind {
                    PanelItemKind::Rail { .. } => g.rails += 1,
                    PanelItemKind::Trunking { .. } => g.trunking += 1,
                    PanelItemKind::CutOut { .. } => g.cut_outs += 1,
                    PanelItemKind::Dimension { .. } => g.dimensions += 1,
                    // It is a device, which stays.
                    PanelItemKind::Busbar { .. } => g.devices += 1,
                    PanelItemKind::FittedPlate { .. } => g.fitted_plates += 1,
                },
                Op::DeleteUnderlay { .. } => g.backgrounds += 1,
                Op::DeletePlacedImage { .. } => g.images += 1,
                Op::DeleteEnclosure { enclosure, .. } => g.in_3d = enclosure.in_3d.is_some(),
                _ => {}
            }
        }
        g
    }
}

/// Deleting the enclosure of the location with tag `location`, with `active` the page shown.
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
            if let Some((id, u)) = doc.underlay_on(*p) {
                ops.push(Op::DeleteUnderlay { id, underlay: Box::new(u.clone()) });
            }
            for (id, x) in doc.placed_images().iter().filter(|(_, x)| x.page == *p) {
                ops.push(Op::DeletePlacedImage { id: *id, placed: Box::new(x.clone()) });
            }
            if let Some(x) = doc.pages().get(p) {
                ops.push(Op::RemovePage { id: *p, page: x.clone(), index });
            }
        }
    }
    ops.push(Op::DeleteEnclosure { id: e, enclosure });
    let with = match pages.len() {
        0 => "",
        1 => " and its panel layout page",
        _ => " and its panel layout pages",
    };
    let message = format!("Deleted {cp}'s enclosure{with}. Press u to bring it back.");
    Ok(EnclosureDeleted { code: cp, ops, show, message })
}
