//! The Library, Publish and Settings
//! inside the shared bars, and the screenshots (written only
//! when `ECAD_TESTER_SHOTS` names a folder; nothing is asserted about the pictures).

use crate::common::ById;
use ecad_app::library::browser;
use ecad_app::library::draft::Picked;
use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use ecad_electrical::symbols;
use ecad_model::Subject;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, rev3_app};

type H = Harness<'static, App>;

/// The whole window as the app's root `Ui` (the harness keeps an 8 px margin round its own).
fn window(deltas: Option<crate::canvas::mouse::Deltas>) -> H {
    let mut b =
        Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0)).with_step_dt(1.0 / 60.0);
    if let Some(d) = deltas {
        b = b.renderer(crate::canvas::mouse::Collect(d));
    }
    let mut h = b.build_ui_state(
        |ui, t: &mut App| {
            let r = ui.ctx().content_rect();
            ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(r), |ui| {
                ui.set_clip_rect(r);
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            });
        },
        rev3_app(),
    );
    h.run_steps(5);
    h
}

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(3);
}

/// Settings floats over the window under the title bar, lists its sections in order, keeps the ribbon from answering
/// under it, and another workspace closes it.
#[test]
fn settings_sit_between_the_bars_and_a_workspace_leaves_them() {
    use ecad_app::settings::Section;
    use egui_kittest::kittest::Queryable;
    let mut h = window(None);
    h.state_mut().open_settings(Section::Project);
    h.run_steps(3);
    // Every group's heading, and only the open page's group unfolded.
    for g in ecad_app::settings::Group::ALL {
        assert!(h.query_by_id(g.name()).is_some(), "{}", g.name());
        for s in g.sections() {
            let open = Some(g) == Section::Project.group();
            assert_eq!(h.query_by_id(s.name()).is_some(), open, "{}", s.name());
        }
    }
    // Settings floats over the window under the title bar, centred across it, as Home does.
    let panel = h.get_by_label(ecad_app::settings::TITLE).rect();
    let window = h.ctx.content_rect();
    let slots = h.state().shell.slots.expect("laid out");
    assert!(window.contains_rect(panel) && panel.top() >= slots.title_bar.bottom(), "under the title bar: {panel:?}");
    assert!((panel.center().x - window.center().x).abs() < 2.0, "centred: {panel:?}");
    assert!(h.query_by_label(ecad_app::shell::title_bar::FILE_MENU).is_some(), "the top bar is still there");
    assert!(h.query_by_label("Workspace Draw").is_some(), "the workspace tile is still there");
    // Text styles is its own page, in the Drawing group, which opening it unfolds.
    h.state_mut().open_settings(Section::TextStyles);
    h.run_steps(2);
    assert!(h.query_by_id(Section::TextStyles.name()).is_some() && h.state().settings.unfolded == Some(ecad_app::settings::Group::Drawing));
    // The ribbon under the panel does not answer: its tile opens no switcher while Settings is open.
    click(&mut h, "Workspace Draw");
    assert!(h.query_by_label(Workspace::Library.label()).is_none() && h.state().shell.settings_open, "the ribbon is under the panel");
    // Another workspace, however chosen (here as an agent's ui command would), leaves Settings.
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    assert!(!h.state().shell.settings_open, "Library closes Settings");
    assert_eq!(h.state().shell.state.workspace, Workspace::Library);
}

/// Library: its tabs on the ribbon (Symbols, Parts, Title blocks), each choosing what the browser shows; the
/// Source filter; Properties beside the browser.
#[test]
fn the_library_has_its_tabs_its_source_filter_and_no_rail() {
    use ecad_app::shell::Tab;
    use egui_kittest::kittest::Queryable;
    let mut h = window(None);
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    for t in [Tab::Symbols, Tab::Parts, Tab::TitleBlocks] {
        assert!(h.query_by_label(t.label()).is_some(), "the ribbon's {} tab", t.label());
    }
    assert!(h.query_by_label("Symbol").is_some(), "Symbols' ribbon makes a new symbol");
    let slots = h.state().shell.slots.expect("laid out");
    assert!(slots.right.width() > 0.0 && slots.main.right() <= slots.right.left(), "Properties beside the browser, clear of it");
    let builtin = h.state().library.listing.builtin_count();
    assert_eq!(h.state().library.listing.shown(&h.state().library.browser).len(), builtin, "no project symbols yet");
    h.state_mut().library.browser.source = browser::SourceFilter::Project;
    h.run_steps(2);
    assert!(h.state().library.listing.shown(&h.state().library.browser).is_empty(), "Source: Project shows none");
    h.state_mut().library.browser.source = browser::SourceFilter::All;
    click(&mut h, ecad_app::shell::Tab::Parts.label());
    assert_eq!(h.state().library.browser.tab, browser::LibraryTab::Parts);
    click(&mut h, ecad_app::shell::Tab::TitleBlocks.label());
    assert_eq!(h.state().library.browser.tab, browser::LibraryTab::TitleBlocks);
}

