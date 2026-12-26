//! PLC: Properties for a picked node (a group, like a terminal strip) and a picked channel (like a
//! connection point). A picked slot is a device with its own sections, in `slot_editor`.

use crate::shell::app::App;
use crate::workspace::detail::*;
use ecad_electrical::checks::Severity;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

/// What Checks says of the node or slot `c`, as its Properties lists it. While Checks is being read it says so:
/// nothing found yet is not a pass.
fn checks_on(t: &App, c: ecad_model::DeviceId) -> Vec<(String, Tone)> {
    if t.panel.checks.building {
        return vec![(tr!("plc.detail.checks_being_read").to_string(), Tone::Neutral)];
    }
    let mut found: Vec<&ecad_electrical::checks::Check> =
        t.panel.checks.rows().iter().map(|r| &r.check).filter(|k| k.object == ecad_electrical::checks::Object::Device(c)).collect();
    found.sort_by_key(|k| match k.severity() {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Note => 2,
    });
    let tone = |s| match s {
        Severity::Error => Tone::Error,
        Severity::Warning => Tone::Warning,
        Severity::Note => Tone::Neutral,
    };
    found.into_iter().map(|k| (crate::checks::line(k), tone(k.severity()))).collect()
}

/// A node: a group like a terminal strip (its name, description, location and function are edited as the
/// device it is), then its network and what it holds.
pub(crate) fn node(t: &App) -> Option<Detail> {
    let io = &t.dialogs.reports.as_ref()?.io;
    let pick = io.picks.get(io.chip)?;
    Some(Detail {
        title: pick.title.clone(),
        subtitle: kind_line(tr!("shell.ribbon.node"), &[&pick.kind, &pick.line]),
        editor: true,
        checks: io.node().map(|c| checks_on(t, c)).unwrap_or_default(),
        slot: false,
        group: true,
        sections: vec![
            // Its connections are its slots', set there.
            Section {
                title: tr!("devices.network.title"),
                lines: io.node_net.clone(),
                note: io.node_net.is_empty().then(|| tr!("devices.network.on_its_slots")),
                fields: match io.node() {
                    // A node without a CPU says which node's CPU it belongs to.
                    Some(c) => io
                        .node_cpu
                        .clone()
                        .map(|value| FieldEdit {
                            label: tr!("checks.word.cpu").into(),
                            on: FieldOn::Device(c),
                            key: ecad_electrical::plc::node::CPU_KEY,
                            value,
                            choices: &[],
                            placeholder: tr!("plc.detail.its_own").into(),
                        })
                        .into_iter()
                        .collect(),
                    None => Vec::new(),
                },
                ..Section::default()
            },
            // How its slots' channels are addressed: the node's rule, not each slot's.
            Section {
                title: tr!("plc.slot_editor.addresses"),
                props: vec![read(tr!("plc.slot_editor.rule"), tr!("plc.slot_editor.follow_slot_order"))],
                addresses: io.node().is_some(),
                ..Section::default()
            },
            Section {
                title: tr!("terminal_strips.strips.holds"),
                props: vec![
                    read(tr!("plc.list.slots"), nonempty(&io.slots_line)),
                    read(tr!("plc.list.channels"), nonempty(&io.totals)),
                    read(tr!("plc.detail.backplane_current_drawn"), nonempty(&io.backplane_line)),
                ],
                fields: io.node().map_or_else(Vec::new, |c| {
                    let typed = |label: &str, key: &'static str, value: &str| FieldEdit {
                        label: label.into(),
                        on: FieldOn::Device(c),
                        key,
                        value: value.into(),
                        choices: &[],
                        placeholder: String::new(),
                    };
                    vec![
                        typed(tr!("plc.detail.slot_limit"), "plc.slots", &io.slot_limit),
                        typed(tr!("plc.detail.first_slot"), "plc.slot.first", &io.first_slot),
                    ]
                }),
                ..Section::default()
            },
        ],
        ..Detail::default()
    })
}

/// A slot: the same layout as a device (Identity, Parts (BOM), Symbol), its Identity carrying what only a
/// slot has. Tile `i`'s values were read into the view just before.
pub(crate) fn slot(t: &App, i: usize) -> Option<Detail> {
    let io = &t.dialogs.reports.as_ref()?.io;
    let info = io.slot_info.as_ref()?;
    let c = info.slot?;
    let store = &t.panel.devices.store;
    let lines = part_lines(
        (&info.manufacturer, &info.manufacturer_part_no, &info.description),
        if store.part_lines.0 == Some(c) { &store.part_lines.1 } else { &[] },
    );
    let reps = io.symbols.get(i).cloned().unwrap_or_default();
    let head_reps = reps.clone();
    let rows = match &info.page {
        Some((_, n, _)) => {
            let (d, u) = info.drawn;
            vec![(
                tr!("plc.detail.d_of_u_channels_drawn", d = d.to_string(), u = u.to_string()),
                n.clone(),
                Vec::new(),
                (!reps.is_empty()).then_some(Go::Symbols(reps)),
            )]
        }
        None => Vec::new(),
    };
    let mut symbol = symbol_section(rows);
    symbol.actions = crate::plc::slot_editor::page_actions(info);
    Some(Detail {
        title: info.tag.clone(),
        subtitle: kind_line(tr!("inspector.layout_tab.slot"), &[&info.subtitle]),
        // To its symbols on the page, as a device has; the go-to names the page.
        go: (!head_reps.is_empty())
            .then(|| (info.page.as_ref().map_or_else(|| tr!("cables.detail.page").to_string(), |(_, n, _)| n.clone()), Go::Symbols(head_reps))),
        slot: true,
        checks: checks_on(t, c),
        sections: vec![parts_section(Parts { owner: PartsOwner::Device(c), lines }), network_section(t, c), symbol],
        ..Detail::default()
    })
}
