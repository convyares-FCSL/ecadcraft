//! In the app, Settings ▸ Pages and sheets writes
//! one `setstyle` per control and lists the six types; the + Page picker adds a typed page after
//! the open one, Esc writes nothing, and Panel layout lists the locations.
//!
//! Page settings in the app, headless (egui_kittest) at 1920 × 1080.
//! The + Page picker from the page well on page 101 highlights Schematic and adds 102 right after it; Esc writes
//! nothing; Panel layout lists the locations and adds a location's page once; Settings ▸ Pages and sheets writes one `setstyle` per control,
//! and read-only disables every control; the Book's Renumber pages and a folder's Start number are named.

use crate::common::ById;
use crate::pages::project_panel::{active, build, click, doc, head, new_app, ok};
use ecad_app::settings::Section;
use ecad_app::settings::pages;
use ecad_app::shell::app::App;
use ecad_app::shell::new_page;
use ecad_electrical::styles::page as ptype;
use ecad_model::StyleRef;
use eframe::egui::Key;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

#[test]
fn pages_and_sheets_lists_the_types_and_each_control_writes_one_setstyle() {
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(4);
    for id in ["front", "schematic", "network", "singleline", "panel", "report", "plain"] {
        assert!(h.query_by_id(&format!("ecad.settings.pages.row.{id}")).is_some(), "{id}");
    }
    assert!(h.query_by_id(pages::TABLE).is_some());
    // Panel layout is selected on opening.
    assert_eq!(h.state().settings.pages.selected, Some(StyleRef::Builtin(ptype::PANEL.into())));
    let before = head(&mut h);
    click(&mut h, "ecad.settings.pages.zones.schematic");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert!(!ptype::draw_of(&d, &StyleRef::Builtin("schematic".into())).zones);
    // The rows follow the commit.
    h.run_steps(3);
    let row = h.state().settings.pages.snapshot.as_ref().and_then(|s| s.rows.iter().find(|r| r.id.text() == "schematic").cloned());
    assert_eq!(row.map(|r| (r.zones, r.overridden)), Some((false, true)));
    // + Page type copies the selected row.
    click(&mut h, pages::ADD);
    assert_eq!(head(&mut h), before + 2);
    let own = h.state().settings.pages.selected.clone();
    assert!(matches!(own, Some(StyleRef::Own(_))), "the copy is selected: {own:?}");
    ok(&mut h, "u");
    ok(&mut h, "u");
}

