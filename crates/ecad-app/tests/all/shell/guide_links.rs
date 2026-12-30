//! Links and pictures of the guides in Help (docs/user/projects.md, "Home").

use ecad_app::shell::theme::Choice;
use ecad_widgets::Theme;
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, Rect, TouchPhase, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::{build, new_app};
use crate::shell::on_the_demo::H;

const BACK: &str = "ecad.help.back";
const FORWARD: &str = "ecad.help.forward";

/// Open the guide `file`, called `title` in the list.
fn guide(h: &mut H, file: &str, title: &str) {
    h.state_mut().open_help();
    h.state_mut().shell.home.guides = title.into();
    h.run_steps(4);
    click(h, &format!("ecad.help.guide.{file}"));
    // Its contents beside it, and read from its top.
    h.state_mut().shell.home.guides.clear();
    h.run_steps(2);
    turn_wheel(h, 100_000.0);
}

/// How far down the window the heading `words` stands, when it is there.
fn heading(h: &H, words: &str) -> Option<f32> {
    h.query_all_by_label(words).filter(|n| n.rect().left() > 500.0).map(|n| n.rect().top()).find(|y| (0.0..1080.0).contains(y))
}

/// Turn the wheel over the page, `by` points: down is less than 0.
fn turn_wheel(h: &mut H, by: f32) {
    let size = h.ctx.content_rect().size();
    h.event(Event::PointerMoved(pos2(size.x * 0.6, size.y * 0.6)));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: MouseWheelSource::Wheel,
    });
    h.run_steps(12);
}

/// Read on until `place` says where in the window it stands, clear of the edges.
fn read_to(h: &mut H, what: &str, place: impl Fn(&H) -> Option<Rect>) -> f32 {
    for _ in 0..200 {
        let all = h.ctx.content_rect();
        // Under Home's head and the bar, and over its foot.
        if let Some(r) = place(h).filter(|r| (175.0..all.bottom() - 70.0).contains(&r.top())) {
            return r.top();
        }
        turn_wheel(h, -250.0);
    }
    panic!("no {what} in the guide");
}

fn rect(h: &H, id: &str) -> Option<Rect> {
    h.query_all_by_id(id).next().map(|n| n.rect())
}

/// Read on to the first of the links with this id. Returns how far down the window it then is.
fn scroll(h: &mut H, id: &str) -> f32 {
    read_to(h, id, |h| rect(h, id))
}

fn place(h: &H, id: &str) -> f32 {
    rect(h, id).unwrap_or_else(|| panic!("no {id}")).top()
}

fn click(h: &mut H, id: &str) {
    h.query_all_by_id(id).next().unwrap_or_else(|| panic!("no {id}")).click();
    h.run_steps(8);
}

/// A link to a heading of another guide opens it there; Back returns, link by link, to the place it was clicked at, and
/// Forward goes on again.
#[test]
fn a_link_opens_the_guide_at_its_heading_and_back_and_forward_go_between() {
    const FIRST: &str = "ecad.help.link.drawing.md#move-turn-copy-delete";
    const SECOND: &str = "ecad.help.link.#themes";
    let mut h = build(new_app(), None);
    guide(&mut h, "quick-start", "Quick start");
    let from = scroll(&mut h, FIRST);
    click(&mut h, FIRST);
    let y = heading(&h, "Move, turn, copy, delete").expect("the heading");
    assert!(y < 250.0, "at the top of the text: {y}");
    // A link in the same guide is a place to return to as well.
    let second = scroll(&mut h, SECOND);
    click(&mut h, SECOND);
    let there = heading(&h, "Themes").expect("the second heading");
    assert!(there < 250.0, "{there}");
    click(&mut h, BACK);
    assert!((place(&h, SECOND) - second).abs() < 1.0, "where the second link was clicked");
    click(&mut h, BACK);
    assert!((place(&h, FIRST) - from).abs() < 1.0, "where the first was");
    click(&mut h, FORWARD);
    click(&mut h, FORWARD);
    assert_eq!(heading(&h, "Themes"), Some(there), "on again, to the second heading");
}

