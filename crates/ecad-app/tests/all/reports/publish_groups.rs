//! Release ▸ Publish on the demo: Release opens there each time, and its pages stand under their folders, their page types
//! or no heading, each heading folding (docs/user/publish.md, "Release ▸ Publish").

use std::collections::BTreeMap;

use ecad_app::publish::{self, GroupBy, GroupKey};
use ecad_app::shell::{ListsView, ShellState, Tab, Workspace};
use ecad_model::PageId;
use serde_json::json;

use crate::canvas::mouse::{Deltas, harness_with};
use crate::common::doc;
use crate::common::save_both;
use crate::common::{get_by_key, has_key, run_undrawn};
use crate::shell::on_the_demo::{H, demo};

fn press(h: &mut H, id: &str) {
    get_by_key(h, id).click();
    h.run_steps(6);
}

fn tile(page: PageId) -> String {
    format!("{}.{}", publish::PAGE, page.hex())
}

#[test]
fn release_opens_on_publish_each_time() {
    let (_tmp, mut h, _) = demo("release-first");
    h.state_mut().set_workspace(Workspace::Release);
    for other in [Tab::Revisions, Tab::Checks] {
        h.state_mut().shell.state.set_tab(other);
        h.run_steps(3);
        // Release again while it is shown changes nothing.
        h.state_mut().set_workspace(Workspace::Release);
        assert_eq!(h.state().shell.state.tab(), other);
        let left = ShellState::from_stored(Some(&h.state().shell.state.to_stored())).0;
        assert_eq!((left.workspace, left.tab()), (Workspace::Release, Tab::Publish), "and when ECAD starts again");
        h.state_mut().set_workspace(Workspace::Devices);
        h.run_steps(3);
        h.state_mut().set_workspace(Workspace::Release);
        assert_eq!(h.state().shell.state.tab(), Tab::Publish);
    }
    // What leads to another tab still does.
    h.state_mut().set_workspace(Workspace::Devices);
    h.state_mut().show_project_tab(ListsView::Checks);
    assert_eq!(h.state().shell.state.tab(), Tab::Checks);
    h.state_mut().set_workspace(Workspace::Devices);
    h.state_mut().open_revisions_tab();
    assert_eq!(h.state().shell.state.tab(), Tab::Revisions);
}

