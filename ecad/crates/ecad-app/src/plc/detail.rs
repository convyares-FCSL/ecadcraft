//! Project ▸ PLC: the workspace's right panel for the selected channel.

use crate::shell::app::App;
use crate::workspace::detail::*;
use cadcraft_ui_egui::i18n;

/// A channel row: its signal, where it is drawn and its test.
pub(crate) fn channel(t: &App, k: crate::plc::list::IoKey) -> Option<Detail> {
    use ecad_electrical::plc::signals;
    let r = t.dialogs.reports.as_ref()?;
    let row = r.io.source.row(k)?;
    let addr = row.address.clone().unwrap_or_default();
    let mut subtitle = vec![addr.clone(), row.ty.to_string()];
    if let Some(tag) = &row.tag {
        subtitle.push(tag.clone());
    }
    let go = row.page.zip(row.at).map(|(pg, at)| (row.place.clone().unwrap_or_else(|| i18n::t("Page").into()), Go::Place(pg, at)));
    let checks = Vec::new();
    let safe = match row.safe_shown() {
        Some((s, true)) => set(i18n::t("Safe"), signals::safe_words(s), "default"),
        Some((s, false)) => set(i18n::t("Safe"), signals::safe_words(s), i18n::t("set here")),
        None => read(i18n::t("Safe"), crate::reports::report::DASH),
    };
    let (drives, through) = signals::drives(&row.targets);
    let mut drawn: Vec<(String, String)> = drives
        .iter()
        .map(|d| (format!("{}:{}{}", d.device, d.point, if through { i18n::t(" (passes through)") } else { "" }), d.place.clone()))
        .collect();
    if drawn.is_empty() {
        drawn.push((i18n::t("Drives").into(), crate::reports::report::DASH.into()));
    }
    Some(Detail {
        title: i18n::format("{card_tag} channel {channel}", &[("card_tag", row.card_tag.to_string()), ("channel", row.channel.to_string())]),
        provisional: false,
        subtitle: subtitle.join(" \u{b7} "),
        go,
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: i18n::t("Signal"),
                hint: i18n::t("set in the table").into(),
                props: vec![
                    set(i18n::t("PLC tag"), nonempty(row.tag.as_deref().unwrap_or_default()), ""),
                    set(i18n::t("Description"), nonempty(row.text.as_deref().unwrap_or_default()), ""),
                    safe,
                    set(
                        i18n::t("Address"),
                        nonempty(&ecad_electrical::plc::iolist::address_words(row)),
                        if row.typed { "typed" } else { "automatic" },
                    ),
                    set(i18n::t("Pins"), nonempty(&ecad_electrical::plc::iolist::pins_words(&row.pins)), ""),
                ],
                ..Section::default()
            },
            Section {
                title: i18n::t("Drawn"),
                hint: i18n::t("read from the drawing").into(),
                props: vec![
                    read(i18n::t("Place"), nonempty(row.place.as_deref().unwrap_or_default())),
                    read(i18n::t("Wire"), nonempty(row.wire.as_deref().unwrap_or_default())),
                ],
                lines: drawn,
                ..Section::default()
            },
            Section { title: i18n::t("Test"), lines: vec![(i18n::t("No tests yet.").into(), String::new())], ..Section::default() },
        ],
    })
}
