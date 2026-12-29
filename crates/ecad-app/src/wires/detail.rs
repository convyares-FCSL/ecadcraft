//! Project ▸ Wires: the workspace's right panel for the selected wire.

use ecad_electrical::reports::kept::WireColumn;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn wire(t: &App, k: usize) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let v = &r.wires;
    let rows = &v.source.rows;
    let number = rows.text(k, WireColumn::WireNumber.header());
    let (from, to, page) = (rows.text(k, WireColumn::From.header()), rows.text(k, WireColumn::To.header()), rows.text(k, WireColumn::Page.header()));
    let says = rows.rows.get(k).map(|r| r.iter().filter_map(|c| c.flag.clone()).map(|f| (f, Tone::Warning)).collect()).unwrap_or_default();
    let (cable, core) = (rows.text(k, WireColumn::Cable.header()), rows.text(k, WireColumn::Core.header()));
    let cable = if core.is_empty() { cable } else { format!("{cable} core {core}") };
    // The hints: a number is given by the numbering ("auto") unless it is provisional; a
    // colour or size is the wire type's ("from wire type") unless the wire sets its own ("set
    // here"), as the wire report records it.
    let number_hint = match (v.source.provisional(k), number.trim().is_empty()) {
        (true, _) => "provisional",
        (false, false) => "auto",
        (false, true) => "",
    };
    let has_wire_type = !rows.text(k, WireColumn::WireType.header()).trim().is_empty();
    let (colour_own, size_own) = v.own.get(k).copied().unwrap_or_default();
    let source = |own: bool, value: &str| match (own, has_wire_type && !value.trim().is_empty()) {
        (true, _) => tr!("cables.editor.set_here"),
        (false, true) => tr!("wires.detail.from_wire_type"),
        (false, false) => "",
    };
    Some(Detail {
        group: false,
        title: number.clone(),
        provisional: v.source.provisional(k),
        subtitle: kind_line(tr!("cables.list.wire"), &[&rows.text(k, WireColumn::Potential.header()), &format!("{from} \u{2192} {to}")]),
        go: v.gos.get(k).copied().flatten().map(|(pg, at)| (page.clone(), Go::Place(pg, at))),
        about: v.source.ids.get(k).copied().map(About::Wire).into_iter().collect(),
        says,
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: tr!("cables.editor.identity"),
                props: vec![
                    set(tr!("wires.detail.number"), nonempty(&number), number_hint).bold(),
                    set(tr!("wires.detail.potential"), nonempty(&rows.text(k, WireColumn::Potential.header())), tr!("wires.detail.from_the_drawing")),
                    read(tr!("cables.list.from"), nonempty(&from)),
                    read(tr!("cables.list.to"), nonempty(&to)),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("wires.detail.made_as"),
                hint: tr!("wires.detail.from_the_wire_type").into(),
                props: vec![
                    set(tr!("settings.potentials.wire_type"), nonempty(&rows.text(k, WireColumn::WireType.header())), "").choice(),
                    set(
                        tr!("cables.list.colour"),
                        nonempty(&rows.text(k, WireColumn::Colour.header())),
                        source(colour_own, &rows.text(k, WireColumn::Colour.header())),
                    )
                    .swatch(&rows.text(k, WireColumn::Colour.header())),
                    set(
                        tr!("checks.which.field_size"),
                        nonempty(&rows.text(k, WireColumn::CrossSection.header())),
                        source(size_own, &rows.text(k, WireColumn::CrossSection.header())),
                    )
                    .unit(MM2),
                    read(tr!("cables.list.cable"), nonempty(&cable)),
                ],
                ..Section::default()
            },
            rating_section(v.source.rating(k), &v.source.rating),
            Section {
                title: tr!("cables.editor.ends"),
                props: vec![read(tr!("wires.detail.ferrules"), nonempty(v.source.ferrules.get(k).and_then(Option::as_deref).unwrap_or_default()))],
                ..Section::default()
            },
        ],
    })
}
