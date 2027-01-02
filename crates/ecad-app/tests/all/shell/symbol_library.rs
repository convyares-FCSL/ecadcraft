//! The Symbol library card on the demo project: groups of their
//! kind with their counts, the search with the project's own symbols first, favourites, the right-click, and tiles of one
//! size.

use crate::canvas::mouse::{Collect, Deltas, shot};
use crate::common::{ById, focused, key, pointer_to, press_id as click};
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::library::browser::{GROUPS, Listing, Tile};
use ecad_app::shell::app::App;
use ecad_app::shell::state::LeftTab;
use ecad_app::shell::symbol_library::{Ask, FAVOURITE, GROUP, Heading, MENU, SOURCE, TILE, TILE_SIZE};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_electrical::symbols::groups::family_of;
use ecad_model::SymbolFamily;
use ecad_model::Word as _;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn demo() -> (tempfile::TempDir, H) {
    demo_drawn(Deltas::default())
}

fn demo_drawn(deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-symbol-library-").tempdir().unwrap();
    let app = |ui: &mut egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .renderer(Collect(deltas))
        .build_ui_state(app, new_app());
    h.run_steps(5);
    let path = crate::checks::ui::demo_file(tmp.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.run_steps(6);
    (tmp, h)
}

fn tile(k: StarterKey) -> String {
    format!("{TILE}.{k}")
}

/// Right-click the tile `id` and choose `item`.
fn right_click(h: &mut H, id: &str, item: &str) {
    h.get_by_id(id).click_secondary();
    h.run_steps(4);
    click(h, &format!("{MENU}.{item}"));
}

fn heading(g: SymbolFamily) -> String {
    format!("{GROUP}.{}", g.word())
}

/// What a heading says: its name and its count.
fn says(h: &H, id: &str) -> String {
    use egui_kittest::kittest::NodeT;
    let node = h.get_by_id(id);
    let node = node.accesskit_node();
    node.label().or(node.value()).unwrap_or_default()
}

/// A project symbol, two points on a line, of type `family` when given one.
fn make(h: &mut H, name: &str, key: &str, family: Option<&str>) {
    let mut d = serde_json::json!({"prefix": "B"});
    if let Some(f) = family {
        d["family"] = serde_json::json!(f);
    }
    let symbol = serde_json::json!({
        "name": name, "key": key,
        "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
        "points": [{"key": "1", "label": null, "at": [-5, 0]}, {"key": "2", "label": null, "at": [5, 0]}],
        "slots": [{"text": "tag", "at": [0, 4]}],
        "defaults": d,
    });
    h.state_mut().cad.run("symbolnew", symbol).unwrap_or_else(|e| panic!("{key}: {e}"));
    h.run_steps(4);
}

fn press_device(h: &mut H) {
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
}

/// The keys of the tiles shown, in order.
fn tiles(h: &H) -> Vec<String> {
    use egui_kittest::kittest::NodeT;
    let ids = h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with(TILE))));
    ids.filter_map(|n| n.accesskit_node().author_id().and_then(|a| a.strip_prefix(TILE)).map(|k| k.trim_start_matches('.').to_string())).collect()
}

#[test]
fn a_tile_starts_placing_its_symbol_by_click_or_by_keyboard() {
    let (_tmp, mut h) = demo();
    // Folded: no tiles until a group is opened.
    assert!(h.query_by_id(&tile(StarterKey::Fuse)).is_none(), "folded at first");
    click(&mut h, &heading(SymbolFamily::Contacts));
    // A click on a tile starts placing that symbol.
    click(&mut h, &tile(StarterKey::No));
    assert_eq!(h.state().shell.tools.placing.symbol, Some(StarterKey::No));
    assert!(h.state().cad.session.running.is_some(), "Place runs");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    // The keyboard: the first tile, Right to the next, Down to the one below it, Enter places that one.
    let first = tile(StarterKey::No);
    h.get_by_id(&first).focus();
    h.run_steps(2);
    key(&mut h, Key::ArrowRight);
    let second = focused(&h).expect("a tile has the keyboard");
    assert_ne!(second, first, "Right moves on");
    key(&mut h, Key::ArrowDown);
    let below = focused(&h).expect("a tile has the keyboard");
    assert!(below != second && below.starts_with(TILE), "Down goes to the tile below: {below}");
    key(&mut h, Key::ArrowUp);
    assert_eq!(focused(&h).as_deref(), Some(second.as_str()), "Up comes back");
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::Enter);
    h.run_steps(3);
    let placed = h.state().shell.tools.placing.symbol.map(tile);
    assert_eq!(placed.as_deref(), Some(below.as_str()), "Enter places the tile with the keyboard");
}

