//! Headless in the app: Settings ▸ Text and tags. A tag height set in the table is one `textstyle` transaction, the page
//! redraws, `u` takes it back. Screenshots
//! are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; they are
//! never committed.

use crate::common::{click_key as click, save_shot as save};
use crate::common::{key, keys};
use eframe::egui::{Key, Modifiers};
use std::sync::Arc;

use crate::canvas::mouse::{Deltas, doc, harness_with, head, ok};

#[test]
fn the_text_section_writes_one_textstyle_transaction() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    // The shell's own interface (the harness turns the developer switch on).
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    crate::pages::project_panel::project_settings(&mut h, ecad_app::settings::Section::Text);
    {
        let d = h.state().dialogs.project_props.as_ref().unwrap();
        let t = d.text.as_ref().expect("the Text section");
        let tag = t.rows.iter().find(|r| r.kind == ecad_model::look::TextKind::Tag).unwrap();
        assert_eq!((tag.height.as_str(), tag.bold, tag.show.as_deref()), ("2.5", true, Some("yes")));
    }
    let before = head(&mut h);
    set_height(&mut h, "tag", "3");
    save(&h, &deltas, "031-text-section.png");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    // The tag text style's project record.
    let rec = d.styles().get(&ecad_model::StyleCatalogue::Text).and_then(|m| m.get(&ecad_model::StyleRef::Builtin("tag".into())));
    assert_eq!(rec.and_then(|r| r.body.entry("height")).as_deref(), Some("3"));
    let page = d.page_order()[0];
    let tags: Vec<f64> = ecad_engine::devices::draw::texts_on_page(&d, page)
        .into_iter()
        .filter(|t| t.of == ecad_electrical::devices::texts::TextOf::Tag)
        .map(|t| t.height)
        .collect();
    assert_eq!(tags, vec![3.0]);
    ok(&mut h, "u");
    assert!(!doc(&mut h).display().contains_key("text.tag.height"));

    // An out-of-range height is not written.
    let before = head(&mut h);
    set_height(&mut h, "tag", "11");
    let refused = &h.state().dialogs.project_props.as_ref().unwrap().refused;
    assert_eq!(refused.iter().map(|r| &r.part).collect::<Vec<_>>(), [&ecad_app::settings::sheets::Part::Text]);
    assert_eq!(head(&mut h), before);
}

/// Type the height of a kind of text and leave the box.
fn set_height(h: &mut crate::common::H, kind: &str, height: &str) {
    let id = format!("ecad.projectsettings.text.{kind}.height");
    click(h, &id);
    keys(h, Modifiers::COMMAND, Key::A);
    crate::common::get_by_key(h, &id).type_text(height);
    key(h, Key::Enter);
    h.run_steps(2);
}
