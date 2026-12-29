//! Draw's tabs, on the demo: what stands in each row, in each language and on a narrow window, the keys of buttons on another
//! tab, the tabs of a report page, and that PLC slot starts placing one. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::commands::ribbon::{self, PageType, Stand};
use ecad_app::languages::Language;
use ecad_app::shell::{Tab, Workspace};
use ecad_model::PageKind;
use eframe::egui::{Key, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, take};
use crate::pages::project_workspace::{H, harness};

/// The demo on its schematic page with the most devices.
pub(super) fn schematic(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let dir = tempfile::Builder::new().prefix("ecad ribbon groups ").tempdir().unwrap();
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let drawn = |p: &ecad_model::PageId| d.representations().values().filter(|r| r.page == *p).count();
    let page = d.page_order().iter().copied().filter(|p| matches!(d.pages()[p].kind, PageKind::Drawn)).max_by_key(drawn).unwrap();
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.state_mut().shell.state.set_tab(Tab::Page);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    (dir, h)
}

fn groups(tab: Tab) -> &'static [ribbon::Group] {
    ribbon::groups(Workspace::Draw, tab, PageType::Schematic)
}

fn show_tab(h: &mut H, tab: Tab) {
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(4);
}

/// The names of the ribbon's tabs on the screen.
fn tabs_shown(h: &H) -> Vec<String> {
    let bar = h.state().shell.slots.unwrap().ribbon;
    h.query_all_by_role(Role::Tab).filter(|n| bar.contains(n.rect().center())).filter_map(|n| n.accesskit_node().label()).collect()
}

/// The names of the buttons on the screen, without their keys.
fn on_screen(h: &H) -> Vec<String> {
    let names = h.query_all_by_role(Role::Button).filter_map(|n| n.accesskit_node().label());
    names.map(|l| l.split(" (").next().unwrap_or_default().to_string()).collect()
}

fn word(l: Language, label: &str) -> String {
    ecad_app::text::scope(l.code(), || ecad_app::text::label(label).to_string())
}

#[test]
fn nothing_in_the_row_folds_on_a_full_screen_in_any_language() {
    let (_dir, mut h) = schematic(&Deltas::default());
    // A whole 1080 px screen, and one with the system's bar on it.
    let sizes = [1080.0, 1032.0].into_iter().flat_map(|tall| [Language::English, Language::French, Language::German].map(|l| (tall, l)));
    for (tall, l) in sizes {
        h.set_size(vec2(1920.0, tall));
        h.state_mut().shell.state.language = l;
        h.run_steps(6);
        for tab in Workspace::Draw.tabs().iter().filter(|t| t.draws()) {
            show_tab(&mut h, *tab);
            let shown = on_screen(&h);
            let row = groups(*tab).iter().flat_map(|g| g.buttons);
            let missing: Vec<String> = row.map(|b| word(l, b.label)).filter(|w| !shown.contains(w)).collect();
            assert!(missing.is_empty(), "{l:?}, {tall} px tall, {tab:?}: {missing:?} are not in the row");
        }
    }
}

/// Panels ▸ Layout has its whole row on a full screen in each language, and Mount's panel has the comb busbar under its own name.
#[test]
fn layout_has_its_whole_row_in_any_language() {
    let deltas = Deltas::default();
    let (_dir, mut h, _, _) = crate::panel::items_on_the_demo::layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    let row = ribbon::groups(Workspace::Panels, Tab::Layout, PageType::Panel).iter().flat_map(|g| g.buttons);
    let row: Vec<_> = row.filter(|b| b.stand != Stand::Panel).collect();
    for (l, comb) in [(Language::English, "Comb busbar"), (Language::French, "Peigne"), (Language::German, "Phasenschiene")] {
        h.state_mut().shell.state.language = l;
        h.run_steps(6);
        let shown = on_screen(&h);
        let missing: Vec<String> = row.iter().map(|b| word(l, b.label)).filter(|w| !shown.contains(w)).collect();
        assert!(missing.is_empty(), "{l:?}: {missing:?} are not in the row");
        h.state_mut().ribbon.open = Some("Mount");
        // The panel has faded in.
        h.run_steps(30);
        assert!(on_screen(&h).iter().any(|w| w == comb), "{l:?}: {comb} is not in Mount's panel");
        let _ = take(&h, &deltas, &format!("10-layout-{}.png", l.code()));
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
}

#[test]
fn a_narrow_window_keeps_wire_and_move() {
    let (_dir, mut h) = schematic(&Deltas::default());
    for w in [1600.0, 1366.0, 1024.0] {
        h.set_size(vec2(w, 768.0));
        h.run_steps(6);
        let shown = on_screen(&h);
        for b in ["Wire", "Move"] {
            assert!(shown.iter().any(|x| x == b), "{b} at {w}");
        }
    }
    assert!(!on_screen(&h).iter().any(|x| x == "Location"), "Annotate goes before them");
}

/// A narrow window loses no button of any tab: what is not in the row is in the list its group opens.
#[test]
fn a_narrow_window_lists_what_the_row_does_not() {
    let (_dir, mut h) = schematic(&Deltas::default());
    h.set_size(vec2(1366.0, 768.0));
    for tab in Workspace::Draw.tabs().iter().filter(|t| t.draws()) {
        show_tab(&mut h, *tab);
        for g in groups(*tab) {
            let row = on_screen(&h);
            let gone: Vec<&str> = g.buttons.iter().map(|b| b.label).filter(|l| !row.iter().any(|x| x == l)).collect();
            if gone.is_empty() {
                continue;
            }
            h.get_by_label(&ecad_app::shell::ribbon::group_name(g)).click();
            h.run_steps(3);
            let listed = on_screen(&h);
            let lost: Vec<&&str> = gone.iter().filter(|l| !listed.iter().any(|x| x == *l)).collect();
            assert!(lost.is_empty(), "{tab:?} ▸ {}: {lost:?}", g.caption);
            h.key_press(Key::Escape);
            h.run_steps(3);
        }
    }
}

/// The keys of Draw's buttons work whichever drawing tab is shown: B is on Wire alone, and A on Home and Place.
#[test]
fn a_key_works_on_every_drawing_tab() {
    let (_dir, mut h) = schematic(&Deltas::default());
    let over = h.state().shell.slots.unwrap().main.center();
    h.event(eframe::egui::Event::PointerMoved(over));
    for tab in Workspace::Draw.tabs().iter().filter(|t| t.draws()) {
        show_tab(&mut h, *tab);
        for (key, command) in [(Key::B, "bridge"), (Key::A, "place")] {
            h.key_press(key);
            h.run_steps(3);
            assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.as_str()), Some(command), "{tab:?}: {key:?}");
            h.state_mut().cad.session.cancel();
            h.run_steps(3);
        }
    }
}

