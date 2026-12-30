//! The themes: picked in the bottom bar and in Settings, switched at the top right between the two defaults, taken from the
//! computer by Auto, each with its own page, and kept. Also the zones numbered across and lettered down, and the
//! screenshots of the themes.

use ecad_app::shell::app::App;
use ecad_app::shell::state::ShellState;
use ecad_app::shell::status_bar;
use ecad_app::shell::theme::Choice;
use ecad_widgets::Theme;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::common::{self, ById, Opts};
use crate::pages::project_panel::new_app;

fn harness() -> Harness<'static, App> {
    common::harness(Opts::new().size(1920.0, 1080.0).app(new_app()))
}

fn background(h: &Harness<'static, App>) -> eframe::egui::Color32 {
    h.state().cad.options.colours.sheet
}

fn named(word: &str) -> Theme {
    Theme::named(word).unwrap_or_else(|| panic!("no theme {word}"))
}

/// The theme on screen: what the shell reads, what egui's own widgets have, and the page of the theme.
fn assert_shown(h: &Harness<'static, App>, theme: Theme) {
    let s = theme.shell();
    assert_eq!(ecad_widgets::theme(), theme);
    let v = h.ctx.style_of(eframe::egui::Theme::Dark).visuals.clone();
    assert_eq!((v.dark_mode, v.panel_fill), (s.dark, ecad_widgets::color(s.panel)), "egui's own widgets follow {theme:?}");
    assert_eq!(background(h), ecad_widgets::color(s.page.sheet), "{theme:?} has its own page");
}

#[test]
fn the_bottom_bar_lists_auto_and_every_theme_and_shows_the_one_in_use() {
    let mut h = harness();
    assert_shown(&h, Theme::DARK);
    for theme in [named("full-dark"), Theme::LIGHT, Theme::DARK] {
        let button = status_bar::theme_button(h.state().shell_state().theme);
        h.get_by_label(&button).click();
        h.run_steps(2);
        for choice in Choice::all() {
            assert!(h.query_by_role_and_label(Role::Button, choice.name()).is_some(), "{} in the list", choice.name());
        }
        h.get_by_role_and_label(Role::Button, theme.shell().name).click();
        h.run_steps(3);
        assert_eq!(h.state().shell_state().theme, Choice::One(theme));
        assert_shown(&h, theme);
        assert_eq!((h.state().shell_state().light_theme, h.state().shell_state().dark_theme), (Theme::LIGHT, Theme::DARK), "the defaults stay");
    }
}

#[test]
fn the_top_right_button_switches_between_the_two_defaults() {
    let mut h = harness();
    let full = named("full-dark");
    let click = |h: &mut Harness<'static, App>, words: &str| {
        h.get_by_label(words).click();
        h.run_steps(3);
    };
    click(&mut h, "Switch to Light");
    assert_shown(&h, Theme::LIGHT);
    click(&mut h, "Switch to Dark");
    assert_shown(&h, Theme::DARK);
    // Another default dark theme: the button goes there. A theme picked by hand does not change what it switches between.
    h.state_mut().shell.state.set_default_theme(full, true);
    click(&mut h, "Switch to Light");
    click(&mut h, "Switch to Full dark");
    assert_shown(&h, full);
    // On Auto its tip says that a click leaves it.
    h.state_mut().shell.state.theme = Choice::Auto;
    h.state_mut().computer_dark = Some(true);
    h.run_steps(3);
    assert_shown(&h, full);
    click(&mut h, "Switch to Light and stop following the computer (Auto)");
    assert_eq!(h.state().shell_state().theme, Choice::One(Theme::LIGHT));
}

#[test]
fn auto_follows_the_computer_between_the_defaults_while_ecad_runs() {
    let mut h = harness();
    let full = named("full-dark");
    h.state_mut().shell.state.theme = Choice::Auto;
    h.state_mut().shell.state.set_default_theme(full, true);
    for (computer, theme, says) in [
        (Some(true), full, "This computer is dark now: Full dark."),
        (Some(false), Theme::LIGHT, "This computer is light now: Light."),
        (None, Theme::LIGHT, "This computer does not say whether it is light or dark, so Auto is light: Light."),
    ] {
        h.state_mut().computer_dark = computer;
        h.run_steps(3);
        assert_shown(&h, theme);
        h.get_by_label(&status_bar::theme_button(Choice::Auto)).click();
        h.run_steps(2);
        assert!(h.query_by_label(says).is_some(), "the list says {says}");
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(2);
    }
}

/// The stable id of a theme's picture in Settings is this and the theme's word; its two buttons add `.light` and `.dark`.
const THEMES: &str = "ecad.settings.themes.";

