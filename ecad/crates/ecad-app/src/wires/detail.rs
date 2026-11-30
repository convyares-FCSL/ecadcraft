//! Project ▸ Wires: the workspace's right panel for the selected wire.

use cadcraft_ui_egui::i18n;
use ecad_electrical::reports::kept::WireColumn;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn wire(t: &App, k: usize) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let v = &r.wires;
    let rows = &v.source.rows;
    let number = rows.text(k, WireColumn::WireNumber.header());
    let (from, to, page) = (rows.text(k, WireColumn::From.header()), rows.text(k, WireColumn::To.header()), rows.text(k, WireColumn::Page.header()));
    let checks = rows.rows.get(k).map(|r| r.iter().filter_map(|c| c.flag.clone()).map(|f| (f, Tone::Warning)).collect()).unwrap_or_default();
    // The hints: a number is given by the numbering ("auto") unless it is provisional; a
    // colour or size is the category's ("from category") unless the wire sets its own ("set
    // here"), as the wire report records it.
    let number_hint = match (v.source.provisional(k), number.trim().is_empty()) {
        (true, _) => "provisional",
        (false, false) => "auto",
        (false, true) => "",
    };
    let has_category = !rows.text(k, WireColumn::Category.header()).trim().is_empty();
    let (colour_own, size_own) = v.own.get(k).copied().unwrap_or_default();
    let source = |own: bool, value: &str| match (own, has_category && !value.trim().is_empty()) {
        (true, _) => i18n::t("set here"),
        (false, true) => i18n::t("from category"),
        (false, false) => "",
    };
    Some(Detail {
        title: number.clone(),
        provisional: v.source.provisional(k),
        subtitle: i18n::format(
            "Wire \u{b7} {from} to {to} \u{b7} {page}",
            &[("from", from.to_string()), ("to", to.to_string()), ("page", page.to_string())],
        ),
        go: v.gos.get(k).copied().flatten().map(|(pg, at)| (page.clone(), Go::Place(pg, at))),
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: i18n::t("Identity"),
                props: vec![
                    set(i18n::t("Number"), nonempty(&number), number_hint).bold(),
                    set(i18n::t("Potential"), nonempty(&rows.text(k, WireColumn::Potential.header())), i18n::t("from the drawing")),
                    read(i18n::t("From"), nonempty(&from)),
                    read(i18n::t("To"), nonempty(&to)),
                ],
                ..Section::default()
            },
            Section {
                title: i18n::t("Made as"),
                hint: i18n::t("from the category").into(),
                props: vec![
                    set(i18n::t("Category"), nonempty(&rows.text(k, WireColumn::Category.header())), "").choice(),
                    set(
                        i18n::t("Colour"),
                        nonempty(&rows.text(k, WireColumn::Colour.header())),
                        source(colour_own, &rows.text(k, WireColumn::Colour.header())),
                    )
                    .swatch(&rows.text(k, WireColumn::Colour.header())),
                    set(
                        i18n::t("Size"),
                        nonempty(&rows.text(k, WireColumn::CrossSection.header())),
                        source(size_own, &rows.text(k, WireColumn::CrossSection.header())),
                    )
                    .unit(MM2),
                    read(i18n::t("Cable"), nonempty(&rows.text(k, WireColumn::Cable.header()))),
                ],
                ..Section::default()
            },
            rating_section(t, v.source.rating(k), &v.source.rating.methods),
            Section {
                title: i18n::t("Ends"),
                props: vec![
                    later(i18n::t("Ferrules"), i18n::t(CABLE_MANAGER_COMES)),
                    later(i18n::t("Marker"), i18n::t(CABLE_MANAGER_COMES)),
                    later(i18n::t("Length"), i18n::t(CABLE_MANAGER_COMES)),
                ],
                ..Section::default()
            },
        ],
    })
}