#[test]
fn a_source_icon_hides_its_symbols() {
    let (_tmp, mut h) = demo();
    let icon = format!("{SOURCE}.built_in");
    let contacts = heading(SymbolFamily::Contacts);
    assert!(h.query_by_id(&contacts).is_some());
    click(&mut h, &icon);
    assert!(h.query_by_id(&contacts).is_none(), "Built-in off: no built-in group");
    assert!(!h.state().shell.tools.symbol_library.shows(ecad_app::shell::symbol_library::Source::BuiltIn));
    click(&mut h, &icon);
    assert!(h.query_by_id(&contacts).is_some(), "back on");
}

#[test]
fn the_projects_symbols_show_under_their_type_and_place() {
    let (_tmp, mut h) = demo();
    make(&mut h, "Float switch", "float1", Some("sensors"));
    make(&mut h, "Odd thing", "odd1", None);
    // A symbol given a type is under it; one given none is under Other.
    click(&mut h, &heading(SymbolFamily::Sensors));
    assert!(h.query_by_id(&format!("{TILE}.float1")).is_some(), "under Sensors");
    click(&mut h, &heading(SymbolFamily::Sensors));
    click(&mut h, &heading(SymbolFamily::Other));
    let odd = format!("{TILE}.odd1");
    assert!(h.query_by_id(&odd).is_some(), "under Other");
    // The project's icon hides them, and the built-ins stay.
    let icon = format!("{SOURCE}.project");
    click(&mut h, &icon);
    assert!(h.query_by_id(&heading(SymbolFamily::Other)).is_none(), "Project off: no project symbol");
    assert!(h.query_by_id(&heading(SymbolFamily::Contacts)).is_some(), "the built-ins stay");
    click(&mut h, &icon);
    // Other is still open; a click on a project symbol's tile starts placing it, and the tool names it.
    click(&mut h, &odd);
    assert!(h.state().cad.session.running.is_some(), "Place runs");
    let title = says(&h, ecad_app::inspector::HEAD_TITLE);
    assert!(title.starts_with("Odd thing"), "{title}");
}

#[test]
fn every_built_in_symbol_is_in_one_group_and_none_is_lost() {
    let (_tmp, mut h) = demo();
    h.state_mut().shell.tools.symbol_library.open = GROUPS.iter().map(|(g, _)| Heading::Group(*g)).collect();
    h.run_steps(4);
    let mut shown = tiles(&h);
    shown.sort();
    let mut all: Vec<String> = STARTERS.iter().filter(|s| s.is_offered()).map(|s| s.key.to_string()).collect();
    all.sort();
    assert_eq!(shown, all);
    assert!(h.query_by_id(&heading(SymbolFamily::Other)).is_none(), "no built-in is of no kind");
}

#[test]
fn a_group_has_the_same_count_here_and_in_library_but_for_what_goes_on_no_page() {
    let (_tmp, mut h) = demo();
    make(&mut h, "Float switch", "float1", Some("sensors"));
    make(&mut h, "Odd thing", "odd1", None);
    right_click_copy_of_lamp(&mut h);
    let d = doc(&mut h);
    let listing = Listing::read(Some(&d), &[], &h.state().library.libraries.shelf, "");
    let placeable = |e: &&ecad_app::library::browser::Entry| e.def.as_ref().is_some_and(|d| d.drawn_for.is_schematic());
    let count = |g: SymbolFamily| listing.entries.iter().filter(|e| e.group == Some(g)).filter(placeable).count();
    for (g, name) in GROUPS {
        let n = count(g);
        assert_eq!(says(&h, &heading(g)), format!("{name}, {n} symbol{}", if n == 1 { "" } else { "s" }));
    }
    let all: usize = GROUPS.iter().map(|(g, _)| count(*g)).sum();
    assert_eq!(ecad_app::shell::left::summary(h.state(), LeftTab::SymbolLibrary), all.to_string(), "the panel's title counts them all");
    let built_in = |g| STARTERS.iter().filter(|s| s.group == g).count();
    assert_eq!(listing.group_count(SymbolFamily::Sensors), built_in(SymbolFamily::Sensors) + 1, "the project's own is counted");
    assert_eq!(listing.group_count(SymbolFamily::Signals), built_in(SymbolFamily::Signals) + 1, "a copy is with what it was copied from");
}