/// Publish: its own right column, no rail; unticking a page leaves it out of Print
/// Book's pages and the count follows.
#[test]
fn publish_ticks_choose_the_pages_print_book_prints() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3f-publish-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut h = window(None);
    demo(&mut h, &dir);
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(4);
    let slots = h.state().shell.slots.expect("laid out");
    assert_eq!(slots.rail.width(), 0.0, "no inspector rail in Publish");
    assert_eq!(slots.right.width(), ecad_app::shell::layout::RIGHT_W_PUBLISH);
    assert!(h.query_by_id(ecad_app::publish::SET_FULL).is_some());
    assert!(h.state().dialogs.release.is_none(), "Release opens only from its button");
    let all = h.state().dialogs.print_book.as_ref().map(|d| d.sheets).unwrap_or(0);
    assert!(all > 1, "{all} sheets");
    // The book is worked out once, not every frame, until a tick changes it.
    let books = h.state().publish.books;
    h.run_steps(10);
    assert_eq!(h.state().publish.books, books, "no rebuild at rest");
    let first = doc(&mut h).page_order()[0];
    click(&mut h, &format!("{}.{}.include", ecad_app::publish::PAGE, first.hex()));
    h.run_steps(2);
    let d = h.state().dialogs.print_book.clone().expect("Print Book's choices");
    assert_eq!(d.scope, ecad_app::reports::panel::ScopeKind::Pages);
    assert!(d.sheets < all, "{} of {all}", d.sheets);
    assert_eq!(h.state().publish.books, books + 1, "one rebuild for the tick");
    // The ribbon's Tick all.
    click(&mut h, "Tick all");
    assert_eq!(h.state().dialogs.print_book.as_ref().map(|d| d.scope), Some(ecad_app::reports::panel::ScopeKind::All));
}

