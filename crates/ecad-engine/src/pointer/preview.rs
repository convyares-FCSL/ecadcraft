//! What a click-based form draws while it waits: preview entities in the canvas colours, rings,
//! lines and preview text. Previews are never entities of the drawing.

use ecad_canvas::Says;
use ecad_canvas::Session;
use ecad_canvas::doc::color::Color as CColor;
use ecad_canvas::doc::{Circle, Entity, EntityKind, Handle, Line, Text};
use ecad_canvas::geom::{Vec2, Vec3};
use ecad_model::Pt;
use ecad_model::objects::wire::Colours;
use ecad_model::palette::{Sheet, wire};

use super::pick::{Capture, capture_at, pixel};

/// Canvas colours (design tokens, ACI on the dark canvas).
pub(crate) const CONNECTION_POINT_ACI: u8 = 4;
pub(crate) const ATTACHED_ACI: u8 = 3;
/// A neutral colour for loose ends, not red: light grey.
pub(crate) const LOOSE_ACI: u8 = 9;
/// "Will be refused" (`ecad.refuse-preview`, ACI 1, red).
pub(crate) const REFUSE_ACI: u8 = 1;

/// Glyph sizes in screen pixels (design tokens).
pub(crate) const CONNECTION_POINT_RING_PX: f64 = 8.0;
pub(crate) const RING_PX: f64 = 16.0;
const PREVIEW_TEXT_PX: f64 = 12.0;

/// A preview entity drawn in ACI colour `aci` (its own properties, not the current layer's).
pub(crate) fn preview_entity(s: &Session, kind: EntityKind, aci: u8) -> Entity {
    let mut common = s.current_common();
    common.color = CColor::Index(aci);
    Entity { handle: Handle(0), common, kind }
}

fn v3(p: Pt) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

/// A circle of `diameter_px` screen pixels around `at`.
pub(crate) fn ring_kind(at: Pt, diameter_px: f64, px: f64) -> EntityKind {
    EntityKind::Circle(Circle { center: v3(at), radius: diameter_px * px / 2.0, fill: None })
}

pub(crate) fn line_kind(a: Pt, b: Pt) -> EntityKind {
    EntityKind::Line(Line { a: v3(a), b: v3(b) })
}

/// A wire along `path` as a click would draw it, in `colours` on `sheet`: the first colour, and the second dashed over it.
/// Colours that draw as no line of their own (three of them) give nothing.
pub(crate) fn coloured_wire(s: &Session, path: &[Pt], colours: &Colours, sheet: &Sheet) -> Option<Vec<Entity>> {
    let of = ecad_electrical::cables::words::wire_colours(colours, sheet)?;
    let line = |a: Pt, b: Pt, c| {
        let mut e = preview_entity(s, line_kind(a, b), CONNECTION_POINT_ACI);
        e.common.color = CColor::True(crate::cables::draw::rgb(c));
        e
    };
    let mut out: Vec<Entity> = path.windows(2).filter_map(|w| if let [a, b] = w { Some(line(*a, *b, of.solid)) } else { None }).collect();
    if let Some(second) = of.dashes {
        let (on, off) = (f64::from(wire::DASH_ON_MM), f64::from(wire::DASH_OFF_MM));
        out.extend(ecad_electrical::cables::words::dash_segments(path, on, off).into_iter().map(|(a, b)| line(a, b, second)));
    }
    Some(out)
}

/// The "will attach" preview of a capture: a bold ring around the connection point. Its name is what the tool
/// [`capture_says`].
pub(crate) fn capture_preview(s: &Session, c: &Capture, aci: u8) -> Vec<Entity> {
    let Some(px) = pixel(s) else { return Vec::new() };
    [RING_PX - 1.0, RING_PX, RING_PX + 1.0].into_iter().map(|d| preview_entity(s, ring_kind(c.at, d, px), aci)).collect()
}

/// What a tool says of the connection point a click at `cursor` would take: `-> A1`.
pub(crate) fn capture_says(s: &Session, cursor: Vec2) -> Option<Says> {
    capture_at(s, cursor).map(|c| Says { text: format!("-> {}", c.name), refused: false })
}

/// A preview text line (`ecad.preview-text`: 12 px high) at `at`, in ACI colour `aci`.
pub(crate) fn preview_text(s: &Session, at: Pt, px: f64, value: String, aci: u8) -> Entity {
    preview_entity(s, preview_text_kind(at, PREVIEW_TEXT_PX * px, value), aci)
}

/// A line of text `height` high with its lower left at `at`.
pub(crate) fn preview_text_kind(at: Pt, height: f64, value: String) -> EntityKind {
    EntityKind::Text(Text {
        insert: v3(at),
        align_pt: None,
        height,
        value,
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: Default::default(),
        valign: Default::default(),
        backwards: false,
        upside_down: false,
    })
}