/// A guide picked from the list can be gone back from too, as far as the start page; the contents only scroll.
#[test]
fn back_leads_from_any_page_to_the_start_page() {
    let mut h = build(new_app(), None);
    h.state_mut().open_home_at(ecad_app::shell::home::View::Learn);
    h.run_steps(4);
    assert!(h.get_by_id(BACK).accesskit_node().is_disabled(), "nothing was read yet");
    click(&mut h, "ecad.help.topic.projects");
    assert!(heading(&h, "Projects").is_some_and(|y| y < 250.0), "the topic opens at its first guide");
    click(&mut h, "ecad.help.guide.saving");
    let top = heading(&h, "Saving").expect("the guide's title");
    click(&mut h, "ecad.help.contents.getting-back-to-an-earlier-state");
    assert_ne!(heading(&h, "Saving"), Some(top), "the contents bring their heading up");
    click(&mut h, BACK);
    assert!(heading(&h, "Projects").is_some_and(|y| y < 250.0));
    click(&mut h, BACK);
    assert!(h.query_by_id("ecad.help.topic.projects").is_some() && h.get_by_id(BACK).accesskit_node().is_disabled());
}

/// What is found opens at the first place that has it, and the arrows go from place to place.
#[test]
fn a_search_opens_the_guide_at_the_word() {
    let mut h = build(new_app(), None);
    h.state_mut().open_help();
    h.state_mut().shell.home.guides = "jumper bar".into();
    h.run_steps(4);
    click(&mut h, "ecad.help.guide.terminal-strips");
    let seen = |h: &H| h.query_all_by_label_contains("umper bar").map(|n| n.rect()).find(|r| r.left() > 500.0 && r.top() < 800.0);
    let first = seen(&h).expect("the word is in view");
    assert!(first.top() < 300.0, "at the top of the text: {first:?}");
    let shown = |h: &H| h.get_by_id("ecad.help.places").accesskit_node().value().unwrap_or_default();
    assert!(shown(&h).starts_with("1 of "), "{}", shown(&h));
    click(&mut h, "ecad.help.next_place");
    assert!(shown(&h).starts_with("2 of ") && seen(&h).is_some());
}

/// A frame draws what is in view: a guide twenty times as long as another costs no more, wherever it is read.
#[test]
fn a_long_guide_draws_only_what_is_in_view() {
    let mut h = build(new_app(), None);
    for (file, title) in [("wires", "Wires"), ("panel-layout", "Panel layout")] {
        guide(&mut h, file, title);
        for _ in 0..4 {
            let drawn = h.state().help_drawn();
            assert!((1..60).contains(&drawn), "{file}: {drawn} blocks in a window 800 high");
            turn_wheel(&mut h, -3000.0);
        }
    }
}

/// The checks are one page of folds. A row opens the check's own page, with nothing of another check on it, and Back
/// returns to the open fold.
#[test]
fn a_row_of_the_checks_page_opens_the_checks_own_page() {
    let mut h = build(new_app(), None);
    h.state_mut().open_home_at(ecad_app::shell::home::View::Learn);
    h.run_steps(4);
    click(&mut h, "ecad.help.topic.checks");
    let row = "ecad.help.row.rating-under";
    assert!(h.query_by_id(row).is_none(), "the groups are folded");
    click(&mut h, "ecad.help.group.Ratings");
    let title = h.get_by_id(row).accesskit_node().label().unwrap_or_default();
    let at = place(&h, row);
    click(&mut h, row);
    assert!(heading(&h, &title).is_some_and(|y| y < 250.0), "{title}");
    let other = ecad_electrical::checks::Kind::NoRating.words();
    assert!(h.query_all_by_label(other).all(|n| n.rect().left() < 500.0), "only the one check's text");
    click(&mut h, BACK);
    assert!((place(&h, row) - at).abs() < 1.0);
}

