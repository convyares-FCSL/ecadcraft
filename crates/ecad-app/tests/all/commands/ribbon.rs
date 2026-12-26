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

/// When the ribbon is too narrow, what is used least goes first: a group whose buttons are all greyed folds before one
/// that has a button to press, and on a schematic page Wire order and Number fold before the tools that draw.
#[test]
fn the_groups_used_least_fold_first() {
    for w in Workspace::ALL {
        for tab in w.tabs() {
            for page in [PageType::Schematic, PageType::SingleLine, PageType::Report, PageType::Panel] {
                let groups = ribbon::groups(w, *tab, page);
                let greyed = |g: &ribbon::Group| g.buttons.iter().all(|b| matches!(b.run, Run::Off(_)));
                let last_greyed = groups.iter().filter(|g| greyed(g)).map(|g| g.fold).max();
                for g in groups.iter().filter(|g| !greyed(g)) {
                    assert!(last_greyed.is_none_or(|l| g.fold > l), "{w:?} {tab:?} {page:?}: {} folds before a greyed group", g.caption);
                }
            }
        }
    }
    let mut draw: Vec<_> = ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, PageType::Schematic).iter().collect();
    draw.sort_by_key(|g| g.fold);
    let order: Vec<&str> = draw.iter().map(|g| g.caption).collect();
    assert_eq!(order, ["Wire order", "Number", "Modify", "Annotate", "Connect", "Place"]);
}
