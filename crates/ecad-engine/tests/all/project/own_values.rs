//! A project is drawn, listed and checked by its own copy of its libraries (chapter 9 of docs/design/library-file.md): a program whose
//! libraries say something else changes nothing in it.

use std::collections::BTreeSet;

use ecad_canvas::doc::EntityKind;
use ecad_drawing_style::REGISTRY;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_engine::export::printbook;
use ecad_model::objects::checks::CheckKind;
use ecad_model::objects::styles::{StyleCatalogue, StyleRef};
use ecad_model::registry::{Scope, resolve};
use ecad_model::{DeviceId, Document, LayerCopy, LayerList, Library, LibraryGroup, LibraryId, Op};
use serde_json::{Value, json};

use crate::common::{H, id};

/// Changes the first library of the standard whose copy `has` what is asked for.
fn change(h: &mut H, has: impl Fn(&LayerCopy) -> bool, change: impl FnOnce(&mut Library)) -> LibraryId {
    let doc = h.doc();
    let (of, library) = doc.standard_layers().find(|(_, l)| l.copy.as_ref().is_some_and(&has)).expect("a layer has it");
    let (before, mut after) = (library.clone(), library.clone());
    change(&mut after);
    h.project.apply_ops(&mut h.s, "Library", vec![Op::SetLibrary { id: of, before: Some(Box::new(before)), after: Some(Box::new(after)) }]).unwrap();
    of
}

/// Gives the default `key` another value in the copy that has it.
fn say(h: &mut H, key: &str, value: &str) {
    change(h, |c| c.values.contains_key(key), |l| _ = l.copy.as_mut().unwrap().values.insert(key.into(), value.into()));
}

fn place_coil(h: &mut H, x: f64) -> String {
    let made: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [x, 60]})).unwrap(), "device");
    ecad_electrical::devices::tags::tag_of(&h.doc(), made).unwrap().to_string()
}

/// The texts of every page as printed: words and height.
fn printed(h: &mut H) -> Vec<(String, f64)> {
    let (doc, tol) = (h.doc(), h.p(|p| p.tolerance));
    let (d, _) = printbook::build_in(&doc, doc.page_order(), &BTreeSet::new(), tol, Some(&ReportPages::build(&doc)), false, true).unwrap();
    let text = |k: &EntityKind| if let EntityKind::Text(t) = k { Some((t.value.to_string(), t.height)) } else { None };
    d.model.iter().filter_map(|e| text(&e.kind)).collect()
}

fn checks(h: &mut H) -> Vec<Value> {
    h.run("checks", json!({})).unwrap()["checks"].as_array().unwrap().clone()
}

#[test]
fn a_letter_and_a_text_height_are_the_projects_own() {
    let mut h = H::new(0x51_01);
    assert!(place_coil(&mut h, 40.0).starts_with("-K"));
    say(&mut h, "symbol.coil.prefix", "Q");
    let tag = place_coil(&mut h, 80.0);
    assert!(tag.starts_with("-Q"), "{tag}");
    let listed = h.run("symbols", json!({"query": "Q"})).unwrap().to_string();
    assert!(listed.contains("\"coil\""), "the letter finds it: {listed}");

    let of_tag = StyleRef::Builtin("tag".into());
    let height = |h: &mut H| printed(h).into_iter().find(|(words, _)| *words == tag).map(|(_, height)| height);
    assert_eq!(height(&mut h), Some(2.5));
    let has = |c: &LayerCopy| c.styles.get(&StyleCatalogue::Text).is_some_and(|s| s.contains_key(&of_tag));
    change(&mut h, has, |l| {
        let style = l.copy.as_mut().unwrap().styles.get_mut(&StyleCatalogue::Text).unwrap().get_mut(&of_tag).unwrap();
        (ecad_drawing_style::catalogues::text::CATALOGUE.set)(&mut style.body, "height", Some("4")).unwrap();
    });
    assert_eq!(height(&mut h), Some(4.0));
}

