//! The smallest size a potential's panel wires have (`PotentialDef::smallest_size`).
//!
//! # Semantics
//! - A wire with no size of its own has the size of its potential, or of the one that feeds it
//!   ([`crate::styles::wire::WireDraws::draw`]). Nothing is stored on the wire, so it follows the potential when that changes.
//! - A size typed on the wire is kept; a smaller one has a row in Checks ([`crate::checks::Kind::WireUnderMinimum`]).
//! - A cable core and a busbar's run have no smallest size. A size in AWG or kcmil and one in mm² are not compared.

use ecad_model::objects::wire::WireSize;
use ecad_model::{Document, WireId};

use crate::error::CmdError;
/// A typed smallest size, in mm² or a US size.
///
/// # Errors
/// It is no wire size, in words.
pub(crate) fn read(text: &str) -> Result<WireSize, CmdError> {
    WireSize::parse(text).ok_or_else(|| {
        CmdError::refused("A size is a cross-section from 0.05 to 1000 mm\u{b2}, such as 0.75, or a US size, such as 18 AWG or 250 kcmil.")
    })
}

/// A typed colour of a potential's wires.
///
/// # Errors
/// It is no list of wire colours, in words.
pub(crate) fn read_colour(text: &str) -> Result<ecad_model::objects::wire::Colours, CmdError> {
    ecad_model::objects::wire::Colours::parse(text).ok_or_else(|| CmdError::refused(format!("{text:?} is no wire colour, such as BU or GN/YE.")))
}

/// Whether wire `w` is one a minimum size is for: not a cable's core, nor a busbar's run.
pub(crate) fn applies(doc: &Document, w: WireId) -> bool {
    crate::circuits::circuit::is_panel_wire(doc, w) && doc.wires().get(&w).is_some_and(|x| x.busbar.is_none())
}