#[test]
fn the_pages_are_grouped_by_nothing_by_folder_or_by_type_and_a_group_folds() {
    let tmp = tempfile::Builder::new().prefix("ecad-publish-groups-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    for (name, range) in [("Site", 0..2), ("Workshop", 2..4)] {
        let folder = run_undrawn(&mut h, "newfolder", json!({"name": name}))["folder"].as_str().unwrap().to_string();
        let pages: Vec<String> = doc(&mut h).page_order()[..].iter().rev().skip(range.start).take(range.len()).map(|p| p.hex()).collect();
        run_undrawn(&mut h, "movepage", json!({"pages": pages, "folder": folder}));
    }
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(8);
    let d = doc(&mut h);
    let order = d.page_order().to_vec();
    // The heading each page belongs under.
    let under = |by: GroupBy| -> BTreeMap<GroupKey, Vec<PageId>> {
        let mut m: BTreeMap<GroupKey, Vec<PageId>> = BTreeMap::new();
        for p in &order {
            let key = match by {
                GroupBy::None => GroupKey::All,
                GroupBy::Folder => GroupKey::Folder(ecad_model::document::book::folder_of(&d, *p)),
                GroupBy::Type => GroupKey::Type(ecad_electrical::styles::page::type_of(&d, *p)),
            };
            m.entry(key).or_default().push(*p);
        }
        m
    };
    assert_eq!(h.state().shell.state.publish_group, GroupBy::Folder);
    let sheets = h.state().dialogs.print_book.as_ref().unwrap().sheets;
    for (by, word) in [(GroupBy::Folder, "folder"), (GroupBy::Type, "type")] {
        press(&mut h, &format!("{}.{word}", publish::GROUP));
        let groups = under(by);
        assert!(groups.len() > 1, "{by:?}: the demo has several");
        // Folded, a group's pages are out of view, and print all the same.
        for (key, pages) in &groups {
            for _ in 0..30 {
                if has_key(&h, &key.id()) {
                    break;
                }
                let at = h.state().shell.slots.unwrap().main.center();
                h.hover_at(at);
                let (unit, delta, phase) = (eframe::egui::MouseWheelUnit::Point, eframe::egui::vec2(0.0, -200.0), eframe::egui::TouchPhase::Move);
                h.event(eframe::egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase,
                    source: eframe::egui::MouseWheelSource::Unknown,
                    modifiers: Default::default(),
                });
                h.run_steps(4);
            }
            press(&mut h, &key.id());
            assert!(pages.iter().all(|p| !has_key(&h, &tile(*p))), "{key:?}");
        }
        assert!(order.iter().all(|p| !has_key(&h, &tile(*p))), "{by:?}: every group is folded");
        let d = h.state().dialogs.print_book.as_ref().unwrap();
        assert_eq!((d.sheets, d.scope), (sheets, ecad_app::reports::panel::ScopeKind::All));
        save_both(&mut h, &deltas, &format!("publish-{word}-folded"));
        let first = groups.iter().find(|(_, p)| p.contains(&order[0])).unwrap().0.id();
        press(&mut h, &first);
        assert!(has_key(&h, &tile(order[0])), "{by:?}: opened again");
        save_both(&mut h, &deltas, &format!("publish-{word}"));
    }
    // By type, the ticked pages still print in book order.
    let last = under(GroupBy::Type).into_values().find(|p| p.contains(&order[0])).unwrap();
    press(&mut h, &format!("{}.include", tile(last[0])));
    let list = h.state().dialogs.print_book.as_ref().unwrap().pages.clone();
    let numbers: Vec<&str> = list.split(", ").collect();
    let at = |n: &str| {
        h.state().panel.rows().iter().position(|r| r.number == n || h.state().panel.report_sheets(r.id).is_some_and(|s| s.iter().any(|x| x == n)))
    };
    let places: Vec<_> = numbers.iter().map(|n| at(n)).collect();
    assert!(places.is_sorted() && places.iter().all(Option::is_some), "{numbers:?}");

    press(&mut h, &format!("{}.none", publish::GROUP));
    assert!(!has_key(&h, publish::GROUP_HEAD) && has_key(&h, &tile(order[0])), "one run of pages, under no heading");
    save_both(&mut h, &deltas, "publish-none");
    let kept = ShellState::from_stored(Some(&h.state().shell.state.to_stored())).0;
    assert_eq!(kept.publish_group, GroupBy::None, "kept on this computer");
}

/// The word before the box of the page range stands as far from it as **Group** does from its choices.
#[test]
fn the_word_before_the_page_range_is_clear_of_its_box() {
    use egui_kittest::kittest::Queryable;
    let tmp = tempfile::Builder::new().prefix("ecad-publish-range-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(6);
    for theme in ecad_widgets::Theme::all() {
        h.state_mut().theme_command(&format!("ui.theme {}", theme.word()));
        h.run_steps(4);
        crate::common::save_shot(&h, &deltas, &format!("publish-range-{}.png", theme.word()));
    }
    let before = |words: &str, thing: eframe::egui::Rect| {
        let on_its_left = |r: &eframe::egui::Rect| r.right() <= thing.left() + 1.0 && r.y_range().contains(thing.center().y);
        let nearest = h.query_all_by_label(words).map(|n| n.rect()).filter(on_its_left).map(|r| thing.left() - r.right());
        nearest.min_by(f32::total_cmp).unwrap_or_else(|| panic!("{words} is on the left"))
    };
    // The box begins the padding of a field before the text in it.
    let range = before("Pages", h.get_by_label("Page range").rect()) - ecad_widgets::tokens::space::M;
    let group = before("Group", get_by_key(&h, &format!("{}.none", publish::GROUP)).rect()) - ecad_widgets::tokens::space::XXS;
    assert!(range >= group - 0.5, "{range} px before the range, {group} px before the groups");
}