#[test]
fn a_conductor_colour_is_the_projects_own() {
    let mut h = H::new(0x51_02);
    h.points_at(&[(100.0, 100.0), (200.0, 100.0)]);
    h.run("wire", json!({"points": [[100, 100], [200, 100]], "potential": "L1"})).unwrap();
    let colour = ecad_electrical::pages::front::wire_lines(&h.doc())[0].colour.clone().expect("L1 has a colour");
    let c = colour.list()[0];
    let paper = &ecad_model::palette::sheet::PAPER;
    let own = ecad_model::palette::Color::hex(0x11_22_33);
    change(
        &mut h,
        |c| c.lists.contains_key(&LayerList::ConductorColours),
        |l| {
            let rows = l.copy.as_mut().unwrap().lists.get_mut(&LayerList::ConductorColours).unwrap();
            let row = rows.iter_mut().find(|(k, _)| k.as_str() == c.key()).unwrap().1;
            for (word, text) in [("name", "Tobacco"), ("code", "TB"), ("on_paper", "#112233")] {
                row.insert(word.into(), text.into());
            }
        },
    );
    let doc = h.doc();
    assert_eq!(ecad_electrical::cables::words::drawn(doc.colours(), c, paper), own);
    let drawn = ecad_electrical::cables::words::wire_colours(doc.colours(), &colour, paper).unwrap();
    assert_eq!(drawn.solid, own);
    let legend = ecad_electrical::pages::front::wire_lines(&doc)[0].text(Language::of(&doc));
    assert!(legend.ends_with("tobacco"), "{legend}");
    let list = h.run("wirelist", json!({})).unwrap().to_string();
    assert!(list.contains("\"TB\""), "{list}");
    assert!(ecad_model::objects::wire::Colours::parse(&colour.to_string()).is_some(), "what is stored keeps the program's code");
}

#[test]
fn a_check_is_switched_by_the_projects_own_copy() {
    let mut h = H::new(0x51_03);
    place_coil(&mut h, 40.0);
    let before = checks(&mut h);
    let kind = before.iter().find_map(|c| c["kind"].as_str()).unwrap_or_else(|| panic!("{before:?}")).to_string();
    let switched = CheckKind::parse(&kind).unwrap();
    change(&mut h, |_| true, |l| _ = l.copy.as_mut().unwrap().checks.insert(switched, false));
    let after = checks(&mut h);
    assert!(after.len() < before.len() && after.iter().all(|c| c["kind"] != *kind), "{kind}: {after:?}");
}

/// A group that is off says nothing here: the library below it does.
#[test]
fn a_group_that_is_off_is_passed_over() {
    let mut h = H::new(0x51_04);
    say(&mut h, "symbol.coil.prefix", "Q");
    h.run("standard", json!({"new": "House"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.coil.prefix", "value": "KM", "level": "standard"})).unwrap();
    assert!(place_coil(&mut h, 40.0).starts_with("-KM"));
    change(&mut h, |c| c.values.get("symbol.coil.prefix").is_some_and(|v| v == "KM"), |l| _ = l.off.insert(LibraryGroup::Tags));
    let tag = place_coil(&mut h, 80.0);
    assert!(tag.starts_with("-Q"), "{tag}");
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    assert!(place_coil(&mut h, 80.0).starts_with("-KM"), "and it counts again");
}

/// What a new project's copies say is what the program says, so that the ready-made values are used.
#[test]
fn a_new_project_says_nothing_otherwise() {
    let mut h = H::new(0x51_05);
    let doc = h.doc();
    for entry in REGISTRY.sets().flat_map(|s| s.valued()) {
        let now = resolve(&doc, entry, Scope::project());
        assert_eq!(now.text(), resolve(&Document::default(), entry, Scope::project()).text(), "{}", entry.key);
        // The letters and the names of terminals are in the symbols and not among the program's values: they are read from the copy.
        let of_symbol = entry.key.ends_with(".prefix") || entry.key.starts_with("terminal_block.");
        assert!(of_symbol || doc.library_value(entry.key).is_none(), "{}", entry.key);
    }
}
