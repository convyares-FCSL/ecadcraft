//! Compare on the demo project: opened from the ribbon and from History, listed in words, marked on the page, a row
//! going to its place, and read again after an edit.

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::checks::ui::demo_file;
use ecad_app::shell::app::App;
use ecad_app::shell::compare::{CLOSE, FROM, TO};
use ecad_electrical::releases::compare::Kind;
use ecad_model::{DeviceId, Form, ItemKind, PageId, RepresentationId, Subject};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

pub(super) type H = Harness<'static, App>;

/// The demo with Rev 1 issued, on its first page with symbols, and two of that page's devices.
pub(super) fn issued(tag: &str, deltas: Option<Deltas>) -> (tempfile::TempDir, H, PageId, Vec<(DeviceId, RepresentationId)>) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-compare-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"revision {"description":"First issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    let d = doc(&mut h);
    let on = |p: PageId| -> Vec<(DeviceId, RepresentationId)> {
        d.representations()
            .iter()
            .filter(|(_, r)| r.page == p && r.form == Form::Symbol)
            .filter_map(|(id, r)| if let Subject::Device(x) = r.subject { Some((x, *id)) } else { None })
            .collect()
    };
    let page = *d.page_order().iter().find(|p| on(**p).len() > 3).expect("a page with symbols");
    let symbols = on(page);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    (tmp, h, page, symbols)
}

pub(super) fn moved(h: &mut H, symbol: RepresentationId) {
    h.state_mut().goto_symbols(&[symbol]).unwrap();
    let handles: Vec<String> = h.state_mut().cad.session.state().unwrap().selection.iter().map(|x| x.hex()).collect();
    h.state_mut().cad.run("move", json!({"handles": handles, "delta": [0.0, -5.0]})).unwrap();
    h.run_steps(3);
}

fn list(h: &H) -> Vec<(String, Kind, String)> {
    h.state().shell.compare.rows().iter().map(|r| (r.thing.english(), r.kind, r.field.clone())).collect()
}

#[test]
fn compare_lists_and_marks_a_change_goes_to_it_and_follows_the_next_edit() {
    let (_tmp, mut h, page, symbols) = issued("list", None);
    moved(&mut h, symbols[0].1);
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut h), symbols[0].0);
    h.state_mut().open_revisions_tab();
    h.run_steps(4);
    h.get_by_label("Compare").click();
    h.run_steps(6);
    assert_eq!(list(&h), [(tag, Kind::Moved, String::new())]);
    assert!(h.state().shell.compare.marks_on(page).is_some_and(|m| m.len() == 1));
    // The row goes to its place from another page.
    let other = *doc(&mut h).page_order().iter().find(|p| **p != page).unwrap();
    h.state_mut().show_page(other).unwrap();
    h.run_steps(3);
    h.state_mut().compare_goto(0);
    h.run_steps(3);
    assert_eq!(h.state().panel.active, Some(page));
    // The next edit is listed too, read once it has settled; an idle frame reads nothing.
    moved(&mut h, symbols[1].1);
    h.run_steps(60);
    assert_eq!(list(&h).len(), 2, "{:?}", list(&h));
    let reads = h.state().shell.compare.reads;
    h.run_steps(60);
    assert_eq!(h.state().shell.compare.reads, reads);
    h.get_by_label(CLOSE).click();
    h.run_steps(3);
    assert!(!h.state().shell.state.compare && h.state().shell.compare.marks_on(page).is_none());
}

#[test]
fn two_issued_revisions_open_their_page_in_the_preview_with_its_marks() {
    let (_tmp, mut h, page, symbols) = issued("two", None);
    moved(&mut h, symbols[0].1);
    ok(&mut h, r#"revision {"description":"Second issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    moved(&mut h, symbols[1].1);
    h.state_mut().compare(Some("1".into()), Some("2".into()));
    h.run_steps(4);
    assert_eq!(list(&h).len(), 1, "{:?}", list(&h));
    assert!(h.state().shell.compare.marks_on(page).is_none(), "the drawing as it stands is not one of the two");
    for id in [FROM, TO] {
        assert!(h.query_all_by(|n| n.author_id() == Some(id)).next().is_some(), "{id}");
    }
    h.state_mut().compare_goto(0);
    h.run_steps(3);
    let p = h.state().dialogs.preview.as_ref().expect("the revision's page");
    assert_eq!((p.page, p.marks.len()), (page, 1));
    h.state_mut().close_compare();
    h.run_steps(2);
    assert!(h.state().dialogs.preview.is_none());
}

/// Pictures of the list and of a marked page, into `ECAD_TESTER_SHOTS`.
#[test]
fn pictures_of_the_list_and_the_marks() {
    let Some(out) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas = Deltas::default();
    let (_tmp, mut h, page, symbols) = issued("shots", Some(deltas.clone()));
    h.set_size(egui::vec2(1600.0, 1000.0));
    moved(&mut h, symbols[0].1);
    h.state_mut().goto_symbols(&[symbols[1].1]).unwrap();
    ok(&mut h, "erase");
    ok(&mut h, &format!("setprop {}", json!({"device": symbols[2].0.hex(), "key": "description", "value": "Pump running"})));
    let d = doc(&mut h);
    let ItemKind::Symbol(s) = &d.items()[&d.representations()[&symbols[0].1].items[0]].kind else { panic!("a symbol") };
    let at = s.placement.origin;
    h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [at.x + 40.0, at.y - 60.0]})).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().open_compare();
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep1-compare-list.png"));
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [at.x - 30.0, at.y - 80.0], "p2": [at.x + 90.0, at.y + 20.0]})).unwrap();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep1-compare-marks.png"));
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("rep1-compare-dark.png"));
}

/// A changed setting is what the workshop has to set again: the list names it, with what it was and what it is.
#[test]
fn a_changed_rating_says_which_it_is_what_it_was_and_what_it_is() {
    let (_tmp, mut h, _, _) = issued("ratings", None);
    for (device, key, value) in [("-Q11", "rating.current_range", "4–6.3 A"), ("-F11", "rating.trip_class", "20"), ("-G01", "rating.current", "10 A")]
    {
        ok(&mut h, &format!(r#"setprop {{"device":"{device}","key":"{key}","value":"{value}"}}"#));
    }
    let v = h.state_mut().cad.run("comparerevisions", json!({"from": "1"})).unwrap();
    let words = |c: &serde_json::Value| ["thing", "field", "was", "now"].map(|k| c[k].as_str().unwrap_or_default().to_string()).join(" | ");
    let said: Vec<String> = v["changes"].as_array().unwrap().iter().map(words).collect();
    let want = ["-Q11 | Current setting range | 2.5–4 A | 4–6.3 A", "-F11 | Trip class | class 10 | class 20", "-G01 | Output current | 5 A | 10 A"];
    assert_eq!(said.len(), want.len(), "{said:#?}");
    // A tag is shown with its place before it.
    assert!(want.iter().all(|w| said.iter().any(|s| s.ends_with(w))), "{said:#?}");
}
