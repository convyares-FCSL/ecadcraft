//! The ribbon's table: every button runs something that exists, and every tool of the old flyouts is
//! still one click away on the ribbon.

use ecad_app::commands::actions::{self, ToolGroup};
use ecad_app::commands::reach;
use ecad_app::commands::ribbon::{self, PageType, Run, Stand};
use ecad_app::shell::Workspace;

/// No dead button: every button of the ribbon and of its lists has something it runs. What is not built has no button.
#[test]
fn every_ribbon_button_runs_something() {
    fn dead(b: &ribbon::Button) -> bool {
        match b.run {
            Run::Action(id) => actions::find(id).is_none(),
            Run::Group(g) => !g.tools().into_iter().any(|a| a.is_tool()),
            Run::Menu(m) => {
                let rows = m.group(Default::default()).buttons;
                rows.is_empty() || rows.iter().any(dead)
            }
            Run::Shell(s) => reach::of_shell(s) == reach::Reach::Command(""),
        }
    }
    let missing: Vec<&str> = ribbon::all().flat_map(|g| g.buttons).filter(|b| dead(b)).map(|b| b.label).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Every tool group the strip offered is on the ribbon of the page it belongs to: listed by a group of Panels ▸ Layout for a
/// panel layout, and with a button for each of its tools in Draw for any other page.
#[test]
fn every_tool_group_is_on_the_ribbon_of_its_page() {
    use ecad_app::shell::Tab;
    let drawn = |t: &Tab| ribbon::groups(Workspace::Draw, *t, PageType::Schematic).iter().flat_map(|g| g.buttons).map(|b| b.run);
    let drawn: Vec<Run> = Workspace::Draw.tabs().iter().flat_map(drawn).collect();
    let layout = ribbon::groups(Workspace::Panels, Tab::Layout, PageType::Panel);
    for g in ToolGroup::ALL.into_iter().filter(|g| *g != ToolGroup::Select) {
        if g.on_strip(true) {
            assert!(layout.iter().any(|r| r.tools.contains(&g)), "{g:?} is listed on Layout");
        }
        if g.on_strip(false) || g == ToolGroup::Modify {
            let missing: Vec<&str> = g.tools().iter().map(|a| a.id).filter(|id| !drawn.contains(&Run::Action(id))).collect();
            assert!(missing.is_empty(), "{g:?}: {missing:?} have no button in Draw");
        }
    }
}

/// What Draw offers while drawing.
const DRAWS: &[&str] = &[
    "place.symbol",
    "place.connector",
    "place.terminal_block",
    "place.terminal_blocks",
    "terminal_block.jumper_bar",
    "terminal_block.accessorytool",
    "terminal_block.swap",
    "terminal_block.reorder",
    "terminal_block.renumber",
    "terminal_block.manager",
    "place.plc_slot",
    "plc.nodes",
    "plc.page",
    "plc.slot_number",
    "plc.channels",
    "device.linksymbols",
    "wire.tool",
    "wire.multi",
    "wire.bridge",
    "reference.add",
    "reference.gototool",
    "wire.potentialline",
    "wire.busbar",
    "wire.turn",
    "wire.jointool",
    "wire.connecttool",
    "wire.disconnecttool",
    "cable.slash",
    "cable.viewtool",
    "cable.astext",
    "cable.asslash",
    "cable.mark",
    "cable.corestool",
    "cable.add",
    "wire.takeoffcable",
    "cable.jointool",
    "numbering.wires.unnumbered",
    "numbering.wires.page",
    "numbering.wires",
    "wire.editnumber",
    "wire.fix",
    "wire.free",
    "numbering.wires.takeoff",
    "text.aligntool",
    "wire.numberagain",
    "wire.turnnumber",
    "point.notused",
    "edit.move",
    "edit.scoot",
    "edit.rotate",
    "edit.grab",
    "edit.mirror",
    "edit.mirror_y",
    "edit.mirror_line",
    "symbol.lock",
    "symbol.unlock",
    "edit.trim",
    "edit.extend",
    "edit.align_row",
    "edit.align_column",
    "edit.array",
    "edit.match",
    "edit.tidywires",
    "text.text",
    "text.find",
    "text.cloud",
    "text.showhidetool",
    "text.movetool",
    "box.location",
    "box.function",
    "box.outline",
    "draw.line",
    "draw.polyline",
    "draw.rectangle",
    "draw.circle",
    "draw.arc",
    "draw.image",
    "draw.background",
];

/// Every command of drawing has a button in the row of one of Draw's tabs, and so have the modes and boxes that go with them,
/// and the project's details. Nothing is in a list alone.
#[test]
fn every_command_of_drawing_has_a_button_on_a_tab() {
    use ecad_app::commands::ribbon::ShellRun;
    let tabs = || Workspace::Draw.tabs().iter().flat_map(|t| ribbon::groups(Workspace::Draw, *t, PageType::Schematic));
    let row: Vec<Run> = tabs().flat_map(|g| g.buttons).filter(|b| b.stand != Stand::Panel).map(|b| b.run).collect();
    let modes = [ShellRun::Mode("wireorder"), ShellRun::Mode("teeform"), ShellRun::Renumber, ShellRun::Properties];
    let want = DRAWS.iter().map(|id| Run::Action(id)).chain(modes.map(Run::Shell));
    let missing: Vec<Run> = want.filter(|r| !row.contains(r)).collect();
    assert!(missing.is_empty(), "with no button on a tab: {missing:#?}");
    let dead: Vec<&&str> = DRAWS.iter().filter(|id| actions::find(id).is_none()).collect();
    assert!(dead.is_empty(), "{dead:?}");
}

/// Every workspace's tabs have groups, but Library \u{25b8} Parts, a list to read; and the folding order puts no two groups of a tab together
/// with the same caption.
#[test]
fn every_tab_has_captioned_groups() {
    for w in Workspace::ALL {
        for tab in w.tabs() {
            let groups = ribbon::groups(w, *tab, PageType::Schematic);
            assert_eq!(groups.is_empty(), *tab == ecad_app::shell::Tab::Parts, "{w:?} {tab:?}");
            let mut captions: Vec<&str> = groups.iter().map(|g| g.caption).collect();
            captions.sort_unstable();
            let n = captions.len();
            captions.dedup();
            assert_eq!(captions.len(), n, "{w:?} {tab:?}: one caption per group");
        }
    }
}

/// The list of every group, which the other tests read, leaves out no tab of any workspace.
#[test]
fn every_tab_is_in_the_list_of_all_groups() {
    let listed: std::collections::HashSet<String> = ribbon::all().map(|g| format!("{g:?}")).collect();
    for w in Workspace::ALL {
        for tab in w.tabs() {
            for page in [PageType::Schematic, PageType::Report, PageType::Panel] {
                for g in ribbon::groups(w, *tab, page) {
                    assert!(listed.contains(&format!("{g:?}")), "{w:?} {tab:?}: {} is not in the list", g.caption);
                }
            }
        }
    }
}

/// A tab's groups with what stands in the row and what in the panel of each, in the words a person reads.
fn rows(groups: &'static [ribbon::Group]) -> Vec<(&'static str, String, String)> {
    let of = |g: &'static ribbon::Group, panel: bool| {
        g.buttons.iter().filter(|b| (b.stand == Stand::Panel) == panel).map(|b| ecad_app::text::label(b.label)).collect::<Vec<_>>().join(", ")
    };
    groups.iter().map(|g| (g.caption, of(g, false), of(g, true))).collect()
}

