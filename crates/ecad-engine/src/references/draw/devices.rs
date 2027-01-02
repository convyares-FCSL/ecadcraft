//! The engine half of [`ecad_electrical::references::devices`]: reference texts aligned as the canvas aligns text, the
//! tables laid out with the canvas's fonts, and the refusal of an edit of a drawn mapping.

use crate::ProjectError;
use ecad_model::{DeviceId, Document, PageId};

use crate::styles::draw::LOOK;
use {
    ecad_electrical::references::devices::classify::Device, ecad_electrical::references::devices::places::Places,
    ecad_electrical::references::devices::table::HAlign, ecad_electrical::references::devices::table::Part,
    ecad_electrical::references::devices::table::Table, ecad_electrical::references::devices::table::VAlign,
};

/// The canvas's horizontal alignment of a reference text.
pub(crate) fn engine_halign(h: HAlign) -> ecad_canvas::doc::HAlign {
    match h {
        HAlign::Left => ecad_canvas::doc::HAlign::Left,
        HAlign::Center => ecad_canvas::doc::HAlign::Center,
        HAlign::Right => ecad_canvas::doc::HAlign::Right,
    }
}

/// The canvas's vertical alignment of a reference text.
pub(crate) fn engine_valign(v: VAlign) -> ecad_canvas::doc::VAlign {
    match v {
        VAlign::Baseline => ecad_canvas::doc::VAlign::Baseline,
        VAlign::Bottom => ecad_canvas::doc::VAlign::Bottom,
        VAlign::Middle => ecad_canvas::doc::VAlign::Middle,
        VAlign::Top => ecad_canvas::doc::VAlign::Top,
    }
}

/// The table under device `dev`'s head, laid out with the canvas's fonts
/// ([`ecad_electrical::references::devices::table::table_measured`]).
pub fn table(doc: &Document, places: &mut Places<'_>, dev: &Device) -> Option<Table> {
    ecad_electrical::references::devices::table::table_measured(doc, places, dev, &LOOK)
}

/// Every reference part drawn on `page`: the texts under its contacts and the tables under its
/// heads, laid out with the canvas's fonts ([`ecad_electrical::references::devices::table::parts_on_page_measured`]).
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<Part> {
    ecad_electrical::references::devices::table::parts_on_page_measured(doc, page, &LOOK)
}

/// `contacts {device}`'s result, its table laid out with the canvas's fonts
/// ([`ecad_electrical::references::devices::read::contacts_measured`]).
///
/// # Errors
/// Unknown component.
pub fn contacts(doc: &Document, c: DeviceId) -> Result<ecad_electrical::references::devices::read::ContactsReply, ProjectError> {
    ecad_electrical::references::devices::read::contacts_measured(doc, c, &LOOK).map_err(ProjectError::from)
}

/// The refusal of an edit of a drawn cross-reference: the contact text's or the table's.
pub fn refusal(doc: &Document, mapped: Option<crate::project::Mapped>) -> &'static str {
    match mapped {
        // A PLC slot's frame.
        Some(crate::project::Mapped::DeviceReference(r)) if ecad_electrical::plc::draw::is_frame_rep(doc, r) => {
            ecad_electrical::plc::draw::FRAME_DERIVED
        }
        Some(crate::project::Mapped::DeviceReference(r)) if ecad_electrical::single_line::of_rep(doc, r).is_some() => {
            ecad_electrical::single_line::draw::DERIVED
        }
        Some(crate::project::Mapped::DeviceReference(r)) if ecad_electrical::plc::drawn_overview::is_overview(doc, r) => {
            ecad_electrical::plc::drawn_overview::DERIVED
        }
        Some(crate::project::Mapped::DeviceReference(r))
            if ecad_electrical::references::devices::classify::class_in(doc, r)
                .is_some_and(|(_, c)| c == ecad_electrical::references::devices::classify::Class::Head) =>
        {
            ecad_electrical::references::devices::read::TABLE_DERIVED
        }
        Some(crate::project::Mapped::DeviceReference(r))
            if ecad_electrical::references::devices::classify::class_in(doc, r)
                .is_some_and(|(_, c)| c == ecad_electrical::references::devices::classify::Class::Arrow) =>
        {
            ecad_electrical::continuations::TEXT_DERIVED
        }
        _ => ecad_electrical::references::devices::read::TEXT_DERIVED,
    }
}
