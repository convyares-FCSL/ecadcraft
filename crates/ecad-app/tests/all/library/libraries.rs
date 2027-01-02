//! docs/user/library.md, "Libraries": a library file is opened in Library ▸ Libraries, its symbols are there to pick from in the Symbol
//! library panel, in Library ▸ Symbols and in Find symbol, and one that is placed is the project's own. `ECAD_TESTER_SHOTS` takes the
//! pictures.

use std::path::PathBuf;
use std::time::Duration;

use ecad_app::commands::ribbon::{LibrariesRun, LibraryRun, Run, ShellRun};
use ecad_app::library::browser::{LibraryTab, TILE as PAGE_TILE, Tile};
use ecad_app::library::libraries::{COPY, IN_PROJECT, LEFT_OUT, Part, TRY_AGAIN, USED};
use ecad_app::library::{in_project, search, standard_change as change};
use ecad_app::settings::standards;
use ecad_app::shell::symbol_library::{MENU, TILE as PANEL_TILE};
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::symbols::project::project_symbols;
use ecad_engine::cables::views::Settings;
use ecad_engine::dev::test_library::{MadeUp, ON_ISO, ON_SECOND};
use ecad_engine::libraries::{Group, Shelf, State};
use ecad_model::LibraryGroup;
use ecad_model::naming::prefix::SymbolId;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use tempfile::TempDir;

use crate::canvas::mouse::Deltas;
use crate::common::{self, ById, H, Opts, doc, press_id, running, save_both, shots, type_enter};

const LONG: Duration = Duration::from_secs(120);

/// A computer with a library folder of its own, and the app on it with the demo project open.
pub(crate) struct Desk {
    pub(crate) h: H,
    pub(crate) dir: TempDir,
    deltas: Deltas,
}

impl Desk {
    pub(crate) fn new(w: f32, high: f32) -> Desk {
        Desk::with_installed(w, high, None)
    }

    /// As [`Desk::new`], on a computer where the made-up library `made_up` was installed with the program.
    fn with_installed(w: f32, high: f32, made_up: Option<&MadeUp>) -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let installed = dir.path().join("installed");
        if let Some(made_up) = made_up {
            std::fs::create_dir(&installed).unwrap();
            made_up.write(&installed.join("example.ecadlib")).unwrap();
        }
        let path = crate::checks::ui::demo_file(dir.path());
        let mut app = crate::pages::project_panel::new_app();
        app.library.libraries.shelf = Shelf::with_installed(Settings::at(dir.path().join("settings")), made_up.map(|_| installed));
        let deltas = Deltas::default();
        let opts = Opts::new().size(w, high).sixty().clipped().deltas(Some(deltas.clone())).app(app);
        let mut h = common::harness(opts);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(4);
        Desk { h, dir, deltas }
    }

    fn shelf(&self) -> std::sync::Arc<Shelf> {
        self.h.state().library.libraries.shelf.clone()
    }

    /// Opens the made-up library in the file `name`, and waits until it is read.
    pub(crate) fn open(&mut self, name: &str, made_up: &MadeUp) -> PathBuf {
        let file = self.dir.path().join(name);
        made_up.write(&file).unwrap();
        self.open_file(&file);
        file
    }

    pub(crate) fn open_file(&mut self, file: &std::path::Path) {
        self.h.state_mut().open_library(file.to_str().unwrap());
        self.read();
    }

    fn read(&mut self) {
        assert!(self.shelf().wait(LONG));
        self.h.run_steps(4);
    }

    pub(crate) fn tab(&mut self, tab: Tab) {
        self.h.state_mut().set_workspace(Workspace::Library);
        self.h.run_steps(3);
        press_tab(&mut self.h, tab);
    }

    fn draw(&mut self) {
        self.h.state_mut().set_workspace(Workspace::Draw);
        self.h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
        self.h.run_steps(6);
    }

    fn symbol(&self, n: usize) -> SymbolId {
        let found = self.shelf().find(&format!("Example part {n}"));
        found.iter().find(|s| s.about.key == format!("part_{n}")).unwrap().symbol()
    }

    fn grey(&self, button: &str) -> bool {
        self.h.get_by_label(button).accesskit_node().is_disabled()
    }

    /// The ribbon's `button` is grey, and resting on it says `why`.
    #[track_caller]
    fn grey_because(&mut self, button: &str, why: &str) {
        assert!(self.grey(button), "{button}");
        let at = self.h.get_by_label(button).rect().center();
        common::pointer_to(&mut self.h, at);
        self.h.run_steps(60);
        assert!(self.h.query_by_label_contains(why).is_some(), "{button} says nothing of {why:?}");
    }
}