/// Which command stands on which tab, in its group's row or in its panel.
#[test]
fn what_stands_on_each_list() {
    use ecad_app::shell::Tab;
    type Row = (&'static str, &'static str, &'static str);
    const REPORT: Row = ("Report", "Add to project", "");
    const COLUMNS: Row = ("Show", "Columns", "");
    const BOTH: Row = ("Go to", "Its page, On panel", "");
    let want: &[(Workspace, Tab, &[Row])] = &[
        (
            Workspace::Devices,
            Tab::Devices,
            &[("Rows", "Add, Place, Duplicate, Delete", ""), BOTH, ("Show", "Group, Columns", ""), ("Data", "Import, Export", ""), REPORT],
        ),
        (
            Workspace::Devices,
            Tab::PartsList,
            &[("Rows", "Add item", ""), ("Order", "New group, My groups", ""), ("Show", "By part", ""), ("Data", "Export", ""), REPORT],
        ),
        (
            Workspace::Devices,
            Tab::PurchaseList,
            &[("Rows", "Add item", ""), ("Order", "New group, My groups", ""), ("Show", "By part, By supplier", ""), ("Data", "Export", ""), REPORT],
        ),
        (
            Workspace::Terminals,
            Tab::Strips,
            &[
                ("Strip", "New strip, Renumber, Its plan, On panel, Duplicate, Delete", "Its page, Place by rule"),
                (
                    "Terminal",
                    "Add, Duplicate, Delete, Move up, Move down, Jumper bar, Its page",
                    "Paste, Remove jumper bar, Swap top and bottom, Change number, Change type, Promote, Demote, Make strip position",
                ),
                ("Accessory", "Add, Delete", ""),
                ("Show", "Group, Columns", ""),
                ("Data", "Export", ""),
            ],
        ),
        (Workspace::Terminals, Tab::TerminalList, &[BOTH, COLUMNS, ("Data", "Export", ""), REPORT]),
        (
            Workspace::Plc,
            Tab::Cards,
            &[
                ("Node", "Add node, Duplicate, Delete, Add to project, Go to, Import, Export", "Addresses"),
                ("Slot", "Add slot, Duplicate, Delete, Add to project, Import, Export", "Go to, On panel"),
                ("Channels", "Make PLC variables", "Not used"),
                ("simulation.plc.link", "simulation.plc.setup, commands.actions.connect", ""),
                COLUMNS,
                ("Report", "Labels", ""),
            ],
        ),
        (Workspace::Plc, Tab::IoList, &[BOTH, COLUMNS, ("Data", "Import, Export", ""), REPORT]),
        (
            Workspace::Wiring,
            Tab::Wires,
            &[
                ("Rows", "Delete", ""),
                ("Go to", "Its page", ""),
                ("Number", "Number wires, Renumber", ""),
                COLUMNS,
                ("Data", "Import, Export", ""),
                REPORT,
            ],
        ),
        (
            Workspace::Wiring,
            Tab::Cables,
            &[
                ("Cable", "Add cable, Assign, Add core, Remove", "Duplicate, Mark spare, Swap ends"),
                ("Cores", "Pair, Group, Ungroup", ""),
                ("Go to", "Its page", ""),
                COLUMNS,
                ("Data", "Import, Export", ""),
                REPORT,
            ],
        ),
        (Workspace::Wiring, Tab::Connectors, &[BOTH, COLUMNS, ("Data", "Export", ""), REPORT]),
        (
            Workspace::Calculations,
            Tab::Power,
            &[("Go to", "Its page, In Panels", ""), ("Show", "Inrush, Diversity, Above warn", ""), ("Data", "Columns, Export", "")],
        ),
        (
            Workspace::Release,
            Tab::Checks,
            &[("Go", "Previous, Next", ""), ("Go to", "Its page", ""), ("Show", "Group, Columns", ""), ("Data", "Export", "")],
        ),
        (
            Workspace::Panels,
            Tab::PanelsManager,
            &[
                ("Enclosure", "New location, Enclosure, Panel page, Its page, Delete", "Drawing from 3D"),
                ("Detail", "Plate, inspector.panel_page.door, Sides, Gland plate", ""),
                ("Contents", "Place, On panel, Duplicate, Delete, Columns", ""),
                REPORT,
            ],
        ),
    ];
    for (w, tab, groups) in want {
        let groups: Vec<_> = groups.iter().map(|(g, r, p)| (*g, r.to_string(), p.to_string())).collect();
        assert_eq!(rows(ribbon::groups(*w, *tab, PageType::Schematic)), groups, "{w:?} {tab:?}");
    }
}

/// Once a page of the book shows a list, Update page stands where Add to project does, and nothing else moves.
#[test]
fn a_list_on_a_page_differs_in_update_page_alone() {
    use ecad_app::shell::Tab;
    for (w, tab, on_page) in [
        (Workspace::Devices, Tab::Devices, ribbon::DEVICES_ON_PAGE),
        (Workspace::Devices, Tab::PartsList, ribbon::PARTS_LIST_ON_PAGE),
        (Workspace::Devices, Tab::PurchaseList, ribbon::PURCHASE_LIST_ON_PAGE),
        (Workspace::Wiring, Tab::Wires, ribbon::WIRES_ON_PAGE),
        (Workspace::Wiring, Tab::Cables, ribbon::CABLES_ON_PAGE),
        (Workspace::Terminals, Tab::TerminalList, ribbon::PLAIN_ON_PAGE),
        (Workspace::Wiring, Tab::Connectors, ribbon::PLAIN_ON_PAGE),
        (Workspace::Plc, Tab::IoList, ribbon::IO_LIST_ON_PAGE),
    ] {
        let mut want = rows(ribbon::groups(w, tab, PageType::Schematic));
        want.last_mut().unwrap().1 = "Update page".into();
        assert_eq!(rows(on_page), want, "{w:?} {tab:?}");
    }
}

/// The rows of Panels ▸ Layout and what is in their panels, the groups that are the same in Draw left out.
#[test]
fn the_fixed_row_of_a_panel_layout() {
    use ecad_app::shell::Tab;
    let layout = rows(ribbon::groups(Workspace::Panels, Tab::Layout, PageType::Panel));
    let of = |caption: &str| layout.iter().find(|g| g.0 == caption).map(|g| (g.1.as_str(), g.2.as_str())).unwrap();
    assert_eq!(of("Place"), ("From list, By tag", ""));
    assert_eq!(of("Annotate"), ("Dimension, Text", "Note, Line, Image"));
    let (row, panel) = of("Modify");
    assert_eq!(row, "Move, Copy, Array on panel, Rotate");
    assert!(panel.starts_with("Mirror X, Mirror Y, Edit, Close up") && !panel.contains("Tidy wires"), "{panel}");
    assert_eq!(of("This panel"), ("Drawing from 3D, Other views", "New page, In Panels, Delete enclosure"));
}

/// No tab offers Split: nothing in the half it opened could close it.
#[test]
fn no_tab_offers_split() {
    for w in Workspace::ALL {
        for tab in w.tabs() {
            for page in [PageType::Schematic, PageType::Report, PageType::Panel] {
                let split = ribbon::groups(w, *tab, page).iter().flat_map(|g| g.buttons).filter(|b| b.label == "Split").count();
                assert_eq!(split, 0, "{w:?} {tab:?}");
            }
        }
    }
}

/// When the ribbon is too narrow, what is used least goes first: on Draw's Home the groups fold from the right, and
/// Wire and Modify stay.
#[test]
fn the_groups_used_least_fold_first() {
    let mut draw: Vec<_> = ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, PageType::Schematic).iter().collect();
    draw.sort_by_key(|g| g.fold);
    let order: Vec<&str> = draw.iter().map(|g| g.caption).collect();
    assert_eq!(order[..4], ["Annotate", "Number", "Cable", "Place"]);
    assert!(draw.iter().filter(|g| ["Wire", "Modify"].contains(&g.caption)).all(|g| g.fold == ribbon::STAYS));
}