/// Settings ▸ Appearance open in a window `width` wide.
fn in_settings(width: f32, deltas: Option<crate::canvas::mouse::Deltas>) -> Harness<'static, App> {
    let mut h = common::built(Opts::new().size(width, 1080.0).clipped().deltas(deltas).app(new_app()));
    h.run_steps(3);
    h.state_mut().open_settings(ecad_app::settings::Section::Display);
    h.run_steps(4);
    h
}

fn click(h: &mut Harness<'static, App>, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// The three choices of **Use now**, and which is lit.
fn use_now(h: &Harness<'static, App>) -> Option<&'static str> {
    let lit = |id: &str| h.get_by_id(id).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True);
    ["light", "dark", "as the computer"].into_iter().find(|w| lit(&format!("ecad.settings.use-now.{w}")))
}

#[test]
fn settings_shows_every_theme_and_a_click_on_its_picture_only_tries_it() {
    let mut h = in_settings(1920.0, None);
    for theme in Theme::all() {
        for end in ["", ".light", ".dark"] {
            assert!(h.query_by_id(&format!("{THEMES}{}{end}", theme.word())).is_some(), "{theme:?}{end}");
        }
        let [picture, light] = ["", ".light"].map(|end| h.get_by_id(&format!("{THEMES}{}{end}", theme.word())).rect());
        let next = h.get_by_label("Placing symbols").rect();
        assert!(picture.bottom() < light.top() && light.bottom() < next.top(), "the buttons of {theme:?} are under its picture, on the card");
    }
    assert_eq!(use_now(&h), Some("dark"));
    click(&mut h, &format!("{THEMES}full-dark"));
    assert_shown(&h, named("full-dark"));
    let state = h.state().shell_state();
    assert_eq!((state.light_theme, state.dark_theme), (Theme::LIGHT, Theme::DARK), "the two stay");
    assert_eq!(use_now(&h), None, "it is neither of the two");
    assert!(h.query_by_label("You are trying Full dark. Your two themes stay.").is_some());
    click(&mut h, "ecad.settings.use-now.light");
    assert_shown(&h, Theme::LIGHT);
}

#[test]
fn any_theme_can_be_the_light_one_or_the_dark_one() {
    let mut h = in_settings(1920.0, None);
    let full = named("full-dark");
    // The dark theme is in use, so another dark theme is in use at once.
    click(&mut h, &format!("{THEMES}full-dark.dark"));
    assert_shown(&h, full);
    assert_eq!(use_now(&h), Some("dark"));
    // A dark theme as the light one: nothing changes until the light one is used, and the button at the top right goes to it and back.
    click(&mut h, &format!("{THEMES}dark.light"));
    assert_shown(&h, full);
    for (to, theme, lit) in [("Switch to Dark", Theme::DARK, "light"), ("Switch to Full dark", full, "dark")] {
        h.get_by_label(to).click();
        h.run_steps(3);
        assert_shown(&h, theme);
        assert_eq!(use_now(&h), Some(lit));
    }
    // As the computer.
    click(&mut h, "ecad.settings.use-now.as the computer");
    assert!(h.query_by_label("This computer does not say whether it is light or dark, so Auto is light: Dark.").is_some());
    assert_shown(&h, Theme::DARK);
    h.state_mut().computer_dark = Some(true);
    h.run_steps(3);
    assert_shown(&h, full);
    assert_eq!(use_now(&h), Some("as the computer"));
    // Kept, whatever kind each is of.
    let back = ShellState::from_stored(Some(&h.state().shell_state().to_stored())).0;
    assert_eq!((back.theme, back.light_theme, back.dark_theme), (Choice::Auto, Theme::DARK, full));
}

#[test]
fn a_strip_of_themes_without_room_goes_along_with_its_arrows() {
    let mut h = in_settings(1000.0, None);
    let last = Theme::all().last().expect("a theme");
    let id = format!("{THEMES}{}", last.word());
    let place = |h: &Harness<'static, App>| h.query_by_id(&id).map(|n| n.rect().left());
    let before = place(&h);
    h.get_by_label("Later themes").click();
    h.run_steps(6);
    let after = place(&h).expect("the last theme is in the strip");
    assert!(before.is_none_or(|b| after < b), "{before:?} -> {after}");
    let right = h.get_by_label("Later themes").rect().left();
    assert!(h.get_by_id(&id).rect().right() <= right + 0.5, "it is in view");
}

/// The page in every theme, kept when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn pictures_of_the_look_page() {
    if common::shots().is_none() {
        return;
    }
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = in_settings(1920.0, Some(deltas.clone()));
    for theme in Theme::all() {
        h.state_mut().theme_command(&format!("ui.theme {}", theme.word()));
        h.run_steps(4);
        common::save_shot(&h, &deltas, &format!("look-{}.png", theme.word()));
    }
}

