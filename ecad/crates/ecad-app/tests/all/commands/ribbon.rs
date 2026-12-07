//! The ribbon's table: every button runs something that exists, and every tool of the old flyouts is
//! still one click away on the ribbon.

use ecad_app::commands::actions::{self, ToolGroup};
use ecad_app::commands::ribbon::{self, PageType, Run};
use ecad_app::shell::Workspace;

/// Every action a button names is in the action table: a button with nothing behind it is greyed
/// with its reason, never a silent no-op.
#[test]
fn every_ribbon_action_is_registered() {
    let missing: Vec<&str> = ribbon::all()
        .flat_map(|g| g.buttons)
        .filter_map(|b| match b.run {
            Run::Action(id) => actions::find(id).is_none().then_some(id),
            _ => None,
        })
        .collect();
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

/// Every workspace's tabs have groups, and the folding order puts no two groups of a tab together
/// with the same caption.
#[test]
fn every_tab_has_captioned_groups() {
    for w in Workspace::ALL {
        for tab in w.tabs() {
            let groups = ribbon::groups(w, *tab, PageType::Schematic);
            assert!(!groups.is_empty(), "{w:?} {tab:?}");
            let mut captions: Vec<&str> = groups.iter().map(|g| g.caption).collect();
            captions.sort_unstable();
            let n = captions.len();
            captions.dedup();
            assert_eq!(captions.len(), n, "{w:?} {tab:?}: one caption per group");
        }
    }
}