/// Publish's DXF: the format button shows the DXF settings, and Export DXF writes one file per
/// ticked sheet into the folder, through `exportdxf`.
#[test]
fn publish_exports_the_ticked_pages_as_dxf() {
    let tmp = tempfile::Builder::new().prefix("ecad-publish-dxf-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use egui_kittest::kittest::Queryable;
    let mut h = window(None);
    demo(&mut h, &dir);
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(4);
    assert!(h.query_by_id(ecad_app::publish::DXF_FOLDER).is_none(), "PDF first");
    click(&mut h, ecad_app::publish::FORMAT_DXF);
    h.run_steps(2);
    assert!(h.state().publish.dxf, "DXF chosen");
    assert!(h.query_by_id(ecad_app::publish::DXF_FOLDER).is_some(), "its folder is shown");
    let first = doc(&mut h).page_order()[0];
    click(&mut h, &format!("{}.{}.include", ecad_app::publish::PAGE, first.hex()));
    h.run_steps(2);
    let sheets = h.state().dialogs.print_book.as_ref().map(|d| d.sheets).unwrap_or(0);
    let out = dir.join("dxf");
    h.state_mut().publish.dxf_folder = out.to_string_lossy().into_owned();
    let v = h.state_mut().export_dxf_from_publish().unwrap();
    assert_eq!(v.files.len(), sheets, "one file per ticked sheet: {}", v.message);
    let written = std::fs::read_dir(&out).unwrap().count();
    assert_eq!(written, sheets, "the files are in the folder");
    // Export DXF… shows the reply's own message, as the command line does.
    click(&mut h, ecad_app::publish::EXPORT);
    h.run_steps(2);
    let note = h.state().publish.note.clone().unwrap_or_default();
    assert!(note.starts_with("Exported ") && note.contains(&format!("as DXF 2018 to {}", out.display())), "{note}");
    // The result line has its own rows under the count, so a long folder never hides it or the
    // page count it starts with.
    let long = dir.join("a folder with a long name to show the result line wraps under the count");
    h.state_mut().publish.dxf_folder = long.to_string_lossy().into_owned();
    click(&mut h, ecad_app::publish::EXPORT);
    h.run_steps(3);
    // Pages ticked (every page but the first) and their sheets (a generated page may run to more than one).
    let ticked = doc(&mut h).page_order().len() - 1;
    let pages = if ticked == 1 { "1 page".to_string() } else { format!("{ticked} pages") };
    let files = if sheets == 1 { "1 file".to_string() } else { format!("{sheets} files") };
    let result = h.get_by_label_contains(&format!("Exported {pages} as DXF 2018")).rect();
    let count = h.get_by_label(&files).rect();
    assert!(result.top() >= count.bottom(), "the result {result:?} is below the count {count:?}, not over it");
    let panel = h.ctx.content_rect();
    assert!(result.right() <= panel.right() + 0.5, "the result wraps inside the window: {result:?}");
    // Back to PDF: no DXF result or error is left showing.
    if let Some(d) = h.state_mut().dialogs.print_book.as_mut() {
        d.error = Some("a DXF error".into());
    }
    click(&mut h, ecad_app::publish::FORMAT_PDF);
    h.run_steps(2);
    assert!(!h.state().publish.dxf, "PDF chosen");
    assert!(h.state().publish.note.is_none() && h.state().dialogs.print_book.as_ref().is_some_and(|d| d.error.is_none()), "nothing left from DXF");
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

/// The demo project open on its second page.
fn demo(h: &mut H, dir: &std::path::Path) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(4);
}

/// A float switch placed three times, the first wired on point 2.
fn three_copies(h: &mut H) -> Vec<ecad_model::RepresentationId> {
    run(
        h,
        "symbolnew",
        json!({
            "name": "Float switch", "key": "float1",
            "graphics": [{"kind": "polyline", "vertices": [[-2.5, -7.5], [2.5, -7.5], [2.5, 7.5], [-2.5, 7.5]], "closed": true}],
            "points": [{"key": "1", "label": "BN", "at": [0, 10]}, {"key": "2", "label": "BU", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [5, 0]}],
            "defaults": {"prefix": "B", "description": "Float switch", "join": "device"},
        }),
    );
    let mut comps = Vec::new();
    for x in [100.0, 150.0, 200.0] {
        let v = run(h, "place", json!({"symbol": "float1", "at": [x, 100.0]}));
        comps.push(ecad_model::DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap()));
    }
    run(h, "wire", json!({"points": [[100.0, 90.0], [100.0, 60.0]]}));
    let d = doc(h);
    comps.iter().filter_map(|c| d.representations_of(Subject::Device(*c)).next().map(|r| r.0)).collect()
}

