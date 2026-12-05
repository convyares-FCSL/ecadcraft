//! Project ▸ PLC: the workspace's right panel for the selected channel.

use crate::shell::app::App;
use crate::workspace::detail::*;
use ecad_text_macros::tr;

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
    let go = row.page.zip(row.at).map(|(pg, at)| (row.place.clone().unwrap_or_else(|| tr!("cables.detail.page").into()), Go::Place(pg, at)));
    let checks = Vec::new();
    let safe = match row.safe_shown() {
        Some((s, true)) => set(tr!("plc.detail.safe"), signals::safe_words(s), "default"),
        Some((s, false)) => set(tr!("plc.detail.safe"), signals::safe_words(s), tr!("cables.editor.set_here")),
        None => read(tr!("plc.detail.safe"), crate::reports::report::DASH),
    };
    let (drives, through) = signals::drives(&row.targets);
    let mut drawn: Vec<(String, String)> = drives
        .iter()
        .map(|d| (format!("{}:{}{}", d.device, d.point, if through { tr!("plc.detail.passes_through") } else { "" }), d.place.clone()))
        .collect();
    if drawn.is_empty() {
        drawn.push((tr!("plc.detail.drives").into(), crate::reports::report::DASH.into()));
    }
    Some(Detail {
        title: tr!("plc.detail.card_tag_channel_channel", card_tag = row.card_tag.to_string(), channel = row.channel.to_string()),
        provisional: false,
        subtitle: subtitle.join(" \u{b7} "),
        go,
        checks,
        editor: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            Section {
                title: tr!("plc.detail.signal"),
                hint: tr!("plc.detail.set_in_the_table").into(),
                props: vec![
                    set(tr!("plc.detail.plc_tag"), nonempty(row.tag.as_deref().unwrap_or_default()), ""),
                    set(tr!("cables.editor.description"), nonempty(row.text.as_deref().unwrap_or_default()), ""),
                    safe,
                    set(
                        tr!("plc.detail.address"),
                        nonempty(&ecad_electrical::plc::iolist::address_words(row)),
                        if row.typed { "typed" } else { "automatic" },
                    ),
                    set(tr!("commands.run.pins"), nonempty(&ecad_electrical::plc::iolist::pins_words(&row.pins)), ""),
                ],
                ..Section::default()
            },
            Section {
                title: tr!("history.release_dialog.drawn"),
                hint: tr!("devices.detail.read_from_the_drawing").into(),
                props: vec![
                    read(tr!("library.browser.place"), nonempty(row.place.as_deref().unwrap_or_default())),
                    read(tr!("cables.list.wire"), nonempty(row.wire.as_deref().unwrap_or_default())),
                ],
                lines: drawn,
                ..Section::default()
            },
            Section { title: tr!("plc.detail.test"), lines: vec![(tr!("plc.detail.no_tests_yet").into(), String::new())], ..Section::default() },
        ],
    })
}
