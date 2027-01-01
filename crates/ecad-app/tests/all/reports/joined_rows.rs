//! **Join rows that say the same** in the Properties of a report page, on the demo (docs/user/reports.md, "Rows that say the
//! same"): the tick, what it says, the page, its file, and a click on a line that stands for several. Pictures are written when
//! `ECAD_TESTER_SHOTS` names a folder.

use std::sync::Arc;

use ecad_app::reports::report_choices::{JOIN, JOINED};
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::pages::generated::{Laid, LineOf};
use ecad_electrical::releases::release::page_table;
use ecad_electrical::reports::Table;
use ecad_electrical::reports::kept::{Listed, RowsOf};
use ecad_model::{GenKind, PageId};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use super::orders::{click, demo_drawn, run};
use crate::canvas::mouse::{Deltas, screen};
use crate::common::{get_by_key, has_key, save_both};
use crate::pages::project_panel::{doc, ok};
use crate::plc::counts_on_the_demo::H;
use crate::shell::on_the_demo::ribbon;

/// A new page of the report `name` with `columns`, shown with its Properties at what it shows.
fn page(h: &mut H, name: &str, columns: &[&str]) -> PageId {
    ok(h, &format!(r#"newpage {{"report":"{name}"}}"#));
    let page = doc(h).page_order().last().copied().unwrap();
    let columns: Vec<_> = columns.iter().map(|c| json!({"field": c})).collect();
    run(h, "report", json!({"page": page.hex(), "columns": columns}));
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.state_mut().shell.state.set_tab(Tab::Page);
    h.run_steps(8);
    ribbon(h, "Group");
    h.run_steps(8);
    page
}

fn listed(h: &mut H, page: PageId) -> Arc<Listed> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.page_report(page)).unwrap().unwrap()
}

/// What **Export** gives for the page, and the words the page prints.
fn file_and_page(h: &mut H, page: PageId) -> (Table, Laid) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let (d, o) = (p.ledger.document(), p.last_reports().unwrap());
        (page_table(d, page, o).unwrap().1, Laid::of(d, page, GenKind::Report, Some(o)))
    })
    .unwrap()
}

/// Each line of `laid`, its texts whole again where they run over several.
fn printed(laid: &Laid) -> Vec<Vec<String>> {
    let mut out: Vec<(usize, Vec<String>)> = Vec::new();
    for r in &laid.rows {
        let Some(LineOf::Row(line)) = r.of else { continue };
        match out.last_mut().filter(|(n, _)| *n == line) {
            Some((_, cells)) => cells.iter_mut().zip(&r.cells).filter(|(_, more)| !more.is_empty()).for_each(|(c, more)| {
                c.push(' ');
                c.push_str(more);
            }),
            None => out.push((line, r.cells.clone())),
        }
    }
    out.into_iter().map(|(_, cells)| cells).collect()
}

fn texts(t: &Table) -> Vec<Vec<String>> {
    t.rows.iter().map(|r| r.iter().map(|c| c.text.clone()).collect()).collect()
}

fn total(t: &Table, column: &str) -> usize {
    let at = t.headers.iter().position(|h| *h == column).unwrap_or_else(|| panic!("{column} in {:?}", t.headers));
    t.rows.iter().map(|r| r[at].text.parse::<usize>().unwrap()).sum()
}

fn point(h: &mut H, at: Pos2, clicks: usize) {
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
    for _ in 0..clicks {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.step();
        }
    }
    h.run_steps(8);
}

