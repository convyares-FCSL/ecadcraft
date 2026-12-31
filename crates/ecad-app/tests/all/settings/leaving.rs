//! The project's own fields in Settings are written when they are left (docs/user/projects.md, "Settings"), each as one step
//! to undo. On the demo project.

use crate::checks::ui::demo_file;
use crate::common::{ById, H, Opts, harness};
use crate::common::{doc, head, key, keys, ok, run};
use ecad_app::settings::Section;
use ecad_app::settings::lines::{LINES, Own};
use ecad_electrical::pages::frames::project_text;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

pub(super) fn demo(section: Section) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-leaving-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness(Opts::new().size(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    show(&mut h, section);
    (tmp, h)
}

fn show(h: &mut H, section: Section) {
    h.state_mut().open_settings(section);
    h.run_steps(5);
}

/// The page scrolled to what sets `own`, unfolded.
pub(super) fn open_own(h: &mut H, own: Own) {
    h.state_mut().open_line(LINES.iter().find(|l| l.own == Some(own)).unwrap(), None);
    h.run_steps(5);
}

/// Type `text` over what the box `id` holds, and stay in it.
pub(super) fn type_over(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(3);
    h.get_by_id(id).focus();
    h.run_steps(2);
    keys(h, Modifiers::COMMAND, Key::A);
    if text.is_empty() {
        key(h, Key::Delete);
    } else {
        h.get_by_id(id).type_text(text);
    }
    h.run_steps(2);
}

fn shown(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

fn customer(h: &mut H) -> Option<String> {
    project_text(&doc(h), "customer").map(|t| t.to_string())
}

const CUSTOMER: &str = "ecad.projectprops.customer";
const SITE: &str = "ecad.projectprops.site";

#[test]
fn a_box_is_written_when_it_is_left_and_undo_takes_back_that_box() {
    let (_tmp, mut h) = demo(Section::Project);
    let before = head(&mut h);
    type_over(&mut h, CUSTOMER, "Northern Pumps");
    assert_eq!(head(&mut h), before, "nothing is written while it is typed");
    key(&mut h, Key::Tab);
    assert_eq!((head(&mut h), customer(&mut h).as_deref()), (before + 1, Some("Northern Pumps")));
    type_over(&mut h, SITE, "Hull");
    // Going to another page of Settings leaves the box too.
    show(&mut h, Section::Look);
    assert_eq!((head(&mut h), project_text(&doc(&mut h), "site").as_deref()), (before + 2, Some("Hull")));
    ok(&mut h, "u");
    assert_eq!((customer(&mut h).as_deref(), project_text(&doc(&mut h), "site")), (Some("Northern Pumps"), None));
    // The box follows the project while it is shown.
    show(&mut h, Section::Project);
    ok(&mut h, "u");
    h.run_steps(2);
    assert_eq!((shown(&h, CUSTOMER).as_str(), customer(&mut h)), ("", None));
    // Closing Settings leaves the box.
    type_over(&mut h, CUSTOMER, "Eastern Pumps");
    h.state_mut().close_settings();
    assert_eq!(customer(&mut h).as_deref(), Some("Eastern Pumps"));
}

#[test]
fn esc_puts_back_what_the_project_holds() {
    let (_tmp, mut h) = demo(Section::Project);
    let before = head(&mut h);
    type_over(&mut h, CUSTOMER, "Northern Pumps");
    key(&mut h, Key::Escape);
    h.run_steps(2);
    assert_eq!((shown(&h, CUSTOMER).as_str(), head(&mut h)), ("", before));
    assert!(h.state().shell.settings_open, "the first Esc is the box's");
}

/// A box that cannot be written keeps what is typed, says why, and holds back no other.
#[test]
fn what_is_refused_stays_as_typed_and_the_rest_is_written() {
    let (_tmp, mut h) = demo(Section::Text);
    let digits = "ecad.projectsettings.padding";
    let before = head(&mut h);
    // A line is drawn where it is in view.
    open_own(&mut h, Own::Digits);
    type_over(&mut h, digits, "99");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!((shown(&h, digits).as_str(), head(&mut h)), ("99", before));
    let why = |h: &H| h.state().dialogs.project_props.as_ref().unwrap().refused.iter().map(|r| r.why.clone()).collect::<Vec<_>>();
    let said = why(&h);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(h.query_by_label(&said[0]).is_some(), "it is said beside the box: {said:?}");
    // What a letter stands for is in the table over it, in view with it.
    let words = "ecad.projectsettings.letter.X";
    type_over(&mut h, words, "Terminals and plugs");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1);
    assert_eq!((shown(&h, digits).as_str(), why(&h).len()), ("99", 1), "still as typed");
    type_over(&mut h, digits, "3");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!((head(&mut h), doc(&mut h).settings().tag_padding(), why(&h).len()), (before + 2, 3, 0));
}

/// A choice and a switch are written as they are picked.
#[test]
fn a_choice_is_written_when_it_is_picked() {
    let (_tmp, mut h) = demo(Section::Wires);
    let before = head(&mut h);
    let code3 = "ecad.projectsettings.colours.code3";
    open_own(&mut h, Own::Colours);
    h.get_by_id(code3).scroll_to_me();
    h.run_steps(3);
    crate::common::click_key(&mut h, code3);
    assert_eq!(head(&mut h), before + 1);
    assert_eq!(doc(&mut h).settings().wiring.colour_style(), ecad_model::geometry::colour::ColourWords::Code3);
}

/// One's own property is written once it has a name and a value, and keeps its place in the list.
#[test]
fn a_property_of_ones_own_is_written_with_its_value() {
    let (_tmp, mut h) = demo(Section::Project);
    run(&mut h, "projectprops", json!({"props": {"zone": "North"}}));
    let before = head(&mut h);
    let add = "Property";
    let button = h.query_all_by_label_contains(add).next().map(|n| n.rect());
    assert!(button.is_some(), "the button that adds one");
    h.query_all_by_label_contains(add).next().unwrap().click();
    h.run_steps(3);
    type_over(&mut h, "ecad.projectprops.other.1.key", "contract");
    key(&mut h, Key::Tab);
    assert_eq!(head(&mut h), before, "a name alone is not finished");
    type_over(&mut h, "ecad.projectprops.other.1.value", "C-114");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1);
    let now = run(&mut h, "projectprops", json!({}));
    assert_eq!((&now["props"]["contract"], &now["props"]["zone"]), (&json!("C-114"), &json!("North")));
    assert_eq!((shown(&h, "ecad.projectprops.other.0.key"), shown(&h, "ecad.projectprops.other.1.key")), ("zone".into(), "contract".into()));
}
