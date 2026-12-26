//! An underlay drawn from its kept DXF, never stored: under the page's own content, on the locked layer
//! [`LAYER`], at the underlay's place and scale.
//!
//! # Semantics
//! - The shapes come from the session's read copy ([`super::cache`]); a DXF not read yet or one that does not read
//!   draws nothing.
//! - A point `p` of the DXF is drawn at `at + scale × (p − corner)`, where `corner` is the bottom-left corner of what the DXF
//!   holds.
//! - The DXF's layers map to tokens: `VISIBLE` in ink, medium; `HIDDEN` in ink 2, thin, dashed; `TEXT` in ink;
//!   `FILL`, `THIN`, `DASHED` and every other layer in ink 2, thin (`DASHED` dashed). Everything prints.
//!
//! The tokens are the Underlay section of `docs/reference/tokens.md`.

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Common, Entity, EntityKind, Handle, Lineweight};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_model::{Document, PageId, UnderlayId};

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

/// The parts of the underlay on `page`, from its read copy; none when the page has no underlay or its DXF is not
/// read.
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<UnderlayPart> {
    let Some((id, u)) = doc.underlay_on(page) else { return Vec::new() };
    let Some(Ok(read)) = super::cache::get(&u.dxf) else { return Vec::new() };
    let Some((corner, _)) = ecad_model::geometry::geom::extents(&read.prims) else { return Vec::new() };
    let m = Mat3::translate(Vec2::new(u.at.x, u.at.y))
        .then_before(Mat3::scale(u.scale, u.scale))
        .then_before(Mat3::translate(Vec2::new(-corner.x, -corner.y)));
    let part = |(i, p)| {
        let mut kind = kind_for_primitive(p);
        kind.transform(&m);
        UnderlayPart { of: id, kind, look: look(read.layer(i)) }
    };
    read.prims.iter().enumerate().map(part).collect()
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

/// The layer [`LAYER`]: locked, so the canvas's own edits and grips never touch the drawing.
pub fn layer() -> ecad_canvas::doc::Layer {
    let mut l = ecad_canvas::doc::Layer::new(LAYER);
    l.locked = true;
    l
}

/// Add the dashed linetype the underlay draws with, when the drawing lacks it.
pub fn add_linetype(d: &mut ecad_canvas::doc::Drawing) {
    if d.linetype(DASHED).is_none()
        && let Some(lt) = ecad_canvas::doc::library::standard_linetypes_for(d).into_iter().find(|l| l.name == DASHED)
    {
        d.linetypes.push(lt);
    }
}
