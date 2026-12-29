//! The engine half of [`crate::continuations`]: the reference parts laid out with the canvas's fonts,
//! and an arrow's other-end text coloured in the sheet's ink.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{Document, PageId};

use crate::styles::draw::LOOK;
use {ecad_electrical::references::devices::places::Places, ecad_electrical::references::devices::table::Part};

/// The parts drawn on `page`: each arrow's reference text and each caption run, laid out with
/// the canvas's fonts ([`ecad_electrical::continuations::parts_on_page_measured`]).
pub fn parts_on_page(doc: &Document, places: &mut Places<'_>, page: PageId) -> Vec<Part> {
    ecad_electrical::continuations::parts_on_page_measured(doc, places, page, &LOOK)
}

/// What the arrows joined by each of `joined` show, by page, laid out with the canvas's fonts
/// ([`ecad_electrical::continuations::shown_measured`]).
pub fn shown(doc: &Document, places: &mut Places<'_>, joined: &BTreeSet<ecad_electrical::continuations::Joined>) -> BTreeMap<PageId, Vec<Part>> {
    ecad_electrical::continuations::shown_measured(doc, places, joined, &LOOK)
}

/// Colour a drawn continuation part (canvas colours): an
/// arrow's other-end text in Ink 2 of `sheet`, the sheet the page is projected for, as zone labels,
/// pin labels and references are, unless it waits (its own red); the bracket and caption stay ByLayer (ink). Other parts unchanged.
pub fn colour(doc: &Document, part: &Part, e: &mut ecad_canvas::doc::Entity, sheet: &ecad_model::palette::Sheet) {
    if part.index == ecad_electrical::continuations::REF_INDEX && part.aci.is_none() && ecad_electrical::continuations::arrow(doc, part.rep).is_some()
    {
        let ink2 = sheet.color(ecad_model::palette::Meaning::Ink2);
        e.common.color = ecad_canvas::doc::color::Color::True(crate::cables::draw::rgb(ink2));
    }
}

#[cfg(test)]
mod tests {
    use ecad_model::{Pt, RepresentationId};

    use {
        ecad_electrical::references::devices::table::HAlign, ecad_electrical::references::devices::table::Part,
        ecad_electrical::references::devices::table::Shape, ecad_electrical::references::devices::table::VAlign,
    };

    /// An unrotated reference part draws byte-identically to
    /// the entity drawn before `rotation` existed.
    #[test]
    fn an_unrotated_part_looks_as_before() {
        let part = Part {
            rep: RepresentationId(7),
            index: 0,
            shape: Shape::Text {
                kind: ecad_model::look::TextKind::Reference,
                at: Pt::new(1.0, 2.0),
                value: "100-B-3".into(),
                height: 2.5,
                halign: HAlign::Left,
                valign: VAlign::Top,
                rotation: 0.0,
            },
            aci: None,
            row: None,
            bar: false,
            place: false,
        };
        let h = ecad_canvas::doc::Handle(0x42);
        let draw = crate::styles::draw::DrawStyles::new(&ecad_model::Document::default(), &ecad_model::palette::sheet::PAPER);
        let mut before = crate::devices::draw::text_entity_with(
            "100-B-3",
            Pt::new(1.0, 2.0),
            2.5,
            ecad_canvas::doc::HAlign::Left,
            ecad_canvas::doc::VAlign::Top,
            h,
            ecad_electrical::devices::TAG_LAYER,
        );
        // And in the Reference text style, as every reference text.
        crate::styles::draw::DrawApply::apply(&draw, &mut before, ecad_model::look::TextKind::Reference);
        assert_eq!(format!("{:?}", crate::project::device_reference_entity(&draw, &part, h)), format!("{before:?}"));
    }
}