fn press_tab(h: &mut H, tab: Tab) {
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(4);
}

/// The id of a library symbol's tile, in the panel and in Library ▸ Symbols.
fn tiles(s: SymbolId) -> [String; 2] {
    [format!("{PANEL_TILE}.{}", s.definition.hex()), Tile::Library(s).name()]
}

#[test]
fn a_library_is_opened_and_its_symbols_are_in_both_lists_until_they_are_not_offered() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.tab(Tab::Libraries);
    assert_eq!(d.h.state().library.browser.tab, LibraryTab::Libraries);
    let file = d.open("example.ecadlib", &MadeUp { parts: 4, ..MadeUp::default() });
    assert_eq!(d.h.state().library.libraries.picked.as_ref(), Some(&file));
    let [panel, page] = tiles(d.symbol(2));
    assert!(page.starts_with(PAGE_TILE));
    d.tab(Tab::Symbols);
    d.h.state_mut().library.browser.query = "gadget".into();
    d.h.run_steps(4);
    assert!(d.h.query_by_id(&page).is_some());
    d.draw();
    d.h.state_mut().shell.tools.symbol_library.query = "gadget".into();
    d.h.run_steps(4);
    assert!(d.h.query_by_id(&panel).is_some());

    d.tab(Tab::Libraries);
    // The switch of its symbols, before that of its parts.
    d.h.get_all_by_label("Toggle").next().unwrap().click();
    d.h.run_steps(4);
    assert!(!d.shelf().listed()[1].offers(Group::Symbols));
    d.draw();
    assert!(d.h.query_by_id(&panel).is_none());
    d.tab(Tab::Symbols);
    assert!(d.h.query_by_id(&page).is_none());
}

/// docs/user/library.md, "Libraries installed with ECADCraft".
#[test]
fn an_installed_library_is_in_the_list_and_an_opened_one_of_the_same_is_not_listed_twice() {
    let mut d = Desk::with_installed(1920.0, 1080.0, Some(&MadeUp::default()));
    d.tab(Tab::Libraries);
    d.read();
    let said = |d: &Desk, words: &str| d.h.query_all_by_label_contains(words).count();
    assert!(said(&d, "Installed with ECADCraft") > 0 && said(&d, "You also opened") == 0);
    d.h.state_mut().library.libraries.picked = d.shelf().listed()[1].file.clone();
    d.h.run_steps(4);
    d.grey_because("Remove", "installed with ECADCraft");

    // An older one that is opened is passed over, and the view says so.
    let older = d.open("mine.ecadlib", &MadeUp { version: "1.1", ..MadeUp::default() });
    assert_eq!(d.shelf().listed().len(), 2);
    assert!(said(&d, "You also opened version 1.1") > 0);
    assert_ne!(d.h.state().library.libraries.picked.as_ref(), Some(&older), "the one that is used is picked");
    if shots().is_some() {
        save_both(&mut d.h, &d.deltas, "05-installed");
    }
}

#[test]
fn a_placed_symbol_is_the_projects_own_and_is_listed_as_taken() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.open("example.ecadlib", &MadeUp::default());
    let s = d.symbol(1);
    d.draw();
    d.h.state_mut().shell.tools.symbol_library.query = "gadget".into();
    d.h.run_steps(4);
    press_id(&mut d.h, &tiles(s)[0]);
    assert_eq!(running(&d.h).as_deref(), Some("place"));
    type_enter(&mut d.h, "150,150");
    common::key(&mut d.h, eframe::egui::Key::Escape);
    d.h.run_steps(6);
    let now = doc(&mut d.h);
    assert!(project_symbols(&now).iter().any(|v| v.lineage == s.definition), "the copy is the project's");
    // The project's is listed in place of the library's.
    d.draw();
    assert!(d.h.query_by_id(&tiles(s)[0]).is_none() && d.h.query_by_id(&format!("{PANEL_TILE}.part_1")).is_some());
    d.tab(Tab::Symbols);
    let mine = d.h.state().library.listing.entries.iter().filter(|e| e.name == "Example part 1").map(|e| e.tile).collect::<Vec<_>>();
    assert_eq!(mine, [Tile::Project(s.definition)]);
    d.tab(Tab::Libraries);
    press_id(&mut d.h, USED);
    assert_eq!(d.h.state().library.libraries.part, Part::Used);
}

