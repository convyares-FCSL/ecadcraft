//! Neutral joined to earth (docs/user/checks/nets.md, "Neutral joined to earth"), drawn on a new page of the demo: a
//! warning wherever it is done, but at the one place marked as the project's neutral and earth bond.

use ecad_electrical::checks::Kind;
use ecad_model::ConnectionPointId;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::joined::strip;
use super::miswired::Drawn;
use crate::pages::project_panel::doc;

/// The point of terminal `label` of `strip`.
fn terminal(d: &mut Drawn, strip: &Value, label: &str) -> ConnectionPointId {
    let c: ecad_model::DeviceId = serde_json::from_value(strip.clone()).unwrap();
    doc(&mut d.h).connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(label)).unwrap().0
}

/// Two strips with N and PE, each with a bar across them, not on one net with each other.
fn two_bonds(d: &mut Drawn) -> (Value, Value) {
    let x = strip(d, &[Some("N"), Some("PE"), Some("N"), Some("PE")]);
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    d.run("jumperbar", json!({"strip": x, "positions": "3-4"}));
    (x.clone(), x)
}

#[test]
fn neutral_joined_to_earth_is_a_warning_but_at_the_place_marked_as_the_bond() {
    let mut d = Drawn::new("bond");
    assert_eq!(d.rows(Kind::NeutralEarth), Vec::<String>::new(), "the demo joins them nowhere");
    let notes = d.rows(Kind::MixedPotentials);
    let (x, _) = two_bonds(&mut d);
    let rows = d.rows(Kind::NeutralEarth);
    assert_eq!(rows.len(), 2, "each bar: {rows:?}");
    assert!(rows.iter().all(|r| r.contains("a jumper bar joins") && r.contains("(N)") && r.contains("(PE)")), "{rows:?}");
    assert_eq!(d.rows(Kind::MixedPotentials), notes, "said once, as the warning");
    // One is the bond, and is right; the other is a second.
    let one = terminal(&mut d, &x, "1");
    d.run("wiresettings", json!({"neutral_earth_bond": one.hex()}));
    let rows = d.rows(Kind::NeutralEarth);
    assert!(matches!(rows.as_slice(), [r] if r.contains("3 (N)") && r.contains("4 (PE)") && r.contains("a second")), "{rows:?}");
    // Marked at the other place, the first is the second.
    let four = terminal(&mut d, &x, "4");
    d.run("wiresettings", json!({"neutral_earth_bond": four.hex()}));
    let rows = d.rows(Kind::NeutralEarth);
    assert!(matches!(rows.as_slice(), [r] if r.contains("1 (N)") && r.contains("2 (PE)")), "{rows:?}");
    d.run("wiresettings", json!({"neutral_earth_bond": ""}));
    assert_eq!(d.rows(Kind::NeutralEarth).len(), 2);
    d.run("u", json!({}));
    assert_eq!(doc(&mut d.h).settings().wiring.neutral_earth_bond, Some(four));
    assert_eq!(d.rows(Kind::NeutralEarth).len(), 1);
}

/// The N wire and the PE wire on one terminal of a device: no strip joins them.
#[test]
fn neutral_and_earth_on_one_point_are_the_same_warning() {
    let mut d = Drawn::new("bond-wire");
    d.place("terminal_block", "X71", [100.0, 200.0]);
    d.place("lamp", "H71", [100.0, 260.0]);
    d.place("lamp", "H72", [100.0, 140.0]);
    d.live(&[[100.0, 255.0], [100.0, 200.0]], "N");
    d.live(&[[100.0, 200.0], [100.0, 145.0]], "PE");
    let rows = d.rows(Kind::NeutralEarth);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let c = doc(&mut d.h).components_tagged("-X71")[0];
    let t = doc(&mut d.h).connection_points_of(c).next().unwrap().0;
    d.run("wiresettings", json!({"neutral_earth_bond": t.hex()}));
    assert_eq!(d.rows(Kind::NeutralEarth), Vec::<String>::new());
}

/// Two supplies' 0V, or an earthed one, stay a note; the button of the row marks the bond.
#[test]
fn an_earthed_0v_stays_a_note_and_the_rows_button_marks_the_bond() {
    let mut d = Drawn::new("bond-button");
    let x = strip(&mut d, &[Some("0V"), Some("PE"), Some("N"), Some("PE")]);
    let notes = d.rows(Kind::MixedPotentials).len();
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    assert_eq!((d.rows(Kind::NeutralEarth).len(), d.rows(Kind::MixedPotentials).len()), (0, notes + 1));
    d.run("jumperbar", json!({"strip": x, "positions": "3-4"}));
    assert_eq!(d.rows(Kind::NeutralEarth).len(), 1);
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Checks);
    d.h.state_mut().cad.session.set_selection(Vec::new());
    d.h.run_steps(4);
    d.h.get_by_label("This is the bond").click();
    d.h.run_steps(2);
    assert_eq!(d.rows(Kind::NeutralEarth), Vec::<String>::new());
    assert!(doc(&mut d.h).settings().wiring.neutral_earth_bond.is_some());
}

/// The rows of coils and of neutral on earth, and the bond on the potentials' screen (written only when `ECAD_TESTER_SHOTS`
/// names a folder).
#[test]
fn coil_and_bond_pictures() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut d = Drawn::pictured("coil-pictures", deltas.clone());
    d.place("no", "K81", [60.0, 200.0]);
    d.place("coil", "K86", [100.0, 200.0]);
    d.place("coil", "K86", [140.0, 200.0]);
    d.place("coil", "K88", [180.0, 200.0]);
    d.place("terminal_block", "X88", [180.0, 240.0]);
    d.wire(&[[180.0, 240.0], [180.0, 205.0]]);
    d.run("zoom", json!({"mode": "extents"}));
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Checks);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("coils.png"));

    let mut d = Drawn::pictured("bond-pictures", deltas.clone());
    let (x, _) = two_bonds(&mut d);
    let one = terminal(&mut d, &x, "1");
    d.run("wiresettings", json!({"neutral_earth_bond": one.hex()}));
    d.run("zoom", json!({"mode": "extents"}));
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Checks);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("second-bond.png"));
    d.h.state_mut().choose_workspace(ecad_app::shell::Workspace::Wiring);
    d.h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Potentials);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("potentials.png"));
}
