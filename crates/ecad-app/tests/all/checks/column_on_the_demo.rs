//! The **Checks** column of every list on the demo: the worst mark of each row, its count, the click that lists its checks, and
//! what an edit renews. The guide: docs/user/workspace.md, "The Checks column". Pictures go to `ECAD_TESTER_SHOTS`.

use ecad_app::checks::column::{CHECKS, Checked};
use ecad_app::shell::app::App;
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_electrical::checks::shown::{Place, Shown};
use ecad_electrical::checks::{Check, Severity};
use ecad_model::{DeviceId, Document};
use ecad_widgets::table::{Cell, Dir, TableSource};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, ok, take};
use crate::shell::on_the_demo::{H, open_core};

/// The demo in a full window, with a core left open and L1 joined to L2 by a jumper bar: errors on a strip, on two of its
/// terminals and on the wires that land there.
pub(super) fn demo(tag: &str) -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-checks-column-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = Deltas::default();
    let mut h = crate::common::harness(crate::common::Opts::new().size(1936.0, 1096.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    open_core(&mut h);
    let x01 = doc(&mut h).components_tagged("X01")[0];
    h.state_mut().cad.run("jumperbar", json!({"strip": x01, "positions": "1, 2"})).unwrap();
    h.run_steps(4);
    (tmp, h, deltas)
}

/// A node with one input slot, on its page when `drawn`, its first two channels with one address typed on both.
fn addressed_twice(h: &mut H, drawn: bool) -> DeviceId {
    let run = |h: &mut H, c: &str, p: serde_json::Value| h.state_mut().cad.run(c, p).unwrap_or_else(|e| panic!("{c}: {e}"));
    let node = run(h, "plcadd", json!({"plc_type": "CPU"}))["node"].clone();
    let slot = run(h, "plcadd", json!({"symbol": "plcdi", "node": node, "channels": 8}))["device"].clone();
    let slot = DeviceId::parse(slot.as_str().unwrap()).unwrap();
    if drawn {
        run(h, "plcpage", json!({"slot": slot.hex()}));
    }
    for channel in [0, 1] {
        run(h, "plcchannel", json!({"slot": slot.hex(), "channel": channel, "address": "I6.0"}));
    }
    h.run_steps(4);
    slot
}

pub(super) fn show(h: &mut H, list: ListsView) {
    h.state_mut().show_list(list);
    h.run_steps(6);
}

pub(super) fn open(h: &mut H) -> (Document, Vec<Check>) {
    let p = h.state().project().unwrap().clone();
    let rows = p.read(&mut h.state_mut().cad.session, |p, _| p.kept_checks().expect("the checks are read").rows().cloned().collect()).unwrap();
    (doc(h), rows)
}

/// Every row's mark counts the open checks about what the row is, as Checks finds them. How many rows have one.
fn right<S: Checked>(h: &mut H, name: &str, source: impl Fn(&App) -> &S) -> usize {
    let (d, open) = open(h);
    let src = source(h.state());
    let mut marked = 0;
    for key in src.keys() {
        let of = src.row_of(*key);
        let shown = Shown::new(&d, of.iter().copied());
        let on: Vec<Severity> = open.iter().filter(|c| shown.has(&d, c)).map(Check::severity).collect();
        let mark = src.checks().mark(&of);
        assert_eq!(mark.map(|m| (m.worst, m.errors + m.warnings + m.notes)), on.iter().min().map(|s| (*s, on.len())), "{name} {key:?}");
        marked += usize::from(mark.is_some());
    }
    marked
}

/// Every list shown, one after another.
fn all_right(h: &mut H) -> Vec<(&'static str, usize)> {
    use ListsView as L;
    let mut out = Vec::new();
    macro_rules! list {
        ($name:literal, $list:expr, $source:expr) => {
            show(h, $list);
            out.push(($name, right(h, $name, $source)));
        };
    }
    fn r(a: &App) -> &ecad_app::reports::panel::Reports {
        a.dialogs.reports.as_ref().unwrap()
    }
    list!("Devices", L::Devices, |a| &a.panel.devices.source);
    list!("Parts list", L::Reports, |a| &r(a).list.parts.source);
    list!("Purchase list", L::PurchaseList, |a| &r(a).list.parts.source);
    list!("Wires", L::Wires, |a| &r(a).wires.source);
    list!("Cables", L::Cables, |a| &r(a).cables.source);
    out.push(("Cores", right(h, "Cores", |a| &r(a).cables.cores)));
    list!("Strips", L::TerminalBlocks, |a| &r(a).strip_list.source);
    out.push(("Terminals", right(h, "Terminals", |a| &r(a).connection_points.source)));
    list!("Terminal list", L::TerminalList, |a| &r(a).terminal_list.source);
    list!("Connectors", L::Connectors, |a| &r(a).connectors.source);
    list!("PLC", L::Plc, |a| &r(a).io.source);
    list!("I/O list", L::IoList, |a| &r(a).io_list.source);
    list!("Power", L::Power, |a| &r(a).power.current);
    out
}

#[test]
fn every_list_marks_its_rows_as_checks_has_them_and_after_each_edit() {
    let (_tmp, mut h, _) = demo("every");
    let marked = all_right(&mut h);
    for list in ["Devices", "Parts list", "Wires", "Cables", "Terminals"] {
        assert!(marked.iter().any(|(l, n)| *l == list && *n > 0), "{list}: {marked:?}");
    }
    // A lamp with both sides open, a tag typed twice, and both taken back.
    let k01 = doc(&mut h).components_tagged("K01")[0];
    for (command, params) in
        [("place", json!({"symbol": "lamp", "at": [60, 700]})), ("setprop", json!({"device": k01, "key": "tag", "value": "-K02"}))]
    {
        h.state_mut().cad.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
        h.run_steps(6);
        all_right(&mut h);
    }
    for _ in 0..2 {
        ok(&mut h, "u");
        h.run_steps(6);
        assert!(all_right(&mut h).iter().any(|(_, n)| *n > 0));
    }
}

/// An address given twice is on the row of the channel whose address is typed, as on its slot.
#[test]
fn a_check_on_a_channel_is_on_its_row() {
    let (_tmp, mut h, _) = demo("channel");
    let slot = addressed_twice(&mut h, true);
    show(&mut h, ListsView::IoList);
    let twice = |h: &mut H, of: &[Place]| {
        let (d, open) = open(h);
        let shown = Shown::new(&d, of.iter().copied());
        open.iter().any(|c| c.kind == ecad_electrical::checks::Kind::AddressTwice && shown.has(&d, c))
    };
    let rows: Vec<_> = {
        let list = &h.state().dialogs.reports.as_ref().unwrap().io_list;
        list.at.iter().enumerate().map(|(k, r)| (r.part.clone(), list.source.row_of(k), list.source.cell(k, CHECKS))).collect()
    };
    let on: Vec<_> = rows.iter().filter(|(_, of, _)| twice(&mut h, of)).collect();
    assert_eq!(on.iter().map(|(part, ..)| part.as_str()).collect::<Vec<_>>(), ["0"]);
    assert!(matches!(on[0].2, Cell::Mark { .. }), "{:?}", on[0].2);
    assert!(twice(&mut h, &[ecad_electrical::checks::About::Device(slot).into()]));
}

/// A channel has its checks before it is drawn, in PLC and in the I/O list: an address given twice, and no more than its own.
/// Drawn, it has the same.
#[test]
fn a_channel_not_drawn_yet_has_its_checks_on_its_row() {
    let (_tmp, mut h, deltas) = demo("undrawn");
    let slot = addressed_twice(&mut h, false);
    let read = |h: &H| h.state().dialogs.reports.as_ref().unwrap().io.source.checks().read();
    let marked = |h: &H, k| {
        let s = &h.state().dialogs.reports.as_ref().unwrap().io.source;
        let of = s.checks().mark(&s.row_of((slot, k))).map(|m| m.count());
        assert_eq!(matches!(s.cell((slot, k), CHECKS), Cell::Mark { .. }), of.is_some(), "{k}: {:?}", s.cell((slot, k), CHECKS));
        of
    };
    show(&mut h, ListsView::Plc);
    right(&mut h, "PLC", |a| &a.dialogs.reports.as_ref().unwrap().io.source);
    let d = doc(&mut h);
    let node = d.devices().keys().copied().find(|n| d.plc_slots(*n).any(|c| c == slot)).expect("its node");
    crate::plc::counts_on_the_demo::pick(&mut h, node);
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    let tile = io.tiles.iter().position(|t| t.slot() == Some(slot)).expect("its tile");
    io.select(tile);
    h.run_steps(6);
    assert_eq!([0, 1, 2].map(|k| marked(&h, k)), [Some(1), None, None], "the row with the address typed again");
    let clean = h.state().dialogs.reports.as_ref().unwrap().io.source.cell((slot, 2), CHECKS);
    assert!(matches!(clean, Cell::Badge(..)), "read, and nothing found: {clean:?}");
    take(&h, &deltas, "channel-not-drawn.png");
    // Its mark lists that check alone.
    let s = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io.source;
    assert!(s.asks_checks(&ecad_widgets::table::TableEvent::GoTo { key: (slot, 0), col: CHECKS }));
    h.run_steps(8);
    let checks = &h.state().panel.checks;
    assert_eq!((h.state().shell.lists, checks.source.keys().len()), (ListsView::Checks, 1));
    show(&mut h, ListsView::IoList);
    assert!(right(&mut h, "I/O list", |a| &a.dialogs.reports.as_ref().unwrap().io_list.source) > 0);
    // Another address for it takes the mark off, and reads no row of another slot.
    show(&mut h, ListsView::Plc);
    let was = read(&h);
    h.state_mut().cad.run("plcchannel", json!({"slot": slot.hex(), "channel": 0, "address": "I6.5"})).unwrap();
    h.run_steps(6);
    assert_eq!(marked(&h, 0), None);
    assert!(read(&h) - was <= 8, "{} rows read", read(&h) - was);
}

/// An edit renews the marks of the rows it reaches, and showing the list again works out nothing.
#[test]
fn an_edit_renews_only_the_rows_it_reaches() {
    let (_tmp, mut h, _) = demo("reach");
    show(&mut h, ListsView::Devices);
    let read = |h: &H| h.state().panel.devices.source.checks().read();
    let rows = h.state().panel.devices.source.keys().len() as u64;
    let first = read(&h);
    assert_eq!(first, rows, "each row once");
    h.run_steps(5);
    assert_eq!(read(&h), first, "at rest nothing is read");
    show(&mut h, ListsView::Wires);
    show(&mut h, ListsView::Devices);
    assert_eq!(read(&h), first, "shown again, nothing is read");
    let k01 = doc(&mut h).components_tagged("K01")[0];
    h.state_mut().cad.run("setprop", json!({"device": k01, "key": "description", "value": "Pump"})).unwrap();
    h.run_steps(6);
    let after = read(&h) - first;
    assert!(after > 0 && after < rows / 4, "{after} of {rows} rows");
}

#[test]
fn the_column_sorts_by_severity_and_is_hidden_like_any_other() {
    let (_tmp, mut h, _) = demo("sort");
    // With fields required, every device of the demo leaves one blank.
    ok(&mut h, "requirenofields");
    show(&mut h, ListsView::Devices);
    let v = &mut h.state_mut().panel.devices;
    v.table.view.set_sort(&v.source, Some((CHECKS, Dir::Asc)));
    let rank = |c: Cell| match c {
        Cell::Mark { tone, .. } => match tone {
            ecad_widgets::prim::Tone::Error => 0,
            ecad_widgets::prim::Tone::Warning => 1,
            _ => 2,
        },
        _ => 3,
    };
    let ranks: Vec<i32> = v.table.view.visible_keys().into_iter().map(|k| rank(v.source.cell(k, CHECKS))).collect();
    assert!(ranks.is_sorted() && ranks.first() == Some(&0) && ranks.last() == Some(&3), "{ranks:?}");
    let c = v.source.columns().iter().find(|c| c.id == CHECKS).expect("the column");
    assert!(!c.stays && c.title == "Checks", "it can be hidden");
}

/// A click on a row's mark opens Checks on that row's checks alone, and Whole project lists them all again.
#[test]
fn a_click_on_a_mark_lists_that_rows_checks() {
    let (_tmp, mut h, _) = demo("click");
    show(&mut h, ListsView::Cables);
    let source = |h: &H| h.state().dialogs.reports.as_ref().unwrap().cables.source.keys().to_vec();
    let marked = source(&h).into_iter().find(|k| {
        let s = &h.state().dialogs.reports.as_ref().unwrap().cables.source;
        matches!(s.cell(*k, CHECKS), Cell::Mark { .. })
    });
    let key = marked.expect("a cable with a check");
    let s = &h.state().dialogs.reports.as_ref().unwrap().cables.source;
    let of = s.row_of(key);
    let count = s.checks().mark(&of).map(|m| m.errors + m.warnings + m.notes).unwrap();
    let name = s.called(key);
    let row = h
        .query_all_by_role(eframe::egui::accesskit::Role::Row)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(&name)))
        .expect("its row")
        .rect();
    let column = h.query_all_by_role(eframe::egui::accesskit::Role::ColumnHeader).filter(|n| n.accesskit_node().label().as_deref() == Some("Checks"));
    // The cables stand over the cores.
    let column = column.map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top())).expect("the heading");
    crate::common::click(&mut h, eframe::egui::pos2(column.left() + 24.0, row.center().y));
    h.run_steps(6);
    let checks = &h.state().panel.checks;
    assert_eq!(h.state().shell.lists, ListsView::Checks);
    assert_eq!(checks.about(), Some(of.as_slice()));
    let listed = checks.source.keys().iter().filter(|k| checks.source.row(**k).is_some_and(|r| r.ignored.is_none())).count();
    assert_eq!(listed, count);
    let all = checks.source.rows().len();
    assert!(listed < all);
    h.get_by_id(ecad_app::checks::panel::WHOLE_PROJECT).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.checks.source.keys().len(), all);
}

/// Each list with a row that has an error, for the pictures.
#[test]
fn the_lists_with_an_error_on_a_row() {
    let (_tmp, mut h, deltas) = demo("pictures");
    addressed_twice(&mut h, true);
    h.state_mut().cad.run("enclosure", json!({"location": "+CP1", "ambient": 45, "inside_limit": 40})).unwrap();
    h.run_steps(4);
    for (name, list) in [
        ("devices", ListsView::Devices),
        ("parts-list", ListsView::Reports),
        ("wires", ListsView::Wires),
        ("cables", ListsView::Cables),
        ("terminals", ListsView::TerminalBlocks),
        ("plc", ListsView::Plc),
    ] {
        show(&mut h, list);
        take(&h, &deltas, &format!("{name}.png"));
    }
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
    take(&h, &deltas, "panels.png");
    assert!(h.query_by_role_and_label(eframe::egui::accesskit::Role::ColumnHeader, "Fullest rail").is_some());
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
    show(&mut h, ListsView::TerminalBlocks);
    take(&h, &deltas, "terminals-light.png");
}