/// What stands in the row of each group of Draw ▸ Home, and that no group has a button twice.
#[test]
fn the_fixed_row_of_draws_home() {
    let groups = ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, PageType::Schematic);
    let row = |g: &ribbon::Group| g.buttons.iter().filter(|b| b.stand != Stand::Panel).map(|b| b.label).collect::<Vec<_>>();
    let rows: Vec<(&str, Vec<&str>)> = groups.iter().map(|g| (g.caption, row(g))).collect();
    let want: [(&str, &[&str]); 6] = [
        ("Place", &["Device", "Terminal", "PLC", "Connector"]),
        ("Wire", &["Wire", "Multi-wire", "Add reference"]),
        ("Cable", &["Cable", "Cable view"]),
        ("Number", &["Number wires", "Align"]),
        ("Modify", &["Move", "Scoot", "Rotate"]),
        ("Annotate", &["Text", "Location", "Function"]),
    ];
    assert_eq!(rows, want.map(|(g, b)| (g, b.to_vec())));
    for g in groups {
        let mut runs: Vec<String> = g.buttons.iter().map(|b| format!("{:?}", b.run)).collect();
        runs.sort();
        let n = runs.len();
        runs.dedup();
        assert_eq!(runs.len(), n, "{}", g.caption);
    }
    // The first to go on a narrow window is never one of those a wire is drawn or moved with.
    let stays: Vec<&str> = groups.iter().flat_map(|g| g.buttons).filter(|b| b.stand == Stand::Row).map(|b| b.label).collect();
    assert!(["Wire", "Move"].iter().all(|b| stays.contains(b)), "{stays:?}");
}

