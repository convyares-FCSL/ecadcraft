//! What a row of the Terminals table offers on the demo: joining a line that ends on nothing, where a sheet starts,
//! hiding a jumper bar, and a part of its own.

use super::strip_tags_on_the_demo::{demo_page, demo_page_with, terminals, wires};
use crate::canvas::mouse::{Deltas, doc, shot};
use crate::common::ById;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_app::terminal_strips::plan::PlanRow;
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::terminal_strips::strip_model::BlockRow;
use ecad_model::DeviceId;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

type H = Harness<'static, App>;

/// Terminals ▸ Strips showing `strip`.
fn show(h: &mut H, strip: DeviceId) {
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(6);
    h.state_mut().show_plan(Some(strip));
    h.run_steps(6);
}

/// The table's row of terminal `label` of the strip shown.
fn row(h: &H, strip: DeviceId, label: &str) -> BlockRow {
    let v = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().strip, Some(strip));
    let row = v.table.view.visible_keys().into_iter().find_map(|k| match v.source.row(k) {
        Some(PlanRow::Block { row, .. }) if row.label == label => Some(BlockRow::clone(row)),
        _ => None,
    });
    row.expect("a row")
}

/// Right-click the row of the terminal whose name has `terminal` in it, and pick `item` of its menu.
fn pick(h: &mut H, terminal: &str, item: &str) {
    h.query_all_by_label_contains(terminal).next().expect("the terminal's row").click_secondary();
    h.run_steps(4);
    // The ribbon, above the menu, may have a button of the same name.
    h.query_all_by_label(item).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("on the menu").click();
    h.run_steps(8);
}

/// Join it joins a line that ends on another line at once; one that ends on nothing is shown, and the next click lands it.
#[test]
fn join_it_joins_an_open_line_or_waits_for_where_it_goes() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [200, 110, 200, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    let far = terminals(&mut h, [190, 160], [210, 160], json!({}));
    // A line across the first one's top end that is not joined to it.
    h.state_mut().cad.run("wire", json!({"points": [[60, 210], [140, 210]], "join": false})).unwrap();
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 2, "above and below the terminal");

    h.query_all_by_label("Join it").next().expect("the button of clamp 1").click();
    h.run_steps(6);
    let d = doc(&mut h);
    let on_a_line = |r: &ecad_model::Route| r.ends.iter().any(|e| matches!(e, ecad_model::RouteEnd::On { .. }));
    assert!(d.routes().values().any(on_a_line), "the line lands on the one it lay on");

    // The line below ends on nothing: its page shows and Connect waits for the point.
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 1);
    h.query_all_by_label("Join it").next().expect("the button of clamp 2").click();
    h.run_steps(6);
    assert!(h.state().cad.session.running.is_some(), "waiting for the connection point");
    let side = d.connection_points_of(far).find(|(t, _)| d.routes_at(*t).next().is_none()).expect("a side with no line").0;
    let to = ecad_model::connectivity::derive::connection_point_position(&d, page, side).unwrap();
    h.state_mut().cad.session.input(Input::Point(Vec2::new(to.x, to.y))).unwrap();
    h.state_mut().cad.session.cancel();
    h.run_steps(4);
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 0);
}

/// A right-click on a terminal starts a new sheet of its plan there, and takes it back.
#[test]
fn a_terminals_menu_starts_a_new_sheet_of_the_plan() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    h.state_mut().cad.run("strip", json!({"strip": strip.hex(), "offer": "4"})).unwrap();
    show(&mut h, strip);
    pick(&mut h, ":3", "Start a new sheet of the plan here");
    assert!(row(&h, strip, "3").new_sheet);
    pick(&mut h, ":3", "No new sheet of the plan here");
    assert!(!row(&h, strip, "3").new_sheet);
}