/// A web address, and a file Help does not hold, open in the browser; the guide stays.
#[test]
fn a_link_out_of_the_guides_opens_the_browser() {
    let mut h = build(new_app(), None);
    h.state_mut().files.open_web = |a| {
        assert_eq!(a.as_str(), "https://github.com/convyares-FCSL/ecadcraft/blob/dev/docs/developer/build.md");
        Err(std::io::Error::other("no browser here"))
    };
    guide(&mut h, "quick-start", "Quick start");
    for link in ["ecad.help.link.#install-and-run", "ecad.help.link.../developer/build.md"] {
        scroll(&mut h, link);
        click(&mut h, link);
    }
    assert!(heading(&h, "Install and run").is_some());
}

/// A picture is drawn in the text's width with its words for a screen reader (pictures of Help in both themes when
/// `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_guide_shows_its_pictures() {
    let deltas = Deltas::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    h.set_size(vec2(1920.0, 1080.0));
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        h.state_mut().shell.state.theme = Choice::One(theme);
        for (file, title, words) in [
            ("drawing", "Drawing", "The wheel of a coil"),
            ("quick-start", "Quick start", "The Symbol library with coil typed in its search"),
            ("wires", "Wires", "The same wire label above the wire, and inline"),
            ("references", "References", "A coil with its contact table under it: each contact's numbers and the place it is drawn at"),
            (
                "panel-layout",
                "Panel layout",
                "The drilling drawing of a door: each hole with its size and tag, its place across and up from the corner",
            ),
        ] {
            guide(&mut h, file, title);
            let image = |h: &H| h.query_by_role_and_label(Role::Image, words).map(|n| n.rect());
            read_to(&mut h, words, image);
            let r = image(&h).expect("the picture");
            assert!(r.width() > 100.0 && r.width() <= 860.0, "{words}: {r:?}");
            if let Some(out) = crate::pages::project_panel::shots() {
                let _ = shot(&h, &deltas, &out.join(format!("help-{file}-{name}.png")));
            }
        }
        // A link followed, with the way back over the text.
        guide(&mut h, "quick-start", "Quick start");
        scroll(&mut h, "ecad.help.link.drawing.md#move-turn-copy-delete");
        click(&mut h, "ecad.help.link.drawing.md#move-turn-copy-delete");
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = shot(&h, &deltas, &out.join(format!("help-back-{name}.png")));
        }
    }
}

/// Help's pages in both themes and in German, when `ECAD_TESTER_SHOTS` names a folder: the start page, a guide with its
/// contents and tables, what a search finds, the checks and one check.
#[test]
fn pictures_of_help() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas = Deltas::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    h.set_size(vec2(1920.0, 1080.0));
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        h.state_mut().shell.state.theme = Choice::One(theme);
        let mut take = |h: &mut H, what: &str| {
            h.run_steps(6);
            drop(shot(h, &deltas, &out.join(format!("{what}-{name}.png"))));
        };
        h.state_mut().open_help();
        h.run_steps(4);
        if !h.get_by_id("ecad.help.start").accesskit_node().is_disabled() {
            click(&mut h, "ecad.help.start");
        }
        take(&mut h, "start");
        click(&mut h, "ecad.help.topic.checks");
        if h.query_by_id("ecad.help.row.rating-under").is_none() {
            click(&mut h, "ecad.help.group.Ratings");
        }
        take(&mut h, "checks");
        click(&mut h, "ecad.help.row.rating-under");
        take(&mut h, "check");
        guide(&mut h, "drawing", "Drawing");
        click(&mut h, "ecad.help.contents.other-keys");
        take(&mut h, "guide-table");
        h.state_mut().shell.home.guides = "ferrule".into();
        h.run_steps(4);
        click(&mut h, "ecad.help.guide.wires");
        take(&mut h, "search");
        h.state_mut().shell.home.guides.clear();
    }
}
