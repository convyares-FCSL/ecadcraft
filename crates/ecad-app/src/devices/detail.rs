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
    let subtitle = kind_line(tr!("commands.actions.device"), &[&e.description, &r.location]);
    // The go-to names the place it goes to.
    let go = place.clone().map(|p| (p, Go::Symbols(e.symbols.iter().map(|s| s.rep).collect())));
    let mut checks = Vec::new();
    if e.tag_state.is_provisional() {
        checks.push((tr!("devices.detail.the_tag_is_provisional").to_string(), Tone::Provisional));
    }
    if e.is_unplaced() {
        checks.push((tr!("devices.detail.not_on_a_page_yet").to_string(), Tone::Warning));
    }
    if prop(3).is_empty() && !e.is_collection {
        checks.push((tr!("devices.detail.no_part_yet_it_has_no").to_string(), Tone::Warning));
    }
    let manufacturer = prop(2);
    let part = prop(3);
    // Its symbols: each with its page's type and its part as pills, its place and a go-to.
    let drawn = symbol_section(
        e.symbols.iter().map(|s| (s.name.clone(), s.place.clone(), symbol_pills(s.page_type, s.part), Some(Go::Symbols(vec![s.rep])))).collect(),
    );
    Some(Detail {
        group: false,
        title: tag,
        provisional: e.tag_state.is_provisional(),
        subtitle,
        go,
        checks,
        editor: true,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        sections: vec![
            parts_section(Parts {
                owner: PartsOwner::Device(c),
                lines: part_lines(
                    (&manufacturer, &part, &e.description),
                    if t.panel.devices.store.part_lines.0 == Some(c) { &t.panel.devices.store.part_lines.1 } else { &[] },
                ),
            }),
            network_section(t, c),
            drawn,
        ],
    })
}