/// Draw's tabs in their order. No caption of a tab that draws lists more than its row, and a command has one name, icon and key
/// on every tab it is on.
#[test]
fn draws_tabs_have_everything_in_their_rows() {
    use ecad_app::shell::Tab;
    use std::collections::HashMap;
    let tabs = Workspace::Draw.tabs();
    let names: Vec<&str> = tabs.iter().map(|t| t.label()).collect();
    assert_eq!(names, ["Home", "Place", "Wire", "Cable", "Number", "Modify", "Annotate", "Pages", "Check", "View"]);
    let mut seen: HashMap<String, String> = HashMap::new();
    for tab in tabs.iter().filter(|t| t.draws()) {
        for g in ribbon::groups(Workspace::Draw, *tab, PageType::Schematic) {
            assert!(g.tools.is_empty() && !g.adds_more, "{tab:?}: {} opens a list", g.caption);
            for b in g.buttons {
                assert_ne!(b.stand, Stand::Panel, "{tab:?}: {} is in a list alone", b.label);
                let is = format!("{} {:?} {:?}", b.label, b.icon, b.key);
                let first = seen.entry(format!("{:?}", b.run)).or_insert_with(|| is.clone());
                assert_eq!(*first, is, "{tab:?}");
            }
        }
        // Nothing draws on a report page.
        assert_eq!(ribbon::groups(Workspace::Draw, *tab, PageType::Report)[0].caption, "Go to");
    }
    let pages = ribbon::groups(Workspace::Draw, Tab::Pages, PageType::Schematic);
    assert!(pages.iter().flat_map(|g| g.buttons).any(|b| b.label == "Project info"));
}
