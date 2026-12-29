//! Project ▸ Terminal blocks: the workspace's right panel for the selected connection point.

use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn connection_point(t: &App, k: crate::terminal_strips::plan::BlockKey) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let row = r.connection_points.source.row(k)?;
    let crate::terminal_strips::plan::PlanRow::Block { tag, row, place, part, .. } = row else {
        return None;
    };
    let strip = r.strips.iter().find(|(c, _)| *c == k.0).map_or_else(|| tag.clone(), |(_, t)| t.clone());
    let mut says = Vec::new();
    if !row.open.is_empty() || row.clamps.iter().flatten().any(|c| c.target.is_none()) {
        says.push((tr!("terminal_strips.detail.an_end_is_open").to_string(), Tone::Error));
    }
    let go = row.go.map(|(pg, at)| Go::Place(pg, at));
    // The same as a device: Identity, Parts (BOM), Symbol; plus a Terminal section only a terminal has.
    Some(Detail {
        group: false,
        title: format!("{tag}:{}", row.shown),
        provisional: false,
        subtitle: kind_line(tr!("commands.actions.terminal"), &[row.ty.name, &strip]),
        go: go.clone().map(|g| (place.clone(), g)),
        about: row.points.iter().copied().map(About::ConnectionPoint).collect(),
        says,
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            // What a terminal is: where it sits on its strip, which deck of it this is, and what kind of
            // terminal it is, with a line saying what each means. Its state, link and ends are read from
            // the drawing: they are columns of the table, not Properties.
            Section {
                title: tr!("cables.editor.identity"),
                hint: tr!("plc.detail.set_in_the_table").into(),
                props: vec![
                    set(tr!("inspector.layout_tab.position"), row.label.clone(), "").bold(),
                    set(
                        tr!("terminal_strips.detail.level"),
                        if row.level_name.is_empty() { row.level.to_string() } else { row.level_name.clone() },
                        "",
                    ),
                    set(tr!("terminal_strips.detail.terminal_type"), row.ty.name, "").choice(),
                ],
                note: Some(tr!("terminal_strips.detail.what_they_are")),
                ..Section::default()
            },
            // What it is bought as: its type's part, until one is typed here for this terminal alone.
            parts_section(Parts { owner: PartsOwner::Terminal(k, row.label.clone()), lines: vec![terminal_part(part, row.ty.name)] }),
            symbol_section(vec![(
                row.ty.name.to_string(),
                place.clone(),
                // Its part pill only: the plan row does not carry its page's type yet.
                symbol_pills(ecad_electrical::devices::device_list::SymbolPage::Schematic, ecad_model::PartRole::TerminalBlock),
                go,
            )]),
        ],
    })
}
