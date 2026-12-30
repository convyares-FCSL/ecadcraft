//! Panels ▸ 3D's card on the folder shared with the 3D program: it makes and shows the folder, the ribbon's **Export for 3D**
//! writes `+CP1` into it and says what it wrote, and everything on the card is inside its edges. The layout page stays in
//! view beside it, and what the link is stands behind its **i**.

use crate::common::{self, ById, run_laid_out as run};
use crate::pages::project_panel::{click, head, new_app};
use ecad_app::panels::three_d::{ABOUT, FOLDER_PATH, STATE};
use ecad_app::shell::app::App;
use ecad_engine::underlay::exchange_folder::{Folder, INDEX};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type H = Harness<'static, App>;

/// A window with `-K01` in `+CP1`, its layout page shown, and `exchange` as the exchange folder.
fn window(exchange: Option<Folder>) -> H {
    window_with(exchange, None)
}

fn window_with(exchange: Option<Folder>, deltas: Option<common::Deltas>) -> H {
    let mut h = common::built(common::Opts::new().size(1920.0, 1080.0).sixty().deltas(deltas).app(new_app()));
    h.state_mut().files.exchange = exchange;
    h.run_steps(5);
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    crate::common::to_panels(&mut h);
    h.run_steps(3);
    h
}

/// What the card says about the link, by its **i**.
fn about(h: &mut H) {
    h.get_by_id(ABOUT).click();
    h.run_steps(4);
}

#[test]
fn the_card_makes_the_folder_and_the_panel_is_exported_into_it() {
    let tmp = tempfile::Builder::new().prefix("ecad 3D card ").tempdir().unwrap();
    let root = tmp.path().join("3D link");
    let mut h = window(Some(Folder::at(&root)));
    run(&mut h, "projectprops", json!({"title": "Motor starter"}));
    assert!(!root.exists(), "nothing is made before the card is shown");
    // The layout page shows in Panels ▸ 2D Layout; its ribbon goes to the 3D tab, whose card shows the folder.
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    assert!(h.query_by_id(FOLDER_PATH).is_none() && h.query_by_id(STATE).is_some(), "the state alone, until the i is pressed");
    about(&mut h);
    assert!(h.query_by_id(FOLDER_PATH).is_some());
    let list = || -> Value { serde_json::from_slice(&std::fs::read(root.join(INDEX)).expect("the list")).unwrap() };
    assert_eq!(list()["panels"], json!([]), "the folder is made, with an empty list");
    h.get_by_label("Copy").click();
    let path = root.display().to_string();
    let copied = (0..4).any(|_| {
        h.run_steps(1);
        h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if *t == path))
    });
    assert!(copied, "Copy puts the folder's path on the clipboard");

    let before = head(&mut h);
    click(&mut h, "Export for 3D");
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "exporting records nothing");
    assert!(h.state().settings.link_3d.result.is_some(), "the export says what it wrote");
    let waiting = list()["panels"][0].clone();
    assert_eq!((waiting["project"]["title"].clone(), waiting["designation"].clone()), (json!("Motor starter"), json!("+CP1")), "it is in the list");
    assert!(root.join(waiting["file"].as_str().unwrap()).is_file(), "the file is written");
}

/// Without an exchange folder (no home folder is known) the card and both buttons say so, and nothing is written.
#[test]
fn without_a_home_folder_the_card_and_the_buttons_say_so() {
    let mut h = window(None);
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    about(&mut h);
    let words = "ECAD cannot find your home folder, so there is no folder for the 3D link.";
    assert!(h.query_by_id(FOLDER_PATH).is_none() && h.query_by_label(words).is_some());
    for button in ["Export for 3D", "Update from 3D"] {
        h.state_mut().settings.link_3d.error = None;
        click(&mut h, button);
        assert!(h.state_mut().wait_from_3d(std::time::Duration::from_secs(20)));
        h.run_steps(3);
        assert_eq!(h.state().settings.link_3d.error.as_deref(), Some(words), "{button}");
    }
}

/// The layout page is in view in Panels ▸ 3D and takes a click as in 2D Layout, but not one on the card over it. The ribbon's
/// **About the link** and the card's **i** are the same switch.
#[test]
fn the_layout_page_stays_in_view_beside_the_card() {
    use ecad_app::shell::Tab;
    let tmp = tempfile::Builder::new().prefix("ecad 3D beside ").tempdir().unwrap();
    let mut h = window(Some(Folder::at(tmp.path())));
    let page = h.state().panel.active;
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(3);
    assert!(h.state().shell.page_rect.is_none());
    h.state_mut().shell.state.set_tab(Tab::ThreeD);
    h.run_steps(4);
    let shown = h.state().shell.page_rect.expect("the page is in view");
    assert_eq!(h.state().panel.active, page);
    let card = h.get_by_id(STATE).rect();
    let ctx = h.ctx.clone();
    assert!(shown.contains(card.center()) && !h.state().over_shown_page(&ctx, card.center()), "the card is over the page");
    assert!(h.state().over_shown_page(&ctx, h.state().shell.slots.unwrap().clear().center()), "and leaves its middle free");
    about(&mut h);
    assert!(h.query_by_id(FOLDER_PATH).is_some());
    let on_ribbon = h.query_all_by_label("About the link").find(|n| n.rect().bottom() < shown.top().max(card.top())).expect("on the ribbon");
    on_ribbon.click();
    h.run_steps(4);
    assert!(h.query_by_id(FOLDER_PATH).is_none(), "the ribbon's button hides it");
}

