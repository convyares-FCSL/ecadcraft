//! Rows ignored and checks turned off (docs/user/checks.md, "Ignoring a row" and "Turning a check off"), on the demo:
//! what leaves the counts and the release, what brings an ignored row back, and what does not.

use ecad_electrical::checks::Kind;
use eframe::egui::{Key, Modifiers};
use serde_json::{Value, json};

use super::miswired::Drawn;
use crate::common::ById;
use crate::pages::project_panel::{click, doc};
use crate::shell::on_the_demo::H;

/// What `checks` answers for `kind`: the open rows, the ignored ones and the checks that are off.
fn answer(d: &mut Drawn, kind: Kind) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let v = d.run("checks", json!({"kinds": [kind.name()], "limit": 2000}));
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    (list("checks"), list("ignored"), list("off"))
}

/// How many rows of `kind` are open and how many ignored.
fn counts(d: &mut Drawn, kind: Kind) -> (usize, usize) {
    let (open, ignored, _) = answer(d, kind);
    d.rows(kind);
    (open.len(), ignored.len())
}

/// Ignore the one row of `kind` that says `word`.
fn ignore(d: &mut Drawn, kind: Kind, word: &str, reason: &str) {
    let (open, ..) = answer(d, kind);
    let mine: Vec<&Value> = open.iter().filter(|r| r["which"].as_str().is_some_and(|w| w.contains(word))).collect();
    assert_eq!(mine.len(), 1, "{word}: {open:?}");
    d.run("ignorecheck", json!({"finding": mine[0]["finding"], "reason": reason}));
}

/// A coil with both sides on one net: one error.
fn shorted(d: &mut Drawn) -> Value {
    let v = d.place("coil", "K91", [150.0, 200.0]);
    d.wire(&[[150.0, 205.0], [160.0, 205.0], [160.0, 195.0], [150.0, 195.0]]);
    v
}

#[test]
fn an_ignored_row_leaves_the_counts_and_the_release_until_it_is_put_back() {
    let mut d = Drawn::new("ignore");
    shorted(&mut d);
    let errors = |d: &mut Drawn| {
        let r = d.run("prerelease", json!({}));
        (r["errors"].as_u64().unwrap(), r["ignored"].as_u64().unwrap_or(0))
    };
    let (before, _) = errors(&mut d);
    let badge = d.h.state().panel.checks.counts();
    ignore(&mut d, Kind::LoadShorted, "-K91", "Drawn so on purpose");
    assert_eq!(errors(&mut d), (before - 1, 1));
    assert_eq!(d.h.state().panel.checks.counts().0, badge.0 - 1);
    let (open, ignored, _) = answer(&mut d, Kind::LoadShorted);
    assert!(open.is_empty());
    assert_eq!(ignored[0]["reason"], "Drawn so on purpose");
    d.run("u", json!({}));
    assert_eq!(counts(&mut d, Kind::LoadShorted), (1, 0), "Undo");
    d.run("redo", json!({}));
    assert_eq!(counts(&mut d, Kind::LoadShorted), (0, 1), "Redo");
    d.run("ignorecheck", json!({"finding": ignored[0]["finding"], "back": true}));
    assert_eq!(counts(&mut d, Kind::LoadShorted), (1, 0));
    assert_eq!(errors(&mut d), (before, 0));
    d.run("u", json!({}));
    assert_eq!(counts(&mut d, Kind::LoadShorted), (0, 1), "putting back is undone too");
}

/// The Release button counts what the Checks screen counts, a PLC slot's and an arrow's rows too, with nothing off or ignored.
#[test]
fn the_release_button_counts_every_row_the_checks_screen_does() {
    let mut d = Drawn::new("release-counts");
    let both = |d: &mut Drawn| {
        d.h.run_steps(3);
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        let (e, w, _) = p.configure(&mut t.cad.session, |p| p.checks().counts()).unwrap();
        ((e, w), t.panel.checks.counts())
    };
    let (kept, shown) = both(&mut d);
    assert_eq!(kept, shown, "the demo");
    d.place("plcdi", "A91", [150.0, 180.0]);
    d.run("plcchannel", json!({"slot": "-A91", "channel": 3, "address": "I0.0"}));
    d.run("place", json!({"symbol": "continuation", "at": [250.0, 100.0], "name": "NOPE"}));
    d.wire(&[[250.0, 100.0], [280.0, 100.0]]);
    let (now, shown) = both(&mut d);
    assert_eq!(now, shown);
    assert!(now.1 >= kept.1 + 2, "the address and the arrow: {kept:?} {now:?}");
}