/// A symbol for a single-line drawing is found in the Library, by its text too, and nowhere that a symbol is picked for a page. A ready size of a
/// symbol that draws itself is found in neither.
#[test]
fn a_single_line_symbol_is_found_in_the_library_alone() {
    use ecad_app::library::browser::Browser;
    let (_tmp, mut h) = demo();
    let listing = Listing::read(Some(&doc(&mut h)), &[], &h.state().library.libraries.shelf, "");
    let found = |query: &str| -> Vec<Tile> {
        let b = Browser { query: query.into(), ..Browser::default() };
        listing.shown(&b).iter().map(|e| e.tile).collect()
    };
    for s in STARTERS.iter().filter(|s| s.is_size()) {
        for q in ["", s.name] {
            assert!(!found(q).contains(&Tile::Builtin(s.key)), "{}: a size has no tile", s.key);
        }
    }
    let single: Vec<_> = STARTERS.iter().filter(|s| !s.goes_on_a_page()).collect();
    assert_eq!(single.len(), 30);
    for s in &single {
        for q in ["", s.name, "single-line"] {
            assert!(found(q).contains(&Tile::Builtin(s.key)), "{}: {q:?} in the Library", s.key);
        }
    }
    assert!(found("fuse").contains(&Tile::Builtin(StarterKey::Fuse)), "the everyday ones are still found");
    h.state_mut().shell.tools.symbol_library.open = GROUPS.iter().map(|(g, _)| Heading::Group(*g)).collect();
    for q in ["", "fuse", "single-line"] {
        h.state_mut().shell.tools.symbol_library.query = q.into();
        h.run_steps(4);
        let shown = tiles(&h);
        assert!(
            STARTERS.iter().filter(|s| s.is_size()).chain(single.iter().copied()).all(|s| !shown.contains(&s.key.to_string())),
            "{q:?} in the list: {shown:?}"
        );
    }
}

fn right_click_copy_of_lamp(h: &mut H) {
    click(h, &heading(SymbolFamily::Signals));
    right_click(h, &tile(StarterKey::Lamp), "copy");
}

/// The project's own symbols come before the built-in ones, and Enter takes the first, in the search as over the page.
#[test]
fn a_search_finds_the_projects_symbols_first() {
    let (_tmp, mut h) = demo();
    make(&mut h, "Special fuse", "sf1", Some("sensors"));
    h.state_mut().shell.tools.symbol_library.query = "fuse".into();
    h.run_steps(4);
    let found = tiles(&h);
    assert_eq!(found[..2], ["sf1", "fuse"], "{found:?}");
    assert_eq!(says(&h, &format!("{GROUP}.found_project")), "This project, 1 symbol");
    press_device(&mut h);
    h.event(egui::Event::Text("fuse".into()));
    h.run_steps(4);
    assert_eq!(tiles(&h), found, "the same list");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().placing_step(), ecad_app::shell::placing::Step::Point);
    let title = says(&h, ecad_app::inspector::HEAD_TITLE);
    assert!(title.starts_with("Special fuse"), "{title}");
}