/// A jumper bar is hidden from its terminal's menu or from its line's wheel, still joins its terminals, and is shown again
/// from the menu.
#[test]
fn a_jumper_bar_is_hidden_and_shown_by_a_right_click() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210]]);
    let strip = terminals(&mut h, [90, 160], [150, 160], json!({}));
    h.state_mut().cad.run("jumperbar", json!({"strip": strip.hex(), "positions": "1-2"})).unwrap();
    let bar = |h: &mut H| doc(h).devices()[&strip].device_type.as_strip().unwrap().jumper_bars[&1].clone();
    let lines = |h: &mut H| ecad_electrical::terminal_strips::jumper_bars::parts_on_page(&doc(h), page).len();
    assert!(bar(&mut h).shown && lines(&mut h) > 0);

    show(&mut h, strip);
    pick(&mut h, ":1", "Hide jumper bar 1-2 on the pages");
    assert!(!bar(&mut h).shown && lines(&mut h) == 0);
    assert_eq!(bar(&mut h).ends.len(), 2);
    pick(&mut h, ":1", "Show jumper bar 1-2 on the pages");
    assert!(bar(&mut h).shown && lines(&mut h) > 0);

    // Its line, away from the terminals.
    h.state_mut().show_page(page).unwrap();
    h.run_steps(6);
    let t = ecad_engine::pointer::kind::under_cursor(&h.state().cad.session, Vec2::new(120.0, 160.0)).unwrap();
    assert_eq!((t.component, t.jumper_bar), (Some(strip), Some(1)));
    let hide = ecad_app::commands::actions::wheel_for(&t).into_iter().flatten().find(|a| a.id == "jumper.hide").expect("on its wheel");
    h.state_mut().run_action(hide, Some(&t), None).unwrap();
    assert!(!bar(&mut h).shown);
}

/// A part number typed in a terminal's Properties is that terminal's alone; cleared, it is its type's again.
#[test]
fn a_part_typed_in_a_terminals_properties_is_that_terminals_alone() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210]]);
    let strip = terminals(&mut h, [90, 160], [150, 160], json!({}));
    h.state_mut().cad.run("strippart", json!({"strip": strip.hex(), "item": "feedthrough", "manufacturer_part_no": "TB-2"})).unwrap();
    show(&mut h, strip);
    h.query_all_by_label_contains(":2").next().expect("the terminal's row").click();
    h.run_steps(6);
    let number = "ecad.project.detail.part.0.manufacturer_part_no";
    // Its type and its part number are each a column.
    let columns = |h: &H, l: &str| {
        use ecad_widgets::table::TableSource as _;
        let source = &h.state().dialogs.reports.as_ref().unwrap().connection_points.source;
        let is = |k: &_| matches!(source.row(*k), Some(PlanRow::Block { row, .. }) if row.label == l);
        let k = source.keys().iter().copied().find(|k| k.0 == strip && is(k)).unwrap();
        let words = ecad_widgets::table::Words::default();
        let of = |name: &str| source.columns().iter().find(|c| c.title == name).map(|c| source.cell(k, c.id).text(&words).into_owned()).unwrap();
        (of("Terminal type"), of("Manufacturer Part No"))
    };
    assert_eq!(h.get_by_id(number).accesskit_node().value().as_deref(), Some("TB-2"), "its type's");
    let own = |h: &H, l: &str| row(h, strip, l).part.and_then(|p| p.manufacturer_part_no().map(str::to_string));
    crate::reports::part_lines::type_into(&mut h, number, "TB-4");
    assert_eq!((own(&h, "1"), own(&h, "2")), (None, Some("TB-4".to_string())));
    let (one, two) = (columns(&h, "1"), columns(&h, "2"));
    assert_eq!((one.1.as_str(), two.1.as_str()), ("TB-2", "TB-4"));
    assert!(one.0 == two.0 && !one.0.is_empty() && one.0 != one.1, "both are of one type: {one:?} {two:?}");
    crate::reports::part_lines::type_into(&mut h, number, "");
    assert_eq!(own(&h, "2"), None);
    assert_eq!(h.get_by_id(number).accesskit_node().value().as_deref(), Some("TB-2"));
}

