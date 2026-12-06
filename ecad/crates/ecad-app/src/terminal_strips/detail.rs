//! Project ▸ Terminal blocks: the workspace's right panel for the selected connection point.

use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn side_text(cells: &[ecad_electrical::terminal_strips::strip_model::SideCell]) -> String {
    let v: Vec<String> = cells
        .iter()
        .map(|c| {
            let target = c.target.clone().unwrap_or_else(|| tr!("cables.list.open_end").into());
            match &c.wire {
                Some(w) => tr!("terminal_strips.detail.target_wire_w", target = target.to_string(), w = w.to_string()),
                None => target,
            }
        })
        .collect();
    if v.is_empty() { tr!("terminal_strips.detail.not_wired").into() } else { v.join(", ") }
}

pub(crate) fn connection_point(t: &App, k: crate::terminal_strips::plan::BlockKey) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let row = r.connection_points.source.row(k)?;
    let crate::terminal_strips::plan::PlanRow::Block { tag, row, place, .. } = row else {
        return None;
    };
    let strip = r.strips.iter().find(|(c, _)| *c == k.0).map_or_else(|| tag.clone(), |(_, t)| t.clone());
    let mut checks = Vec::new();
    if row.inside.iter().chain(&row.outside).any(|c| c.target.is_none()) {
        checks.push((tr!("terminal_strips.detail.an_end_is_open").to_string(), Tone::Error));
    }
    let cable = row.outside.iter().find_map(|c| c.cable.as_ref().map(|(_, t)| t.clone().unwrap_or_default())).unwrap_or_default();
    let core = row.outside.iter().find_map(|c| c.core.clone()).unwrap_or_default();
    let mut outside = side_text(&row.outside);
    if !cable.is_empty() {
        outside = format!("{outside} \u{b7} {cable} {core}");
    }
    Some(Detail {
        title: format!("{tag}:{}", row.shown),
        provisional: false,
        subtitle: format!("{} \u{b7} {strip}", row.ty.name),
        go: row.go.map(|(pg, at)| (place.clone(), Go::Place(pg, at))),
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: tr!("cables.editor.identity"),
                props: vec![
                    read(tr!("terminal_strips.detail.strip"), strip),
                    set(tr!("inspector.layout_tab.position"), row.label.clone(), tr!("plc.detail.set_in_the_table")),
                    read(tr!("terminal_strips.detail.level"), if row.level_name.is_empty() { row.level.to_string() } else { row.level_name.clone() }),
                    read(tr!("plc.list.state"), row.state()),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("cables.editor.part"),
                hint: tr!("terminal_strips.detail.from_part_set").into(),
                props: vec![read(tr!("cables.editor.type"), row.ty.name)],
                ..Section::default()
            },
            Section {
                title: tr!("inspector.device.connections"),
                hint: tr!("devices.detail.read_from_the_drawing").into(),
                props: vec![
                    read(tr!("terminal_strips.detail.inside"), side_text(&row.inside)),
                    read(tr!("terminal_strips.detail.outside"), outside),
                    read(
                        tr!("inspector.device.jumper_bar"),
                        row.bridge_group
                            .map_or_else(|| tr!("properties.none").to_string(), |g| tr!("terminal_strips.detail.bridge_g", g = g.to_string())),
                    ),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("cables.editor.where_it_is_drawn"),
                lines: vec![(tr!("terminal_strips.detail.schematic").into(), place.clone())],
                ..Section::default()
            },
        ],
    })
}
