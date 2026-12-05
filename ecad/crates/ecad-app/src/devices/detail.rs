//! Project ▸ Devices: the workspace's right panel for the selected device.

use ecad_model::DeviceId;
use ecad_text_macros::tr;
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
        Some(p) => tr!("devices.detail.description_drawn_at_p", description = nonempty(&e.description).to_string(), p = p.to_string()),
        None => tr!("devices.detail.description_not_on_a_page_yet", description = nonempty(&e.description).to_string()),
    };
    let go = (!e.symbols.is_empty()).then(|| (tr!("cables.detail.page").to_string(), Go::Symbols(e.symbols.iter().map(|s| s.rep).collect())));
    let mut checks = Vec::new();
    if e.tag_state.is_provisional() {
        checks.push((tr!("devices.detail.the_tag_is_provisional").to_string(), Tone::Provisional));
    }
    if e.symbols.is_empty() {
        checks.push((tr!("devices.detail.not_on_a_page_yet").to_string(), Tone::Warning));
    }
    if prop(3).is_empty() {
        checks.push((tr!("devices.detail.no_part_yet_it_has_no").to_string(), Tone::Warning));
    }
    let maker = prop(2);
    let part = prop(3);
    let main = if part.is_empty() { tr!("devices.detail.no_parts_yet").to_string() } else { part.clone() };
    let mut lines = vec![(
        main,
        if maker.is_empty() { tr!("devices.detail.main_part").to_string() } else { tr!("devices.detail.maker_main_part", maker = maker.to_string()) },
    )];
    if r.parts > 1 {
        lines.push((tr!("devices.detail.n_more_line", n = (r.parts - 1) as u64), tr!("devices.detail.listed_in_project_reports_parts_list").into()));
    }
    let drawn = Section {
        title: tr!("cables.editor.where_it_is_drawn"),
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
                title: tr!("commands.actions.symbol"),
                hint: tr!("devices.detail.read_from_the_drawing").into(),
                props: vec![read(tr!("commands.actions.symbol"), symbol), read(tr!("cables.editor.location"), nonempty(&r.location))],
                ..Section::default()
            },
            Section {
                title: tr!("devices.detail.parts"),
                hint: tr!("devices.detail.n_line", n = r.parts as u64),
                lines,
                later: vec![
                    (tr!("devices.detail.accessory"), crate::text::label(CATALOGUE_COMES)),
                    (tr!("devices.detail.from_catalogue"), crate::text::label(CATALOGUE_COMES)),
                    (tr!("devices.detail.save_as_a_kit"), crate::text::label(CATALOGUE_COMES)),
                ],
                note: Some(tr!("devices.detail.the_main_part_is_first_and")),
                ..Section::default()
            },
            drawn,
        ],
    })
}