/// Drag the row whose name has `from` in it onto the one with `to`, in steps as a hand does.
fn drag(h: &mut H, from: &str, to: &str) {
    let at = |h: &H, l: &str| h.query_all_by_label_contains(l).next().expect("the terminal's row").rect().left_center() + egui::vec2(20.0, 0.0);
    let (a, b) = (at(h, from), at(h, to));
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    h.event(egui::Event::PointerMoved(a));
    h.event(button(a, true));
    h.run_steps(2);
    for f in [0.3, 0.7, 1.0] {
        h.event(egui::Event::PointerMoved(a + (b - a) * f));
        h.run_steps(2);
    }
    h.event(button(b, false));
    h.run_steps(8);
}

/// A row dropped on another takes its place, in one step, and stays picked.
#[test]
fn a_terminal_is_dragged_to_its_place_on_the_strip() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210], [180, 110, 180, 210]]);
    let strip = terminals(&mut h, [90, 160], [190, 160], json!({}));
    let points = |h: &mut H| {
        let d = doc(h);
        let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, strip);
        at.iter().map(|p| p.connection_points().min().unwrap()).collect::<Vec<_>>()
    };
    let was = points(&mut h);
    show(&mut h, strip);
    drag(&mut h, ":1", ":3");
    assert_eq!(points(&mut h), [was[1], was[2], was[0]]);
    let v = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    let picked = v.table.selection.cursor().and_then(|k| v.source.row(k));
    assert!(matches!(picked, Some(PlanRow::Block { row, .. }) if row.label == "3"), "{picked:?}");
    h.state_mut().cad.run("undo", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(points(&mut h), was);
}

/// A terminal selected on the page is swapped from Draw's Terminal list, and from its row's menu.
#[test]
fn a_terminal_is_swapped_from_the_page_and_from_its_row() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    let above = |h: &mut H| {
        let d = doc(h);
        let at = |t| ecad_model::connectivity::derive::connection_point_position(&d, page, t).unwrap().y;
        let on = |t: &ecad_model::ConnectionPointId| d.routes_at(*t).next().is_some();
        let t = d.connection_points_of(strip).map(|(t, _)| t).filter(on).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
        ecad_electrical::terminal_strips::terminal_blocks::level_of(&d, t).1
    };
    assert_eq!(above(&mut h), 1);
    let t = ecad_engine::pointer::kind::under_cursor(&h.state().cad.session, Vec2::new(100.0, 160.0)).unwrap();
    let swap = ecad_app::commands::actions::find("terminal_block.swap").unwrap();
    h.state_mut().run_action(swap, Some(&t), None).unwrap();
    assert_eq!(above(&mut h), 2);
    show(&mut h, strip);
    pick(&mut h, ":1", "Swap top and bottom");
    assert_eq!(above(&mut h), 1);
}

/// Demote and Promote on the ribbon make a terminal a level of the one before it and back; on a fuse terminal Promote makes
/// it a device.
#[test]
fn promote_and_demote_change_the_picked_terminal() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210], [180, 110, 180, 210]]);
    let strip = terminals(&mut h, [90, 160], [150, 160], json!({}));
    terminals(&mut h, [170, 160], [190, 160], json!({"strip": strip.hex(), "type": "FUSE"}));
    let types = |h: &mut H| {
        let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&doc(h), strip);
        at.iter().map(|p| p.ty.type_word()).collect::<Vec<_>>()
    };
    show(&mut h, strip);
    let press = |h: &mut H, row: &str, button: &str| {
        h.query_all_by_label_contains(row).next().expect("the terminal's row").click();
        h.run_steps(4);
        crate::shell::on_the_demo::from_panel(h, "Terminal", button);
    };
    press(&mut h, ":2", "Demote");
    assert_eq!(types(&mut h), ["x2", "fuse"]);
    press(&mut h, ":1.2", "Promote");
    assert_eq!(types(&mut h), ["feed-through", "feed-through", "fuse"]);
    let devices = doc(&mut h).devices().len();
    pick(&mut h, ":3", "Make it a device");
    assert_eq!(types(&mut h), ["feed-through", "feed-through"]);
    assert_eq!(doc(&mut h).devices().len(), devices + 1);
}

