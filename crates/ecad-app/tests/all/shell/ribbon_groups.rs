//! The groups of Draw ▸ Schematic, on the demo: what stands in the row, in each language and on a narrow window, what a
//! group's panel holds, and that PLC slot starts placing one. `ECAD_TESTER_SHOTS` takes the pictures.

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

fn groups() -> &'static [ribbon::Group] {
    ribbon::groups(Workspace::Draw, Tab::Page, PageType::Schematic)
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
        let shown = on_screen(&h);
        let row = groups().iter().flat_map(|g| g.buttons).filter(|b| b.stand != Stand::Panel);
        let missing: Vec<String> = row.map(|b| word(l, b.label)).filter(|w| !shown.contains(w)).collect();
        assert!(missing.is_empty(), "{l:?}, {tall} px tall: {missing:?} are not in the row");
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

#[test]
fn a_panel_holds_what_the_row_does_not() {
    let (_dir, mut h) = schematic(&Deltas::default());
    for g in groups() {
        let count = |h: &H, label: &str| on_screen(h).iter().filter(|x| *x == label).count();
        let before: Vec<usize> = g.buttons.iter().map(|b| count(&h, b.label)).collect();
        h.state_mut().ribbon.open = Some(g.caption);
        h.run_steps(3);
        for (b, was) in g.buttons.iter().zip(before) {
            let more = usize::from(b.stand == Stand::Panel);
            assert_eq!(count(&h, b.label), was + more, "{} ▸ {}", g.caption, b.label);
        }
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
}

#[test]
fn plc_slot_places_a_plc_slot() {
    let (_dir, mut h) = schematic(&Deltas::default());
    crate::shell::on_the_demo::ribbon(&mut h, "PLC slot");
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("place"));
    assert_eq!(h.state().shell.tools.placing.query, "plc", "the picker shows the PLC slots");
    assert!(on_screen(&h).iter().any(|b| b.starts_with("PLC digital input slot")), "{:?}", on_screen(&h));
}

#[test]
fn the_pictures() {
    let deltas = Deltas::default();
    let (_dir, mut h) = schematic(&deltas);
    let _ = take(&h, &deltas, "1-ribbon.png");
    for g in groups() {
        h.state_mut().ribbon.open = Some(g.caption);
        // The panel has faded in.
        h.run_steps(30);
        let _ = take(&h, &deltas, &format!("2-panel-{}.png", g.caption.to_lowercase()));
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
}
