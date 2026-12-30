//! In the app, Project ▸ PLC as the signal list: the node heading, the tiles' kind words, the slot
//! header, the signal columns with free channels folded, Import PLC variables, Export PLC variables, the slot
//! editor in the right panel, and the footer's overview page. Screenshots when
//! `ECAD_TESTER_SHOTS` names a folder.

use crate::common::ById;
use ecad_app::plc::list::{self, IoView};
use ecad_app::shell::app::App;
use ecad_app::shell::{ListsView, Workspace};
use ecad_app::workspace::ListAction;
use ecad_model::DeviceId;
use ecad_widgets::table::TableSource;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Collect, Deltas};
use crate::pages::project_panel::{doc, head, new_app, ok, take};

type H = Harness<'static, App>;

const TAGS: &str = include_str!("../../../../../tests/fixtures/plc/P56-tags.csv");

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

/// Fixture P56, as `ecad-engine`'s PLC signal tests build it, with the `plcnodes` page added last (no page
/// is added by itself), then page 1 open again.
pub(crate) fn p56(h: &mut H) {
    ok(h, r#"place {"symbol":"plccpu","at":[30,250]}"#);
    for (i, key) in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd"].iter().enumerate() {
        ok(h, &format!(r#"place {{"symbol":"{key}","at":[{},250]}}"#, 70 + 40 * i));
    }
    ok(h, r#"plcaddress {"node":"-N01","style":"percent","output_start":2}"#);
    for i in 0..9 {
        let x = 60 + 20 * i;
        ok(h, &format!(r#"place {{"symbol":"lamp","at":[{x},160]}}"#));
        ok(h, &format!(r#"wire {{"points":[[{x},155],[{x},60]]}}"#));
    }
    ok(h, r#"place {"symbol":"terminal_block","at":[100,130]}"#);
    ok(h, r#"plcchannels {"slot":"-N01S02","from":[55,100],"to":[225,100]}"#);
    let a03 = [
        ("Fan_On", "Fan contactor on"),
        ("Heater_On", "Heater relay on"),
        ("Valve_Inlet", "Inlet valve open"),
        ("Valve_Drain", "Drain valve open"),
        ("Lamp_Fault", "Fault lamp"),
        ("Lamp_Auto", "Automatic mode lamp"),
        ("Horn", "Alarm horn"),
        ("Pump2_Run", "Standby pump contactor"),
        ("Dosing_On", "Dosing pump on"),
    ];
    for (ch, (tag, text)) in a03.iter().enumerate() {
        ok(h, &format!(r#"plcchannel {{"slot":"-N01S02","channel":{ch},"plc_variable":"{tag}","text":"{text}"}}"#));
    }
    let (a02, a03) = (tagged(h, "-N01S01").hex(), tagged(h, "-N01S02").hex());
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"description","value":"Outputs, pumps and valves"}}"#));
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"plc.signal","value":"relay"}}"#));
    ok(h, &format!(r#"setprop {{"device":"{a02}","key":"plc.signal","value":"dc24v"}}"#));
    // A PLC slot with its main part and a front connector; the control function from the page
    // and the cabinet from a location box drawn round the node.
    ok(h, &format!(r#"partset {{"device":"{a03}","manufacturer":"Generic","manufacturer_part_no":"DQ16-R-2A"}}"#));
    ok(
        h,
        &format!(
            r#"partline {{"device":"{a03}","add":{{"description":"Front connector","manufacturer_part_no":"FC-20-S","manufacturer":"Generic"}}}}"#
        ),
    );
    ok(h, r#"pageprops {"function":"=CTRL"}"#);
    ok(h, &format!(r#"setfunction {{"device":"{a03}","value":"=CTRL"}}"#));
    ok(h, r#"locationbox {"location":"+CAB1","corners":[[10,200],[300,320]]}"#);
    let first = doc(h).page_order()[0].hex();
    ok(h, r#"newpage {"generated":"plcnodes"}"#);
    ok(h, &format!(r#"openpage {{"page":"{first}"}}"#));
}

fn show_plc(h: &mut H) {
    h.state_mut().show_list(ListsView::Plc);
    h.run_steps(4);
}

fn view(h: &H) -> &IoView {
    &h.state().dialogs.reports.as_ref().expect("Project ▸ PLC opens Reports' models").io
}

fn act(h: &mut H, a: ListAction) {
    let out = h.state_mut().dialogs.reports.as_mut().and_then(|r| r.io.handle(a));
    assert!(out.is_none(), "answered by the view: {out:?}");
    h.run_steps(4);
}

fn tagged(h: &mut H, tag: &str) -> DeviceId {
    ecad_electrical::devices::tags::device_named(&doc(h), tag).unwrap_or_else(|e| panic!("{tag}: {e}"))
}

pub(crate) fn import(h: &mut H) {
    let line = format!("plcimport {}", json!({"text": TAGS, "name": "P56-tags.csv"}));
    ok(h, &line);
    h.run_steps(4);
}

#[test]
fn project_plc_shows_the_node_the_slot_and_its_signal_list() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    let a03 = tagged(&mut h, "-N01S02");

    // A: the node heading and the tiles.
    let v = view(&h);
    assert!(v.slots_line.contains("05 / 32"), "its five slots beside the CPU: {}", v.slots_line);
    assert_eq!(v.strip[2].kind, "16 outputs, relay");
    assert_eq!(v.strip[2].lines, ["Outputs, pumps and valves"]);
    assert_eq!(v.strip[1].kind, "16 inputs, 24 V");
    assert_eq!(v.strip[6].head, "Slot 6", "the free slot says which it is");
    assert!(v.strip[6].dashed && v.strip[6].title.is_empty(), "and has no tag");
    assert!(view(&h).book_page.is_some(), "the overview page is in the book");

    // B: -N01S02 selected: the slot named in the Channels head, the columns, every channel listed.
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let v = view(&h);
    assert_eq!(v.source.only(), Some(a03));
    let head = v.head.clone().unwrap();
    assert_eq!(head.title, "Slot: 2, Tag: -N01S02, Desc: Outputs, pumps and valves");
    assert_eq!(head.page.as_ref().map(|(_, n)| n.as_str()), Some("1"), "it is drawn in detail there");
    let titles: Vec<&str> = v.source.columns().iter().map(|c| c.title.as_ref()).collect();
    assert_eq!(
        titles,
        [
            "Ch",
            "Address",
            "PLC variable",
            "Description",
            "Channel type",
            "Signal",
            "Min",
            "Max",
            "Unit",
            "Safe state",
            "Safety",
            "Test pulse",
            "Not used",
            "Terminals",
            "Drives",
            "Checks",
            "Page"
        ],
        "no PLC or Test column"
    );
    assert_eq!((v.source.total, v.source.folded), (16, 0), "every channel of the slot is listed, free ones too");
    let r2 = v.source.row((a03, 2)).unwrap();
    assert!(list::edit_line(r2, list::PLC_VARIABLE, "Valve_In").is_some_and(|l| l.contains(r#""plc_variable":"Valve_In""#)));
    assert!(list::edit_line(r2, list::SAFE, "On").is_some_and(|l| l.contains(r#""safe":"On""#)));
    let r9 = v.source.row((a03, 9)).unwrap();
    assert_eq!(list::edit_line(r9, list::PLC_VARIABLE, ecad_electrical::plc::iolist::FREE), None, "the placeholder is not a tag");
    assert!(h.query_by_id("ecad.plc.slot.editor.tag").is_some(), "the right panel edits the slot");

    // G: Import PLC variables fills tags and descriptions, one transaction.
    let before = head_of(&mut h);
    import(&mut h);
    assert_eq!(head_of(&mut h), before + 1, "one transaction");
    let v = view(&h);
    assert_eq!(v.source.row((a03, 2)).and_then(|r| r.plc_variable.clone()).as_deref(), Some("Valve_In"));
    assert_eq!(v.source.row((a03, 12)).and_then(|r| r.plc_variable.clone()).as_deref(), Some("Spare_Out4"));
    assert!(!v.source.is_free((a03, 12)), "a channel that took a tag is no longer free");
    take(&h, &deltas, "056-plc.png");

    // The light theme of the list.
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
    h.run_steps(4);
    take(&h, &deltas, "056-plc-light.png");
}

/// Pick `option` in the slot's Type list.
fn pick_type(h: &mut H, option: &str) {
    h.get_by_id("ecad.plc.slot.editor.type").click();
    h.run_steps(4);
    h.get_by_label(option).click();
    h.run_steps(4);
}

fn head_of(h: &mut H) -> u64 {
    head(h)
}

#[test]
fn importing_an_io_list_from_the_path_row_is_one_transaction_and_refusals_stay_in_the_row() {
    let tmp = tempfile::Builder::new().prefix("ecad-056-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    // The import then visibly brings channel 2's tag back.
    ok(&mut h, r#"plcchannel {"slot":"-N01S02","channel":2,"plc_variable":null}"#);
    let file = dir.join("P56-tags.csv");
    std::fs::write(&file, TAGS).unwrap();
    // A file that is not a tag table is refused in the path row, in words, and writes nothing.
    std::fs::write(dir.join("x.csv"), "PK\u{3}\u{4}junk").unwrap();
    let before = head_of(&mut h);
    run_path(&mut h, ListAction::ImportVariables, &dir.join("x.csv"));
    let err = view(&h).path_row.as_ref().and_then(|r| r.error.clone());
    assert_eq!(err.as_deref(), Some(ecad_electrical::plc::tagtable::UNKNOWN));
    assert_eq!(head_of(&mut h), before);
    // The path row, filled in (a screenshot), then the import: one transaction, and
    // the row closes.
    act(&mut h, ListAction::ImportVariables);
    h.state_mut().dialogs.reports.as_mut().unwrap().io.path_row.as_mut().unwrap().path = r"C:\Projects\Pump station\P56-tags.csv".into();
    h.run_steps(4);
    take(&h, &deltas, "056-import-row.png");
    run_path(&mut h, ListAction::ImportVariables, &file);
    take(&h, &deltas, "056-import-done.png");
    assert_eq!(head_of(&mut h), before + 1);
    assert!(view(&h).path_row.is_none(), "done: the row closes");
}

/// Open the path row with `a`, give it `path`, press its OK, and run what it asks.
fn run_path(h: &mut H, a: ListAction, path: &std::path::Path) {
    act(h, a);
    h.state_mut().dialogs.reports.as_mut().unwrap().io.path_row.as_mut().unwrap().path = path.to_string_lossy().into_owned();
    let run = h.state_mut().dialogs.reports.as_mut().and_then(|r| r.io.handle(ListAction::PathOk));
    let Some(ListAction::Run(line)) = run else { panic!("{run:?}") };
    let refusal = h.state_mut().submit_command(&line);
    if let Some(r) = h.state_mut().dialogs.reports.as_mut() {
        r.ran(refusal);
    }
    h.run_steps(4);
}

#[test]
fn the_slot_editor_edits_type_id_node_slot_parts_and_start() {
    use ecad_app::plc::slot_editor::field_line;
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let a03 = tagged(&mut h, "-N01S02");
    // A slot's Identity: what a device has, then its type, its node, its slot and where its addresses start.
    for label in ["tag", "description", "type", "node", "slot", "output_start"] {
        assert!(h.query_by_id(&format!("ecad.plc.slot.editor.{label}")).is_some(), "{label}");
    }
    assert!(h.query_by_id("ecad.project.detail.part").is_some(), "its parts are picked from one line, as a device's are");
    // The slot's Parts: the main part (what the slot is, maker and part number, `main part`),
    // then the front connector, each with its quantity; Function and Location with their source.
    let info = ecad_app::plc::slot_editor::info(h.state_mut(), 2).unwrap();
    let rows: Vec<_> = info.parts.iter().map(|r| (r.description.clone().unwrap_or_default(), r.qty.clone(), r.note.clone())).collect();
    assert_eq!(
        rows,
        [
            ("16 outputs, relay".to_string(), "\u{d7}1".to_string(), Some("main part".to_string())),
            ("Front connector".to_string(), "\u{d7}1".to_string(), None),
        ]
    );
    assert_eq!(info.function, ("=CTRL".to_string(), "from page"));
    assert_eq!(info.location, ("+CAB1".to_string(), "from box"));
    assert!(ecad_app::plc::slot_editor::part_rows(Vec::new(), None, None, "Output slot".into()).is_empty(), "none yet only with no part");
    // The commands the fields run, each one transaction.
    let before = head_of(&mut h);
    for (key, value) in [("description", "Outputs, pumps"), ("manufacturer", "Acme"), ("manufacturer_part_no", "DQ16-R-2B"), ("slot", "7")] {
        let line = field_line(a03, key, value).unwrap();
        ok(&mut h, &line);
    }
    assert_eq!(head_of(&mut h), before + 4);
    let d = doc(&mut h);
    assert_eq!(d.devices()[&a03].get("manufacturer_part_no"), Some("DQ16-R-2B"));
    let ecad_model::DeviceType::PlcSlot(m) = &d.devices()[&a03].device_type else { panic!("a module") };
    assert_eq!(m.slot_number, Some(7), "the slot is the module's field");
    // An accessory (the front connector) as a part line.
    ok(
        &mut h,
        &format!(
            "partline {}",
            json!({"device": a03.hex(), "add": {"description": "Front connector, 20-pin, screw", "manufacturer_part_no": "FC-20-S"}})
        ),
    );
    let parts = ecad_electrical::reports::bom::part_set(&doc(&mut h), a03);
    assert_eq!(parts.len(), 3, "the main part and the two accessories: {parts:?}");
    // The type: picking one shows the confirm step, which says what happens to the signals.
    use ecad_electrical::plc::node::SlotKind;
    let before = head_of(&mut h);
    pick_type(&mut h, "AO · analogue outputs");
    assert_eq!(view(&h).slot_editor.pending_type, Some(ecad_model::objects::plc::PlcType::AnalogOut));
    let confirm = "Change -N01S07 to an AO slot? Its channels become analogue outputs (they were digital outputs); PLC variables and descriptions stay. It keeps its 16 channels.";
    assert!(h.query_by_label(confirm).is_some(), "the confirm step says what changes");
    assert_eq!(head_of(&mut h), before, "nothing yet");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert_eq!(head_of(&mut h), before);
    assert_eq!(ecad_electrical::plc::slot_kind_of(&doc(&mut h), a03), Some(SlotKind::Dq));
    // Changed: one transaction; tags and descriptions stay.
    pick_type(&mut h, "DI · digital inputs");
    h.get_by_label("Change PLC type").click();
    h.run_steps(4);
    assert_eq!(head_of(&mut h), before + 1);
    assert_eq!(ecad_electrical::plc::slot_kind_of(&doc(&mut h), a03), Some(SlotKind::Di), "the slot is now a DI slot");
    let d = doc(&mut h);
    let ecad_model::DeviceType::PlcSlot(m) = &d.devices()[&a03].device_type else { panic!("a module") };
    assert_eq!(m.channel(2).and_then(|c| c.plc_variable.as_ref()).map(|t| t.as_str()), Some("Valve_Inlet"));
    assert_eq!(ecad_electrical::fields::plc_start("%Q4.0"), Ok(Some(4)));
    assert_eq!(ecad_electrical::fields::plc_start("IW64"), Ok(Some(64)));
    assert_eq!(ecad_electrical::fields::plc_start(""), Ok(None), "empty unpins");
    // The app passes the text; the command refuses what is not a slot.
    assert!(field_line(a03, "slot", "x").is_some_and(|l| l.contains(r#""slot_number":"x""#)));
    take(&h, &deltas, "056-slot-editor.png");
}

#[test]
fn export_tags_writes_the_node_and_changes_nothing() {
    let tmp = tempfile::Builder::new().prefix("ecad-056-x-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let file = dir.join("out.csv");
    let before = head_of(&mut h);
    act(&mut h, ListAction::ExportVariables);
    let row = view(&h).path_row.clone().unwrap();
    assert!(row.path.ends_with("PLC variables.csv"), "{}", row.path);
    h.state_mut().dialogs.reports.as_mut().unwrap().io.path_row.as_mut().unwrap().path = file.to_string_lossy().into_owned();
    let run = h.state_mut().dialogs.reports.as_mut().and_then(|r| r.io.handle(ListAction::PathOk));
    let Some(ListAction::Run(line)) = run else { panic!("{run:?}") };
    assert!(line.starts_with("plcexport "), "{line}");
    ok(&mut h, &line);
    assert_eq!(head_of(&mut h), before, "export records nothing");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("Valve_Inlet,%Q2.2,Bool,Inlet valve open,'-N01S02,2,Off,'-P03:X2,"), "{text}");
}

#[test]
fn the_node_sheet_prints_the_new_tile_lines() {
    let Some(_) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    let d = doc(&mut h);
    let nodes: Vec<_> = d
        .page_order()
        .iter()
        .copied()
        .filter(|p| ecad_electrical::pages::generated::kind_of(&d, *p) == Some(ecad_model::GenKind::PlcNodes))
        .collect();
    assert_eq!(nodes.len(), 1, "one node page, the one the fixture added");
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().show_page(nodes[0]).unwrap();
    h.run_steps(2);
    h.state_mut().zoom_to_drawing();
    h.run_steps(6);
    take(&h, &deltas, "056-node-sheet.png");
}

/// The button of a PLC variable given twice opens that channel's cell for typing, from another node and from a later
/// page of the table; the button of any other PLC check carries out the command it names.
#[test]
fn a_plc_checks_button_does_what_it_says() {
    use ecad_electrical::checks::Fix;
    use ecad_electrical::plc::PlcFix;
    let mut h = harness(Deltas::default());
    p56(&mut h);
    let (one, two) = (tagged(&mut h, "-N01S01"), tagged(&mut h, "-N01S02"));
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"plc.ch.7.plc_variable","value":"Fan_On"}}"#, two.hex()));
    // Two slots in one place.
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"plc.slot_number","value":"3"}}"#, one.hex()));
    // Another node is the one shown.
    ok(&mut h, r#"place {"symbol":"plccpu","at":[330,250]}"#);
    show_plc(&mut h);
    act(&mut h, ListAction::Chip(1));
    assert!(view(&h).tiles.iter().all(|t| t.slot() != Some(two)));
    h.state_mut().show_checks();
    h.run_steps(4);
    let rows = h.state().panel.checks.rows().to_vec();
    let mut seen = 0;
    for f in rows.iter().filter_map(|r| r.check.fix).filter(|f| matches!(f, Fix::Plc(_, p) if !matches!(p, PlcFix::Rename(_)))) {
        let p = h.state().project().expect("open").clone();
        let commands = p
            .configure(&mut h.state_mut().cad.session, |p| {
                let d = p.ledger.document();
                ecad_electrical::reports::accessory_fix_commands(d, p.derived().plc(d), f)
            })
            .unwrap();
        let names = ecad_app::checks::list::fix_names(f);
        assert_eq!(names.len(), commands.len(), "{names:?} {commands:?}");
        for (n, c) in names.iter().zip(&commands) {
            assert_eq!(n.split(' ').next(), c.0.split(' ').next(), "the button names its command");
        }
        seen += 1;
    }
    assert!(seen > 0, "no PLC check to try");
    let row = rows.iter().find(|r| matches!(r.check.fix, Some(Fix::Plc(c, PlcFix::Rename(7))) if c == two)).expect("Fan_On twice").clone();
    h.state_mut().panel.checks.table.query = row.check.which();
    h.run_steps(3);
    let name = ecad_app::checks::list::fix_names(row.check.fix.unwrap()).remove(0);
    h.get_all_by_label(&name).next().unwrap().click();
    h.run_steps(6);
    let v = view(&h);
    let e = v.table.edit.as_ref().expect("its cell is open");
    assert_eq!((e.key, e.col), ((two, 7), list::PLC_VARIABLE));
    assert!(v.source.keys().contains(&e.key), "and on the page shown");
}
