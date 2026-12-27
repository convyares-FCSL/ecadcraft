//! A line of a report page and its row in the list the page is made from (docs/user/reports.md, "A report page's own tools"), on
//! the demo: a click picks a line, and **Row of this line** opens the list at that very row. Pictures are written when
//! `ECAD_TESTER_SHOTS` names a folder.

use std::collections::BTreeSet;

use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::pages::generated::LineOf;
use ecad_electrical::reports::kept::{Listed, RowsOf};
use ecad_engine::pages::generated::Line;
use ecad_model::{GenKind, PageId, Pt};
use ecad_widgets::table::TableSource as _;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2};
use std::sync::Arc;

use super::orders::picture;
use crate::canvas::mouse::{Deltas, screen};
use crate::pages::project_panel::{doc, ok};
use crate::plc::counts_on_the_demo::{H, demo};
use crate::plc::iolist_on_the_demo::nodes;
use crate::shell::on_the_demo::{ribbon, ribbon_greyed};

const ROW: &str = "Row of this line";

/// Show a new page of `what` (`{"report":"Wire list"}`), all of its sheet in view.
fn page(h: &mut H, what: &str) -> PageId {
    ok(h, &format!("newpage {what}"));
    let page = doc(h).page_order().last().copied().unwrap();
    show(h, page);
    page
}

fn show(h: &mut H, page: PageId) {
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.state_mut().shell.state.set_tab(Tab::Page);
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(4);
}

fn show_sheet(h: &mut H, page: PageId, sheet: usize) {
    show(h, page);
    assert!(h.state_mut().show_sheet(page, sheet));
    h.state_mut().fit_sheet();
    h.run_steps(4);
}

fn lines(h: &H) -> Vec<Line> {
    h.state().page_lines.lines().to_vec()
}

fn picked(h: &H) -> Option<LineOf> {
    h.state().page_lines.picked().map(|l| l.of)
}

/// A place on `l` clear of the ribbon and the cards: a little in from its left end.
fn on(h: &H, l: &Line) -> Pos2 {
    screen(h, l.lo.x + (l.hi.x - l.lo.x) * 0.4, (l.lo.y + l.hi.y) / 2.0)
}

fn press(h: &mut H, at: Pos2, button: PointerButton, times: usize) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    for _ in 0..times {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
            h.step();
        }
    }
    h.run_steps(8);
}

/// Wait for the first click to be no part of the next one.
fn apart(h: &mut H) {
    h.run_steps(60);
}

fn report_of(h: &mut H, page: PageId) -> Arc<Listed> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.page_report(page)).unwrap().unwrap()
}

fn row(of: LineOf) -> usize {
    let LineOf::Row(i) = of else { panic!("{of:?}") };
    i
}

/// The line in the middle of the sheet shown, picked with a click.
fn pick_middle(h: &mut H) -> LineOf {
    let all = lines(h);
    let l = all[all.len() / 2];
    let at = on(h, &l);
    press(h, at, PointerButton::Primary, 1);
    assert_eq!(picked(h), Some(l.of));
    l.of
}

#[test]
fn a_line_of_the_wire_list_opens_its_wire_and_a_line_of_the_cable_schedule_its_cable() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let wires = page(&mut h, r#"{"report":"Wire list"}"#);
    assert!(ribbon_greyed(&h, ROW), "no line is picked yet");
    let l = lines(&h)[3];
    let at = on(&h, &l);
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
    assert_eq!((h.state().page_lines.over().map(|l| l.of), picked(&h)), (Some(l.of), None), "it is lit, not picked");
    let of = pick_middle(&mut h);
    let _ = picture(&h, &deltas, "3-a-line-of-the-wire-list-picked.png");
    let listed = report_of(&mut h, wires);
    let RowsOf::Wires(_, ids) = &listed.of else { panic!("wires") };
    ribbon(&mut h, ROW);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Wiring, Tab::Wires));
    let view = &h.state().dialogs.reports.as_ref().unwrap().wires;
    let at = view.table.selection.keys().iter().map(|k| view.source.ids[*k]).collect::<Vec<_>>();
    assert_eq!(at, [ids[row(of)]]);
    let _ = picture(&h, &deltas, "4-its-row-in-wires.png");

    // A double-click does the same. A frame of the harness takes longer than the time between its clicks.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    let cables = page(&mut h, r#"{"report":"Cable schedule"}"#);
    let all = lines(&h);
    let l = *all.last().unwrap();
    let at = on(&h, &l);
    press(&mut h, at, PointerButton::Primary, 2);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Wiring, Tab::Cables));
    let listed = report_of(&mut h, cables);
    let RowsOf::Cables(_, ids) = &listed.of else { panic!("cables") };
    let view = &h.state().dialogs.reports.as_ref().unwrap().cables;
    let at = view.table.selection.keys().iter().map(|k| view.ids[*k]).collect::<Vec<_>>();
    assert_eq!(at, [ids[row(l.of)]]);
    let _ = picture(&h, &deltas, "5-the-cable-of-a-line-double-clicked.png");
}