/// It can be placed and a new one made from it. To change it, its copy in the project is edited.
#[test]
fn a_library_symbol_is_not_edited_and_says_why() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.open("example.ecadlib", &MadeUp::default());
    let s = d.symbol(1);
    d.tab(Tab::Symbols);
    d.h.state_mut().library.browser.query = "gadget".into();
    d.h.state_mut().library.browser.selected = Some(Tile::Library(s));
    d.h.run_steps(4);
    d.grey_because("Edit", "Place it");
    d.grey_because("Save to library", "stays in this project");
    d.h.get_by_id(&tiles(s)[1]).click_secondary();
    d.h.run_steps(4);
    press_id(&mut d.h, &format!("{MENU}.new_from"));
    assert_eq!(d.h.state().library.builder.as_ref().unwrap().draft.name, "Example part 1");
}

#[test]
fn find_symbol_lists_what_a_library_offers() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.open("example.ecadlib", &MadeUp::default());
    let now = doc(&mut d.h);
    let keys = |shelf: &Shelf| search::rows(Some(&now), shelf, "gadget").0.into_iter().map(|r| r.pick).collect::<Vec<_>>();
    let found = keys(&d.shelf());
    assert_eq!(found.len(), 3);
    d.h.state_mut().start_pick(found[0].clone()).unwrap();
    d.h.run_steps(2);
    assert_eq!(running(&d.h).as_deref(), Some("place"));
    d.shelf().offer(None, Group::Symbols, false, true).unwrap();
    assert!(search::rows(None, &d.shelf(), "contactor").0.iter().all(|r| !matches!(r.pick, search::Pick::Symbol(_))));
}

#[test]
fn what_is_wrong_is_said_in_the_list_and_stops_nothing() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.tab(Tab::Libraries);
    let faulty = d.open("faulty.ecadlib", &MadeUp { faults: true, ..MadeUp::default() });
    press_id(&mut d.h, LEFT_OUT);
    assert!(d.h.query_by_id(COPY).is_some());
    save_both(&mut d.h, &d.deltas, "11-left-out");

    let bad = d.dir.path().join("old.ecadlib");
    std::fs::write(&bad, "no library at all").unwrap();
    d.open_file(&bad);
    assert!(d.h.query_by_id(TRY_AGAIN).is_some());
    save_both(&mut d.h, &d.deltas, "12-cant-be-opened");
    MadeUp { id: 'b', short: "other", name: "Other Works", ..MadeUp::default() }.write(&bad).unwrap();
    press_id(&mut d.h, TRY_AGAIN);
    d.read();
    assert_eq!(d.shelf().listed()[2].state, State::UpToDate);

    std::fs::remove_file(&faulty).unwrap();
    d.shelf().look();
    d.read();
    assert_eq!(d.shelf().listed()[1].state, State::Away);
    assert_eq!(d.shelf().find("gadget").len(), 6, "the last good copy is used");
    save_both(&mut d.h, &d.deltas, "11-away");
}

#[test]
fn what_cannot_be_done_yet_is_grey_and_says_why() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.tab(Tab::Libraries);
    d.grey_because("Remove", "ISO is part of the program");
    d.grey_because("New from this", "can't be made here yet");
    d.open("example.ecadlib", &MadeUp::default());
    d.grey_because("New from this", "can't be a standard");
    d.grey_because("Send out", "can't be sent out");
    d.grey_because("Look at update", "can't be looked at");
    assert!(!d.grey("Remove") && d.shelf().listed().len() == 2);
    d.h.state_mut().ribbon_run(Run::Shell(ShellRun::Library(LibraryRun::Libraries(LibrariesRun::Remove))));
    d.h.run_steps(4);
    assert_eq!((d.shelf().listed().len(), d.h.state().library.libraries.picked.clone()), (1, None));
}

