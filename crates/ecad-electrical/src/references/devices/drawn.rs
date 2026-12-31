//! The lines and texts a drawn reference is made of.

use ecad_model::{Pt, RepresentationId};

/// Where a reference text sits across its point (the drawing maps it to the canvas's alignment,
/// `draw::reference`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Where a reference text sits up and down its point (as [`HAlign`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Baseline,
    Bottom,
    Middle,
    Top,
}

/// A drawn part of a reference: a line or a text, in drawing units.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Line(Pt, Pt),
    /// `rotation` in radians: 0 for every text but a continuation's reference.
    /// `kind` is the text style it is drawn in: its height is that style's, and the
    /// engine applies the style's font, weight and colour.
    Text {
        kind: ecad_model::look::TextKind,
        at: Pt,
        value: String,
        height: f64,
        halign: HAlign,
        valign: VAlign,
        rotation: f64,
    },
}

/// One part of a contact's text or a head's table.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The contact (its text) or the head (its table).
    pub rep: RepresentationId,
    /// Its index among that representation's parts (handles are kept by it).
    pub index: u32,
    pub shape: Shape,
    /// A colour of its own (spare, over), else ByLayer.
    pub aci: Option<u8>,
    /// The table row it belongs to.
    pub row: Option<usize>,
    /// The table's top bar (drawn at the wire lineweight).
    pub bar: bool,
    /// It says where a coil or a contact is: drawn in `sheet.place`, unless its text style has a colour of its own.
    pub place: bool,
}
