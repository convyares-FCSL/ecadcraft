//! Project ▸ Terminal blocks: the workspace's right panel for the selected connection point.

use cadcraft_ui_egui::i18n;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn side_text(cells: &[ecad_electrical::terminal_strips::strip_model::SideCell]) -> String {
    let v: Vec<String> = cells
        .iter()
        .map(|c| {
            let target = c.target.clone().unwrap_or_else(|| i18n::t("open end").into());
            match &c.wire {
                Some(w) => i18n::format("{target} \u{b7} wire {w}", &[("target", target.to_string()), ("w", w.to_string())]),
                None => target,
            }
        })
        .collect();
    if v.is_empty() { i18n::t("not wired").into() } else { v.join(", ") }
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
        checks.push((i18n::t("An end is open.").to_string(), Tone::Error));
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
                title: i18n::t("Identity"),
                props: vec![
                    read(i18n::t("Strip"), strip),
                    set(i18n::t("Position"), row.label.clone(), i18n::t("set in the table")),
                    read(i18n::t("Level"), if row.level_name.is_empty() { row.level.to_string() } else { row.level_name.clone() }),
                    read(i18n::t("State"), row.state()),
                ],
                ..Section::default()
            },
            Section {
                title: i18n::t("Part"),
                hint: i18n::t("from part set").into(),
                props: vec![read(i18n::t("Type"), row.ty.name)],
                ..Section::default()
            },
            Section {
                title: i18n::t("Connections"),
                hint: i18n::t("read from the drawing").into(),
                props: vec![
                    read(i18n::t("Inside"), side_text(&row.inside)),
                    read(i18n::t("Outside"), outside),
                    read(
                        i18n::t("Jumper bar"),
                        row.bridge_group.map_or_else(|| "none".to_string(), |g| i18n::format("bridge {g}", &[("g", g.to_string())])),
                    ),
                ],
                ..Section::default()
            },
            Section { title: i18n::t("Where it is drawn"), lines: vec![(i18n::t("Schematic").into(), place.clone())], ..Section::default() },
        ],
    })
}
