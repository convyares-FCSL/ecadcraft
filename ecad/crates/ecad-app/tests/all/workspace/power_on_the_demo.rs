//! Calculations on the demo project, as the hand test saw it: Heat with no enclosure sums to 0 W (never `-0 W`), and
//! a source's Feeds name each load by its device tag, with no empty part in its summary.

use ecad_app::shell::ListsView;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::Deltas;
use crate::pages::project_workspace::{harness, project, show};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The painted text right of `left`.
fn painted_right_of(h: &H, left: f32) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.pos.x >= left => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// Click the ribbon's Power or Heat tab, which chooses the view.
fn tab(h: &mut H, label: &str) {
    let at = h.query_all_by_label(label).find(|n| n.accesskit_node().role() == egui::accesskit::Role::Tab).unwrap().rect().center();
    crate::common::click(h, at);
    h.run_steps(4);
}

#[test]
fn heat_with_no_enclosure_sums_to_zero_watts() {
    let mut h = harness(Deltas::default());
    let dir = std::env::temp_dir().join(format!("ecad-power-zero-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    project(&mut h, &dir);
    // The demo's one enclosure goes, so Heat has none.
    crate::pages::project_panel::ok(&mut h, r#"deleteenclosure {"location":"+CP1"}"#);
    show(&mut h, ListsView::Power);
    tab(&mut h, "Heat");
    let p = &h.state().dialogs.reports.as_ref().unwrap().power;
    assert_eq!(p.mode, 1, "Heat shown");
    assert!(p.cards.is_empty(), "the demo has no enclosure");
    let counts: Vec<String> = p.counts().into_iter().map(|(t, _)| t).collect();
    assert!(counts.iter().any(|c| c == "0 W"), "{counts:?}");
    assert!(!counts.iter().any(|c| c.starts_with('-')), "{counts:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn feeds_name_each_load_by_its_tag() {
    let mut h = harness(Deltas::default());
    let dir = std::env::temp_dir().join(format!("ecad-power-feeds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The Book open on the left and the Devices tab's list never built, as in the hand test (the list is kept only
    // while the Devices tab shows).
    h.state_mut().set_left_tab(ecad_app::shell::state::LeftTab::Pages);
    project(&mut h, &dir);
    h.state_mut().panel.devices = ecad_app::devices::panel::DevicesPanel::default();
    show(&mut h, ListsView::Power);
    let d = crate::pages::project_panel::doc(&mut h);
    // Every source that feeds a load: each load's tag is in its Feeds, and the Load summary has no empty part.
    let fed: Vec<(usize, Vec<String>)> = {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        p.current
            .lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let b = p.budget.sources.get(&l.key)?;
                let tags: Vec<String> = b.loads.iter().filter_map(|x| ecad_electrical::devices::tags::tag_shown_of(&d, x.device)).collect();
                (!tags.is_empty()).then_some((i, tags))
            })
            .collect()
    };
    assert!(!fed.is_empty(), "the demo has a source that feeds a tagged load");
    for (k, tags) in fed {
        h.state_mut().dialogs.reports.as_mut().unwrap().power.table.selection.set([k]);
        h.run_steps(4);
        // The right panel: right of the Load section's Feeds (the ribbon has a Feeds switch too, further left).
        let panel = h.query_all_by_label("Feeds").map(|n| n.rect().left()).fold(f32::MIN, f32::max);
        let shown = painted_right_of(&h, panel - 4.0);
        for t in &tags {
            assert!(shown.contains(t), "{t} in Feeds: {shown:?}");
        }
        assert!(!shown.iter().any(|s| s.contains("\u{b7}  \u{b7}")), "an empty part in a summary: {shown:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