/// A report page has its own tab in place of those that draw. The tab chosen before comes back with the next drawn page.
#[test]
fn a_report_page_has_no_drawing_tabs() {
    let (_dir, mut h) = schematic(&Deltas::default());
    assert_eq!(tabs_shown(&h), ["Home", "Place", "Wire", "Cable", "Number", "Modify", "Annotate", "Pages", "Check", "View"]);
    let drawn = h.state().panel.active.unwrap();
    show_tab(&mut h, Tab::Cable);
    let of = |p: &ecad_model::Page| p.kind.report() == Some(ecad_model::objects::report::PARTS_LIST);
    let list = doc(&mut h).pages().iter().find(|(_, p)| of(p)).map(|(id, _)| *id).expect("the demo has one");
    h.state_mut().show_page(list).unwrap();
    h.run_steps(4);
    assert_eq!(tabs_shown(&h), ["Report", "Pages", "Check", "View"]);
    assert!(on_screen(&h).iter().any(|b| b == "Open its list"));
    h.state_mut().show_page(drawn).unwrap();
    h.run_steps(4);
    assert!(on_screen(&h).iter().any(|b| b == "Core labels"), "Cable again");
}

/// Pages ▸ Project info opens the project's details.
#[test]
fn the_project_s_details_open_from_pages() {
    let (_dir, mut h) = schematic(&Deltas::default());
    show_tab(&mut h, Tab::Pages);
    crate::shell::on_the_demo::ribbon(&mut h, "Project info");
    assert!(h.state().shell.settings_open);
    assert_eq!(h.state().settings.section, ecad_app::settings::Section::Project);
}

#[test]
fn plc_slot_places_a_plc_slot() {
    let (_dir, mut h) = schematic(&Deltas::default());
    crate::shell::on_the_demo::ribbon(&mut h, "PLC slot");
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("place"));
    assert_eq!(h.state().shell.tools.symbol_library.query, "plc", "the Symbol library shows the PLC slots");
    assert!(on_screen(&h).iter().any(|b| b.starts_with("PLC digital input slot")), "{:?}", on_screen(&h));
}

#[test]
fn the_pictures() {
    let deltas = Deltas::default();
    let (_dir, mut h) = schematic(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    for (i, tab) in Workspace::Draw.tabs().iter().enumerate() {
        show_tab(&mut h, *tab);
        let _ = take(&h, &deltas, &format!("{}-{}.png", i + 1, tab.label().to_lowercase()));
    }
    show_tab(&mut h, Tab::Page);
    h.set_size(vec2(1366.0, 768.0));
    h.run_steps(6);
    let _ = take(&h, &deltas, "11-home-1366.png");
    show_tab(&mut h, Tab::Place);
    let _ = take(&h, &deltas, "12-place-1366.png");
    h.set_size(vec2(1920.0, 1080.0));
    h.state_mut().shell.state.language = Language::French;
    h.state_mut().ribbon.switcher = true;
    // The switcher has faded in.
    h.run_steps(30);
    let _ = take(&h, &deltas, "13-place-french.png");
}
