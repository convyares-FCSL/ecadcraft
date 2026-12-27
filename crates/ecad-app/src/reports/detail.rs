//! Project ▸ Reports: the workspace's right panel for the selected report row.

use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn report(t: &App, k: usize) -> Option<Detail> {
    // A row that is one loose item shows that item, its part typed there as a device's is.
    if let Some((id, line)) = &t.panel.devices.store.item {
        return Some(Detail {
            title: if line.description.trim().is_empty() { tr!("panels.item").to_string() } else { line.description.clone() },
            subtitle: tr!("reports.detail.loose_item").into(),
            sections: vec![parts_section(Parts { owner: PartsOwner::Item(*id), lines: vec![line.clone()] })],
            ..Detail::default()
        });
    }
    let rep = crate::reports::list::REPORTS.get(k)?;
    let r = t.dialogs.reports.as_ref()?;
    // Counted when the copy is taken, not each frame.
    let flagged = if rep.tab == Some(r.tab) { r.flagged } else { 0 };
    let checks = if flagged > 0 {
        vec![(tr!("reports.detail.flagged_marked", flagged = tr!("reports.detail.n_cell", n = flagged as u64)), Tone::Warning)]
    } else {
        Vec::new()
    };
    let [by, sorted] = r.list.parts.order_words(&r.names);
    Some(Detail {
        group: false,
        title: if r.tab == crate::reports::panel::Tab::Bom && r.list.parts.purchase {
            tr!("reports.list.purchase_list").to_string()
        } else {
            crate::text::label(rep.name).to_string()
        },
        provisional: false,
        subtitle: tr!("reports.detail.report_generated_on_demand").into(),
        go: None,
        checks,
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: tr!("reports.detail.contents"),
                props: vec![
                    read(tr!("reports.detail.reads"), crate::text::label(rep.reads)),
                    read(tr!("reports.detail.group_by"), by),
                    read(tr!("reports.to_page.sort"), sorted),
                    later(tr!("agent.busy.merge"), crate::text::label(crate::workspace::frame::REPORTS_COME)),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("reports.detail.output"),
                // Its place in the book, its layout and when it updates: one row until they are built.
                props: vec![later(tr!("reports.detail.in_the_book"), crate::text::label(crate::workspace::frame::REPORTS_COME))],
                note: Some(tr!("reports.detail.export_csv_from_the_preview")),
                ..Section::default()
            },
        ],
    })
}