#[test]
fn a_new_tag_place_page_or_location_leaves_a_row_ignored() {
    let mut d = Drawn::new("ignore-renamed");
    let k = shorted(&mut d);
    ignore(&mut d, Kind::LoadShorted, "-K91", "");
    d.run("setprop", json!({"device": k["device"], "key": "tag", "value": "-K77"}));
    d.run("setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    d.run("designationedit", json!({"aspect": "location", "code": "+CP1", "to": "+CAB7"}));
    let page = d.h.state().panel.active.unwrap().hex();
    d.run("pageprops", json!({"page": page, "number": "77"}));
    let handles = symbols(&mut d, &k["device"]);
    d.run("move", json!({"handles": handles, "delta": [0, 20]}));
    let (_, ignored, _) = answer(&mut d, Kind::LoadShorted);
    assert_eq!(ignored.len(), 1);
    assert!(ignored[0]["which"].as_str().unwrap().contains("K77"), "the row reads the new tag: {ignored:?}");
    assert_eq!(counts(&mut d, Kind::LoadShorted), (0, 1));
}

/// The canvas handles of a device's symbols on the page being drawn on.
fn symbols(d: &mut Drawn, device: &Value) -> Vec<String> {
    let id: ecad_model::DeviceId = serde_json::from_value(device.clone()).unwrap();
    let page = d.h.state().panel.active.unwrap();
    let t = d.h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let (doc, map) = (p.ledger.document(), &p.pages[&page].map);
        let shown = doc.representations_of(ecad_model::Subject::Device(id)).filter(|(_, r)| r.page == page);
        shown.flat_map(|(_, r)| r.items.iter().filter_map(|i| map.item(*i)).map(|h| h.hex()).collect::<Vec<_>>()).collect()
    })
    .unwrap()
}

#[test]
fn a_third_potential_brings_the_row_back_and_taking_it_away_ignores_it_again() {
    let mut d = Drawn::new("ignore-third");
    for (i, p) in ["L1", "L2", "L3"].iter().enumerate() {
        let x = 100.0 + 30.0 * i as f64;
        d.place("lamp", &format!("H7{i}1"), [x, 260.0]);
        d.place("lamp", &format!("H7{i}2"), [x, 200.0]);
        d.live(&[[x, 255.0], [x, 205.0]], p);
    }
    let x = d.run("terminalblocks", json!({"from": [95, 230], "to": [165, 230]}))["strip"].clone();
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    ignore(&mut d, Kind::JoinsPotentials, "(L1)", "One phase at a time");
    let open = counts(&mut d, Kind::JoinsPotentials).0;
    d.run("jumperbar", json!({"strip": x, "positions": "2-3"}));
    let (after, ignored, _) = answer(&mut d, Kind::JoinsPotentials);
    assert_eq!((after.len(), ignored.len()), (open + 1, 0), "{after:?}");
    assert!(after.iter().any(|r| r["which"].as_str().unwrap().contains("(L3)")), "{after:?}");
    d.run("u", json!({}));
    assert_eq!(counts(&mut d, Kind::JoinsPotentials), (open, 1), "what was ignored, again");
}

#[test]
fn deleting_the_device_takes_the_ignore_with_it_and_one_undo_brings_both_back() {
    let mut d = Drawn::new("ignore-deleted");
    let k = shorted(&mut d);
    ignore(&mut d, Kind::LoadShorted, "-K91", "");
    let held = doc(&mut d.h).ignored().clone();
    assert_eq!(held.len(), 1);
    d.run("devicedelete", json!({"device": k["device"]}));
    assert!(doc(&mut d.h).ignored().is_empty());
    d.run("u", json!({}));
    assert_eq!(*doc(&mut d.h).ignored(), held);
    assert_eq!(counts(&mut d, Kind::LoadShorted), (0, 1));
}

/// Two rows are never one finding: ignoring one would take the other with it.
#[test]
fn every_row_of_the_demo_is_a_finding_of_its_own() {
    let mut d = Drawn::new("ignore-each");
    let rows = ecad_engine::checks::all(&doc(&mut d.h), 0.01);
    assert!(rows.len() > 20);
    let mut seen = std::collections::BTreeMap::new();
    for r in &rows {
        if let Some(other) = seen.insert(r.finding(), r.which()) {
            panic!("{:?}: {other} and {}", r.kind, r.which());
        }
    }
}

