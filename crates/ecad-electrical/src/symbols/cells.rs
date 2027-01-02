//! The PLC channel-cell shapes, and the mark of each as its symbol draws it.

use super::*;

/// The width of a slot terminal's symbol: one step of a cell's points, mm.
pub(crate) const TERMINAL_WIDTH: f64 = crate::plc::points::POINT_PITCH;

/// A cell's width and its points (role, x): its wiring's data ([`crate::plc::points::cell_shape`]).
pub(crate) fn cell_shape(key: StarterKey) -> Option<(f64, Vec<(ecad_model::ChannelRole, f64)>)> {
    crate::plc::points::cell_shape(key)
}

/// The width of the cell or the slot's terminal that `s` draws, which its slot's frame goes round; `None` for any other symbol.
pub(crate) fn cell_width(s: &Starter) -> Option<f64> {
    cell_shape(s.key).map(|(w, _)| w).or((s.key == StarterKey::Chterm).then_some(TERMINAL_WIDTH))
}

/// The line of a cell's points: its top edge, local y.
pub(crate) const CELL_TOP: f64 = 5.0;
/// The header band under the top edge (the dividers), mm.
pub(crate) const HEADER_BAND: f64 = 10.0;
/// The mark band under the header, mm; a cell's mark sits at its centre.
pub(crate) const MARK_BAND: f64 = 15.0;
/// The name band at the built-in text styles, mm (at least 12.5).
pub(crate) const NAME_BAND: f64 = 12.5;
/// A channel text's end under the frame's bottom edge, mm.
pub(crate) const OUTSIDE_GAP: f64 = 2.0;
/// The frame's depth under the top edge at the built-in text styles: header, mark and name bands.
pub(crate) const FRAME_DEPTH: f64 = HEADER_BAND + MARK_BAND + NAME_BAND;
/// The height of a role name drawn under its pin, mm (`point_label`'s built-in).
pub(crate) const ROLE_H: f64 = 1.5;
/// How far under the edge a role name ends, in the middle under its point and below the pin label, mm.
pub(crate) const ROLE_DEPTH: f64 = 6.5;

/// The mark of cell `key`, drawn as `d`, about x 0, at the centre of the mark band: what its symbol draws but for its share of the slot's edge, which
/// is first, and the role names. A list and the pointer show the whole symbol; on a page only the edge is the symbol's
/// ([`super::catalogue::on_page`]) and the rest is drawn with its slot ([`crate::plc::draw`]), which knows the other terminals of the channel.
pub(crate) fn mark(key: StarterKey, d: &Definition) -> Vec<Primitive> {
    if cell_shape(key).is_none() {
        return Vec::new();
    }
    d.graphics.iter().skip(1).map(|g| &g.shape).filter(|g| !matches!(g, Primitive::Text { .. })).cloned().collect()
}