#[test]
fn favourites_are_the_persons_in_every_project() {
    let (_tmp, mut h) = demo();
    let favourites = format!("{GROUP}.favourites");
    assert_eq!(says(&h, &favourites), "Favourites, 0 symbols");
    make(&mut h, "Float switch", "float1", Some("sensors"));
    click(&mut h, &heading(SymbolFamily::Sensors));
    right_click(&mut h, &format!("{TILE}.float1"), "favourite");
    click(&mut h, &heading(SymbolFamily::Sensors));
    click(&mut h, &heading(SymbolFamily::Signals));
    right_click(&mut h, &tile(StarterKey::Lamp), "favourite");
    assert_eq!(says(&h, &favourites), "Favourites, 2 symbols");
    let lamp = format!("{FAVOURITE}.{}", StarterKey::Lamp);
    assert!(h.query_by_id(&tile(StarterKey::Lamp)).is_some(), "it is still in its own group");
    // Kept for the next session, and through Reset layout.
    let kept = serde_json::to_string(&h.state().shell.state).unwrap();
    let mut next: ecad_app::shell::state::ShellState = serde_json::from_str(&kept).unwrap();
    next.reset_layout();
    assert_eq!(next.favourites, h.state().shell.state.favourites);
    // Another project has the built-in one; the first project's own symbol is not there.
    h.state_mut().close_project();
    h.run_steps(2);
    let other = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(other.path());
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.run_steps(4);
    assert_eq!(says(&h, &favourites), "Favourites, 1 symbol");
    right_click(&mut h, &lamp, "favourite");
    assert_eq!(says(&h, &favourites), "Favourites, 0 symbols");
}

#[test]
fn a_built_in_symbol_is_copied_and_the_copy_edited() {
    use egui_kittest::kittest::NodeT;
    let (_tmp, mut h) = demo();
    click(&mut h, &heading(SymbolFamily::Contacts));
    h.get_by_id(&tile(StarterKey::No)).click_secondary();
    h.run_steps(4);
    let edit = h.get_by_id(&format!("{MENU}.edit"));
    assert!(edit.accesskit_node().is_disabled(), "a built-in is not edited");
    let at = edit.rect().center();
    pointer_to(&mut h, at);
    h.run_steps(60);
    assert!(h.query_by_label_contains("Copy it to this project and edit the copy").is_some(), "the reason is given");
    click(&mut h, &format!("{MENU}.copy"));
    let copy = format!("{TILE}.no-2");
    assert!(h.query_by_id(&copy).is_some(), "the copy is in the same group");
    let d = doc(&mut h);
    let made = ecad_electrical::symbols::project::project_by_key(&d, "no-2").expect("the copy");
    let kind = ecad_electrical::symbols::catalogue::kind_of_definition(made.def);
    assert_eq!(kind, Some(ecad_electrical::symbols::Kind::Contact { make: true }), "still a contact");
    // A new symbol from the copy is one too, and in no way the copy itself.
    right_click(&mut h, &copy, "new_from");
    assert!(h.state().builder_open());
    h.state_mut().library.builder.as_mut().unwrap().draft.key = "mine".into();
    h.state_mut().builder_save(false);
    h.run_steps(4);
    let d = doc(&mut h);
    let mine = ecad_electrical::symbols::project::project_by_key(&d, "mine").expect("the new symbol");
    assert_eq!(ecad_electrical::symbols::catalogue::kind_of_definition(mine.def), kind);
    assert_eq!(family_of(mine.def), SymbolFamily::Contacts);
    // The copy opens in the symbol builder.
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.run_steps(6);
    right_click(&mut h, &copy, "edit");
    assert_eq!(h.state().library.builder.as_ref().map(|b| b.draft.key.as_str()), Some("no-2"));
}

#[test]
fn show_in_library_opens_its_group_on_the_symbol() {
    let (_tmp, mut h) = demo();
    click(&mut h, &heading(SymbolFamily::Signals));
    right_click(&mut h, &tile(StarterKey::Lamp), "show");
    let b = &h.state().library.browser;
    assert_eq!(b.selected, Some(ecad_app::library::browser::Tile::Builtin(StarterKey::Lamp)));
    assert_eq!(b.category, ecad_app::library::browser::Category::Group(SymbolFamily::Signals));
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Library);
}