#[test]
fn a_check_turned_off_makes_no_row_and_the_ignore_stays_for_when_it_is_on() {
    let mut d = Drawn::new("check-off");
    shorted(&mut d);
    ignore(&mut d, Kind::LoadShorted, "-K91", "");
    d.run("checkrule", json!({"check": "load-shorted", "on": "no"}));
    let (open, ignored, off) = answer(&mut d, Kind::LoadShorted);
    assert_eq!((open.len(), ignored.len(), off), (0, 0, vec![json!("load-shorted")]));
    let r = d.run("prerelease", json!({}));
    assert_eq!(r["checks_off"], json!(["load-shorted"]));
    d.run("checkrule", json!({"check": "load-shorted", "on": "yes"}));
    assert_eq!(counts(&mut d, Kind::LoadShorted), (0, 1));
}

/// The key ignores the picked row with the reason typed, and puts it back from the Ignored rows.
#[test]
fn a_row_is_ignored_and_put_back_by_keyboard() {
    use ecad_app::checks::{list, panel};
    use egui_kittest::kittest::Queryable;
    let mut d = Drawn::new("ignore-keys");
    shorted(&mut d);
    let h = &mut d.h;
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(4);
    h.state_mut().panel.checks.table.query = "-K91".into();
    h.run_steps(3);
    let shown = h.state().panel.checks.table.view.item_count();
    let id = h.state().panel.checks.table.id();
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    // Picking a row shows its page; the list is what the key acts on.
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(3);
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::I);
    h.run_steps(3);
    let field = h.get_by_id(panel::REASON);
    assert!(field.is_focused(), "the reason is typed at once");
    field.type_text("As built");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let held: Vec<Option<String>> = doc(h).ignored().values().map(|i| i.reason.as_ref().map(ToString::to_string)).collect();
    assert_eq!(held, [Some("As built".to_string())]);
    assert!(h.query_by_id(panel::REASON).is_none());
    // Under the Ignored chip, with its reason; the same key puts it back.
    let view = &h.state().panel.checks.table.view;
    assert_eq!(view.item_count(), shown - 1, "gone from the open rows");
    assert_eq!(view.chip_count(list::IGNORED_CHIP), 1);
    h.get_by_label("Ignored 1").click();
    h.run_steps(3);
    assert_eq!(h.state().panel.checks.table.view.item_count(), 1);
    h.state_mut().panel.checks.table.query = "As built".into();
    h.run_steps(3);
    assert_eq!(h.state().panel.checks.table.view.item_count(), 1, "the reason is in the row");
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(1);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(2);
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::I);
    h.run_steps(4);
    assert!(doc(h).ignored().is_empty(), "put back");
}

/// The buttons do the same; Esc leaves the row as it was.
#[test]
fn a_row_is_ignored_and_put_back_by_button() {
    use ecad_app::checks::panel;
    use egui_kittest::kittest::Queryable;
    let mut d = Drawn::new("ignore-buttons");
    shorted(&mut d);
    let h = &mut d.h;
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.state_mut().panel.checks.table.query = "-K91".into();
    h.run_steps(4);
    let ignore = |h: &H| h.query_all_by_label(panel::IGNORE).next().expect("the row's button").click();
    ignore(h);
    h.run_steps(3);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_id(panel::REASON).is_none() && doc(h).ignored().is_empty());
    ignore(h);
    h.run_steps(3);
    click(h, panel::IGNORE_IT);
    assert_eq!(doc(h).ignored().len(), 1, "no reason is needed");
    h.get_by_label("Ignored 1").click();
    h.run_steps(3);
    h.get_by_label(panel::PUT_BACK).click();
    h.run_steps(4);
    assert!(doc(h).ignored().is_empty());
}

/// The Release dialog says what its check leaves out, and nothing when it leaves out nothing.
#[test]
fn the_release_dialog_says_what_is_left_out() {
    use egui_kittest::kittest::NodeT;
    let mut d = Drawn::new("ignore-dialog");
    shorted(&mut d);
    let drawn = |d: &Drawn| d.h.query_by_id("ecad.release.left_out").and_then(|n| n.accesskit_node().value().or_else(|| n.accesskit_node().label()));
    // The dialog floats over the Release workspace.
    d.h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    d.h.state_mut().open_release(None);
    until(&mut d, |d| d.h.state().dialogs.release.as_ref().is_some_and(|r| r.view.is_some()));
    assert_eq!(drawn(&d), None);
    ignore(&mut d, Kind::LoadShorted, "-K91", "");
    d.run("checkrule", json!({"check": "open-end", "on": "no"}));
    // The dialog left open follows.
    until(&mut d, |d| drawn(d).is_some_and(|w| w.contains("1 row ignored") && w.contains("1 check off") && w.contains("Open end")));
}

/// Frames until `done`: the dialog's view is built in the background.
fn until(d: &mut Drawn, done: impl Fn(&Drawn) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        d.h.run_steps(2);
        if done(d) {
            return;
        }
        assert!(std::time::Instant::now() < end, "the dialog never said so");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