/// Nothing on the 3D card is laid out past its edges, at a full and at a small window, before and after a step has said
/// what it wrote: what is past the edges is cut off.
#[test]
fn everything_on_the_3d_card_is_inside_its_edges() {
    let title = "Drawing from 3D \u{b7} +CP1";
    let tmp = tempfile::Builder::new().prefix("ecad-3d-card-").tempdir().unwrap();
    for width in [1920.0, 1000.0] {
        let mut h = common::built(common::Opts::new().size(width, 1080.0).sixty().app(new_app()));
        h.state_mut().files.exchange = Some(Folder::at(tmp.path().join("a person's folder with a long name").join("ECADCraft").join("3D link")));
        h.run_steps(5);
        let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
        run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
        run(&mut h, "newpage", json!({"location": "+CP1"}));
        crate::common::to_panels(&mut h);
        h.run_steps(3);
        h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::ThreeD);
        h.run_steps(4);
        about(&mut h);
        for said in [None, Some("Wrote +CP1 for 3D: ")] {
            if let Some(words) = said {
                let folder = "a project folder with a long name/".repeat(4);
                let words =
                    format!("{words}12 devices, 3 rails, 4 trunking runs (2 without a size, 12 not in panel yet), C:/{folder}+CP1.panel.json.");
                let page = h.state().panel.active.expect("a page is shown");
                h.state_mut().settings.link_3d.result = Some((page, words));
                h.run_steps(3);
            }
            // The card clips what it holds to itself, so its shapes are those clipped as its title is.
            let shapes = &h.output().shapes;
            let holds_title = |s: &egui::Shape| matches!(s, egui::Shape::Text(t) if t.galley.text() == title);
            let card = shapes.iter().find(|s| holds_title(&s.shape)).expect("the card's title").clip_rect;
            let inside = shapes.iter().filter(|s| s.clip_rect == card).map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_positive());
            let mut count = 0;
            for r in inside {
                count += 1;
                assert!(card.expand(0.5).contains_rect(r), "at {width}: {r:?} is past the card {card:?}");
            }
            assert!(count > 6, "the card's lines, fields and buttons");
        }
    }
}

/// A project given on the program's command line is open before the program has worked out its folder for the 3D link.
#[test]
fn a_project_open_before_the_exchange_folder_is_known_gets_it_too() {
    let tmp = tempfile::Builder::new().prefix("ecad folder later ").tempdir().unwrap();
    let mut h = window(None);
    for (folder, said) in [(None, "A person sets it"), (Some(Folder::at(tmp.path())), "No drawing of +CP1 came from 3D yet")] {
        h.state_mut().set_exchange_folder(folder);
        let e = h.state_mut().cad.run("panelfrom3dinfo", json!({"location": "+CP1"})).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
}

/// Another folder chosen in Settings is used at once and kept, SolidCraft's approval is asked for, and the card makes and shows
/// the folder. The button goes back to the one in the home folder.
#[test]
fn the_folder_is_chosen_in_settings() {
    use ecad_app::settings::{Section, projects};
    use ecad_app::shell::state::ShellState;
    let tmp = tempfile::Builder::new().prefix("ecad folder chosen ").tempdir().unwrap();
    let (home, other) = (tmp.path().join("home"), tmp.path().join("other drive"));
    let deltas = common::Deltas::default();
    let mut h = window_with(None, Some(deltas.clone()));
    h.state_mut().files.home = Some(home.clone());
    h.state_mut().use_link_folder();
    let own = Folder::in_home(&home);
    assert_eq!(h.state().files.exchange, Some(own.clone()), "the one in the home folder to begin with");
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    assert!(own.root().join(INDEX).is_file());

    h.state_mut().open_settings(Section::Projects);
    h.run_steps(4);
    let asks = |h: &H| h.query_all_by_label_contains("SolidCraft has to approve the new folder").next().is_some();
    assert!(!asks(&h) && h.query_by_id(projects::OWN_LINK_FOLDER).is_none());
    h.get_by_id(projects::LINK_FOLDER).click();
    h.run_steps(2);
    common::keys(&mut h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(other.display().to_string()));
    h.run_steps(2);
    assert!(!other.exists(), "nothing is made while a path is typed");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().files.exchange, Some(Folder::at(&other)));
    assert!(asks(&h) && other.join(INDEX).is_file(), "it is there to be approved, and the page says so");
    for theme in ecad_widgets::Theme::all() {
        h.state_mut().theme_command(&format!("ui.theme {}", theme.word()));
        h.run_steps(4);
        common::save_shot(&h, &deltas, &format!("link-folder-{}.png", theme.word()));
    }

    // Started again.
    let kept = h.state().shell.state.to_stored();
    h.state_mut().shell.state = ShellState::from_stored(Some(&kept)).0;
    h.state_mut().use_link_folder();
    assert_eq!(h.state().files.exchange, Some(Folder::at(&other)));

    h.state_mut().open_settings(Section::Projects);
    h.run_steps(4);
    h.get_by_id(projects::OWN_LINK_FOLDER).click();
    h.run_steps(4);
    assert_eq!((h.state().files.exchange.clone(), h.state().shell.state.link_folder.as_str()), (Some(own), ""));
}
