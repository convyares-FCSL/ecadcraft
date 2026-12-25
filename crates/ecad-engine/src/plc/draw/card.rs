//! The engine side of a PLC card's frame: its parts with their texts
//! measured in the canvas's fonts. The runs and the frame rules are [`ecad_electrical::plc::draw`].

use ecad_model::{Document, PageId};

use crate::styles::draw::LOOK;
use ecad_electrical::references::devices::table::Part;

/// Every frame part on `page`: [`ecad_electrical::plc::draw::parts_on_page_measured`].
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<Part> {
    ecad_electrical::plc::draw::parts_on_page_measured(doc, page, &LOOK)
}
