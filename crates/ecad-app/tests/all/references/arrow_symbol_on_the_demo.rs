//! docs/user/references.md, "The arrow's symbol": the arrow chosen on Add Reference's card and in Properties, and its symbol seen
//! in the Library with the tool as it was afterwards. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::library::browser::{RETURN, Tile};
use ecad_app::shell::Workspace;
use ecad_app::shell::reference_card::{DESCRIPTION, DIRECTION, SYMBOL, WHAT};
use ecad_electrical::continuations;
use ecad_electrical::symbols::StarterKey;
use ecad_model::{AidId, AidKind, PageId, Subject};
use eframe::egui::{Event, Key, vec2};
use serde_json::json;

use crate::canvas::mouse::{Deltas, shot};
use crate::common::{ById, press};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// A new page with four loose wires to the right from a coil each, and four to the left opposite them.
fn page(h: &mut H) -> PageId {
    let cad = &mut h.state_mut().cad;
    cad.session.cancel();
    let v = cad.run("newpage", json!({"type": "schematic", "title": "Arrows"})).unwrap();
    let id = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(id).unwrap();
    h.run_steps(8);
    for y in WIRES {
        let cad = &mut h.state_mut().cad;
        cad.run("place", json!({"symbol": "coil", "at": [130, y - 5.0]})).unwrap();
        cad.run("wire", json!({"points": [[130, y], [170, y]], "potential": "24V"})).unwrap();
        cad.run("place", json!({"symbol": "coil", "at": [280, y - 5.0]})).unwrap();
        cad.run("wire", json!({"points": [[280, y], [240, y]], "potential": "24V"})).unwrap();
    }
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [80, 50], "p2": [310, 190]})).unwrap();
    h.run_steps(20);
    id
}

const WIRES: [f64; 4] = [130.0, 110.0, 90.0, 70.0];

fn click(h: &mut H, x: f64, y: f64) {
    let at = ecad_canvas::geom::Vec2::new(x, y);
    h.state_mut().cad.session.cursor = at;
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(at)).unwrap();
    h.run_steps(6);
}

fn take(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(6);
}

fn symbol(h: &mut H, key: &str) {
    take(h, &format!("{SYMBOL}.{key}"));
}

