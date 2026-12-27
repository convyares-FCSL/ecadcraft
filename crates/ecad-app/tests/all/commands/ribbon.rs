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