#[test]
fn tiles_are_of_one_size_and_a_wider_card_has_more_in_a_row() {
    let (_tmp, mut h) = demo();
    click(&mut h, &heading(SymbolFamily::Contacts));
    let rects = |h: &H| tiles(h).iter().map(|k| h.get_by_id(&format!("{TILE}.{k}")).rect()).collect::<Vec<_>>();
    let in_a_row = |r: &[egui::Rect]| r.iter().filter(|x| x.top() == r[0].top()).count();
    let narrow = rects(&h);
    h.state_mut().shell.state.side_width[0] = Some(520.0);
    h.run_steps(4);
    let wide = rects(&h);
    assert!(in_a_row(&wide) > in_a_row(&narrow), "{} then {}", in_a_row(&narrow), in_a_row(&wide));
    for r in narrow.iter().chain(&wide) {
        assert!((r.size() - TILE_SIZE).length() < 0.6, "{r:?}");
    }
}

/// Every built-in symbol that stands for a device can be copied. The rest are refused with the reason, and nothing is made:
/// most terminals have connection points off the grid, and a channel's terminal has no tag of its own.
#[test]
fn every_built_in_symbol_of_a_device_can_be_copied() {
    use ecad_electrical::symbols::Kind;
    let (_tmp, mut h) = demo();
    let made = |h: &mut H| {
        Listing::read(Some(&doc(h)), &[], &h.state().library.libraries.shelf, "")
            .entries
            .iter()
            .filter(|e| matches!(e.tile, Tile::Project(_)))
            .count()
    };
    for s in STARTERS.iter().filter(|s| !matches!(s.kind, Kind::Tagless | Kind::CableMark)) {
        h.state_mut().shell.tools.intent.refusal = None;
        let before = made(&mut h);
        h.state_mut().symbol_menu_act(Ask::Copy, Tile::Builtin(s.key));
        let refused = h.state().shell.tools.intent.refusal.as_ref().map(|r| r.why.clone());
        let on_grid = |v: f64| (v / 5.0 - (v / 5.0).round()).abs() < 1e-6;
        let points = &s.iso_definition().unwrap().connection_points;
        let off = s.key == StarterKey::Chterm || points.iter().any(|p| !(on_grid(p.at.x) && on_grid(p.at.y)));
        assert_eq!(refused.is_some(), off, "{}: {refused:?}", s.key);
        assert_eq!(made(&mut h), before + usize::from(!off), "{}", s.key);
    }
}

/// Pictures of the list in the folder `ECAD_LIST_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_LIST_SHOTS set: writes pictures"]
fn child_pictures_of_the_list() {
    let Some(out) = std::env::var_os("ECAD_LIST_SHOTS").map(std::path::PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(deltas.clone());
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
    let take = |h: &mut H, name: &str| {
        h.run_steps(6);
        let _ = shot(h, &deltas, &out.join(format!("{name}.png")));
    };
    let away = |h: &mut H| pointer_to(h, egui::pos2(1150.0, 860.0));
    make(&mut h, "Fuse with lamp", "fuselamp", Some("protection"));
    away(&mut h);
    take(&mut h, "1-groups-shut");
    h.state_mut().shell.tools.symbol_library.open = [Heading::Group(SymbolFamily::Contacts), Heading::Group(SymbolFamily::Protection)].into();
    take(&mut h, "2-groups-open");
    for k in [StarterKey::Coil, StarterKey::No, StarterKey::Fuse] {
        h.state_mut().symbol_menu_act(Ask::Favourite(true), Tile::Builtin(k));
    }
    h.state_mut().shell.tools.symbol_library.open = [Heading::Favourites].into();
    take(&mut h, "3-favourites");
    h.state_mut().shell.tools.symbol_library.query = "fuse".into();
    take(&mut h, "4-search-project-first");
    h.state_mut().shell.tools.symbol_library.query.clear();
    h.state_mut().shell.tools.symbol_library.open = [Heading::Favourites, Heading::Group(SymbolFamily::Contacts)].into();
    h.state_mut().shell.state.side_width[0] = Some(520.0);
    take(&mut h, "5-wider");
    h.state_mut().shell.state.side_width[0] = None;
    h.run_steps(4);
    h.get_by_id(&tile(StarterKey::No)).click_secondary();
    take(&mut h, "6-right-click");
    key(&mut h, Key::Escape);
}
