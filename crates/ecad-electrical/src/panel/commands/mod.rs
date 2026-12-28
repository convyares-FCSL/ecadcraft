//! The panel layout's generic commands: `enclosure` makes or changes the enclosure of a location; `rail`,
//! `trunking`, `cutout`, `fittedplate`, `dimension` and `panelbusbar` draw or change a panel item; `deletepanelitem` deletes one;
//! `placefootprint`, `panelmove`, `panelrotate` and `removefootprint` place, move, turn and remove footprints;
//! `panelcopy` and `panelarray` make more of what is there;
//! `panellabel` and `panelautoplace` set the labels of a panel layout page;
//! the panel layout page and deleting an enclosure are planned here for the engine's session commands.
//!
//! # Semantics
//! - Each is one transaction. Nothing placed moves when an item or the enclosure changes: what ends up off a
//!   face, over a run or past a rail's end is listed by Checks, never refused.
//! - Positions and sizes are face millimetres, from the face's bottom-left corner.

mod busbar;
mod copies;
mod enclosure;
mod footprints;
mod items;
mod labels;
mod page;
mod plates;

pub use busbar::*;
pub use copies::*;
pub use enclosure::*;
pub use footprints::*;
pub use items::*;
pub use labels::*;
pub use page::*;
pub use plates::*;

/// Refuses `face` of enclosure `e` when the enclosure does not have it (an enclosure with no door):
/// `+CP1 has no door.`
pub(crate) fn has_face(
    doc: &ecad_model::Document, e: ecad_model::EnclosureId, face: ecad_model::objects::panel::Face,
) -> Result<(), crate::CmdError> {
    let enc = doc.enclosures().get(&e).ok_or(crate::CmdError::NotFound(ecad_model::Noun::Object))?;
    match enc.face(face) {
        Some(_) => Ok(()),
        // The walls follow from the size, so a door is all an enclosure can lack.
        None => Err(crate::CmdError::refused(format!("{} has no door.", crate::panel::checks::code(doc, enc)))),
    }
}