#[test]
fn a_line_of_the_parts_list_and_of_the_purchase_list_opens_its_part() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    for (name, purchase) in [("Parts list", false), ("Purchase list", true)] {
        let pg = page(&mut h, &format!(r#"{{"report":"{name}"}}"#));
        let listed = report_of(&mut h, pg);
        let RowsOf::Parts(_, rows) = &listed.of else { panic!("parts") };
        for l in [lines(&h)[0], *lines(&h).last().unwrap()] {
            show(&mut h, pg);
            apart(&mut h);
            let at = on(&h, &l);
            press(&mut h, at, PointerButton::Primary, 1);
            ribbon(&mut h, ROW);
            let parts = &h.state().dialogs.reports.as_ref().unwrap().list.parts;
            assert_eq!(parts.purchase, purchase);
            let want = &rows[row(l.of)];
            let keys: Vec<usize> = parts.table.selection.keys().iter().copied().collect();
            let says = |k: usize, t: &str| parts.source.columns().iter().any(|c| parts.source.cell(k, c.id).text(&Default::default()) == t);
            let has = |text: &Option<String>| keys.iter().all(|k| text.as_ref().is_none_or(|t| says(*k, t)));
            assert!(!keys.is_empty() && has(&want.manufacturer_part_no) && has(&want.manufacturer), "{name}: {want:?} is not {keys:?}");
        }
        let _ = picture(&h, &deltas, &format!("6-{}-row.png", name.to_lowercase().replace(' ', "-")));
    }
}

#[test]
fn a_heading_a_total_and_the_empty_sheet_have_no_row() {
    let (_tmp, mut h) = demo(Deltas::default());
    let pg = page(&mut h, r#"{"report":"Terminal list"}"#);
    let all = lines(&h);
    let rows = report_of(&mut h, pg).table.rows.len();
    assert!(all.iter().map(|l| row(l.of)).collect::<BTreeSet<_>>().len() == all.len() && all.len() <= rows, "each line is one row");
    // The strip's heading stands over its first line.
    let first = all[0];
    let over = Line { lo: Pt::new(first.lo.x, first.hi.y + 0.2), hi: Pt::new(first.hi.x, first.hi.y + (first.hi.y - first.lo.y) - 0.2), ..first };
    pick_middle(&mut h);
    apart(&mut h);
    let at = on(&h, &over);
    press(&mut h, at, PointerButton::Primary, 1);
    assert_eq!(picked(&h), None, "a heading is not picked, and leaves none picked");
    assert!(ribbon_greyed(&h, ROW));
    // The wheel offers it on a line only.
    let offered = |h: &H| h.state().shell.tools.wheel.as_ref().unwrap().slots.iter().flatten().any(|a| a.label == ROW);
    press(&mut h, at, PointerButton::Secondary, 1);
    assert!(!offered(&h));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(20);
    let at = on(&h, &all[1]);
    press(&mut h, at, PointerButton::Secondary, 1);
    assert!(offered(&h) && picked(&h) == Some(all[1].of), "the line under the wheel is picked");
}

#[test]
fn every_report_page_that_has_a_list_goes_to_its_row() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    nodes(&mut h);
    for n in ["First", "Second"] {
        ok(&mut h, &format!(r#"revision {{"description":"{n} issue","drawn":"CVA"}}"#));
        ok(&mut h, "issuerevision {}");
    }
    for name in ["Cable types", "Wire types", "Fuses", "Device list", "Connector plan", "Terminal list", "I/O list"] {
        let pg = page(&mut h, &format!(r#"{{"report":"{name}"}}"#));
        let listed = report_of(&mut h, pg);
        if listed.table.rows.is_empty() {
            assert!(lines(&h).is_empty(), "{name}: what is said in place of rows is no line");
            continue;
        }
        let i = row(pick_middle(&mut h));
        ribbon(&mut h, ROW);
        let t = h.state();
        let r = t.dialogs.reports.as_ref();
        let plain = |view| {
            let l = r.unwrap().plain(view).unwrap();
            let at = l.selected().unwrap();
            (at.device, at.part.clone(), l.table().selection.keys().len())
        };
        match &listed.of {
            RowsOf::CableTypes(of) => {
                let v = &r.unwrap().cables;
                let at: BTreeSet<_> = v.table.selection.keys().iter().map(|k| v.ids[*k]).collect();
                assert_eq!(at, of[i].iter().copied().collect(), "{name}");
            }
            RowsOf::WireTypes(_, of) => {
                let v = &r.unwrap().wires;
                let at: BTreeSet<_> = v.table.selection.keys().iter().map(|k| v.source.ids[*k]).collect();
                assert_eq!(at, of[i].iter().copied().collect(), "{name}");
            }
            RowsOf::Fuses(of) => assert_eq!(t.panel.devices.table.selection.cursor(), Some(of[i]), "{name}"),
            RowsOf::Devices(_, of) => assert_eq!(t.panel.devices.table.selection.cursor(), Some(of[i].device()), "{name}"),
            RowsOf::ConnectorPins(_, of) => {
                let (device, part, n) = plain(ecad_app::shell::ListsView::Connectors);
                assert!(device == of[i].device && of[i].pin.ends_with(&part) && n == 1, "{name}: {part}");
            }
            RowsOf::Terminals(_, of) => {
                assert_eq!(plain(ecad_app::shell::ListsView::TerminalList), (of[i].strip, of[i].block.shown.clone(), 1), "{name}");
            }
            RowsOf::PlcChannels(_, of) => {
                assert_eq!(plain(ecad_app::shell::ListsView::IoList), (of[i].row.slot, of[i].row.index.to_string(), 1), "{name}");
            }
            other => panic!("{other:?}"),
        }
    }
    for kind in [GenKind::Contents, GenKind::Revisions, GenKind::IoTest, GenKind::PlcNodes, GenKind::Network] {
        page(&mut h, &format!(r#"{{"generated":"{}"}}"#, ecad_model::Word::word(kind)));
        let of = pick_middle(&mut h);
        ribbon(&mut h, ROW);
        h.run_steps(6);
        let _ = picture(&h, &deltas, &format!("7-{}-row.png", ecad_model::Word::word(kind)));
        let t = h.state();
        let io = || &t.dialogs.reports.as_ref().unwrap().io;
        match of {
            LineOf::Page(p) => assert_eq!((t.panel.cursor.map(|i| t.panel.rows()[i].id), t.panel.armed), (Some(p), true)),
            // Row 0 of the table is the revision not issued yet.
            LineOf::Revision(n) => assert_eq!(t.shell.revisions.picked_key(), Some(n + 1)),
            LineOf::Channel { slot, index } => assert_eq!(io().table.selection.cursor(), Some((slot, index))),
            LineOf::Slot(slot) => assert_eq!(io().picked(), Some(slot)),
            LineOf::OnNetwork(d) => {
                let at = io().net_table.selection.cursor().unwrap();
                assert_eq!(io().net.rows[at].on.as_ref().map(|(on, _)| *on), Some(d));
            }
            other => panic!("{other:?}"),
        }
    }
}

/// Both ways a terminal plan is drawn: a table, and the strip as it is wired.
#[test]
fn a_terminal_of_a_plan_opens_its_strip_at_that_terminal() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    for style in ["graphic", "table"] {
        let all = page(&mut h, &format!(r#"{{"generated":"terminal_blocks","style":"{style}"}}"#));
        for sheet in 0..2 {
            show_sheet(&mut h, all, sheet);
            let kinds: Vec<Line> = {
                let all = lines(&h);
                let of = |want: fn(&LineOf) -> bool| all.iter().rev().find(|l| want(&l.of)).copied();
                [of(|l| matches!(l, LineOf::Terminal { .. })), of(|l| matches!(l, LineOf::Accessory { .. }))].into_iter().flatten().collect()
            };
            assert!(!kinds.is_empty(), "{style}");
            for l in kinds {
                show_sheet(&mut h, all, sheet);
                apart(&mut h);
                let at = on(&h, &l);
                press(&mut h, at, PointerButton::Primary, 1);
                if sheet == 0 && style == "graphic" {
                    let _ = picture(&h, &deltas, "8-a-terminal-of-the-plan-picked.png");
                }
                ribbon(&mut h, ROW);
                assert_eq!(h.state().shell.state.tab(), Tab::Strips);
                let t = h.state_mut();
                let p = t.project().unwrap().clone();
                let strips =
                    p.read(&mut t.cad.session, |p, _| p.last_reports().unwrap().strips.sorted().into_iter().cloned().collect::<Vec<_>>()).unwrap();
                let view = &t.dialogs.reports.as_ref().unwrap().connection_points;
                let key = view.table.selection.cursor().unwrap();
                let shown = view.source.row(key).unwrap();
                use ecad_app::terminal_strips::plan::PlanRow;
                match (l.of, shown) {
                    (LineOf::Terminal { strip, row }, PlanRow::Block { row: at, .. }) => {
                        let s = strips.iter().find(|s| s.component == strip).unwrap();
                        assert_eq!((key.0, &at.shown, at.level), (strip, &s.rows[row].shown, s.rows[row].level));
                    }
                    (LineOf::Accessory { strip, .. }, PlanRow::Gap { .. }) => assert_eq!(key.0, strip),
                    (of, _) => panic!("{of:?} is not {key:?}"),
                }
            }
        }
    }
    let _ = picture(&h, &deltas, "9-its-row-in-strips.png");
}