#[test]
fn what_is_kept_is_the_theme_in_use_and_the_two_defaults() {
    let mut state = ShellState { theme: Choice::Auto, interface_scale: 1.25, ..ShellState::default() };
    state.set_default_theme(named("full-dark"), true);
    let stored = state.to_stored();
    let back = ShellState::from_stored(Some(&stored)).0;
    assert_eq!((back.theme, back.light_theme, back.dark_theme), (Choice::Auto, Theme::LIGHT, named("full-dark")));
    let new = ShellState::from_stored(Some("{}")).0;
    assert_eq!((new.theme, new.light_theme, new.dark_theme), (Choice::One(Theme::DARK), Theme::LIGHT, Theme::DARK), "to begin with");
    // A word that names no theme is what ECAD starts with, and nothing else kept is lost.
    let odd = r#"{"theme": "sepia", "light_theme": "sepia", "dark_theme": "sepia", "interface_scale": 1.25}"#;
    let (back, said) = ShellState::from_stored(Some(odd));
    assert_eq!((back.theme, back.light_theme, back.dark_theme), (Choice::One(Theme::DARK), Theme::LIGHT, Theme::DARK));
    assert_eq!((back.interface_scale, said), (1.25, None));
}

#[test]
fn ui_theme_picks_a_theme_and_a_default() {
    let mut h = harness();
    let t = h.state_mut();
    t.theme_command("ui.theme full-dark");
    assert_eq!(t.shell_state().theme, Choice::One(named("full-dark")));
    t.theme_command("ui.theme default FULL-DARK");
    assert_eq!(t.shell_state().dark_theme, named("full-dark"));
    t.theme_command("ui.theme default dark light");
    assert_eq!((t.shell_state().light_theme, t.shell_state().dark_theme), (Theme::DARK, named("full-dark")));
    t.theme_command("ui.theme default light");
    t.theme_command("ui.theme default full-dark sideways");
    assert_eq!(t.developer.reply, ["ui.theme default takes a theme, then light or dark, not \"sideways\"."]);
    t.theme_command("ui.theme auto");
    assert_eq!(t.developer.reply, ["The theme is Auto. The default light theme is Light, the default dark one Full dark."]);
    for wrong in ["ui.theme paper", "ui.theme default auto"] {
        t.theme_command(wrong);
        assert!(t.developer.reply.concat().contains("auto, light, dark, full-dark"), "{:?}", t.developer.reply);
    }
    assert_eq!(t.shell_state().theme, Choice::Auto, "a wrong word changes nothing");
}

/// Every theme has its name in every language ECAD speaks: one added to the list is not shown in English alone.
#[test]
fn every_theme_is_named_in_every_language() {
    for theme in Theme::all() {
        let english = theme.shell().name;
        for language in ["fr", "de"] {
            let shown = ecad_app::text::scope(language, || ecad_app::shell::theme::name(theme));
            assert_ne!(shown, english, "{language}");
        }
    }
}

#[test]
fn a_new_projects_zones_are_numbered_across_and_lettered_down() {
    let mut h = harness();
    let p = h.state().project().cloned().expect("a project");
    let (col, row) = p
        .read(&mut h.state_mut().cad.session, |p, _| {
            let doc = p.ledger.document();
            let page = doc.page_order().first().copied().expect("a page");
            let g = ecad_model::document::sheet::Grid::of(doc, page);
            (g.column_label(5), g.row_label(2))
        })
        .expect("read");
    assert_eq!((col.as_str(), row.as_str()), ("5", "B"), "zones A–F down the sides, 1–8 across the top");
}

