//! In the app, Project ▸ PLC as the signal list: the rack heading, the tiles' kind words, the card
//! header, the signal columns with free channels folded, Import an I/O list, Export tags, the card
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
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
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

/// Fixture P56, as `ecad-engine`'s PLC signal tests build it, with the `plcrack` page added last (no page
/// is added by itself), then page 1 open again.
pub(crate) fn p56(h: &mut H) {
    ok(h, r#"place {"symbol":"plccpu","at":[30,250]}"#);
    for (i, key) in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd"].iter().enumerate() {
        ok(h, &format!(r#"place {{"symbol":"{key}","at":[{},250]}}"#, 70 + 40 * i));
    }
    ok(h, r#"plcaddress {"rack":"-A01","style":"percent","output_start":2}"#);
    for i in 0..9 {
        let x = 60 + 20 * i;
        ok(h, &format!(r#"place {{"symbol":"lamp","at":[{x},160]}}"#));
        ok(h, &format!(r#"wire {{"points":[[{x},155],[{x},60]]}}"#));
    }
    ok(h, r#"place {"symbol":"terminal_block","at":[100,130]}"#);
    ok(h, r#"plcchannels {"card":"-A03","from":[55,100],"to":[225,100]}"#);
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
        ok(h, &format!(r#"plcchannel {{"card":"-A03","channel":{ch},"tag":"{tag}","text":"{text}"}}"#));
    }
    let (a02, a03) = (tagged(h, "-A02").hex(), tagged(h, "-A03").hex());
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"description","value":"Outputs, pumps and valves"}}"#));
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"plc.signal","value":"relay"}}"#));
    ok(h, &format!(r#"setprop {{"device":"{a02}","key":"plc.signal","value":"dc24v"}}"#));
    // A PLC card with its main part and a front connector; the control function from the page
    // and the cabinet from a location box drawn round the rack.
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"maker","value":"Generic"}}"#));
    ok(h, &format!(r#"setprop {{"device":"{a03}","key":"part_number","value":"DQ16-R-2A"}}"#));
    ok(h, &format!(r#"partline {{"device":"{a03}","add":{{"description":"Front connector","part_number":"FC-20-S","maker":"Generic"}}}}"#));
    ok(h, r#"pageprops {"function":"=CTRL"}"#);
    ok(h, &format!(r#"setfunction {{"device":"{a03}","value":"=CTRL"}}"#));
    ok(h, r#"locationbox {"location":"+CAB1","corners":[[10,200],[300,320]]}"#);
    let first = doc(h).page_order()[0].hex();
    ok(h, r#"newpage {"generated":"plcrack"}"#);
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
    doc(h).components_tagged(tag).first().copied().unwrap_or_else(|| panic!("{tag}"))
}

pub(crate) fn import(h: &mut H) {
    let line = format!("plcimport {}", json!({"text": TAGS, "name": "P56-tags.csv"}));
    ok(h, &line);
    h.run_steps(4);
}

#[test]
fn project_plc_shows_the_rack_the_card_and_its_signal_list() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    let a03 = tagged(&mut h, "-A03");

    // A: the rack heading and the tiles.
    let v = view(&h);
    assert_eq!(v.rack_title, "Rack 1");
    assert!(v.rack_line.starts_with("-A01 to -A06 \u{b7} 6 of 7 slots used \u{b7} "), "{}", v.rack_line);
    assert_eq!(v.strip[2].kind, "16 outputs, relay");
    assert_eq!(v.strip[2].lines, ["Outputs, pumps and valves"]);
    assert_eq!(v.strip[1].kind, "16 inputs, 24 V");
    assert_eq!(v.strip[6].head, "Slot 6", "the free slot says which it is");
    assert!(v.strip[6].dashed && v.strip[6].title.is_empty(), "and has no tag");
    assert!(view(&h).book_page.is_some(), "the overview page is in the book");

    // B: -A03 selected: the slot named in the Channels head, the columns, every channel listed.
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let v = view(&h);
    assert_eq!(v.source.only(), Some(a03));
    let head = v.head.clone().unwrap();
    assert_eq!(head.title, "Slot: 2, Tag: -A03, Desc: Outputs, pumps and valves");
    assert!(head.words.starts_with("16 channels, 9 in use, drawn in detail on page "), "{}", head.words);
    let titles: Vec<&str> = v.source.columns().iter().map(|c| c.title).collect();
    assert_eq!(
        titles,
        ["Ch", "Address", "Tag", "Description", "Type", "Signal", "Min", "Max", "Unit", "Safe state", "Safety", "Not used", "Drives", "Page"],
        "no PLC or Test column"
    );
    assert_eq!((v.source.total, v.source.folded), (16, 0), "every channel of the slot is listed, free ones too");
    let r2 = v.source.row((a03, 2)).unwrap();
    assert!(list::edit_line(r2, list::TAG, "Valve_In").is_some_and(|l| l.contains(r#""tag":"Valve_In""#)));
    assert!(list::edit_line(r2, list::SAFE, "On").is_some_and(|l| l.contains(r#""safe":"On""#)));
    let r9 = v.source.row((a03, 9)).unwrap();
    assert_eq!(list::edit_line(r9, list::TAG, ecad_electrical::plc::iolist::FREE), None, "the placeholder is not a tag");
    assert!(h.query_by_id("ecad.plc.card.editor.tag").is_some(), "the right panel edits the card");

    // G: Import an I/O list fills tags and descriptions, one transaction.
    let before = head_of(&mut h);
    import(&mut h);
    assert_eq!(head_of(&mut h), before + 1, "one transaction");
    let v = view(&h);
    assert_eq!(v.source.row((a03, 2)).and_then(|r| r.tag.clone()).as_deref(), Some("Valve_In"));
    assert_eq!(v.source.row((a03, 12)).and_then(|r| r.tag.clone()).as_deref(), Some("Spare_Out4"));
    assert!(!v.source.is_free((a03, 12)), "a channel that took a tag is no longer free");
    take(&h, &deltas, "056-plc.png");

    // The light theme of the list.
    h.state_mut().shell.state.theme = ecad_app::shell::state::Theme::Light;
    h.run_steps(4);
    take(&h, &deltas, "056-plc-light.png");
}

/// Pick `option` in the slot's Type list.
fn pick_type(h: &mut H, option: &str) {
    h.get_by_id("ecad.plc.card.editor.type").click();
    h.run_steps(4);
    h.get_by_label(option).click();
    h.run_steps(4);
}

fn head_of(h: &mut H) -> u64 {
    head(h)
}

#[test]
fn importing_an_io_list_from_the_path_row_is_one_transaction_and_refusals_stay_in_the_row() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    // The import then visibly brings channel 2's tag back.
    ok(&mut h, r#"plcchannel {"card":"-A03","channel":2,"tag":null}"#);
    let dir = std::env::temp_dir().join(format!("ecad-056-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("P56-tags.csv");
    std::fs::write(&file, TAGS).unwrap();
    // A file that is not a tag table is refused in the path row, in words, and writes nothing.
    std::fs::write(dir.join("x.csv"), "PK\u{3}\u{4}junk").unwrap();
    let before = head_of(&mut h);
    run_path(&mut h, ListAction::ImportTags, &dir.join("x.csv"));
    let err = view(&h).path_row.as_ref().and_then(|r| r.error.clone());
    assert_eq!(err.as_deref(), Some(ecad_electrical::plc::tagtable::UNKNOWN));
    assert_eq!(head_of(&mut h), before);
    // The path row, filled in (a screenshot), then the import: one transaction, and
    // the row closes.
    act(&mut h, ListAction::ImportTags);
    h.state_mut().dialogs.reports.as_mut().unwrap().io.path_row.as_mut().unwrap().path = r"C:\Projects\Pump station\P56-tags.csv".into();
    h.run_steps(4);
    take(&h, &deltas, "056-import-row.png");
    run_path(&mut h, ListAction::ImportTags, &file);
    take(&h, &deltas, "056-import-done.png");
    assert_eq!(head_of(&mut h), before + 1);
    assert!(view(&h).path_row.is_none(), "done: the row closes");
    let _ = std::fs::remove_dir_all(&dir);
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
fn the_card_editor_edits_type_id_rack_slot_parts_and_start() {
    use ecad_app::plc::card_editor::field_line;
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let a03 = tagged(&mut h, "-A03");
    // A slot's Identity: what a device has, then its type, its node, its slot and where its addresses start.
    for label in ["tag", "description", "type", "rack", "slot", "start"] {
        assert!(h.query_by_id(&format!("ecad.plc.card.editor.{label}")).is_some(), "{label}");
    }
    assert!(h.query_by_id("ecad.project.detail.part").is_some(), "its parts are picked from one line, as a device's are");
    // The card's Parts: the main part (what the card is, maker and part number, `main part`),
    // then the front connector, each with its quantity; Function and Location with their source.
    let info = ecad_app::plc::card_editor::info(h.state_mut(), 2).unwrap();
    let rows: Vec<_> = info.parts.iter().map(|r| (r.description.clone().unwrap_or_default(), r.qty.clone(), r.note.clone())).collect();
    assert_eq!(
        rows,
        [
            ("Output card, 16 outputs, relay".to_string(), "\u{d7}1".to_string(), Some("main part".to_string())),
            ("Front connector".to_string(), "\u{d7}1".to_string(), None),
        ]
    );
    assert_eq!(info.function, ("=CTRL".to_string(), "from page"));
    assert_eq!(info.location, ("+CAB1".to_string(), "from box"));
    assert!(ecad_app::plc::card_editor::part_rows(Vec::new(), None, None, "Output card".into()).is_empty(), "none yet only with no part");
    // The commands the fields run, each one transaction.
    let before = head_of(&mut h);
    for (key, value) in [("description", "Outputs, pumps"), ("maker", "Acme"), ("part_number", "DQ16-R-2B"), ("slot", "7")] {
        let line = field_line(a03, key, value).unwrap();
        ok(&mut h, &line);
    }
    assert_eq!(head_of(&mut h), before + 4);
    let d = doc(&mut h);
    assert_eq!(d.devices()[&a03].get("part_number"), Some("DQ16-R-2B"));
    let ecad_model::DeviceType::PlcModule(m) = &d.devices()[&a03].device_type else { panic!("a module") };
    assert_eq!(m.slot, Some(7), "the slot is the module's field");
    // An accessory (the front connector) as a part line.
    ok(
        &mut h,
        &format!("partline {}", json!({"device": a03.hex(), "add": {"description": "Front connector, 20-pin, screw", "part_number": "FC-20-S"}})),
    );
    let parts = ecad_electrical::reports::bom::part_set(&doc(&mut h), a03);
    assert_eq!(parts.len(), 3, "the main part and the two accessories: {parts:?}");
    // The type: picking one shows the confirm step, which says what happens to the signals.
    use ecad_electrical::plc::rack::CardType;
    let before = head_of(&mut h);
    pick_type(&mut h, "AO · Analogue output card");
    assert_eq!(view(&h).card_editor.pending_type, Some(CardType::Ao));
    let confirm = "Change -A03 to an AO card? Its channels become analogue outputs (they were digital outputs); tags and descriptions stay.";
    assert!(h.query_by_label(confirm).is_some(), "the confirm step says what changes");
    assert_eq!(head_of(&mut h), before, "nothing yet");
    // Nine signals do not fit an AO card's four channels: refused under Type, nothing written.
    h.get_by_label("Change type").click();
    h.run_steps(4);
    assert_eq!(head_of(&mut h), before);
    assert!(h.query_by_label("-A03 has 9 signals; an AO card has 4 channels. Move or remove 5 signals first.").is_some(), "the refusal shows");
    assert_eq!(ecad_electrical::plc::card_type_of(&doc(&mut h), a03), Some(CardType::Dq));
    take(&h, &deltas, "056-card-type-refused.png");
    // DI has room: one transaction; tags and descriptions stay.
    pick_type(&mut h, "DI · Input card");
    h.get_by_label("Change type").click();
    h.run_steps(4);
    assert_eq!(head_of(&mut h), before + 1);
    assert_eq!(ecad_electrical::plc::card_type_of(&doc(&mut h), a03), Some(CardType::Di), "the card is now a DI card");
    let d = doc(&mut h);
    let ecad_model::DeviceType::PlcModule(m) = &d.devices()[&a03].device_type else { panic!("a module") };
    assert_eq!(m.channel(2).and_then(|c| c.tag.as_ref()).map(|t| t.as_str()), Some("Valve_Inlet"));
    assert_eq!(ecad_electrical::fields::plc_start("%Q4.0"), Ok(Some(4)));
    assert_eq!(ecad_electrical::fields::plc_start("IW64"), Ok(Some(64)));
    assert_eq!(ecad_electrical::fields::plc_start(""), Ok(None), "empty unpins");
    // The app passes the text; the command refuses what is not a slot.
    assert!(field_line(a03, "slot", "x").is_some_and(|l| l.contains(r#""slot":"x""#)));
    take(&h, &deltas, "056-card-editor.png");
}

#[test]
fn export_tags_writes_the_rack_and_changes_nothing() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    p56(&mut h);
    show_plc(&mut h);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(4);
    let dir = std::env::temp_dir().join(format!("ecad-056-x-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("out.csv");
    let before = head_of(&mut h);
    act(&mut h, ListAction::ExportTags);
    let row = view(&h).path_row.clone().unwrap();
    assert!(row.path.ends_with("PLC tags.csv"), "{}", row.path);
    h.state_mut().dialogs.reports.as_mut().unwrap().io.path_row.as_mut().unwrap().path = file.to_string_lossy().into_owned();
    let run = h.state_mut().dialogs.reports.as_mut().and_then(|r| r.io.handle(ListAction::PathOk));
    let Some(ListAction::Run(line)) = run else { panic!("{run:?}") };
    assert!(line.starts_with("plcexport "), "{line}");
    ok(&mut h, &line);
    assert_eq!(head_of(&mut h), before, "export records nothing");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("Valve_Inlet,%Q2.2,Bool,Inlet valve open,'-A03,2,Off,'-P03:X2,"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_rack_sheet_prints_the_new_tile_lines() {
    let Some(_) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    p56(&mut h);
    let d = doc(&mut h);
    let racks: Vec<_> =
        d.page_order().iter().copied().filter(|p| ecad_electrical::pages::generated::kind_of(&d, *p) == Some(ecad_model::GenKind::PlcRack)).collect();
    assert_eq!(racks.len(), 1, "one rack page, the one the fixture added");
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().show_page(racks[0]).unwrap();
    h.run_steps(2);
    h.state_mut().zoom_to_drawing();
    h.run_steps(6);
    take(&h, &deltas, "056-rack-sheet.png");
}
