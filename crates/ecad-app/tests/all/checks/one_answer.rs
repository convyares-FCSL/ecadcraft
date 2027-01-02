//! A row's Checks column, its panel, the count over its list and Release > Checks say the same (docs/user/workspace.md, "The
//! Checks column"): a tick only where the checks looked and found nothing.

use ecad_app::checks::column::{CHECKS, Checked};
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_app::workspace::detail::checks_listed;
use ecad_electrical::checks::{About, Check, Kind};
use ecad_model::WireId;
use ecad_widgets::table::{Cell, TableSource};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::column_on_the_demo::{demo, open, show};
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::H;

/// Every text on the screen that ends with `words`.
fn reads(h: &H, words: &str) -> Vec<String> {
    let said = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().or(n.accesskit_node().value()).unwrap_or_default();
    h.query_all_by(|_| true).map(|n| said(&n)).filter(|t| t.ends_with(words)).collect()
}

fn wires(a: &App) -> &ecad_app::wires::list::WiresView {
    &a.dialogs.reports.as_ref().unwrap().wires
}

/// Two lamps on a page of their own, with a wire between them that has no potential, type, colour or size.
fn bare_wire(h: &mut H, page: serde_json::Value) -> WireId {
    let run = |h: &mut H, c: &str, p: serde_json::Value| h.state_mut().cad.run(c, p).unwrap_or_else(|e| panic!("{c}: {e}"));
    let before: Vec<WireId> = doc(h).wires().keys().copied().collect();
    run(h, "newpage", page);
    run(h, "place", json!({"symbol": "lamp", "at": [60, 200]}));
    run(h, "place", json!({"symbol": "lamp", "at": [60, 150]}));
    run(h, "wire", json!({"points": [[60, 195], [60, 155]]}));
    h.run_steps(6);
    *doc(h).wires().keys().find(|w| !before.contains(w)).expect("a wire")
}

/// A wire with no colour and no size has no tick, and the count over the list counts the rows the column marks.
#[test]
fn a_wire_with_no_colour_and_no_size_has_no_tick() {
    let (_tmp, mut h, deltas) = demo("bare");
    bare_wire(&mut h, json!({"title": "Bare too"}));
    let w = bare_wire(&mut h, json!({"title": "Bare"}));
    show(&mut h, ListsView::Wires);
    let k = wires(h.state()).source.ids.iter().position(|i| *i == w).expect("its row");
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.run_steps(4);
    take(&h, &deltas, "wire.png");
    let src = &wires(h.state()).source;
    assert!(matches!(src.cell(k, CHECKS), Cell::Mark { .. }), "{:?}", src.cell(k, CHECKS));
    let marked = src.keys().iter().filter(|k| matches!(src.cell(**k, CHECKS), Cell::Mark { .. })).count();
    assert!(!reads(&h, &format!("{marked} with a check")).is_empty(), "{marked}: {:?}", reads(&h, "with a check"));
    assert!(!reads(&h, "wires have no Size").is_empty(), "its panel says the row Checks has");
    // With its size typed, the row that counts the wires with none still counts the others, and is not on it.
    let of = |h: &H| wires(h.state()).source.checks().mark(&[About::Wire(w).into()]).map_or(0, |m| m.errors + m.warnings + m.notes);
    let before = of(&h);
    let read = |h: &H| wires(h.state()).source.checks().read();
    let (rows, was) = (wires(h.state()).source.keys().len() as u64, read(&h));
    h.state_mut().cad.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "1.5"})).unwrap();
    h.run_steps(6);
    assert_eq!(of(&h), before - 1, "one that counted it does no more");
    let after = read(&h) - was;
    assert!(after > 0 && after < rows / 4, "{after} of {rows} rows, though the row counts others too");
}

/// How many checks each row's mark counts, its panel lists and Checks holds are one number; so is the count of the rows.
fn same<S: Checked>(h: &mut H, name: &str, source: impl Fn(&App) -> &S, pick: impl Fn(&mut App, S::Key)) -> usize {
    let (d, rows): (_, Vec<Check>) = open(h);
    let keys = source(h.state()).keys().to_vec();
    let mut marked = 0;
    for key in keys {
        let src = source(h.state());
        let (of, cell) = (src.row_of(key), src.cell(key, CHECKS));
        let count = src.checks().mark(&of).map_or(0, |m| m.errors + m.warnings + m.notes);
        marked += usize::from(count > 0);
        assert_eq!(matches!(cell, Cell::Mark { .. }), count > 0, "{name} {key:?}: {cell:?}");
        let shown = ecad_electrical::checks::shown::Shown::new(&d, of.iter().copied());
        assert_eq!(rows.iter().filter(|c| shown.has(&d, c)).count(), count, "{name} {key:?}: Checks");
        pick(h.state_mut(), key);
        let listed = checks_listed(h.state_mut()).unwrap_or_else(|| panic!("{name} {key:?} has a panel"));
        assert_eq!(listed.len(), count, "{name} {key:?}: its panel lists {listed:?}");
    }
    assert_eq!(source(h.state()).checks().with_a_check(), marked, "{name}: the count over the list");
    marked
}