/// "Can't be a standard" in the table of the same page: each value that is missing is named, and the list of Settings ▸ Standard has it grey.
#[test]
fn a_library_that_lacks_values_says_that_it_cant_be_a_standard() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.open("north.ecadlib", &MadeUp::second_standard().without(&["page.sheet", "rating.method", "cable.prefix"]));
    d.tab(Tab::Libraries);
    assert!(d.h.query_all_by_label_contains("Can't be a standard").next().is_some());
    press_id(&mut d.h, LEFT_OUT);
    assert!(d.h.query_by_id(COPY).is_some(), "the list of what is missing");
    save_both(&mut d.h, &d.deltas, "libraries-no-standard");
    in_settings(&mut d);
    save_both(&mut d.h, &d.deltas, "settings-no-standard");
    let listed = d.h.query_all_by_label("Northern Standard").last().unwrap().rect().center();
    common::click(&mut d.h, listed);
    d.h.run_steps(6);
    assert!(d.h.query_by_id(change::DO).is_none(), "a grey one is not picked");
}

/// The computer with the second standard and a company's library on it, the company's picked as the standard.
fn with_house(w: f32, high: f32) -> Desk {
    let mut d = Desk::new(w, high);
    d.open("north.ecadlib", &MadeUp::second_standard());
    d.open("house.ecadlib", &MadeUp::house(ON_SECOND));
    d
}

fn named(d: &mut Desk) -> Vec<String> {
    doc(&mut d.h).standard_layers().map(|(_, l)| l.name.to_string()).collect()
}

/// Settings ▸ Standard, with its list open.
fn in_settings(d: &mut Desk) {
    d.h.state_mut().open_settings(ecad_app::settings::Section::Standard);
    d.h.run_steps(4);
    press_id(&mut d.h, standards::PICK);
    d.h.run_steps(3);
}

/// "Pick the standard" in docs/user/styles.md: asked first, done in one step, and undone in one.
#[test]
fn a_standard_is_picked_in_settings_after_a_question() {
    let mut d = with_house(1920.0, 1080.0);
    let before = doc(&mut d.h);
    in_settings(&mut d);
    d.h.get_by_label("Example House Style").click();
    d.h.run_steps(6);
    assert!(d.h.query_by_id(change::DO).is_some());
    save_both(&mut d.h, &d.deltas, "05-pick-a-standard");
    press_id(&mut d.h, change::CANCEL);
    assert_eq!(doc(&mut d.h), before);
    in_settings(&mut d);
    d.h.get_by_label("Example House Style").click();
    d.h.run_steps(6);
    press_id(&mut d.h, change::DO);
    d.h.run_steps(4);
    assert_eq!(named(&mut d), ["Example House Style", "Northern Standard", "Base"]);
    d.h.state_mut().settings.standards.focus_key("wiring.digits");
    d.h.run_steps(4);
    let chain = |n: usize| format!("{}.{n}", standards::CHAIN);
    assert!((0..3).all(|n| d.h.query_by_id(&chain(n)).is_some()), "each layer by its name");
    save_both(&mut d.h, &d.deltas, "standard-level-by-level");
    d.h.state_mut().cad.run("undo", json!({})).unwrap();
    d.h.run_steps(4);
    assert_eq!(doc(&mut d.h), before);
}

/// The switches of the nearest library, from the top: one for each group that it says something of.
fn nearest_switches(d: &Desk) -> Vec<eframe::egui::Pos2> {
    let all: Vec<_> = d.h.query_all_by_label("Toggle").map(|n| n.rect().center()).collect();
    let left = all.iter().map(|c| c.x).fold(f32::INFINITY, f32::min);
    let mut first: Vec<_> = all.into_iter().filter(|c| c.x < left + 1.0).collect();
    first.sort_by(|a, b| a.y.total_cmp(&b.y));
    first
}

/// "In this project" in docs/user/library.md: a group is switched after a question, and nothing that is drawn goes.
#[test]
fn a_group_is_turned_off_in_the_project_and_on_again() {
    let mut d = with_house(1920.0, 1080.0);
    d.h.state_mut().cad.run("librarystandard", json!({"library": "house"})).unwrap();
    d.tab(Tab::Libraries);
    press_id(&mut d.h, IN_PROJECT);
    d.h.run_steps(4);
    assert!(d.h.query_by_id(in_project::STANDARD).is_some());
    let drawn = doc(&mut d.h).representations().clone();
    let at = nearest_switches(&d)[1];
    common::click(&mut d.h, at);
    d.h.run_steps(6);
    assert!(d.h.query_by_id(change::DO).is_some());
    save_both(&mut d.h, &d.deltas, "05-turn-off");
    press_id(&mut d.h, change::DO);
    d.h.run_steps(4);
    let off = |d: &mut Desk| doc(&mut d.h).standard_layers().next().unwrap().1.off.clone();
    assert_eq!(off(&mut d).into_iter().collect::<Vec<_>>(), [LibraryGroup::Tags]);
    assert_eq!(doc(&mut d.h).representations(), &drawn);
    save_both(&mut d.h, &d.deltas, "04-tags-are-off");
    d.h.state_mut().cad.run("undo", json!({})).unwrap();
    d.h.run_steps(4);
    assert!(off(&mut d).is_empty());
}

