//! PLC visuals in the app: Lists ▸ PLC shows the node's tiles over the
//! channel table; a tile filters the table, a square selects its row, Add to project draws an
//! undrawn slot, Description is edited in the table, and the strip follows its update map.
//! A screenshot when `ECAD_TESTER_SHOTS` names a folder.

use crate::common::ById;
use ecad_app::plc::list::{self, IoView};
use ecad_app::shell::app::App;
use ecad_app::shell::{ListsView, Workspace};
use ecad_model::DeviceId;
use ecad_widgets::table::TableSource;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Collect, Deltas};
use crate::pages::project_panel::{doc, head, new_app, ok, take};

type H = Harness<'static, App>;

fn harness(deltas: Deltas) -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .renderer(Collect(deltas))
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h
}

fn tagged(h: &mut H, tag: &str) -> DeviceId {
    ecad_electrical::devices::tags::device_named(&doc(h), tag).unwrap_or_else(|e| panic!("{tag}: {e}"))
}

/// Fixture P51 in short: a CPU with six slots in slots 1–6 on the node page; the DI slot's first
/// eight channels fenced on wires; three DQ channels described (reserved) but no DQ cell drawn; the
/// AI slot on its own page; DI channel 3 typed with channel 0's address (a check).
fn fixture(h: &mut H) {
    ok(h, r#"place {"symbol":"plccpu","at":[30,250]}"#);
    for (i, key) in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd", "plciol"].iter().enumerate() {
        ok(h, &format!(r#"place {{"symbol":"{key}","at":[{},250]}}"#, 70 + 40 * i));
    }
    for i in 0..8 {
        let x = 60 + 20 * i;
        ok(h, &format!(r#"place {{"symbol":"lamp","at":[{x},160]}}"#));
        ok(h, &format!(r#"wire {{"points":[[{x},155],[{x},60]]}}"#));
    }
    ok(h, r#"plcchannels {"slot":"-N01S01","from":[55,100],"to":[205,100]}"#);
    for (ch, text) in [(0, "Pump 1 run"), (1, "Pump 2 run"), (2, "Mixer run")] {
        ok(h, &format!(r#"plcchannel {{"slot":"-N01S02","channel":{ch},"text":"{text}"}}"#));
    }
    ok(h, r#"plcpage {"slot":"-N01S03"}"#);
    ok(h, r#"plcchannel {"slot":"-N01S01","channel":3,"address":"I0.0"}"#);
}

fn show_plc(h: &mut H) {
    h.state_mut().show_list(ListsView::Plc);
    h.run_steps(4);
}

fn view(h: &H) -> &IoView {
    &h.state().dialogs.reports.as_ref().expect("Lists ▸ PLC opens Reports' models").io
}

#[test]
fn lists_plc_tiles_filter_the_table_and_edit_it() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    fixture(&mut h);
    show_plc(&mut h);
    let (di, dq) = (tagged(&mut h, "-N01S01"), tagged(&mut h, "-N01S02"));
    let v = view(&h);
    assert!(v.chips.len() == 1, "one node, no chips drawn: {:?}", v.chips);
    let names: Vec<String> = v.strip.iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, ["0", "1", "2", "3", "4", "5", "6", "free.7"].map(|s| format!("ecad.plc.tile.{s}")));
    assert_eq!(v.totals, "8 used, 3 reserved, 37 spare", "of 16 + 16 + 4 + 4 + 4 + 4 channels");
    // The first slot is selected: all its 16 channels, used and free, in the signal columns.
    assert_eq!(v.source.only(), Some(di));
    assert_eq!((v.source.total, v.source.folded), (16, 0));
    assert!(v.source.columns().iter().all(|c| c.id != list::SLOT), "one slot's rows do not repeat its tag");
    // Squares: in use, reserved, a check.
    let dq_tile = &v.strip[2];
    assert_eq!(dq_tile.marks.iter().filter(|m| **m == ecad_widgets::table::strip::Mark::Soft).count(), 3);
    assert_eq!(v.strip[1].marks[3], ecad_widgets::table::strip::Mark::Alert);
    assert!(h.query_by_id("ecad.plc.tile.2.toproject").is_some(), "DQ has no channel drawn");
    // No page is added by itself: the AI slot's page is the next one, 2.
    let go = |i: usize| view(&h).strip[i].go.clone().map(|(_, kind)| kind);
    assert_eq!(go(3), Some(ecad_widgets::table::strip::GoKind::GoTo), "the AI slot is drawn: its mark goes to its page");
    assert_eq!(go(2), Some(ecad_widgets::table::strip::GoKind::Make), "the DQ slot is not: its mark makes its page");

    // K: a tile filters the table; a square selects its row.
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    assert_eq!(view(&h).source.only(), Some(dq));
    take(&h, &deltas, "051-lists-plc.png");
    h.get_by_id("ecad.plc.tile.1.ch.5").click();
    h.run_steps(4);
    let v = view(&h);
    assert_eq!(v.source.only(), Some(di));
    assert_eq!(v.table.selection.keys().iter().copied().collect::<Vec<_>>(), [(di, 5)]);

    // M: Description edited in the table is one `plcchannel`; its tile shows it.
    let before = head(&mut h);
    {
        let t = h.state_mut();
        let io = &mut t.dialogs.reports.as_mut().unwrap().io;
        io.table.cursor_col = Some(list::TEXT);
        // Channel 8 is the first free channel.
        io.table.selection.click((di, 8));
    }
    h.state_mut().cad.session.cancel();
    edit(&mut h, "Edit Description", "Spare sensor");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let v = view(&h);
    assert_eq!(v.source.row((di, 8)).and_then(|r| r.text.clone()).as_deref(), Some("Spare sensor"));
    assert_eq!(v.strip[1].marks[8], ecad_widgets::table::strip::Mark::Soft);
    // Too long: refused on the cell, nothing written.
    let before = head(&mut h);
    {
        let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
        io.table.cursor_col = Some(list::TEXT);
        // Channel 9 is now the first free channel.
        io.table.selection.click((di, 9));
    }
    edit(&mut h, "Edit Description", &"x".repeat(81));
    assert_eq!(head(&mut h), before);
    assert!(view(&h).table.refusal.is_some(), "the refusal shows on the cell");

    // P: a commit touching no PLC data changes neither the strip nor the rows.
    let look = |v: &IoView| (v.strip.iter().map(|t| (t.name.clone(), t.marks.clone())).collect::<Vec<_>>(), v.patched);
    let before = look(view(&h));
    ok(&mut h, r#"wire {"points":[[300,0],[300,50]]}"#);
    show_plc(&mut h);
    assert!(look(view(&h)) == before, "no tile and no row changed");

    // L: Add to project draws the DQ slot on a new page, one transaction; the tile then links it.
    let pages = doc(&mut h).page_order().len();
    let before = head(&mut h);
    h.get_by_id("ecad.plc.tile.2.toproject").click();
    h.run_steps(4);
    h.get_by_id(ecad_app::plc::add_slots::ADD).click();
    h.run_steps(4);
    show_plc(&mut h);
    assert_eq!(head(&mut h), before + 1);
    assert_eq!(doc(&mut h).page_order().len(), pages + 1);
    assert!(h.query_by_id("ecad.plc.tile.2.toproject").is_none());
    assert!(view(&h).strip[2].go.as_ref().is_some_and(|(name, _)| name.starts_with("ecad.plc.tile.2.page.")), "its mark now goes to the page");

    // Selecting a drawn slot's tile selects its symbols, so the inspector shows the slot; Lists
    // stays on screen.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.get_by_id("ecad.plc.tile.3").click();
    h.run_steps(4);
    assert!(!h.state().cad.session.selection().is_empty(), "the AI slot's symbols are selected");
    assert_eq!(h.state().shell.state.workspace, Workspace::Plc);
    take(&h, &deltas, "051-lists-plc-slot.png");
}

#[test]
fn edit_lines_follow_the_column() {
    use ecad_electrical::plc::iolist::Row;
    let row = |pins: Vec<(ecad_model::ChannelRole, String)>| Row {
        slot: DeviceId(1),
        slot_tag: "-N01S01".into(),
        node: None,
        slot_number: None,
        ty: "DI".into(),
        channel: 3,
        index: 3,
        address: None,
        address_out: None,
        typed: false,
        pins,
        points: Vec::new(),
        beside: Vec::new(),
        terminals_from: ecad_electrical::plc::terminals::Source::Counted,
        text: None,
        state: ecad_electrical::plc::ChannelState::Spare,
        drawn: false,
        place: None,
        page: None,
        at: None,
        targets: Vec::new(),
        wire: None,
        landed: Vec::new(),
        plc_variable: None,
        safe: None,
        safe_default: None,
        safe_fixed: None,
        test_pulse: None,
        safety: None,
        range: None,
        signal: None,
        mixed: false,
        not_used: false,
        filler: None,
        more: 0,
        test: Default::default(),
    };
    let one = row(vec![(ecad_model::ChannelRole::In, "4".into())]);
    let two = row(vec![(ecad_model::ChannelRole::Plus, "1".into()), (ecad_model::ChannelRole::Minus, "5".into())]);
    let cases: Vec<(&Row, ecad_widgets::table::ColumnId, &str, Option<&str>)> = vec![
        (&one, list::TEXT, "Pump", Some(r#""text":"Pump""#)),
        (&one, list::TEXT, "  ", Some(r#""text":null"#)),
        (&one, list::ADDRESS, "I9.9*", Some(r#""address":"I9.9""#)),
        (&one, list::ADDRESS, "", Some(r#""address":null"#)),
        (&one, list::PINS, "7", Some(r#""pins":{"in":"7"}"#)),
        (&two, list::PINS, "+:2 -:6", Some(r#""pins":{"+":"2","-":"6"}"#)),
        (&two, list::PINS, "2", None),
        (&two, list::PINS, "x:2", None),
        (&one, list::STATE, "used", None),
    ];
    for (r, col, value, want) in cases {
        let line = list::edit_line(r, col, value);
        match want {
            Some(w) => assert!(line.as_deref().is_some_and(|l| l.starts_with("plcchannel ") && l.contains(w)), "{value}: {line:?}"),
            None => assert!(line.is_none(), "{value}: {line:?}"),
        }
    }
}

/// Edit the cell under the table's cursor: Enter, select all, type `text`, Enter.
fn edit(h: &mut H, label: &str, text: &str) {
    use eframe::egui::{Event, Key, Modifiers};
    // The table has the keyboard (a click in it gives it; here the strip was clicked last).
    let id = view(h).table.id();
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(1);
    crate::pages::project_panel::key(h, Key::Enter, Modifiers::NONE);
    let field = h.get_by_label(label);
    field.focus();
    h.run_steps(1);
    h.event(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.event(Event::Text(text.into()));
    h.run_steps(1);
    crate::pages::project_panel::key(h, Key::Enter, Modifiers::NONE);
    h.run_steps(2);
}

/// Screenshots of the I/O list sheet and the node sheet, for a person to look at (only when `ECAD_TESTER_SHOTS` names
/// a folder and a wgpu adapter exists; nothing is asserted about the pictures).
#[test]
fn screenshots_of_the_io_and_node_sheets() {
    let Some(_) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    fixture(&mut h);
    let di = tagged(&mut h, "-N01S01").hex();
    ok(&mut h, &format!(r#"partset {{"device":"{di}","manufacturer":"Maker","manufacturer_part_no":"DI-16-24V"}}"#));
    for (name, kind) in [("051-node-sheet.png", "plcnodes"), ("051-iolist-sheet.png", "I/O list")] {
        let what = if kind == "I/O list" { "report" } else { "generated" };
        ok(&mut h, &format!(r#"newpage {{"{what}":"{kind}"}}"#));
        h.state_mut().set_workspace(Workspace::Draw);
        h.state_mut().zoom_to_drawing();
        h.run_steps(6);
        take(&h, &deltas, name);
    }
    // The I/O sheet's first table, readable (the page on screen is the I/O list).
    let page = doc(&mut h).page_order().last().copied().unwrap();
    h.state_mut().goto_place(page, ecad_model::Pt::new(130.0, 240.0));
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(190.0, 205.0), height: 230.0 });
    }
    h.run_steps(6);
    take(&h, &deltas, "051-iolist-sheet-zoom.png");
}

/// Screenshots of the slots on the page (only with `ECAD_TESTER_SHOTS`): the DI slot fenced on eight wires 20 mm
/// apart, its body moved to the run's end, and the DQ slot's own page, at 180°.
#[test]
fn screenshots_of_the_slots_on_the_page() {
    let Some(_) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    fixture(&mut h);
    let di = tagged(&mut h, "-N01S01").hex();
    ok(&mut h, &format!(r#"partset {{"device":"{di}","manufacturer":"Maker A","manufacturer_part_no":"DI-16-24V"}}"#));
    ok(&mut h, r#"plcpage {"slot":"-N01S02"}"#);
    let d = doc(&mut h);
    let (first, last) = (d.page_order()[0], *d.page_order().last().unwrap());
    let view = |h: &mut H, x: f64, y: f64, height: f64| {
        if let Ok(st) = h.state_mut().cad.session.state_mut() {
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(x, y), height });
        }
        h.run_steps(6);
    };
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().show_page(first).unwrap();
    view(&mut h, 130.0, 90.0, 150.0);
    take(&h, &deltas, "051-di-slot.png");
    h.state_mut().show_page(last).unwrap();
    view(&mut h, 210.0, 150.0, 300.0);
    take(&h, &deltas, "051-dq-slot.png");
}