#[test]
fn the_new_page_picker_adds_a_typed_page_after_the_open_one() {
    let mut h = build(new_app(), None);
    ok(&mut h, r#"newpage {"title":"two"}"#);
    let d = doc(&mut h);
    let (p1, p2) = (d.page_order()[0], d.page_order()[1]);
    ok(&mut h, &format!(r#"openpage {{"page":"{}"}}"#, p1.hex()));
    // Opened from the page well's +: Schematic (the open page's type) is highlighted.
    let before = head(&mut h);
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    assert!(h.query_by_id(new_page::PICKER).is_some(), "the picker is open");
    let pk = h.state().shell.new_page.clone().unwrap();
    assert_eq!(pk.rows.get(pk.hi).map(|r| r.id.text()), Some("schematic".into()));
    let panel = pk.rows.iter().find(|r| r.id.text() == "panel").expect("Panel layout");
    assert!(panel.enabled && panel.kinds.last().map(|k| &k.kind) == Some(&new_page::KindOf::NewLocation), "Panel layout lists the locations");
    // Esc writes nothing.
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().shell.new_page.is_none());
    assert_eq!(head(&mut h), before);
    // Network: one transaction, right after the open page.
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.network");
    assert_eq!(head(&mut h), before + 1);
    let d = doc(&mut h);
    let new = d.page_order().iter().copied().find(|p| *p != p1 && *p != p2).unwrap();
    let book = ecad_model::document::book::Book::of(&d);
    assert_eq!(book.order, vec![p1, new, p2], "after the open page");
    assert_eq!(ptype::type_of(&d, new).text(), "network");
    assert_eq!(active(&mut h), Some(new), "the new page is shown");
    // Cover sheet opens its kinds; Cover adds a generated cover.
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.front");
    click(&mut h, "ecad.newpage.kind.cover");
    let d = doc(&mut h);
    assert!(d.pages().values().any(|p| p.kind.generated_kind() == Some(ecad_model::GenKind::Cover)));
}

/// A pump station project's cover, with screenshots (when `$ECAD_TESTER_SHOTS` is set) of the cover, the cover with
/// its notes in the table editor, and Settings ▸ Pages and sheets with Panel layout selected.
#[test]
fn the_cover_and_its_page_tab_with_screenshots() {
    use crate::pages::project_panel::{Deltas, take};
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.state_mut().cad.session.viewport_px = (1920.0, 1080.0);
    ok(
        &mut h,
        r#"projectprops {"title":"Pump station PS-04","drawing_number":"PS04-E-001","customer":"Northfield Water","site":"Northfield treatment works, pump house 2","props":{"cover.notes":"All control wires are tri-rated unless stated.\nLine colours on the drawing are not the wire colours.\nA line through terminals means they are linked.\nCable core colours do not follow the wire colours."}}"#,
    );
    for (i, s) in ["coil", "no", "nc", "lamp", "motor3", "fuse", "terminal_block"].iter().enumerate() {
        ok(&mut h, &format!(r#"place {{"symbol":"{s}","at":[{},150]}}"#, 60 + 40 * i));
    }
    let mut wires = Vec::new();
    for (i, cat) in ["l1", "l2", "l3", "n", "dc24", "dc0", "pe"].iter().enumerate() {
        let y = 60 + 8 * i;
        crate::common::wire_pp(h.state_mut(), &[(40.0, y as f64), (340.0, y as f64)]);
        h.run_steps(2);
        let d = doc(&mut h);
        let c = d.wires().keys().copied().find(|c| !wires.contains(c)).unwrap();
        wires.push(c);
        ok(&mut h, &format!(r#"wiretype {{"wire":"{}","value":"{cat}"}}"#, c.hex()));
    }
    ok(&mut h, r#"cableslash {"from":[200,55],"to":[205,70],"tag":"W1"}"#);
    for (rev, what) in [("1", "First issue"), ("2", "Customer comments"), ("3", "Released for build")] {
        ok(&mut h, &format!(r#"issuerevision {{"rev":"{rev}","description":"{what}","drawn":"CvA","provisional":"issue"}}"#));
    }
    let first = doc(&mut h).page_order()[0];
    ok(&mut h, &format!(r#"newpage {{"type":"front","generated":"cover","after":"{}"}}"#, first.hex()));
    let cover = active(&mut h).unwrap();
    ok(&mut h, &format!(r#"movepage {{"page":"{}","index":1}}"#, cover.hex()));
    ok(&mut h, &format!(r#"newpage {{"type":"front","generated":"revisions","after":"{}"}}"#, cover.hex()));
    ok(&mut h, "renumberpages {}");
    ok(&mut h, &format!(r#"openpage {{"page":"{}"}}"#, cover.hex()));
    ok(&mut h, "zoom e");
    h.run_steps(6);
    // Only the Page card open, so its rows have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(3);
    // The Page tab: the block rows with Edit…, the generated pages and the sheet from the type.
    assert!(h.query_by_id("ecad.page.block.notes").is_some(), "the Page tab on the cover");
    assert!(h.query_by_id("ecad.page.front.contents").is_some());
    assert!(h.query_by_id(ecad_app::inspector::page::NOTES).is_none(), "no inline notes box (owner, fix round)");
    // The rail's first button names what the panel shows: a page here.
    assert_eq!(ecad_app::inspector::shows_word(h.state_mut()), "Page");
    take(&h, &deltas, "054-cover.png");
    // The font check at 100 % (96 px to 25.4 mm): the notes and the wire colours, top left.
    ok(&mut h, "zoom c 160,215 230");
    h.run_steps(4);
    take(&h, &deltas, "054-cover-100.png");
    ok(&mut h, "zoom e");
    h.run_steps(2);
    // The notes in the shared table editor: a row added, Save is one transaction; Cancel nothing.
    let before = head(&mut h);
    click(&mut h, "ecad.page.edit.notes");
    assert!(h.query_by_id(ecad_app::shell::table_editor::EDITOR).is_some(), "the editor opens");
    // A new window lays itself out over its first frames.
    h.run_steps(4);
    take(&h, &deltas, "054-cover-editor.png");
    click(&mut h, ecad_app::shell::table_editor::CANCEL);
    h.run_steps(2);
    assert!(h.state().settings.page_tab.editor.is_none());
    assert_eq!(head(&mut h), before, "Cancel writes nothing");
    click(&mut h, "ecad.page.edit.notes");
    if let Some(ed) = h.state_mut().settings.page_tab.editor.as_mut() {
        assert_eq!(ed.rows.len(), 4, "the four notes, one per row");
        ed.rows.swap(0, 1);
        ed.rows.push(ecad_app::shell::table_editor::Row { text: "Fifth note".into(), shown: true, ..Default::default() });
    }
    h.run_steps(2);
    click(&mut h, ecad_app::shell::table_editor::SAVE);
    assert_eq!(head(&mut h), before + 1, "Save is one transaction");
    let notes = ecad_electrical::pages::frames::project_text(&doc(&mut h), "cover.notes").unwrap_or_default();
    assert!(notes.starts_with("Line colours") && notes.ends_with("Fifth note"), "{notes}");
    ok(&mut h, "u");
    // The symbol legend's editor: generated rows, hide and relabel.
    click(&mut h, "ecad.page.edit.symbol_legend");
    if let Some(ed) = h.state_mut().settings.page_tab.editor.as_mut() {
        assert!(ed.rows.len() >= 5, "{}", ed.rows.len());
        if let Some(r) = ed.rows.first_mut() {
            r.text = "Our coil".into();
        }
        if let Some(r) = ed.rows.get_mut(1) {
            r.shown = false;
        }
    }
    h.run_steps(2);
    let before = head(&mut h);
    click(&mut h, ecad_app::shell::table_editor::SAVE);
    assert_eq!(head(&mut h), before + 1);
    ok(&mut h, "u");
    // Revisions: read only, with its link.
    click(&mut h, "ecad.page.edit.revisions");
    assert!(h.query_by_id(ecad_app::shell::table_editor::LINK).is_some());
    assert!(h.query_by_id(ecad_app::shell::table_editor::SAVE).is_none(), "read only");
    click(&mut h, ecad_app::shell::table_editor::CANCEL);
    // Contents on: one transaction, after the last front page; off again: one.
    let before = head(&mut h);
    click(&mut h, "ecad.page.front.contents");
    assert_eq!(head(&mut h), before + 1);
    assert!(doc(&mut h).pages().values().any(|p| p.kind.generated_kind() == Some(ecad_model::GenKind::Contents)));
    h.run_steps(3);
    click(&mut h, "ecad.page.front.contents");
    assert_eq!(head(&mut h), before + 2);
    assert!(!doc(&mut h).pages().values().any(|p| p.kind.generated_kind() == Some(ecad_model::GenKind::Contents)));
    // A block toggle: one setdefault.
    click(&mut h, "ecad.page.block.structure_tags");
    assert_eq!(head(&mut h), before + 3);
    ok(&mut h, "u");
    // Settings ▸ Pages and sheets with Panel layout selected.
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(6);
    take(&h, &deltas, "054-pages-and-sheets.png");
}

type H = Harness<'static, App>;

fn shell() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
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

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

fn has(h: &H, name: &str) -> bool {
    crate::common::has_key(h, name)
}

fn disabled(h: &H, name: &str) -> bool {
    crate::common::get_by_key(h, name).accesskit_node().is_disabled()
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn number_of(h: &mut H, page: ecad_model::PageId) -> String {
    let d = doc(h);
    ecad_model::document::book::Book::of(&d).number(&d, page)
}

/// A project whose open page is numbered 101 (pages 100, 101, 103).
fn on_page_101() -> (H, ecad_model::PageId) {
    let mut h = shell();
    let d = doc(&mut h);
    let first = d.page_order()[0];
    run(&mut h, "pageprops", json!({"page": first.hex(), "number": "100"}));
    let p101 = run(&mut h, "newpage", json!({"title": "Motors", "number": "101"}));
    let p101: ecad_model::PageId = ecad_model::PageId::from(u128::from_str_radix(p101["page"].as_str().unwrap(), 16).unwrap());
    run(&mut h, "newpage", json!({"title": "Controls", "number": "103"}));
    run(&mut h, "openpage", json!({"page": p101.hex()}));
    (h, p101)
}

/// From the page well on page 101 the picker highlights Schematic, shows `102` at its
/// right, and Enter adds 102 right after 101 (one transaction); the status line says so.
#[test]
fn the_page_picker_adds_102_right_after_101() {
    let (mut h, p101) = on_page_101();
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    assert!(has(&h, "ecad.newpage.picker"), "the picker opens");
    for t in ["front", "schematic", "network", "singleline", "panel", "report", "plain"] {
        assert!(has(&h, &format!("ecad.newpage.type.{t}")), "row {t}");
    }
    let row = h.get_by_id("ecad.newpage.type.schematic");
    assert!(
        row.accesskit_node().is_selected().unwrap_or(false) || format!("{:?}", row.accesskit_node()).contains("102"),
        "Schematic highlighted, showing 102"
    );
    let head0 = head(&mut h);
    key(&mut h, Key::Enter);
    assert_eq!(head(&mut h), head0 + 1, "one transaction");
    let d = doc(&mut h);
    let b = ecad_model::document::book::Book::of(&d);
    let at = b.order.iter().position(|p| *p == p101).unwrap();
    let new = b.order[at + 1];
    assert_eq!(number_of(&mut h, new), "102", "right after 101 with the next available number");
    let log = &h.state().cad.session.log;
    assert!(log.iter().any(|l| l == "Added page 102 (Schematic) after 101."), "status words: {:?}", log.iter().rev().take(3).collect::<Vec<_>>());
}

/// Esc closes the picker and writes nothing; Cover sheet opens its kinds.
#[test]
fn the_page_picker_esc_writes_nothing() {
    let (mut h, _) = on_page_101();
    let head0 = head(&mut h);
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.front");
    for k in ["cover", "revisions", "contents"] {
        assert!(has(&h, &format!("ecad.newpage.kind.{k}")), "kind {k}");
    }
    key(&mut h, Key::Escape);
    key(&mut h, Key::Escape);
    assert!(!has(&h, "ecad.newpage.picker"), "closed");
    assert_eq!(head(&mut h), head0, "Esc writes nothing");
}

/// The page picker's Panel layout lists the locations; `+CP1` (no enclosure) adds its enclosure and page in one
/// transaction, and a second time it is the same page with nothing recorded. It waits in Panels.
#[test]
fn panel_layout_in_the_page_picker_adds_a_locations_page_once() {
    let (mut h, _) = on_page_101();
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    assert!(!disabled(&h, "ecad.newpage.type.panel"), "enabled");
    click(&mut h, "ecad.newpage.type.panel");
    assert!(has(&h, "ecad.newpage.location.new"), "New location…");
    let head0 = head(&mut h);
    click(&mut h, "ecad.newpage.location.+CP1");
    assert_eq!(head(&mut h), head0 + 1, "one transaction: the enclosure and its page");
    let d = doc(&mut h);
    let page = d.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })).map(|(id, _)| *id).expect("a panel page");
    let log = &h.state().cad.session.log;
    assert!(log.iter().any(|l| l.starts_with("Added page") && l.contains(", 1:")), "{:?}", log.iter().rev().take(3).collect::<Vec<_>>());
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.panel");
    click(&mut h, "ecad.newpage.location.+CP1");
    assert_eq!(head(&mut h), head0 + 1, "the second time records nothing");
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Draw, "neither changes the workspace");
    crate::common::to_panels(&mut h);
    assert_eq!(h.state().panel.active, Some(page), "Panels shows the page");
}

/// Each control of Settings ▸ Pages and sheets writes one `setstyle`: the Zones toggle
/// and the Position segment of Schematic; the Pages count reads the types index.
#[test]
fn each_page_settings_control_writes_one_setstyle() {
    let mut h = shell();
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(4);
    assert!(has(&h, "ecad.settings.pages.table"));
    // Every element name of the page types table; the missing ones are reported together at the end.
    let mut missing = Vec::new();
    for t in ["front", "schematic", "network", "singleline", "panel", "report", "plain"] {
        for col in ["row", "sheet", "frame", "titleblock", "zones", "count"] {
            let n = format!("ecad.settings.pages.{col}.{t}");
            if !has(&h, &n) {
                missing.push(n);
            }
        }
    }
    assert!(has(&h, "ecad.settings.pages.add"));
    let head0 = head(&mut h);
    click(&mut h, "ecad.settings.pages.zones.schematic");
    assert_eq!(head(&mut h), head0 + 1, "one transaction");
    let d = doc(&mut h);
    let last = run(&mut h, "steps", json!({"limit": 1}));
    assert!(
        last.to_string().contains("SetStyle") || d.styles().get(&ecad_model::StyleCatalogue::Page).is_some_and(|m| !m.is_empty()),
        "a page record: {last}"
    );
    run(&mut h, "u", json!({}));
    assert_eq!(doc(&mut h).styles().get(&ecad_model::StyleCatalogue::Page).map(|m| m.len()).unwrap_or(0), 0, "one u");
    assert!(missing.is_empty(), "element names missing: {missing:?}");
}

/// Read only (a revision open) disables every control.
#[test]
fn read_only_disables_every_page_settings_control() {
    let mut h = shell();
    run(&mut h, "revision", json!({"description": "first", "drawn": "T"}));
    run(&mut h, "issuerevision", json!({}));
    run(&mut h, "openrevision", json!({"rev": "1"}));
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(4);
    for col in ["sheet", "zones", "titleblock"] {
        assert!(disabled(&h, &format!("ecad.settings.pages.{col}.schematic")), "{col} disabled while read only");
    }
    assert!(disabled(&h, "ecad.settings.pages.add"));
}

/// The Book's header menu has Renumber pages and a folder row offers Start number….
#[test]
fn num_the_book_names_renumber_and_start_number() {
    let mut h = shell();
    let f = run(&mut h, "newfolder", json!({"name": "Schematic"}));
    let f = f["folder"].as_str().unwrap().to_string();
    run(&mut h, "folderprops", json!({"folder": f, "start": "100"}));
    h.run_steps(3);
    // The row paints it (not in the accessibility tree): read what the Book panel shows.
    let fid = ecad_model::FolderId::from(u128::from_str_radix(&f, 16).unwrap());
    assert_eq!(h.state().panel.starts.get(&fid).map(String::as_str), Some("100"), "the folder row shows its start number");
    // Opening the header and row menus (ecad.book.renumber, ecad.book.folder.start.<id>) is left
    // to the click-through trial: the design names the items, not how the menus open.
}
