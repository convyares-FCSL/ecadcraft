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

/// Every tool group the strip offered is listed by a group of the page it belongs to: a schematic
/// page's in Draw, a panel layout's in Panels ▸ Layout.
#[test]
fn every_tool_group_is_on_the_ribbon_of_its_page() {
    use ecad_app::shell::Tab;
    let schematic = ribbon::groups(Workspace::Draw, Tab::Page, PageType::Schematic);
    let layout = ribbon::groups(Workspace::Panels, Tab::Layout, PageType::Panel);
    for g in ToolGroup::ALL.into_iter().filter(|g| *g != ToolGroup::Select) {
        let groups = if g.on_strip(true) && !g.on_strip(false) { layout } else { schematic };
        assert!(groups.iter().any(|r| r.tools.contains(&g)), "{g:?} is listed on its page's ribbon");
    }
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
            for page in [PageType::Schematic, PageType::SingleLine, PageType::Report, PageType::Panel] {
                for g in ribbon::groups(w, *tab, page) {
                    assert!(listed.contains(&format!("{g:?}")), "{w:?} {tab:?}: {} is not in the list", g.caption);
                }
            }
        }
    }
}

/// A tab's groups with what stands in the row and what in the panel of each.
fn rows(groups: &'static [ribbon::Group]) -> Vec<(&'static str, String, String)> {
    let of = |g: &'static ribbon::Group, panel: bool| {
        g.buttons.iter().filter(|b| (b.stand == Stand::Panel) == panel).map(|b| b.label).collect::<Vec<_>>().join(", ")
    };
    groups.iter().map(|g| (g.caption, of(g, false), of(g, true))).collect()
}

/// Which command stands on which tab, in its group's row or in its panel.
#[test]
fn what_stands_on_each_list() {
    use ecad_app::shell::Tab;
    type Row = (&'static str, &'static str, &'static str);
    const REPORT: Row = ("Report", "Add to project, Labels", "");
    const COLUMNS: Row = ("Show", "Columns", "");
    const BOTH: Row = ("Go to", "Its page, On panel", "");
    let want: &[(Workspace, Tab, &[Row])] = &[
        (
            Workspace::Devices,
            Tab::Devices,
            &[("Rows", "Add, Place, Duplicate, Delete", ""), BOTH, ("Show", "Group, Columns", ""), ("Data", "Import, Export", ""), REPORT],
        ),
        (Workspace::Devices, Tab::PartsList, &[("Rows", "Add item", ""), ("Show", "By part", ""), ("Data", "Export", ""), REPORT]),
        (
            Workspace::Terminals,
            Tab::Strips,
            &[
                ("Rows", "Insert, Duplicate, Delete, Move up, Move down", "Paste, Swap top and bottom, Promote, Demote, Make strip position"),
                BOTH,
                ("Strip", "New strip, Renumber", ""),
                ("Connect", "Jumper bar, Accessory", "Remove jumper bar, Place by rule"),
                ("Show", "Group, Columns", ""),
                ("Data", "Export", ""),
                ("Report", "Labels", ""),
            ],
        ),
        (Workspace::Terminals, Tab::TerminalList, &[BOTH, COLUMNS, ("Data", "Export", ""), REPORT]),
        (Workspace::Terminals, Tab::Connectors, &[BOTH, COLUMNS, ("Data", "Export", ""), REPORT]),
        (
            Workspace::Plc,
            Tab::Cards,
            &[
                ("Node", "Add node, Addresses", ""),
                ("Slots", "Add slot, Make its page, Go to its page", "Duplicate, Delete, On panel"),
                ("Channels", "Not used, Make PLC variables", ""),
                ("PLC project", "Import PLC variables, Export PLC variables", ""),
                COLUMNS,
                ("Data", "Import I/O list, Export", ""),
                REPORT,
            ],
        ),
        (Workspace::Plc, Tab::IoList, &[BOTH, COLUMNS, ("Data", "Import I/O list, Export", ""), REPORT]),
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
                ("Go to", "Its page", ""),
                COLUMNS,
                ("Data", "Import, Export", ""),
                REPORT,
            ],
        ),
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
            &[("Locations", "Location, Enclosure", "Delete enclosure"), ("Pages", "Panel page, On its page", "Drawing from 3D"), REPORT],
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
        (Workspace::Wiring, Tab::Wires, ribbon::WIRES_ON_PAGE),
        (Workspace::Wiring, Tab::Cables, ribbon::CABLES_ON_PAGE),
        (Workspace::Terminals, Tab::TerminalList, ribbon::PLAIN_ON_PAGE),
        (Workspace::Plc, Tab::IoList, ribbon::IO_LIST_ON_PAGE),
    ] {
        let mut want = rows(ribbon::groups(w, tab, PageType::Schematic));
        want.last_mut().unwrap().1 = "Update page, Labels".into();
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
    assert_eq!(of("This panel"), ("Drawing from 3D, Other views", "In Panels, Delete enclosure"));
}

/// Split stands on View and nowhere else, and View is one and the same in every workspace.
#[test]
fn split_stands_on_view_alone() {
    use ecad_app::shell::Tab;
    for w in Workspace::ALL {
        for tab in w.tabs() {
            for page in [PageType::Schematic, PageType::SingleLine, PageType::Report, PageType::Panel] {
                let split = ribbon::groups(w, *tab, page).iter().flat_map(|g| g.buttons).filter(|b| b.label == "Split").count();
                assert_eq!(split, usize::from(*tab == Tab::View), "{w:?} {tab:?}");
            }
        }
    }
}

/// When the ribbon is too narrow, what is used least goes first: on a schematic page the groups fold from the right, and
/// Wire and Modify stay.
#[test]
fn the_groups_used_least_fold_first() {
    let mut draw: Vec<_> = ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, PageType::Schematic).iter().collect();
    draw.sort_by_key(|g| g.fold);
    let order: Vec<&str> = draw.iter().map(|g| g.caption).collect();
    assert_eq!(order[..4], ["Annotate", "Number", "Cable", "Place"]);
    assert!(draw.iter().filter(|g| ["Wire", "Modify"].contains(&g.caption)).all(|g| g.fold == ribbon::STAYS));
}

/// What stands in the row of each group of Draw ▸ Schematic, and that nothing of a group is in its row and its panel.
#[test]
fn the_fixed_row_of_a_schematic_page() {
    let groups = ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, PageType::Schematic);
    let row = |g: &ribbon::Group| g.buttons.iter().filter(|b| b.stand != Stand::Panel).map(|b| b.label).collect::<Vec<_>>();
    let rows: Vec<(&str, Vec<&str>)> = groups.iter().map(|g| (g.caption, row(g))).collect();
    let want: [(&str, &[&str]); 6] = [
        ("Place", &["Device", "Terminal", "PLC slot", "Connector"]),
        ("Wire", &["Wire", "Multi-wire", "Bridge", "Add reference"]),
        ("Cable", &["Cable", "Cable view"]),
        ("Number", &["Number wires", "Align"]),
        ("Modify", &["Move", "Scoot", "Rotate"]),
        ("Annotate", &["Text", "Location"]),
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