#[test]
fn a_wire_list_joined_says_how_many_wires_each_line_is_and_opens_the_first() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    let pg = page(&mut h, "Wire list", &["cross_section", "colour", "wire_type"]);
    let before = listed(&mut h, pg);
    let rows = before.table.rows.len();
    assert!(!has_key(&h, JOINED), "nothing is said of rows that are not joined");

    click(&mut h, JOIN);
    h.run_steps(8);
    let l = listed(&mut h, pg);
    let lines = l.table.rows.len();
    assert!(lines < rows, "{lines} of {rows}");
    assert_eq!((l.joined_into(), total(&l.table, "Qty")), (Some((rows, lines)), rows), "no wire is lost");
    get_by_key(&h, JOINED);
    assert!(h.query_by_label(&format!("{rows} rows joined into {lines}")).is_some());
    let (file, laid) = file_and_page(&mut h, pg);
    assert_eq!(texts(&file), texts(&l.table), "the file has the lines of the page");
    assert_eq!(printed(&laid), texts(&file));
    save_both(&mut h, &deltas, "1-wire-list-setup");

    // The line pointed at says how many it stands for, and a double-click opens the first of them.
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let line = (0..lines).find(|i| l.rows_of(*i).len() > 1).unwrap();
    let on = *h.state().page_lines.lines().iter().find(|x| x.of == LineOf::Row(line)).unwrap();
    let at = screen(&h, on.lo.x + (on.hi.x - on.lo.x) * 0.4, (on.lo.y + on.hi.y) / 2.0);
    point(&mut h, at, 0);
    let n = l.rows_of(line).len();
    assert_eq!(h.state().page_lines.stands_for(), Some(n));
    assert!(h.query_by_label_contains(&format!("{n} rows joined into this line")).is_some());
    save_both(&mut h, &deltas, "2-wire-list-page");
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    point(&mut h, at, 2);
    let RowsOf::Wires(_, ids) = &l.of else { panic!("wires") };
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Wiring, Tab::Wires));
    let view = &h.state().dialogs.reports.as_ref().unwrap().wires;
    let picked: Vec<_> = view.table.selection.keys().iter().map(|k| view.source.ids[*k]).collect();
    assert_eq!(picked, [ids[l.rows_of(line).start]]);

    // One step back is every wire on its own row, in Draw, where they were joined.
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(pg).unwrap();
    ok(&mut h, "undo {}");
    h.run_steps(8);
    assert_eq!(listed(&mut h, pg).table, before.table);
}

#[test]
fn a_cable_type_list_joined_adds_up_its_cables_and_lengths() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    for (name, length) in [("Flex A", "10"), ("Flex B", "2.5"), ("Flex C", "")] {
        run(&mut h, "setstyle", json!({"catalogue": "cable", "new": true, "name": name, "fields": {"size": "1.5"}}));
        let tag = format!("-W9{}", name.chars().last().unwrap() as u32);
        run(&mut h, "cablenew", json!({"tag": tag, "manufacturer": "Copperline"}));
        run(&mut h, "cableedit", json!({"cable": tag, "set": {"cable_type": name}}));
        if !length.is_empty() {
            run(&mut h, "cableedit", json!({"cable": tag, "set": {"length": length}}));
        }
    }
    let pg = page(&mut h, "Cable types", &["manufacturer", "used_length", "cables"]);
    let cables = total(&listed(&mut h, pg).table, "Cables");
    click(&mut h, JOIN);
    h.run_steps(8);
    let l = listed(&mut h, pg);
    assert_eq!(l.table.headers.last(), Some(&"Cables"), "its own column says how many");
    assert_eq!(total(&l.table, "Cables"), cables);
    let of = |maker: &str| texts(&l.table).into_iter().find(|r| r[0] == maker).unwrap();
    assert_eq!(of("Copperline")[1..], ["12.5 + 1 without length", "3"]);
    let (file, laid) = file_and_page(&mut h, pg);
    assert_eq!(texts(&file), texts(&l.table));
    assert_eq!(printed(&laid), texts(&file));
    save_both(&mut h, &deltas, "3-cable-types");
}

#[test]
fn a_parts_list_offers_the_tick_only_where_two_of_its_rows_are_alike() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    let pg = page(&mut h, "Purchase list", &["manufacturer_part_no", "manufacturer", "description", "qty"]);
    let l = listed(&mut h, pg);
    let mut said = texts(&l.table);
    said.iter_mut().for_each(|r| r.truncate(3));
    let rows = said.len();
    said.sort();
    said.dedup();
    assert_eq!(has_key(&h, JOIN), said.len() < rows, "{} of {rows}", said.len());
    run(&mut h, "report", json!({"page": pg.hex(), "columns": [{"field": "manufacturer"}, {"field": "qty"}]}));
    h.run_steps(8);
    click(&mut h, JOIN);
    h.run_steps(8);
    assert!(listed(&mut h, pg).table.rows.len() < rows);
    assert!(has_key(&h, JOIN), "it can be taken off again");
}