/// A library of 2,000 parts and 500 symbols: frames that change nothing search nothing.
#[test]
fn a_large_library_is_searched_once_for_what_is_typed() {
    let mut d = Desk::new(1920.0, 1080.0);
    d.open("large.ecadlib", &MadeUp { symbols: 500, parts: 2_000, ..MadeUp::default() });
    for tab in [None, Some(Tab::Symbols)] {
        match tab {
            None => d.draw(),
            Some(t) => d.tab(t),
        }
        d.h.state_mut().shell.tools.symbol_library.query = "part 37".into();
        d.h.state_mut().library.browser.query = "part 37".into();
        d.h.run_steps(4);
        let before = d.shelf().work();
        d.h.run_steps(20);
        assert_eq!(d.shelf().work(), before);
    }
}

/// The pictures of the tab, for an eye: two libraries beside ISO, on a large window and on a laptop's.
#[test]
fn the_pictures_of_the_tab() {
    if shots().is_none() {
        return;
    }
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let mut d = Desk::new(w, high);
        d.tab(Tab::Libraries);
        save_both(&mut d.h, &d.deltas, &format!("03-iso-alone-{w}"));
        let company =
            MadeUp { id: 'c', short: "house", name: "Example House Style", version: "2.1", symbols: 4, stands_on: ON_ISO, ..MadeUp::default() };
        d.open("house.ecadlib", &company);
        save_both(&mut d.h, &d.deltas, &format!("02-company-{w}"));
        d.open("example.ecadlib", &MadeUp { symbols: 38, parts: 420, ..MadeUp::default() });
        d.h.state_mut().cad.run("place", json!({"symbol": "example:part_2", "at": [150, 150]})).unwrap();
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("01-libraries-{w}"));
        d.h.state_mut().library.libraries.part = Part::Used;
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("01-used-{w}"));
        press_id(&mut d.h, IN_PROJECT);
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("04-iso-{w}"));
        d.h.state_mut().cad.run("librarystandard", json!({"library": "house"})).unwrap();
        d.h.run_steps(4);
        let row = nearest_switches(&d)[1] - eframe::egui::vec2(300.0, 0.0);
        common::click(&mut d.h, row);
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("04-in-this-project-{w}"));
        d.h.state_mut().open_standard(Some("wiring.digits"));
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("00-standard-{w}"));
        d.tab(Tab::Symbols);
        d.h.state_mut().library.browser.query = "gadget".into();
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("symbols-{w}"));
        d.draw();
        d.h.state_mut().shell.tools.symbol_library.query = "example".into();
        d.h.run_steps(4);
        save_both(&mut d.h, &d.deltas, &format!("palette-{w}"));
    }
}

/// "In this project" in docs/user/library.md: both lists offer the symbols of the picked standard in the place of ISO's, those too that ECAD
/// places itself, and a built-in one only where ISO is turned on and the standard has none of its own.
#[test]
fn the_lists_offer_the_standards_own_symbols() {
    use ecad_app::library::browser::Listing;
    let mut d = Desk::new(1600.0, 1000.0);
    d.open("north.ecadlib", &MadeUp::whole_standard(&["lamp"]));
    let count = |d: &mut Desk| {
        let (now, shelf) = (doc(&mut d.h), d.shelf());
        let all = Listing::read(Some(&now), &[], &shelf, "");
        (all.builtin_count(), all.library_count())
    };
    let (iso, beside) = count(&mut d);
    common::run(&mut d.h, "librarystandard", json!({"library": "north"}));
    let (built_in, own) = count(&mut d);
    assert_eq!(built_in, 0, "ISO is not its standard");
    assert!(own > beside && own >= iso - 1, "{own} of its own, {iso} of ISO");
    common::run(&mut d.h, "libraryoffer", json!({"library": "iso", "group": "symbols", "on": true}));
    assert_eq!(count(&mut d).0, 1, "the lamp, which the standard lacks");
    d.draw();
    save_both(&mut d.h, &d.deltas, "symbols-of-the-standard");
}
