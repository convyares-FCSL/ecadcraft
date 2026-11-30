//! Project ▸ Devices: the workspace's right panel for the selected device.

use cadcraft_ui_egui::i18n;
use ecad_model::DeviceId;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn device(t: &App, c: DeviceId) -> Option<Detail> {
    let r = t.panel.devices.source.row(c)?;
    let e = &r.entry;
    let prop = |i: usize| e.properties.get(i).cloned().flatten().unwrap_or_default();
    let tag = e.shown().unwrap_or_default();
    let place = e.symbols.first().map(|s| s.place.clone());
    let symbol = e.symbols.first().map(|s| s.name.clone()).unwrap_or_else(|| crate::reports::report::DASH.into());
    let subtitle = match &place {
        Some(p) => i18n::format("{description} \u{b7} drawn at {p}", &[("description", nonempty(&e.description).to_string()), ("p", p.to_string())]),
        None => i18n::format("{description} \u{b7} not on a page yet", &[("description", nonempty(&e.description).to_string())]),
    };
    let go = (!e.symbols.is_empty()).then(|| (i18n::t("Page").to_string(), Go::Symbols(e.symbols.iter().map(|s| s.rep).collect())));
    let mut checks = Vec::new();
    if e.tag_state.is_provisional() {
        checks.push((i18n::t("The tag is provisional.").to_string(), Tone::Provisional));
    }
    if e.symbols.is_empty() {
        checks.push((i18n::t("Not on a page yet.").to_string(), Tone::Warning));
    }
    if prop(3).is_empty() {
        checks.push((i18n::t("No part yet: it has no order code.").to_string(), Tone::Warning));
    }
    let maker = prop(2);
    let part = prop(3);
    let main = if part.is_empty() { i18n::t("No parts yet").to_string() } else { part.clone() };
    let mut lines = vec![(
        main,
        if maker.is_empty() { i18n::t("main part").to_string() } else { i18n::format("{maker} \u{b7} main part", &[("maker", maker.to_string())]) },
    )];
    if r.parts > 1 {
        lines.push((
            i18n::count((r.parts - 1) as u64, "{n} more line", "{n} more lines"),
            i18n::t("listed in Project \u{25b8} Reports \u{25b8} Parts list").into(),
        ));
    }
    let drawn = Section {
        title: i18n::t("Where it is drawn"),
        hint: String::new(),
        lines: e.symbols.iter().map(|s| (s.name.clone(), s.place.clone())).collect(),
        ..Section::default()
    };
    Some(Detail {
        title: tag,
        provisional: e.tag_state.is_provisional(),
        subtitle,
        go,
        checks,
        editor: true,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: i18n::t("Symbol"),
                hint: i18n::t("read from the drawing").into(),
                props: vec![read(i18n::t("Symbol"), symbol), read(i18n::t("Location"), nonempty(&r.location))],
                ..Section::default()
            },
            Section {
                title: i18n::t("Parts"),
                hint: i18n::count(r.parts as u64, "{n} line", "{n} lines"),
                lines,
                later: vec![
                    (i18n::t("+ Accessory"), i18n::t(CATALOGUE_COMES)),
                    (i18n::t("From catalogue"), i18n::t(CATALOGUE_COMES)),
                    (i18n::t("Save as a kit"), i18n::t(CATALOGUE_COMES)),
                ],
                note: Some(i18n::t("The main part is first and gives the device its ratings. A line with no order code raises a check.")),
                ..Section::default()
            },
            drawn,
        ],
    })
}
