//! PLC: Properties for a picked node (a group, like a terminal strip) and a picked channel (like a
//! connection point). A picked slot is a device with its own sections, in `card_editor`.

use crate::shell::app::App;
use crate::workspace::detail::*;
use ecad_text_macros::tr;

/// A node: a group like a terminal strip (its name, description, location and function are edited as the
/// device it is), then its network and what it holds.
pub(crate) fn node(t: &App) -> Option<Detail> {
    let io = &t.dialogs.reports.as_ref()?.io;
    let pick = io.picks.get(io.chip)?;
    let (network, address) = io.node_net.clone();
    // Where its head is drawn, or Make its page.
    let tile = io.node().and_then(|c| io.tile_of(c));
    let reps = tile.and_then(|i| io.symbols.get(i)).cloned().unwrap_or_default();
    let page = tile.and_then(|i| io.numbers.get(i)).and_then(|n| n.first()).cloned().unwrap_or_default();
    let go = (!reps.is_empty()).then_some(Go::Symbols(reps));
    let mut symbol = symbol_section(go.iter().map(|g| (pick.kind.clone(), page.clone(), Vec::new(), Some(g.clone()))).collect());
    symbol.actions = io.node().filter(|_| go.is_none()).and_then(crate::plc::card_editor::make_page).into_iter().collect();
    Some(Detail {
        title: pick.title.clone(),
        subtitle: kind_line(tr!("shell.ribbon.node"), &[&pick.kind, &pick.line]),
        editor: true,
        slot: false,
        group: true,
        go: go.map(|g| (page, g)),
        sections: vec![
            // One connection is stored today: its network and its address there, typed here.
            Section {
                title: tr!("page_types.network"),
                fields: match io.node() {
                    Some(c) => vec![
                        FieldEdit {
                            label: tr!("page_types.network").into(),
                            on: FieldOn::Device(c),
                            key: "plc.network",
                            value: network,
                            choices: &[],
                        },
                        FieldEdit {
                            label: tr!("plc.detail.address").into(),
                            on: FieldOn::Device(c),
                            key: "plc.network.address",
                            value: address,
                            choices: &[],
                        },
                    ],
                    None => Vec::new(),
                },
                later: vec![(tr!("plc.detail.add_connection"), tr!("plc.detail.one_connection_for_now"))],
                ..Section::default()
            },
            // How its slots' channels are addressed: the node's rule, not each slot's.
            Section {
                title: tr!("plc.card_editor.addresses"),
                props: vec![read(tr!("plc.card_editor.rule"), tr!("plc.card_editor.follow_slot_order"))],
                ..Section::default()
            },
            Section {
                title: tr!("terminal_strips.strips.holds"),
                props: vec![read(tr!("plc.list.slots"), nonempty(&io.slots_line)), read(tr!("plc.list.channels"), nonempty(&io.totals))],
                ..Section::default()
            },
            symbol,
        ],
        ..Detail::default()
    })
}

/// A slot: the same layout as a device (Identity, Parts (BOM), Symbol), its Identity carrying what only a
/// slot has. Tile `i`'s values were read into the view just before.
pub(crate) fn slot(t: &App, i: usize) -> Option<Detail> {
    let io = &t.dialogs.reports.as_ref()?.io;
    let info = io.slot_info.as_ref()?;
    let c = info.card?;
    let store = &t.panel.devices.store;
    let lines =
        part_lines((&info.maker, &info.part_number, &info.description), if store.part_lines.0 == Some(c) { &store.part_lines.1 } else { &[] });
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
    symbol.actions = crate::plc::card_editor::page_actions(info);
    Some(Detail {
        title: info.tag.clone(),
        subtitle: kind_line(tr!("inspector.layout_tab.slot"), &[&info.subtitle]),
        // To its symbols on the page, as a device has; the go-to names the page.
        go: (!head_reps.is_empty())
            .then(|| (info.page.as_ref().map_or_else(|| tr!("cables.detail.page").to_string(), |(_, n, _)| n.clone()), Go::Symbols(head_reps))),
        slot: true,
        sections: vec![parts_section(Parts { owner: PartsOwner::Device(c), lines }), symbol],
        ..Detail::default()
    })
}
