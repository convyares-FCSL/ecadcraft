//! Project ▸ Cables: the workspace's right panel for the selected cable.

use ecad_electrical::reports::kept::CableColumn;
use ecad_model::objects::parts::OnBom;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn cable(t: &App, k: usize) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let v = &r.cables;
    let rows = &v.source.rows;
    let tag = rows.text(k, CableColumn::Tag.header());
    let (from, to) = (rows.text(k, CableColumn::From.header()), rows.text(k, CableColumn::To.header()));
    // A cable not drawn has no drawing to flag (no type, no ends yet): its one row is
    // "not in the drawing yet".
    let mut says: Vec<(String, Tone)> = if v.source.drawn(k) {
        rows.rows.get(k).map(|r| r.iter().filter_map(|c| c.flag.clone()).map(|f| (f, Tone::Error)).collect()).unwrap_or_default()
    } else {
        Vec::new()
    };
    // Each open core, as an error, with its two fixes.
    let mut core_fixes = Vec::new();
    for (i, open) in v.source.open.get(k).into_iter().flatten().enumerate() {
        says.push((crate::text::said(&open.sentence()), Tone::Error));
        if let Some(cable) = v.ids.get(k) {
            core_fixes.push(ecad_electrical::checks::Fix::CoreOpen(*cable, u16::try_from(i).unwrap_or(u16::MAX)));
        }
    }
    if let Some(n) = v.source.spare(k).filter(|n| *n > 0) {
        says.push((format!("{}.", ecad_electrical::cables::cores::spare_core_words(n)), Tone::Neutral));
    }
    // A cable not drawn says so (Note), with no core rows.
    let drawn = v.source.drawn(k);
    if !drawn {
        says.push((tr!("cables.detail.tag_is_not_in_the_drawing", tag = tag.to_string()), Tone::Neutral));
    }
    let runs = if drawn {
        format!(
            "{} \u{2192} {}",
            nonempty(&rows.text(k, CableColumn::FromLocation.header())),
            nonempty(&rows.text(k, CableColumn::ToLocation.header()))
        )
    } else {
        tr!("cables.detail.not_drawn").to_string()
    };
    let subtitle = kind_line(tr!("cables.list.cable"), &[&rows.text(k, CableColumn::Type.header()), &runs]);
    // The go-to names the page it goes to.
    let place = v.edit.copy.pages.first().map_or_else(|| tr!("cables.detail.page").to_string(), |(_, words)| words.clone());
    Some(Detail {
        group: false,
        title: tag.clone(),
        provisional: false,
        subtitle,
        go: v.gos.get(k).copied().flatten().map(|(pg, at)| (place, Go::Place(pg, at))),
        about: v.ids.get(k).copied().map(About::Cable).into_iter().collect(),
        says,
        editor: false,
        slot: false,
        cable_editor: v.ids.get(k).map(|c| (*c, [from, to])),
        core_fixes,
        // Identity and Ends are the cable editor's; Parts (BOM) is the shared section, its one line the
        // cable's own manufacturer, part number and description; then Rating, with a note when the cable
        // has nothing to rate yet.
        page_first: false,
        sections: vec![
            parts_section(Parts {
                owner: v.ids.get(k).map_or(PartsOwner::Read, |c| PartsOwner::Cable(*c)),
                lines: vec![PartLine {
                    n: 0,
                    qty: "1".into(),
                    description: v.edit.value(ecad_electrical::cables::CableField::Description).0,
                    manufacturer: v.edit.value(ecad_electrical::cables::CableField::Manufacturer).0,
                    manufacturer_part_no: v.edit.value(ecad_electrical::cables::CableField::ManufacturerPartNo).0,
                    supplier: v.edit.value(ecad_electrical::cables::CableField::Supplier).0,
                    supplier_part_no: v.edit.value(ecad_electrical::cables::CableField::SupplierPartNo).0,
                    pack_size: v.edit.value(ecad_electrical::cables::CableField::PackSize).0,
                    datasheet: v.edit.value(ecad_electrical::cables::CableField::Datasheet).0,
                    link: v.edit.value(ecad_electrical::cables::CableField::Link).0,
                    supplied: v.edit.copy.supplied,
                    on_bom: {
                        let on = |listed: bool| if listed { OnBom::Listed } else { OnBom::LeftOut };
                        crate::workspace::detail::Ticks { now: on(v.edit.copy.on_bom.0), unset: on(v.edit.copy.on_bom.1) }
                    },
                    ..PartLine::default()
                }],
            }),
            match v.source.rating(k) {
                Some(r) => rating_section(Some(r), &v.source.rating),
                None => Section {
                    title: tr!("cables.detail.rating"),
                    hint: tr!("cables.detail.not_rated").into(),
                    note: Some(crate::text::label(RATE_NOTE)),
                    ..Section::default()
                },
            },
        ],
    })
}
