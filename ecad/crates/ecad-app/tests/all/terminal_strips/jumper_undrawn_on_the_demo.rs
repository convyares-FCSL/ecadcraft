//! A jumper bar is strip data: it names positions and levels whether or not a page draws them, as a strip's plan
//! links terminals inside it. Two bars that meet in a level no page draws join through it.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_model::ConnectionPointId;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn opened(path: &str) -> H {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    h
}

fn point(r: &Value) -> ConnectionPointId {
    serde_json::from_value(r["connection_points"][0]["connection_point"].clone()).unwrap()
}

fn joined(h: &mut H, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let d = doc(h);
    let c = d.connectivity();
    c.net_of_connection_point(a).is_some() && c.net_of_connection_point(a) == c.net_of_connection_point(b)
}

#[test]
fn jumper_bars_meeting_in_a_level_no_page_draws_join_through_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-jumper-undrawn-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    ok(&mut h, r#"newpage {"title":"Undrawn level"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    // A three-level strip: position 1 drawn on level 1, position 2 on level 2; 2.1 is drawn nowhere.
    let r = h.state_mut().cad.run("terminalblocks", json!({"from": [90, 150], "to": [110, 150], "type": "x3", "level": "1"})).unwrap();
    let strip = r["strip"].clone();
    let a = point(&r);
    let p = json!({"from": [110, 150], "to": [130, 150], "strip": strip, "type": "x3", "level": "2", "position": "2"});
    let b = point(&h.state_mut().cad.run("terminalblocks", p).unwrap());
    // 1.1 to 2.1 on level 1, then 2.1 to 2.2: two bars that meet in the undrawn 2.1.
    let run = h.state_mut().cad.run("jumper", json!({"strip": strip, "positions": "1-2"})).unwrap();
    h.state_mut().cad.run("jumper", json!({"strip": strip, "positions": "2.1-2.2"})).unwrap();
    h.run_steps(2);
    assert!(joined(&mut h, a, b), "1.1 and 2.2 are one net through the undrawn 2.1");
    // Taking the first bar away parts them again.
    h.state_mut().cad.run("jumper", json!({"jumper_bar": {"strip": strip, "n": run["jumper_bar"]}, "delete": true})).unwrap();
    h.run_steps(2);
    assert!(!joined(&mut h, a, b), "without the level-1 bar, 2.2 is not joined to 1.1");
    h.state_mut().cad.run("jumper", json!({"strip": strip, "positions": "1-2"})).unwrap();
    // The joined nets hold after a save and reopen.
    h.state_mut().save_as(&path).unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    drop(h);
    let mut h = opened(&path);
    assert!(joined(&mut h, a, b), "after a reopen, 1.1 and 2.2 are still one net");
}