/// Boards 1.15, 1.16, 1.17 and 1.18 at 1920 × 1080 for the side-by-sides (written only when
/// `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; nothing is asserted about the
/// pictures).
#[test]
fn screenshots_of_both_themes_the_parts_list_and_compare() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3d-shots-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = common::built(common::Opts::new().size(1920.0, 1080.0).clipped().deltas(Some(deltas.clone())).app(new_app()));
    h.run_steps(6);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let project = h.state().project().cloned();
    let order =
        project.and_then(|p| p.read(&mut h.state_mut().cad.session, |p, _| p.ledger.document().page_order().to_vec()).ok()).unwrap_or_default();
    let page = order.get(1).or(order.first()).copied();
    let fit = |h: &mut Harness<'static, App>| {
        h.run_steps(6);
        h.state_mut().fit_sheet();
        h.run_steps(4);
    };
    // 1.17: the light interface on paper, Book and the inspector open.
    if let Some(p) = page {
        h.state_mut().show_page(p).unwrap();
    }
    h.state_mut().shell.state.theme = Choice::One(Theme::LIGHT);
    h.state_mut().open_card(ecad_app::shell::cards::Card::Browser);
    h.state_mut().open_inspector();
    fit(&mut h);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-D-1.17-ours.png"));
    // 1.18: full dark with its dark page, the theme list open.
    let full = Choice::One(named("full-dark"));
    h.state_mut().shell.state.theme = full;
    h.state_mut().close_card(ecad_app::shell::cards::Card::Browser);
    fit(&mut h);
    h.get_by_label(&status_bar::theme_button(full)).click();
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-D-1.18-ours.png"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    // 1.15: the parts list page, its lines listed under each device, Book open.
    h.state_mut().shell.state.theme = Choice::One(Theme::DARK);
    h.state_mut().open_card(ecad_app::shell::cards::Card::Browser);
    let _ = h.state_mut().cad.session.execute("setdefault", &serde_json::json!({"key": "bom.lines", "level": "project", "value": "nested"}));
    if let Ok(v) = h.state_mut().cad.session.execute("newpage", &serde_json::json!({"report": "Parts list", "title": "Parts list"})) {
        h.run_steps(4);
        let hex = v["page"].as_str().unwrap_or_default().rsplit('-').next().unwrap_or_default().to_string();
        if let Ok(n) = u128::from_str_radix(&hex, 16) {
            let _ = h.state_mut().show_page(ecad_model::PageId::from(n));
        }
    }
    fit(&mut h);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-D-1.15-ours.png"));
    // 1.16: the Compare layout, opened from History.
    if let Some(p) = page {
        h.state_mut().show_page(p).unwrap();
    }
    h.state_mut().open_compare();
    fit(&mut h);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-D-1.16-ours.png"));
}

#[test]
fn compare_lays_out_a_header_over_the_canvas_and_a_list_under_it_and_closes() {
    let mut h = harness();
    let before = h.state().shell.slots.expect("slots").main;
    h.state_mut().open_compare();
    h.run_steps(3);
    let slots = h.state().shell.slots.expect("slots");
    let (head, list) = slots.compare.expect("compare's slots");
    assert_eq!((head.height(), list.height()), (ecad_app::shell::layout::COMPARE_HEADER, ecad_app::shell::layout::COMPARE_LIST));
    assert!(slots.main.top() >= head.bottom() && slots.main.bottom() <= list.top(), "the canvas sits between them");
    assert!(slots.main.height() < before.height());
    assert!(h.state().shell.compare.rows().is_empty(), "nothing is issued yet, so there is nothing to compare");
    h.get_by_label(ecad_app::shell::compare::CLOSE).click();
    h.run_steps(3);
    assert!(!h.state().shell_state().compare);
    assert_eq!(h.state().shell.slots.expect("slots").main, before);
}

/// Every file in `dir`, by its name, with its bytes.
fn files(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let read = std::fs::read_dir(dir).expect("the folder");
    read.map(|f| f.expect("a file").path()).map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap())).collect()
}

#[test]
fn prints_pdfs_and_dxf_are_the_same_under_every_theme() {
    let (_tmp, mut h) = crate::wires::volt_drop::demo(crate::canvas::mouse::Deltas::default());
    let mut first = None;
    for theme in Theme::all() {
        h.state_mut().theme_command(&format!("ui.theme {}", theme.word()));
        h.run_steps(4);
        assert_shown(&h, theme);
        let dir = common::Tmp::new("theme-output");
        for colour in ["mono", "colour"] {
            let session = &mut h.state_mut().cad.session;
            let file = dir.0.join(format!("{colour}.pdf"));
            session.execute("printbook", &serde_json::json!({"path": file, "colour": colour})).unwrap();
        }
        h.state_mut().cad.session.execute("exportdxf", &serde_json::json!({"folder": dir.0, "colour": "colour"})).unwrap();
        let written = files(&dir.0);
        assert!(written.len() > 2 && written.values().all(|bytes| !bytes.is_empty()), "{:?}", written.keys());
        let first = first.get_or_insert_with(|| written.clone());
        assert!(first.keys().eq(written.keys()), "{theme:?}");
        for (name, bytes) in &written {
            assert!(first[name] == *bytes, "{name} differs under {theme:?}");
        }
    }
}