fn typed(h: &mut H, id: &str, text: &str) {
    take(h, id);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// What the arrows of `page` are drawn with, from the top wire down.
fn drawn(h: &mut H, page: PageId) -> Vec<(AidId, String)> {
    let d = doc(h);
    let arrows = d.aids().iter().filter(|(_, a)| a.kind() == AidKind::Continuation);
    let mut at: Vec<_> = arrows
        .flat_map(|(a, _)| d.representations_of(Subject::Aid(*a)))
        .filter(|(_, r)| r.page == page)
        .filter_map(|(r, _)| continuations::arrow(&d, r))
        .collect();
    at.sort_by(|a, b| b.foot.y.total_cmp(&a.foot.y));
    at.iter().map(|a| (a.aid, continuations::symbol_of(&d, a.aid).unwrap())).collect()
}

fn keys(h: &mut H, page: PageId) -> Vec<String> {
    drawn(h, page).into_iter().map(|(_, k)| k).collect()
}

#[test]
fn the_arrow_chosen_on_the_card_holds_until_another_is_and_starts_as_the_projects() {
    let (_t, mut h, _) = demo("arrow-symbol");
    h.state_mut().cad.run("setdefault", json!({"key": "continuation.symbol", "value": "continuation_filled"})).unwrap();
    let page = page(&mut h);
    press(&mut h, "Add Reference");
    click(&mut h, 165.0, WIRES[0]);
    symbol(&mut h, "continuation_hexagon");
    click(&mut h, 165.0, WIRES[1]);
    h.state_mut().cad.session.cancel();
    h.run_steps(4);
    press(&mut h, "Add Reference");
    click(&mut h, 165.0, WIRES[2]);
    assert_eq!(keys(&mut h, page), ["continuation_filled", "continuation_hexagon", "continuation_hexagon"]);

    // In Properties the same pictures change the one that is there.
    h.state_mut().cad.session.cancel();
    let (aid, _) = drawn(&mut h, page)[1];
    let rep = doc(&mut h).representations_of(Subject::Aid(aid)).map(|(id, _)| id).next().unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
    take(&mut h, "ecad.props.continuation.symbol.continuation_open");
    assert_eq!(keys(&mut h, page), ["continuation_filled", "continuation_open", "continuation_hexagon"]);
}

#[test]
fn the_arrows_symbol_is_seen_in_the_library_and_the_tool_goes_on_as_it_was() {
    let (_t, mut h, _) = demo("arrow-library");
    let page = page(&mut h);
    press(&mut h, "Add Reference");
    take(&mut h, &format!("{WHAT}.join two ends"));
    symbol(&mut h, "continuation_filled");
    typed(&mut h, DESCRIPTION, "TO PSU");
    click(&mut h, 165.0, WIRES[0]);
    take(&mut h, &format!("{SYMBOL}.library"));
    let app = h.state();
    assert_eq!(app.shell_state().workspace, Workspace::Library);
    assert_eq!(app.library.browser.selected, Some(Tile::Builtin(StarterKey::ContinuationFilled)));

    // A symbol of one's own made there is on the card afterwards.
    let own = json!({
        "name": "Our arrow", "key": "ourarrow", "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -10]}],
        "points": [{"key": "1", "at": [0, 0]}, {"key": "2", "at": [0, -10]}], "slots": [], "defaults": {"family": "references"},
    });
    h.state_mut().cad.run("symbolnew", own).unwrap();
    h.run_steps(4);
    take(&mut h, RETURN);
    assert_eq!(h.state().shell_state().workspace, Workspace::Draw);
    assert!(h.state().cad.session.running.is_some(), "the tool goes on");
    assert!(keys(&mut h, page).is_empty(), "nothing was made meanwhile");
    symbol(&mut h, "ourarrow");
    click(&mut h, 165.0, WIRES[1]);
    let d = doc(&mut h);
    let made = drawn(&mut h, page);
    assert_eq!(made.iter().map(|(_, k)| k.as_str()).collect::<Vec<_>>(), ["ourarrow", "ourarrow"], "both ends, with the first one kept");
    assert_eq!(d.linked_arrow(made[0].0), Some(made[1].0));
    h.state_mut().cad.session.cancel();
    h.run_steps(4);

    // Left for another workspace, it does not start again.
    press(&mut h, "Add Reference");
    take(&mut h, &format!("{SYMBOL}.library"));
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(4);
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(4);
    assert!(h.state().cad.session.running.is_none());
}

/// The card, one end just placed, the way to the Library, and a printed page with the three shapes, for a person to look at
/// (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_arrows_symbols() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let picture = |h: &H, name: &str| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png"))));
        let page = page(&mut h);
        press(&mut h, "Add Reference");
        picture(&h, "1-card-one-end");
        typed(&mut h, DESCRIPTION, "TO PSU");
        click(&mut h, 165.0, WIRES[2]);
        picture(&h, "2-one-end-placed");
        for (key, y, words) in [("continuation_filled", WIRES[1], "TO PUMP 1"), ("continuation_hexagon", WIRES[0], "TO PUMP 2")] {
            symbol(&mut h, key);
            typed(&mut h, DESCRIPTION, words);
            click(&mut h, 165.0, y);
        }
        take(&mut h, &format!("{DIRECTION}.from"));
        typed(&mut h, DESCRIPTION, "FROM PLC");
        click(&mut h, 165.0, WIRES[3]);
        take(&mut h, &format!("{SYMBOL}.library"));
        picture(&h, "3-in-the-library");
        take(&mut h, RETURN);
        h.state_mut().cad.session.cancel();
        // Each has its other end, on the same page; one waits.
        for ((aid, key), y) in drawn(&mut h, page).into_iter().take(3).zip(WIRES) {
            let rep = doc(&mut h).representations_of(Subject::Aid(aid)).map(|(id, _)| id).next().unwrap();
            let other = json!({"direction": "from", "at": [240, y], "link": rep.hex(), "symbol": key, "description": "FROM PUMP CONTROL"});
            h.state_mut().cad.run("addreference", other).unwrap();
        }
        let (aid, _) = drawn(&mut h, page)[0];
        let rep = doc(&mut h).representations_of(Subject::Aid(aid)).map(|(id, _)| id).next().unwrap();
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [80, 50], "p2": [310, 190]})).unwrap();
        h.run_steps(20);
        picture(&h, "4-properties");
        h.state_mut().cad.session.set_selection(Vec::new());
        h.run_steps(200);
        picture(&h, "4b-page");
        let number = ecad_electrical::references::cables::page_number_words(&doc(&mut h), page).replace("page ", "");
        for colour in ["colour", "mono"] {
            let path = out.join(format!("5-printed-{colour}.pdf"));
            h.state_mut().cad.run("printbook", json!({"path": path, "scope": {"pages": number}, "colour": colour})).unwrap();
        }
    }
}
