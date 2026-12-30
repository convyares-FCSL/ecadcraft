//! Links and pictures of the guides in Help (docs/user/projects.md, "Home").

use ecad_app::shell::theme::Choice;
use ecad_widgets::Theme;
use eframe::egui::accesskit::Role;
use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::{build, new_app};
use crate::shell::on_the_demo::H;

const BACK: &str = "ecad.help.back";

/// Open the guide `file`, called `title` in the list.
fn guide(h: &mut H, file: &str, title: &str) {
    h.state_mut().open_help();
    h.state_mut().shell.home.guides = title.into();
    h.run_steps(4);
    click(h, &format!("ecad.help.guide.{file}"));
}

/// How far down the window the heading `words` stands, when it is there.
fn heading(h: &H, words: &str) -> Option<f32> {
    h.query_all_by_label(words).filter(|n| n.rect().left() > 500.0).map(|n| n.rect().top()).find(|y| (0.0..1080.0).contains(y))
}

/// Bring the first of the links with this id into view. Returns how far down the window it then is.
fn scroll(h: &mut H, id: &str) -> f32 {
    h.query_all_by_id(id).next().unwrap_or_else(|| panic!("no {id}")).scroll_to_me();
    h.run_steps(8);
    place(h, id)
}

fn place(h: &H, id: &str) -> f32 {
    h.query_all_by_id(id).next().unwrap_or_else(|| panic!("no {id}")).rect().top()
}

fn click(h: &mut H, id: &str) {
    scroll(h, id);
    h.query_all_by_id(id).next().unwrap_or_else(|| panic!("no {id}")).click();
    h.run_steps(8);
}

/// A link to a heading of another guide opens it there, and Back returns, link by link.
#[test]
fn a_link_opens_the_guide_at_its_heading_and_back_returns() {
    const FIRST: &str = "ecad.help.link.drawing.md#move-turn-copy-delete";
    const SECOND: &str = "ecad.help.link.#trim-line-up-copy-in-rows";
    let mut h = build(new_app(), None);
    guide(&mut h, "quick-start", "Quick start");
    assert!(h.query_by_id(BACK).is_none(), "no link was followed");
    let from = scroll(&mut h, FIRST);
    click(&mut h, FIRST);
    let y = heading(&h, "Move, turn, copy, delete").expect("the heading");
    assert!(y < 250.0, "at the top of the text: {y}");
    // A link in the same guide is a place to return to as well.
    let second = scroll(&mut h, SECOND);
    click(&mut h, SECOND);
    let y = heading(&h, "Trim, line up, copy in rows").expect("the second heading");
    assert!(y < 250.0, "{y}");
    click(&mut h, BACK);
    assert!((place(&h, SECOND) - second).abs() < 1.0, "where the second link was clicked");
    click(&mut h, BACK);
    assert!((place(&h, FIRST) - from).abs() < 60.0, "where the first was, the Back button's row gone");
    assert!(h.query_by_id(BACK).is_none());
}

/// Picking a guide from the list starts anew: there is nothing to go back to.
#[test]
fn a_guide_picked_from_the_list_forgets_the_way_back() {
    let mut h = build(new_app(), None);
    guide(&mut h, "quick-start", "Quick start");
    click(&mut h, "ecad.help.link.#where-next");
    assert!(h.query_by_id(BACK).is_some());
    click(&mut h, "ecad.help.guide.projects");
    assert!(h.query_by_id(BACK).is_none());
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
    click(&mut h, "ecad.help.link.#install-and-run");
    click(&mut h, "ecad.help.link.../developer/build.md");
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
            h.get_by_role_and_label(Role::Image, words).scroll_to_me();
            h.run_steps(8);
            let r = h.get_by_role_and_label(Role::Image, words).rect();
            assert!(r.width() > 100.0 && r.width() <= 860.0, "{words}: {r:?}");
            if let Some(out) = crate::pages::project_panel::shots() {
                let _ = shot(&h, &deltas, &out.join(format!("help-{file}-{name}.png")));
            }
        }
        // A link followed, with the way back over the text.
        guide(&mut h, "quick-start", "Quick start");
        click(&mut h, "ecad.help.link.drawing.md#move-turn-copy-delete");
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = shot(&h, &deltas, &out.join(format!("help-back-{name}.png")));
        }
    }
}
