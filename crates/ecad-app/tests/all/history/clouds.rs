//! Clouds round what changed on the demo project: drawn from the ribbon and from Compare, undone in one step.

use super::compare::{H, issued, moved};
use crate::canvas::mouse::{Deltas, doc, ok, shot};
use ecad_app::shell::compare::CLOUD;
use ecad_electrical::releases::clouds::clouds_on;
use ecad_model::PageId;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn clouds(h: &mut H, page: PageId) -> usize {
    clouds_on(&doc(h), page).count()
}

#[test]
fn clouds_are_drawn_from_the_ribbon_and_from_compare_and_undone_in_one_step() {
    let (_tmp, mut h, page, symbols) = issued("clouds", None);
    moved(&mut h, symbols[0].1);
    h.state_mut().open_revisions_tab();
    h.run_steps(4);
    h.get_by_label(CLOUD).click();
    h.run_steps(4);
    assert_eq!(clouds(&mut h, page), 1);
    ok(&mut h, "u");
    assert_eq!(clouds(&mut h, page), 0);
    h.state_mut().open_compare();
    h.run_steps(4);
    let listed = h.state().shell.compare.rows().len();
    h.get_by_label(CLOUD).click();
    h.run_steps(60);
    assert_eq!(clouds(&mut h, page), 1);
    assert_eq!(h.state().shell.compare.rows().len(), listed, "a cloud is no change");
    // Between two issued revisions there is nothing to draw on.
    h.state_mut().compare(Some("1".into()), Some("1".into()));
    h.run_steps(4);
    assert!(h.query_by_label(CLOUD).is_none());
}

/// A page with clouds, into `ECAD_TESTER_SHOTS`.
#[test]
fn picture_of_a_page_with_clouds() {
    let Some(out) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas = Deltas::default();
    let (_tmp, mut h, page, symbols) = issued("clouds-shots", Some(deltas.clone()));
    h.set_size(egui::vec2(1600.0, 1000.0));
    moved(&mut h, symbols[0].1);
    h.state_mut().goto_symbols(&[symbols[1].1]).unwrap();
    ok(&mut h, "erase");
    ok(&mut h, &format!("setprop {}", json!({"device": symbols[2].0.hex(), "key": "description", "value": "Pump running"})));
    ok(&mut h, "cloudchanges {}");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep2-clouds.png"));
    h.state_mut().open_compare();
    h.run_steps(6);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep2-clouds-compare.png"));
    // A wire removed, one renumbered and a device changed.
    let (_tmp, mut h, page, symbols) = issued("clouds-wires", Some(deltas.clone()));
    h.set_size(egui::vec2(1600.0, 1000.0));
    let d = doc(&mut h);
    let labels = ecad_engine::wires::draw::labels_on_page(&d, page);
    // The longest line goes, and the first wire gets another number.
    let long = |l: &ecad_electrical::wires::labels::WireLabel| match d.representations()[&l.rep].subject {
        ecad_model::Subject::Route(r) => d.routes()[&r].points.windows(2).map(|p| (p[1].x - p[0].x).abs()).sum::<f64>(),
        _ => 0.0,
    };
    let longest = labels.iter().max_by(|a, b| long(a).total_cmp(&long(b))).unwrap();
    let renumbered = labels.iter().find(|l| l.conductor != longest.conductor).unwrap().conductor;
    h.state_mut().goto_symbols(&[longest.rep]).unwrap();
    ok(&mut h, "erase");
    ok(&mut h, &format!("wirenumber {}", json!({"wire": renumbered.hex(), "value": "77"})));
    ok(&mut h, &format!("setprop {}", json!({"device": symbols[2].0.hex(), "key": "description", "value": "Pump running"})));
    ok(&mut h, "cloudchanges {}");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep2-clouds-wires.png"));
}