/// Boards 3.01–3.04, 4.01, 5.01 and 5.02 at 1920 × 1080, as `uiv3-F-<board>-ours.png`.
#[test]
fn screenshots_of_section_f() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3f-shots-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = window(Some(deltas.clone()));
    let shot = |h: &H, board: &str| {
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("uiv3-F-{board}-ours.png")));
    };
    demo(&mut h, &dir);

    // Library ▸ Symbols, a tile selected.
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    h.state_mut().library.browser.selected = Some(browser::Tile::Builtin(ecad_electrical::symbols::StarterKey::Coil));
    h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
    h.run_steps(4);
    shot(&h, "3.01");

    // New symbol, with a line drawn.
    h.state_mut().new_symbol();
    h.run_steps(4);
    shot(&h, "3.02");
    h.state_mut().close_builder(true);
    h.run_steps(2);

    // Make symbol from lines and a text on the page.
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(2);
    let mut hs = Vec::new();
    for (a, b) in
        [((0.0, -10.0), (0.0, -5.0)), ((-5.0, -5.0), (5.0, -5.0)), ((5.0, -5.0), (5.0, 5.0)), ((5.0, 5.0), (-5.0, 5.0)), ((-5.0, 5.0), (-5.0, -5.0))]
    {
        let v = run(&mut h, "line", json!({"points": [[a.0 + 300.0, a.1 + 100.0], [b.0 + 300.0, b.1 + 100.0]]}));
        if let Some(x) = v["handles"][0].as_str().and_then(ecad_canvas::doc::Handle::parse_hex) {
            hs.push(x);
        }
    }
    if let Ok(v) = h.state_mut().cad.run("text", json!({"at": [307.5, 97.5], "text": "-LS1", "height": 2.5})) {
        hs.extend(
            v["handles"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(v.get("handle"))
                .filter_map(|x| x.as_str())
                .filter_map(ecad_canvas::doc::Handle::parse_hex),
        );
    }
    h.state_mut().cad.session.set_selection(hs);
    if h.state_mut().make_symbol(None).is_ok() {
        h.run_steps(4);
        shot(&h, "3.03");
        h.state_mut().close_builder(true);
        h.run_steps(2);
    }

    // Edit symbol with its review ("Before saving").
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(2);
    let reps = three_copies(&mut h);
    if let Some(&r) = reps.get(1) {
        h.state_mut().edit_placed(r).unwrap();
        h.run_steps(3);
        if let Some(b) = h.state_mut().library.builder.as_mut() {
            b.draft.delete(Picked::Point(1));
        }
        h.run_steps(2);
        h.state_mut().builder_save(false);
        h.run_steps(4);
        shot(&h, "3.04");
        h.state_mut().close_builder(true);
        h.run_steps(2);
    }
    let _ = symbols::catalogue::STARTERS.len();

    // Publish.
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(6);
    shot(&h, "4.01");

    // Settings.
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(2);
    h.state_mut().open_settings(ecad_app::settings::Section::Project);
    h.run_steps(4);
    shot(&h, "5.01");
    h.state_mut().open_settings(ecad_app::settings::Section::Standards);
    h.run_steps(4);
    shot(&h, "5.02");
}

/// Library ▸ Symbols' Place from a panel layout page: the symbol is placed in Draw on a schematic page, never on
/// the layout page the person came from.
#[test]
fn place_from_the_library_goes_to_a_schematic_page() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = window(None);
    let page1 = doc(&mut h).page_order()[0];
    let k = h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    h.state_mut().cad.run("setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"})).unwrap();
    h.state_mut().cad.run("newpage", json!({"location": "+CP1"})).unwrap();
    h.run_steps(4);
    crate::common::to_panels(&mut h);
    assert_eq!(h.state().shell.state.workspace, Workspace::Panels, "the layout page is shown in Panels");
    h.state_mut().set_workspace(Workspace::Library);
    h.state_mut().library.browser.selected = Some(browser::Tile::Builtin(ecad_electrical::symbols::StarterKey::Coil));
    h.run_steps(3);
    let place =
        h.query_all_by_label("Place").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).expect("the ribbon's Place");
    place.click();
    h.run_steps(5);
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);
    assert_eq!(h.state().panel.active, Some(page1), "on the schematic page");
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.as_str()), Some("place"), "placing the coil");
}

/// Show in Library, on a symbol of the page's Symbol library, opens Library on its symbols, and a symbol picked there
/// shows its details in Properties.
#[test]
fn show_in_library_opens_the_symbols_and_a_picked_symbol_shows_in_properties() {
    let mut h = window(None);
    let _ = h.state_mut().submit_command("place");
    h.run_steps(4);
    let beside = browser::Tile::Builtin(ecad_electrical::symbols::StarterKey::Heater);
    h.state_mut().symbol_menu_act(ecad_app::shell::symbol_library::Ask::ShowInLibrary, beside);
    h.run_steps(4);
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Library);
    assert_eq!(h.state().library.browser.tab, browser::LibraryTab::Symbols, "the symbols, not the parts");
    let name = "Contactor / relay coil";
    let tile = h.query_all_by_label(name).map(|n| n.rect().center()).next().expect("the coil's tile");
    crate::common::click(&mut h, tile);
    h.run_steps(4);
    assert_eq!(h.state().library.browser.selected, Some(browser::Tile::Builtin(ecad_electrical::symbols::StarterKey::Coil)));
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Device), "Properties opens on the picked symbol");
    assert_eq!(h.state().shell.state.right_tab, ecad_app::shell::RightTab::Device);
    let details = h.state().shell.slots.expect("the window's slots").right;
    assert!(h.query_all_by_label(name).any(|n| details.contains(n.rect().center())), "Properties names the coil");
}