#[test]
fn the_column_the_panel_the_count_and_checks_say_the_same_of_every_row() {
    fn r(a: &mut App) -> &mut ecad_app::reports::panel::Reports {
        a.dialogs.reports.as_mut().unwrap()
    }
    let (_tmp, mut h, _) = demo("same");
    bare_wire(&mut h, json!({"title": "Bare"}));
    show(&mut h, ListsView::Wires);
    let n = same(&mut h, "Wires", |a| &wires(a).source, |a, k| r(a).wires.table.selection.set([k]));
    assert!(n > 0);
    show(&mut h, ListsView::Cables);
    assert!(same(&mut h, "Cables", |a| &a.dialogs.reports.as_ref().unwrap().cables.source, |a, k| r(a).cables.table.selection.set([k])) > 0);
    show(&mut h, ListsView::TerminalBlocks);
    let pick = |a: &mut App, k| {
        r(a).strips_focus = true;
        r(a).strip_list.table.selection.set([k]);
    };
    assert!(same(&mut h, "Strips", |a| &a.dialogs.reports.as_ref().unwrap().strip_list.source, pick) > 0);
    let pick = |a: &mut App, k| {
        r(a).strips_focus = false;
        r(a).connection_points.table.selection.set([k]);
    };
    assert!(same(&mut h, "Terminals", |a| &a.dialogs.reports.as_ref().unwrap().connection_points.source, pick) > 0);
    show(&mut h, ListsView::Devices);
    assert!(same(&mut h, "Devices", |a| &a.panel.devices.source, |a, k| a.panel.devices.selected = Some(k)) > 0);
    show(&mut h, ListsView::Reports);
    assert!(
        same(&mut h, "Parts list", |a| &a.dialogs.reports.as_ref().unwrap().list.parts.source, |a, k| r(a).list.parts.table.selection.set([k])) > 0
    );
    show(&mut h, ListsView::Power);
    same(&mut h, "Power", |a| &a.dialogs.reports.as_ref().unwrap().power.current, |a, k| r(a).power.table.selection.set([k]));
}

/// The enclosure's row in Panels > Manage, and a potential's in Wiring > Potentials.
#[test]
fn an_enclosure_and_a_potential_say_the_same_as_their_rows() {
    use ecad_app::shell::{Tab, Workspace};
    let (_tmp, mut h, _) = demo("others");
    h.state_mut().cad.run("enclosure", json!({"location": "+CP1", "ambient": 45, "inside_limit": 40})).unwrap();
    h.run_steps(4);
    let (d, rows) = open(&mut h);
    let on = |of: About| {
        let shown = ecad_electrical::checks::shown::Shown::new(&d, [of]);
        rows.iter().filter(|c| shown.has(&d, c)).count()
    };
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
    let row = h.query_all_by_role(eframe::egui::accesskit::Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("+CP1")));
    let at = row.expect("its row").rect().left_center() + eframe::egui::vec2(20.0, 0.0);
    crate::common::click(&mut h, at);
    h.run_steps(4);
    let of = d.enclosures().keys().map(|e| on(About::Enclosure(*e))).max().unwrap();
    assert!(of > 0);
    assert_eq!(checks_listed(h.state_mut()).expect("its panel").len(), of);
    h.state_mut().set_workspace(Workspace::Wiring);
    h.state_mut().shell.state.set_tab(Tab::Potentials);
    h.run_steps(6);
    let keys = h.state().settings.potentials.source.keys().to_vec();
    for k in keys {
        h.state_mut().settings.potentials.table.selection.set([k]);
        h.run_steps(2);
        let src = &h.state().settings.potentials.source;
        let of = src.about(k);
        assert_eq!(src.checks().mark(&src.row_of(k)).map_or(0, |m| m.errors + m.warnings + m.notes), on(of[0]));
        assert_eq!(checks_listed(h.state_mut()).map_or(0, |l| l.len()), on(of[0]), "potential {k}");
    }
}

/// A row that counts over the project names each thing it counts, as many as it says.
#[test]
fn a_row_that_counts_is_on_each_thing_it_counts() {
    let (_tmp, mut h, _) = demo("counts");
    bare_wire(&mut h, json!({"title": "Bare"}));
    let (d, rows) = open(&mut h);
    let on = |c: &Check| d.wires().keys().filter(|w| ecad_electrical::checks::shown::Shown::new(&d, [About::Wire(**w)]).has(&d, c)).count();
    let mut seen = 0;
    for c in rows.iter().filter(|c| c.kind == Kind::RequiredBlank && c.which().contains(" wires have no ")) {
        seen += 1;
        assert_eq!(c.which().split(' ').next(), Some(on(c).to_string().as_str()), "{}", c.which());
    }
    assert!(seen > 0);
}

/// A wire on a page whose type has checks off was not looked at: no tick, and its panel says why.
#[test]
fn a_wire_on_a_page_with_checks_off_has_no_tick() {
    let (_tmp, mut h, _) = demo("off");
    h.state_mut().cad.run("requirenofields", json!({})).unwrap();
    // The count of nets with no number is of every page.
    h.state_mut().cad.run("checkrule", json!({"check": "unnumbered", "on": "no"})).unwrap();
    let w = bare_wire(&mut h, json!({"title": "Bare", "type": "plain"}));
    show(&mut h, ListsView::Wires);
    let k = wires(h.state()).source.ids.iter().position(|i| *i == w).expect("its row");
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.run_steps(4);
    let cell = |h: &H| wires(h.state()).source.cell(k, CHECKS);
    assert!(matches!(cell(&h), Cell::NotApplicable), "{:?}", cell(&h));
    assert!(reads(&h, "No checks on").is_empty() && !reads(&h, "checks are off on its page").is_empty());
    // On a page with checks, it has its tick or its marks.
    let page = doc(&mut h).pages().iter().find(|(_, p)| p.title.as_str() == "Bare").map(|(p, _)| p.hex()).unwrap();
    h.state_mut().cad.run("setdefault", json!({"key": "page.type", "level": "page", "page": page, "value": "schematic"})).unwrap();
    h.run_steps(6);
    assert!(!matches!(cell(&h), Cell::NotApplicable | Cell::Empty), "{:?}", cell(&h));
}
