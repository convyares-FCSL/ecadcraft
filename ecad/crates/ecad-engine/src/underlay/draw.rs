//! An underlay drawn from its kept DXF, never stored: under the page's own content, on the locked layer
//! [`LAYER`], at the underlay's place and scale, cropped to the map's drawing area when asked.
//!
//! # Semantics
//! - The shapes come from the session's read copy ([`super::cache`]); a DXF not read yet or one that does not read
//!   draws nothing (its status says why).
//! - A sheet point `p` is drawn at `at + scale × (p − origin)`, where `origin` is the drawing area's bottom-left
//!   corner when `crop` is on and the map gives one, else the sheet's origin. Cropped, only shapes wholly inside
//!   the drawing area are drawn.
//! - With a map, each device's tag (as the map gives it) is drawn at the middle of its outline, in `ecad.underlay.text`,
//!   [`ecad_electrical::panel::underlay::TAG_MM`] high on paper or smaller to fit the outline (never below
//!   [`ecad_electrical::panel::underlay::MIN_TAG_MM`]), horizontal, in every view the map has; cropped, only the tags whose
//!   middle is inside the drawing area. The drawing does not need the DXF to carry the tags.
//! - With a map, the DXF's layer `ECAD-TAGS` (the 3D program's own tags) is not drawn, so each tag shows once; without
//!   a map it is drawn like any other layer.
//! - The DXF's layers map to tokens: `VISIBLE` in ink, medium; `HIDDEN` in ink 2, thin, dashed; `TEXT` in ink;
//!   `FILL`, `THIN`, `DASHED` and every other layer in ink 2, thin (`DASHED` dashed). Everything prints.
//!
//! The tokens are the Underlay section of `docs/reference/tokens.md`.

use cadcraft_engine::doc::color::Color;
use cadcraft_engine::doc::{Common, Entity, EntityKind, Handle, Lineweight};
use cadcraft_engine::geom::{Mat3, Vec2};
use ecad_model::{Document, PageId, Pt, Underlay, UnderlayId};

use crate::convert::kind_for_primitive;

/// The locked layer underlays are drawn on.
pub const LAYER: &str = "ECAD-UNDERLAY";
/// `ecad.underlay.visible`: medium, hundredths of a millimetre.
pub const VISIBLE_WEIGHT: u16 = 35;
/// `ecad.underlay.thin` and `ecad.underlay.hidden`: thin.
pub const THIN_WEIGHT: u16 = 13;
/// The dashed linetype of `HIDDEN` and `DASHED` lines.
pub const DASHED: &str = "DASHED";

/// How a DXF layer is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// `ecad.underlay.visible`.
    Visible,
    /// `ecad.underlay.thin` (`dashed` for `DASHED`).
    Thin { dashed: bool },
    /// `ecad.underlay.hidden`.
    Hidden,
    /// `ecad.underlay.text`.
    Text,
    /// `ecad.underlay.fill`.
    Fill,
}

/// The look of DXF layer `name` (case is ignored).
pub fn look(name: &str) -> Look {
    match name.to_ascii_uppercase().as_str() {
        "VISIBLE" => Look::Visible,
        "HIDDEN" => Look::Hidden,
        "TEXT" => Look::Text,
        "FILL" => Look::Fill,
        "DASHED" => Look::Thin { dashed: true },
        _ => Look::Thin { dashed: false },
    }
}

/// One shape of an underlay as drawn on its page.
#[derive(Debug, Clone, PartialEq)]
pub struct UnderlayPart {
    pub of: UnderlayId,
    pub kind: EntityKind,
    pub look: Look,
}

/// Where a sheet point of `u` is drawn: the transform from sheet millimetres to the page, and the sheet's crop
/// box when cropped.
pub fn placement(u: &Underlay) -> (Mat3, Option<[Pt; 2]>) {
    let area = u.map.as_ref().and_then(|m| m.sheet.drawing_area).filter(|_| u.crop).map(|[a, b]| [Pt::new(a[0], a[1]), Pt::new(b[0], b[1])]);
    let origin = area.map_or(Pt::new(0.0, 0.0), |[a, _]| a);
    let m = Mat3::translate(Vec2::new(u.at.x, u.at.y))
        .then_before(Mat3::scale(u.scale, u.scale))
        .then_before(Mat3::translate(Vec2::new(-origin.x, -origin.y)));
    (m, area)
}

/// The parts of the underlay on `page`, from its read copy; none when the page has no underlay or its DXF is not
/// read.
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<UnderlayPart> {
    let Some((id, u)) = doc.underlay_on(page) else { return Vec::new() };
    let Some(Ok(read)) = super::cache::get(&u.dxf) else { return Vec::new() };
    let (m, area) = placement(u);
    let mut out = Vec::with_capacity(read.prims.len());
    let own_tags = u.map.is_some();
    for (i, p) in read.prims.iter().enumerate() {
        if area.is_some_and(|a| !ecad_electrical::panel::underlay::inside(p, a)) {
            continue;
        }
        if own_tags && read.layer(i).eq_ignore_ascii_case(ecad_model::objects::underlay::TAGS_LAYER) {
            continue;
        }
        let mut kind = kind_for_primitive(p);
        kind.transform(&m);
        out.push(UnderlayPart { of: id, kind, look: look(read.layer(i)) });
    }
    let k = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    out.extend(ecad_electrical::panel::underlay::tags(u, area, k).into_iter().map(|t| UnderlayPart {
        of: id,
        kind: kind_for_primitive(&t),
        look: Look::Text,
    }));
    out
}

/// The entity of `part` with `handle`, in the colours of `sheet`.
pub fn entity(part: &UnderlayPart, handle: Handle, sheet: &ecad_model::palette::Sheet) -> Entity {
    let (weight, linetype, ink2) = match part.look {
        Look::Visible => (VISIBLE_WEIGHT, "Continuous", false),
        Look::Thin { dashed } => (THIN_WEIGHT, if dashed { DASHED } else { "Continuous" }, true),
        Look::Hidden => (THIN_WEIGHT, DASHED, true),
        Look::Text => (THIN_WEIGHT, "Continuous", false),
        Look::Fill => (THIN_WEIGHT, "Continuous", true),
    };
    let color = if ink2 { Color::True(crate::cables::draw::rgb(sheet.color(ecad_model::palette::Meaning::Ink2))) } else { Color::ByLayer };
    Entity {
        handle,
        common: Common { layer: LAYER.into(), linetype: linetype.into(), lineweight: Lineweight::Mm100(weight), color, ..Common::default() },
        kind: part.kind.clone(),
    }
}

/// The layer [`LAYER`]: locked, so CADCraft's own edits and grips never touch the drawing.
pub fn layer() -> cadcraft_engine::doc::Layer {
    let mut l = cadcraft_engine::doc::Layer::new(LAYER);
    l.locked = true;
    l
}

/// Add the dashed linetype the underlay draws with, when the drawing lacks it.
pub fn add_linetype(d: &mut cadcraft_engine::doc::Drawing) {
    if d.linetype(DASHED).is_none()
        && let Some(lt) = cadcraft_engine::doc::library::standard_linetypes_for(d).into_iter().find(|l| l.name == DASHED)
    {
        d.linetypes.push(lt);
    }
}
