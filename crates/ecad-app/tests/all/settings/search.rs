//! The search of Settings on the demo project: it finds every setting, by the name on its page too, and opens it there.

use crate::canvas::mouse::{Deltas, harness_with};
use crate::checks::ui::demo_file;
use crate::common::{ById, save_shot as picture};
use ecad_app::settings::{Section, lines, page, search};
use ecad_app::shell::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn demo() -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix("ecad-search-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h, deltas)
}

fn type_in(h: &mut H, id: &str, text: &str) {
    let r = h.get_by_id(id);
    r.focus();
    r.type_text(text);
    h.run_steps(3);
}

/// The search finds a page, a line by its name and by what it changes, and a default, and goes there.
#[test]
fn the_search_finds_every_setting() {
    // Every default and every page is found by its own words.
    for e in ecad_drawing_style::REGISTRY.entries().filter(|e| lines::place(e.key).is_some()) {
        assert!(search::find(e.label).iter().any(|f| f.key == Some(e.key)), "{}", e.key);
    }
    for l in lines::LINES {
        assert!(search::find(l.name()).iter().any(|f| f.line == Some(l)), "{l:?}");
        assert!(search::find(l.what()).iter().any(|f| f.line == Some(l)), "{l:?}");
    }
    assert!(search::find("wire types").iter().any(|f| f.table == Some(ecad_model::StyleCatalogue::Wire)));
    for s in Section::ALL {
        assert_eq!(search::find(s.label()).iter().filter(|f| f.key.is_none() && f.section == s && f.label == s.label()).count(), 1, "{s:?}");
    }
    let (_tmp, mut h, deltas) = demo();
    h.state_mut().open_settings_where_left();
    h.run_steps(4);
    type_in(&mut h, search::BOX, "spare");
    picture(&h, &deltas, "search.png");
    let found = search::find("spare");
    let at = found.iter().position(|f| f.key == Some("plc.spare.text")).expect("the PLC's spare text");
    h.get_by_id(&format!("{}.{at}", search::RESULT)).click();
    h.run_steps(4);
    assert_eq!(h.state().settings.section, Section::Plc);
    let value = h.get_by_id(&format!("{}.plc.spare.text", page::VALUE));
    assert!(value.accesskit_node().is_focused(), "ready to type in");
    // The results stay for the next one; Enter takes the first.
    h.get_by_id(search::BOX).focus();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    type_in(&mut h, search::BOX, "theme");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().settings.section, Section::Look);
    type_in(&mut h, search::BOX, "zzz");
    assert!(h.query_by_label("No setting has these words.").is_some());
    // A line that is no default opens in view, also one folded away.
    let found = search::find("Rating tables").into_iter().find(|f| f.table.is_some()).expect("the tables");
    h.state_mut().open_found(found);
    h.run_steps(5);
    assert_eq!(h.state().settings.section, Section::Panel);
    let v = &h.state().settings.standards;
    assert_eq!(v.cats[v.catalogue].0.catalogue.catalogue, ecad_model::StyleCatalogue::RatingTable, "its table is open");
}

/// Each check, each field that can be required and each key is found by its own words, and what is chosen stands under the
/// keyboard on its page, whatever was picked or filtered there.
#[test]
fn checks_fields_and_keys_are_found_and_gone_to() {
    use ecad_model::objects::checks::CheckKind;
    use ecad_model::objects::fields::FieldId;
    use search::Row;
    let row = |words: &str, row: Row| search::find(words).into_iter().find(|f| f.row == Some(row));
    for k in CheckKind::ALL {
        assert!(row(&ecad_app::checks::kind_words(k), Row::Check(k)).is_some(), "{k:?}");
    }
    for f in FieldId::ALL.into_iter().filter(|f| f.user_no().is_none()) {
        assert!(row(ecad_app::text::label(f.label()), Row::Field(f)).is_some(), "{f:?}");
    }
    for e in ecad_app::shell::keymap::TABLE {
        assert!(row(&e.name(), Row::Key(e.id)).is_some(), "{}", e.id);
    }
    let (_tmp, mut h, _) = demo();
    let last = *CheckKind::ALL.last().unwrap();
    let field = FieldId::ALL.into_iter().find(|f| f.word() == "part.supplier_part_no").unwrap();
    let key = ecad_app::shell::keymap::TABLE.iter().rfind(|e| e.rebindable).unwrap().id;
    for (row, section, id) in [
        (Row::Check(last), Section::Checks, format!("ecad.settings.checks.on.{}", last.name())),
        (Row::Field(field), Section::Checks, "ecad.settings.checks.required.part.supplier_part_no".to_string()),
        (Row::Key(key), Section::Keys, format!("ecad.settings.keys.change.{key}")),
    ] {
        h.state_mut().settings.checks.find = "zzz".into();
        let words = match row {
            Row::Check(k) => ecad_app::checks::kind_words(k),
            Row::Field(f) => ecad_app::text::label(f.label()).to_string(),
            Row::Key(id) => ecad_app::shell::keymap::TABLE.iter().find(|e| e.id == id).unwrap().name(),
        };
        let found = search::find(&words).into_iter().find(|f| f.row == Some(row)).unwrap();
        h.state_mut().open_found(found);
        h.run_steps(5);
        assert_eq!(h.state().settings.section, section);
        assert_eq!(crate::common::focused(&h).as_deref(), Some(id.as_str()));
    }
}
