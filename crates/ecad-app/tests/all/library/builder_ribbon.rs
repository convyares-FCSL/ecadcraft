//! While a symbol or a title block is drawn in the Library: Undo and Redo are the draft's, another tab leaves it as it is, and
//! the ribbon has the tools of the side shown.

use ecad_app::library::draft::Draft;
use ecad_app::library::sides::Side;
use ecad_app::library::{browser, builder, details, works};
use ecad_app::shell::theme::Choice;
use ecad_app::shell::view_shown::Drawing;
use ecad_app::shell::{Tab, Workspace};
use ecad_model::objects::title_block::{BlockItem, Rect, TitleBlockLayout};
use ecad_model::{Primitive, Pt};
use ecad_widgets::Theme;
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::{Event, Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use super::symbol_builder::{H, click_at, shell};
use crate::canvas::mouse::ok;
use crate::common::{ById, Tmp};
use crate::pages::project_panel::head;

/// A new symbol with two lines drawn, each one step, in a project that has a change of its own to undo.
fn two_lines() -> H {
    let mut h = shell(None);
    ok(&mut h, "line 0,0 40,0");
    h.state_mut().new_symbol();
    h.run_steps(4);
    for y in [0.0, 5.0] {
        draft(&mut h).add_graphic(Primitive::Line { a: Pt::new(0.0, y), b: Pt::new(10.0, y) });
    }
    h.run_steps(3);
    h
}

fn draft(h: &mut H) -> &mut Draft {
    &mut h.state_mut().library.builder.as_mut().expect("the builder").draft
}

fn lines(h: &mut H) -> usize {
    draft(h).shape.graphics.len()
}

/// The ribbon's button called `name`, with or without its key, if it is there; whether it can be pressed.
fn on_ribbon(h: &H, name: &str) -> Option<bool> {
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let with_key = format!("{name} (");
    h.query_all_by_role(Role::Button)
        .filter(|n| ribbon.contains(n.rect().center()))
        .find(|n| n.accesskit_node().label().is_some_and(|l| l == name || l.starts_with(&with_key)))
        .map(|n| !n.accesskit_node().is_disabled())
}

fn open_tab(h: &mut H, tab: Tab) {
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let at = h.query_all_by_label(tab.label()).map(|n| n.rect().center()).find(|c| ribbon.contains(*c)).expect("the ribbon's tab");
    click_at(h, at);
    h.run_steps(3);
    assert_eq!(h.state().shell.state.tab(), tab);
}

fn press(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    h.run_steps(3);
}

#[test]
fn the_undo_and_redo_buttons_step_the_symbol_that_is_drawn() {
    let mut h = two_lines();
    let before = head(&mut h);
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!((lines(&mut h), head(&mut h)), (1, before), "the last line goes, and the project stays");
    press(&mut h, "Redo (Ctrl+Y)");
    assert_eq!((lines(&mut h), head(&mut h)), (2, before));
}

#[test]
fn the_undo_and_redo_buttons_step_the_title_block_that_is_drawn() {
    let mut h = shell(None);
    ok(&mut h, r#"titleblock {"new":{"from":"blank","sheet":"A3","name":"Mine"}}"#);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    let id = h.state().library.tb.rows.iter().find(|r| r.name == "Mine").unwrap().id.clone();
    h.state_mut().tb_open(&id);
    h.run_steps(2);
    let d = h.state_mut().library.tb.draft.as_mut().unwrap();
    d.step();
    let text = BlockItem::Text { at: Rect::new(100.0, 20.0, 30.0, 8.0), text: "Aa".into(), draw: Default::default() };
    d.now.layout = TitleBlockLayout { items: vec![text], ..TitleBlockLayout::blank(180.0, 40.0) };
    h.run_steps(3);
    let items = |h: &H| h.state().library.tb.draft.as_ref().unwrap().now.layout.items.len();
    let (before, drawn) = (head(&mut h), items(&h));
    press(&mut h, "Undo (Ctrl+Z)");
    assert_ne!(items(&h), drawn, "the draft's step is undone");
    assert_eq!(head(&mut h), before, "and the project stays");
    press(&mut h, "Redo (Ctrl+Y)");
    assert_eq!((items(&h), head(&mut h)), (drawn, before));
}

#[test]
fn another_tab_shows_what_it_says_and_the_symbol_waits_in_its_own() {
    let mut h = two_lines();
    for tab in [Tab::Parts, Tab::TitleBlocks, Tab::Images, Tab::Libraries] {
        open_tab(&mut h, tab);
        assert!(h.query_by_id(builder::CANVAS).is_none(), "{tab:?} is under the symbol");
        assert!(h.query_by_id(details::NAME).is_none(), "{tab:?} has the symbol's details beside it");
    }
    // Ctrl+Z on another tab is not the symbol's.
    h.event(Event::PointerMoved(h.state().shell.slots.unwrap().main.center()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    open_tab(&mut h, Tab::Symbols);
    assert!(h.query_by_id(builder::CANVAS).is_some(), "it is there again");
    assert_eq!(lines(&mut h), 2, "as it was left");
    press(&mut h, "Undo (Ctrl+Z)");
    assert_eq!(lines(&mut h), 1, "with its steps");
}

#[test]
fn a_symbol_opened_from_another_tab_shows() {
    let mut h = shell(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(3);
    h.state_mut().new_symbol();
    h.run_steps(4);
    assert_eq!(h.state().shell.state.tab(), Tab::Symbols);
    assert!(h.query_by_id(builder::CANVAS).is_some());
}

#[test]
fn nothing_on_the_ribbon_acts_on_the_browsers_symbol_while_one_is_drawn() {
    let mut h = shell(None);
    h.state_mut().set_workspace(Workspace::Library);
    h.state_mut().shell.state.set_tab(Tab::Symbols);
    h.state_mut().library.browser.selected = Some(browser::Tile::Builtin(ecad_electrical::symbols::StarterKey::Coil));
    h.run_steps(3);
    assert_eq!((on_ribbon(&h, "Edit"), on_ribbon(&h, "Place")), (Some(true), Some(true)), "in the browser they are for what is picked");
    h.state_mut().new_symbol();
    h.run_steps(4);
    for name in ["Edit", "Place"] {
        assert_ne!(on_ribbon(&h, name), Some(true), "{name}");
    }
}

fn side(h: &mut H, side: Side) {
    h.state_mut().library.builder.as_mut().expect("the builder").side = side;
    h.run_steps(3);
}

/// The captions of the ribbon's groups, in their order.
fn groups(h: &H) -> Vec<String> {
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let named = h.query_all_by_role(Role::Button).filter(|n| ribbon.contains(n.rect().center()));
    let mut all: Vec<(f32, String)> =
        named.filter_map(|n| Some((n.rect().left(), n.accesskit_node().label()?.strip_suffix(" group")?.to_string()))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn the_ribbon_has_the_tools_of_the_side_shown() {
    let mut h = two_lines();
    assert_eq!(groups(&h), ["Symbol", "Draw", "Add", "Modify"]);
    h.get_by_label("Circle").click();
    h.run_steps(2);
    assert_eq!(h.state().library.builder.as_ref().unwrap().tool, ecad_app::library::Tool::Circle);
    h.get_by_label("Contacts").click();
    h.run_steps(3);
    assert_eq!(draft(&mut h).shape.contacts.as_ref().map(|c| c.list.len()), Some(1));
    assert_eq!(on_ribbon(&h, "Contacts"), Some(false), "once: more are added in the panel");

    side(&mut h, Side::Works);
    assert_eq!(groups(&h), ["Symbol", "Pick", "Its positions"]);
    assert_eq!(on_ribbon(&h, "Position"), Some(false), "nobody said that it is a switch");
    draft(&mut h).step();
    works::set_is(&mut draft(&mut h).shape, works::Is::Switch);
    h.run_steps(3);
    let count = |h: &mut H| draft(h).shape.works.positions.len();
    let (was, ribbon) = (count(&mut h), h.state().shell.slots.unwrap().ribbon);
    let position = h.query_all_by_label("Position").find(|n| ribbon.contains(n.rect().center())).expect("on the ribbon");
    position.click();
    h.run_steps(3);
    assert_eq!(count(&mut h), was + 1);
    h.get_by_label("Remove the last").click();
    h.run_steps(3);
    assert_eq!(count(&mut h), was);

    side(&mut h, Side::Panel);
    assert_eq!(groups(&h), ["Symbol"], "nothing is drawn there");
}

#[test]
fn close_keeps_what_was_changed_and_forgets_a_symbol_that_was_only_opened() {
    let drafts = |h: &mut H| {
        let of = h.state().library.drafts.by_project.values().map(Vec::len).sum::<usize>();
        h.run_steps(1);
        of
    };
    let mut h = two_lines();
    h.get_by_id(details::CLOSE).click();
    h.run_steps(3);
    assert!(h.state().library.builder.is_none() && h.query_by_id(builder::CANVAS).is_none(), "the browser is back");
    assert_eq!(drafts(&mut h), 1, "it stands under Drafts");
    assert_eq!(on_ribbon(&h, "Place"), Some(false), "and so are the browser's buttons");
    h.state_mut().new_symbol();
    h.run_steps(3);
    h.get_by_id(details::CLOSE).click();
    h.run_steps(3);
    assert_eq!(drafts(&mut h), 1, "an empty one leaves nothing behind");
}

/// Another project opens without the symbol that was being drawn, whose draft stays with its own project.
#[test]
fn another_project_never_takes_the_symbol_that_was_being_drawn() {
    let dir = Tmp::new("builder-projects");
    let mut h = two_lines();
    let kept =
        |h: &H| h.state().library.drafts.by_project.values().map(|of| of.iter().map(|d| d.shape.graphics.len()).collect()).collect::<Vec<Vec<_>>>();
    assert_eq!(kept(&h), [vec![2]]);
    // In a file, so that closing asks nothing.
    h.state_mut().save_as(&dir.path("first.ecadproj")).unwrap();
    h.state_mut().close_project();
    h.run_steps(3);
    assert!(!h.state().project_open());
    h.state_mut().new_project().unwrap();
    h.run_steps(3);
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    assert!(h.state().library.builder.is_none(), "the browser shows");
    h.state_mut().new_symbol();
    h.run_steps(3);
    let mut all = kept(&h);
    all.sort();
    assert_eq!(all, [vec![0], vec![2]], "each project has its own");
}

/// Save, Save as new and Close are on the ribbon whole at any width, on every side, and a grey Save is there with its reason.
#[test]
fn save_is_in_reach_at_any_width() {
    for (w, height) in [(1366.0, 768.0), (1024.0, 700.0)] {
        let mut h = two_lines();
        h.set_size(vec2(w, height));
        for s in Side::ALL {
            side(&mut h, s);
            let ribbon = h.state().shell.slots.unwrap().ribbon;
            for id in [details::SAVE, details::SAVE_AS, details::CLOSE] {
                assert!(ribbon.contains_rect(h.get_by_id(id).rect()), "{id} at {w}, {s:?}");
            }
        }
        let doc = crate::pages::project_panel::doc(&mut h);
        let missing = draft(&mut h).missing(&doc, None).first().expect("something is missing").text.clone();
        let save = h.get_by_id(details::SAVE);
        assert!(save.accesskit_node().is_disabled());
        save.hover();
        h.run_steps(60);
        assert!(h.query_by_label(&format!("Save to project\n{missing}")).is_some(), "its tip says what is missing: {missing}");
    }
}

/// Over a symbol and a title block the switches of the bottom bar are grey, and nothing pressed there reaches the page behind.
#[test]
fn the_switches_never_act_on_a_page_that_is_hidden() {
    let mut h = two_lines();
    let page = |h: &H| (h.state().shell.state.grid, h.state().cad.session.drafting_settings().snapmode, h.state().cad.canvas.xf.map(|x| x.scale));
    let look = |h: &mut H, name: &str| {
        let was = page(h);
        let bar = h.state().shell.slots.unwrap().status;
        for name in ["Grid", "Snap", "Ortho"] {
            let n = h.query_all_by_label(name).find(|n| bar.contains(n.rect().center())).expect(name);
            let node = n.accesskit_node();
            assert!(node.is_disabled() && node.toggled() != Some(Toggled::True), "{name}");
            let at = n.rect().center();
            click_at(h, at);
        }
        h.event(Event::PointerMoved(h.state().shell.slots.unwrap().main.center()));
        h.key_press(Key::F);
        h.run_steps(3);
        assert_eq!(page(h), was, "{name}: the page is as it was");
        assert_eq!(h.state().zoom_percent(), None, "{name}: and its zoom is not said");
    };
    assert_eq!(h.state().drawing_shown(), Some(Drawing::Symbol(Side::Symbol)));
    look(&mut h, "a symbol");
    side(&mut h, Side::Panel);
    assert_eq!(h.state().drawing_shown(), Some(Drawing::Symbol(Side::Panel)));
    look(&mut h, "its panel side");
    open_tab(&mut h, Tab::TitleBlocks);
    assert_eq!(h.state().drawing_shown(), Some(Drawing::TitleBlock));
    look(&mut h, "a title block");
    // The View tab keeps to the drawing that stays under it.
    open_tab(&mut h, Tab::View);
    for name in ["Grid", "Snap", "Ortho", "Points", "Fit"] {
        assert_eq!(on_ribbon(&h, name), Some(false), "{name}");
    }
    open_tab(&mut h, Tab::Parts);
    assert_eq!(h.state().drawing_shown(), None, "a list is no drawing");
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(3);
    assert_eq!(h.state().drawing_shown(), Some(Drawing::Page));
    assert!(h.state().zoom_percent().is_some());
}

/// The builder's three sides, a title block and a page, wide and narrow, in dark and light, for a person to look at (written only
/// when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_what_is_drawn_in_the_library() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = shell(Some(deltas.clone()));
    h.state_mut().new_symbol();
    h.run_steps(3);
    let d = draft(&mut h);
    works::add_contacts(&mut d.shape);
    works::add_contact(&mut d.shape);
    works::set_is(&mut d.shape, works::Is::Switch);
    works::set_ready(&mut d.shape, works::Ready::OffBetween);
    works::add_contact(&mut d.shape);
    (d.name, d.key, d.prefix) = ("Hand off auto".into(), "hoa".into(), "S".into());
    d.add_slot("tag", Pt::new(-20.0, 0.0)).unwrap();
    for (width, height) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(vec2(width, height));
        for (theme, called) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
            h.state_mut().shell.state.theme = Choice::One(theme);
            let of = format!("{width}-{called}");
            let take = |h: &mut H, name: &str| {
                h.event(Event::PointerMoved(eframe::egui::pos2(5.0, height / 2.0)));
                h.run_steps(8);
                let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("{name}-{of}.png")));
            };
            h.state_mut().set_workspace(Workspace::Library);
            h.state_mut().shell.state.set_tab(Tab::Symbols);
            for (s, name) in [(Side::Symbol, "symbol"), (Side::Works, "works"), (Side::Panel, "panel")] {
                side(&mut h, s);
                take(&mut h, name);
            }
            h.state_mut().open_title_blocks(None);
            take(&mut h, "title-block");
            h.state_mut().set_workspace(Workspace::Draw);
            take(&mut h, "page");
        }
    }
}
