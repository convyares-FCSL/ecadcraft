//! Project ▸ Reports: the workspace's right panel for the selected report row.

use cadcraft_ui_egui::i18n;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::workspace::detail::*;

pub(crate) fn report(t: &App, k: usize) -> Option<Detail> {
    let rep = crate::reports::list::REPORTS.get(k)?;
    let r = t.dialogs.reports.as_ref()?;
    let columns: Vec<(String, String)> =
        if rep.tab == Some(r.tab) { r.table().headers.iter().map(|h| ((*h).to_string(), "shown".to_string())).collect() } else { Vec::new() };
    // Counted when the copy is taken, not each frame.
    let flagged = if rep.tab == Some(r.tab) { r.flagged } else { 0 };
    let checks = if flagged > 0 {
        vec![(i18n::format("{flagged} marked ?", &[("flagged", i18n::count(flagged as u64, "{n} cell", "{n} cells"))]), Tone::Warning)]
    } else {
        Vec::new()
    };
    Some(Detail {
        title: rep.name.to_string(),
        provisional: false,
        subtitle: i18n::t("Report \u{b7} generated on demand").into(),
        go: None,
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: i18n::t("Contents"),
                props: vec![
                    read(i18n::t("Reads"), rep.reads),
                    read(i18n::t("Group by"), rep.grouped),
                    later(i18n::t("Merge"), i18n::t(crate::workspace::frame::REPORTS_COME)),
                ],
                ..Section::default()
            },
            Section {
                title: i18n::t("Columns"),
                hint: i18n::t("as the preview shows them").into(),
                lines: columns,
                later: vec![(i18n::t("Choose columns"), i18n::t(crate::workspace::frame::REPORTS_COME))],
                ..Section::default()
            },
            Section {
                title: i18n::t("Output"),
                props: vec![
                    later(i18n::t("In the book"), i18n::t(crate::workspace::frame::REPORTS_COME)),
                    later(i18n::t("Layout"), i18n::t(crate::workspace::frame::REPORTS_COME)),
                    later(i18n::t("Updates"), i18n::t(crate::workspace::frame::REPORTS_COME)),
                ],
                note: Some(i18n::t("Export CSV from the preview.")),
                ..Section::default()
            },
        ],
    })
}