/// Place by rule puts what the project's rule asks for on the strip picked, and says why when no rule is set.
#[test]
fn place_by_rule_dresses_the_picked_strip() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    show(&mut h, strip);
    let press = |h: &mut H| {
        crate::shell::on_the_demo::from_panel(h, "Strip", "Place by rule");
        doc(h).devices()[&strip].device_type.as_strip().unwrap().items.iter().filter(|i| i.as_accessory().is_some_and(|a| a.by_rule)).count()
    };
    assert_eq!(press(&mut h), 0);
    assert!(h.query_all_by_label_contains("No rule is set").next().is_some(), "it says why");
    h.state_mut().cad.run("setdefault", json!({"key": "terminal_block.rule.end_stops", "level": "project", "value": "yes"})).unwrap();
    h.run_steps(4);
    assert_eq!(press(&mut h), 2);
}

/// Ctrl+V over the Terminals table makes the terminals copied from a spreadsheet, and says so.
#[test]
fn pasted_cells_become_terminals_of_the_strip_shown() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    show(&mut h, strip);
    h.query_all_by_label_contains(":1").next().expect("the terminal's row").click();
    h.run_steps(4);
    h.event(egui::Event::Paste("2\tPE\n3\tFUSE\n9\n2\n".to_string()));
    h.run_steps(8);
    assert_eq!(row(&h, strip, "2").ty.type_word(), "pe");
    assert_eq!(row(&h, strip, "3").ty.type_word(), "fuse");
    assert_eq!(row(&h, strip, "9").ty.type_word(), "feed-through", "a gap in the numbers is kept");
    assert!(h.query_all_by_label_contains("Left out: row 4").next().is_some(), "it says what was not taken");
}

/// What the last frame put on the clipboard.
fn clipboard(h: &H) -> Option<String> {
    let commands = &h.output().platform_output.commands;
    commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
}

/// A picture of the window, when `ECAD_TESTER_SHOTS` names a folder.
fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &std::path::Path::new(&dir).join(name));
    }
}

/// Ctrl+C with rows picked puts them on the clipboard as cells, not what is selected on the page, and Ctrl+V on another
/// strip makes the same terminals there, in one undo step.
#[test]
fn copied_rows_are_cells_and_paste_as_terminals_of_another_strip() {
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = demo_page_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210]]);
    let strip = terminals(&mut h, [90, 160], [150, 160], json!({}));
    let far = h.state_mut().cad.run("stripnew", json!({})).unwrap()["strip"].as_str().unwrap().to_string();
    let far = ecad_model::DeviceId::parse(&far).unwrap();
    h.state_mut().cad.run("strippaste", json!({"strip": strip.hex(), "text": "3\tFUSE\n4\tx2"})).unwrap();
    h.state_mut().cad.run("jumperbar", json!({"strip": strip.hex(), "positions": "1-3"})).unwrap();
    h.state_mut().cad.run("accessory", json!({"strip": strip.hex(), "at": "3", "items": ["end_plate"]})).unwrap();
    show(&mut h, strip);
    h.query_all_by_label_contains(":2").next().expect("the terminal's row").click();
    h.run_steps(4);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(4);
    h.event(egui::Event::Copy);
    h.step();
    let cells = clipboard(&h).expect("the rows");
    let rows: Vec<Vec<&str>> = cells.lines().map(|l| l.split('\t').collect()).collect();
    let at = |name: &str| rows[0].iter().position(|c| *c == name).unwrap_or_else(|| panic!("{name} in {:?}", rows[0]));
    let of = |name: &str| rows[1..].iter().map(|r| r[at(name)]).collect::<Vec<_>>();
    assert_eq!(of("Terminal")[..3], ["1", "2", "3"]);
    assert!(of("Terminal").contains(&"4.1"), "a level says its terminal: {rows:?}");
    assert_eq!(of("Jumper bars, bridges")[..2], ["1-3", "1-3"]);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Copied 6 rows").next().is_some(), "it says so");
    picture(&h, &deltas, "copied.png");

    show(&mut h, far);
    let before = doc(&mut h);
    h.query_all_by_label_contains(":1").next().expect("the terminal's row").click();
    h.run_steps(4);
    h.event(egui::Event::Paste(cells));
    h.run_steps(8);
    let after = doc(&mut h);
    let made = after.devices()[&far].device_type.as_strip().unwrap().clone();
    let types: Vec<String> = ecad_electrical::terminal_strips::accessories::positions(&after, far)
        .iter()
        .map(|l| format!("{l} {}", row(&h, far, l).ty.type_word()))
        .collect();
    assert_eq!(types, ["1 feed-through", "2 feed-through", "3 feed-through", "4 fuse", "5 x2"], "its own 1 stays");
    let bars: Vec<String> = made.jumper_bars.values().map(|j| made.positions_of(j).text()).collect();
    assert_eq!(bars, ["2-4"]);
    assert!(made.items.iter().any(|i| i.as_accessory().is_some()), "the end plate came too");
    assert!(h.query_all_by_label_contains("1 to 4 are now 2 to 5").next().is_some(), "it says what the numbers became");
    picture(&h, &deltas, "pasted.png");
    h.state_mut().cad.run("undo", json!({})).unwrap();
    assert!(doc(&mut h) == before, "one undo");
}

