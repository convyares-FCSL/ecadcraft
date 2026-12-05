//! Project ▸ Reports: the workspace's right panel for the selected report row.

use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn report(t: &App, k: usize) -> Option<Detail> {
    let rep = crate::reports::list::REPORTS.get(k)?;
    let r = t.dialogs.reports.as_ref()?;
    let columns: Vec<(String, String)> = if rep.tab == Some(r.tab) {
        r.table().headers.iter().map(|h| (crate::text::label(h).to_string(), tr!("reports.detail.shown").to_string())).collect()
    } else {
        Vec::new()
    };
    // Counted when the copy is taken, not each frame.
    let flagged = if rep.tab == Some(r.tab) { r.flagged } else { 0 };
    let checks = if flagged > 0 {
        vec![(tr!("reports.detail.flagged_marked", flagged = tr!("reports.detail.n_cell", n = flagged as u64)), Tone::Warning)]
    } else {
        Vec::new()
    };
    Some(Detail {
        title: crate::text::label(rep.name).to_string(),
        provisional: false,
        subtitle: tr!("reports.detail.report_generated_on_demand").into(),
        go: None,
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: tr!("reports.detail.contents"),
                props: vec![
                    read(tr!("reports.detail.reads"), crate::text::label(rep.reads)),
                    read(tr!("reports.detail.group_by"), crate::text::label(rep.grouped)),
                    later(tr!("agent.busy.merge"), crate::text::label(crate::workspace::frame::REPORTS_COME)),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("reports.detail.columns"),
                hint: tr!("reports.detail.as_the_preview_shows_them").into(),
                lines: columns,
                later: vec![(tr!("reports.detail.choose_columns"), crate::text::label(crate::workspace::frame::REPORTS_COME))],
                ..Section::default()
            },
            Section {
                title: tr!("reports.detail.output"),
                props: vec![
                    later(tr!("reports.detail.in_the_book"), crate::text::label(crate::workspace::frame::REPORTS_COME)),
                    later(tr!("reports.detail.layout"), crate::text::label(crate::workspace::frame::REPORTS_COME)),
                    later(tr!("reports.detail.updates"), crate::text::label(crate::workspace::frame::REPORTS_COME)),
                ],
                note: Some(tr!("reports.detail.export_csv_from_the_preview")),
                ..Section::default()
            },
        ],
    })
}