/// The ticks End stop, start; End stop, end; and End plate of a strip's row close it, for every strip picked, in one step
/// (docs/user/terminal-strips.md, "Accessories").
#[test]
fn a_strip_is_closed_by_the_ticks_of_its_row() {
    use ecad_app::terminal_strips::strips::{END_PLATE, END_STOP_END, END_STOP_START};
    use ecad_electrical::terminal_strips::ends::Ends;
    use ecad_widgets::table::TableSource as _;
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = demo_page_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    wires(&mut h, &[[100, 110, 100, 210], [140, 110, 140, 210]]);
    let strip = terminals(&mut h, [90, 160], [150, 160], json!({}));
    let other = h.state_mut().cad.run("stripnew", json!({})).unwrap()["strip"].as_str().unwrap().to_string();
    let other = ecad_model::DeviceId::parse(&other).unwrap();
    show(&mut h, strip);
    let ends = |h: &mut H, c| Ends::of(doc(h).devices()[&c].device_type.as_strip().unwrap());
    let tick = |h: &mut H, c: DeviceId, col| {
        let row = h.state().dialogs.reports.as_ref().unwrap().strip_list.source.keys().iter().position(|k| *k == c).unwrap();
        let of = [END_STOP_START, END_STOP_END, END_PLATE].iter().position(|x| *x == col).unwrap();
        h.query_all_by_label("Tick").nth(3 * row + of).expect("the tick").click();
        h.run_steps(6);
    };
    tick(&mut h, strip, END_STOP_START);
    assert_eq!(ends(&mut h, strip), Ends { end_stop_start: true, ..Ends::default() });
    h.state_mut().dialogs.reports.as_mut().unwrap().strip_list.table.selection.set([strip, other]);
    h.run_steps(2);
    for col in [END_STOP_END, END_PLATE] {
        tick(&mut h, strip, col);
    }
    for c in [strip, other] {
        assert!(ends(&mut h, c).end_stop_end && ends(&mut h, c).end_plate);
    }
    picture(&h, &deltas, "strip-ends.png");
    tick(&mut h, strip, END_PLATE);
    assert!(!ends(&mut h, other).end_plate, "off for both");
    h.state_mut().cad.run("undo", json!({})).unwrap();
    assert!(ends(&mut h, strip).end_plate && ends(&mut h, other).end_plate, "one step");
}
