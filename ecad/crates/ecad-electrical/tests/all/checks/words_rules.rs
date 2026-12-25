//! The rules of the unknown-word check: a stored word that is not one of the
//! words its setting allows is named, and so is a key a typed field has taken over.

use ecad_model::registry::data::Registry;

/// The electrical rules' own registry.
static REGISTRY: Registry = Registry::new(&[&ecad_electrical::defaults::data::DATA]);

fn check(doc: &ecad_model::Document) -> Vec<ecad_model::document::strict::UnknownWord> {
    ecad_electrical::checks::words_check::check(doc, &REGISTRY)
}
use ecad_model::Document;
use ecad_model::document::strict::{UnknownWord, WordPlace};
use ecad_model::naming::keys;

fn doc() -> Document {
    Document::default()
}

#[test]
fn an_old_style_cable_holding_its_tag_or_description_in_its_bag_is_named() {
    let mut d = doc();
    let c = ecad_model::CableId(5);
    let mut cable = ecad_model::Cable::default();
    for key in ["tag", "description"] {
        cable.properties.insert(key.into(), "x".into());
    }
    d.edit_parts(|parts| {
        parts.cables.insert(c, cable);
    });
    let found = check(&d);
    let keys: Vec<&str> = found
        .iter()
        .filter_map(|f| if let UnknownWord::ReservedKey { place: WordPlace::Cable(k), key } = f { (*k == c).then_some(key.as_str()) } else { None })
        .collect();
    assert_eq!(keys.len(), 2, "{found:?}");
    for key in ["tag", "description"] {
        assert!(keys.contains(&key), "{key} is named: {keys:?}");
    }
}

#[test]
fn values_that_are_not_words_are_left_to_their_readers() {
    let mut d = doc();
    d.edit_parts(|parts| {
        parts.display.insert("text.tag.height".into(), "huge".into());
    });
    d.edit_parts(|parts| {
        parts.display.insert("my_own_field".into(), "anything".into());
    });
    assert!(check(&d).is_empty());
}

#[test]
fn tag_prefixes_name_built_in_symbols() {
    use ecad_electrical::symbols::{STARTER_LIBRARY, catalogue, project::PROJECT_SYMBOLS};
    use ecad_model::naming::prefix::SymbolId;
    let mut d = doc();
    let q = ecad_model::naming::prefix::TagPrefix::typed("Q").unwrap();
    let coil = catalogue::by_key("coil").unwrap().symbol();
    // No starter has this ID in the starter library.
    let nosuch = SymbolId { library: STARTER_LIBRARY, definition: ecad_model::DefinitionId(1) };
    // A project symbol's prefix names a project symbol the project holds: none here.
    let gone = SymbolId { library: PROJECT_SYMBOLS, definition: ecad_model::DefinitionId(2) };
    d.edit_parts(|parts| {
        parts.settings.tag_prefixes.insert(coil, q.clone());
        parts.settings.tag_prefixes.insert(nosuch, q.clone());
        parts.settings.tag_prefixes.insert(gone, q);
    });
    let found = check(&d);
    assert_eq!(found.len(), 2, "{found:?}");
    let shown = |id: SymbolId| format!("{:032x}/{:032x}", id.library.0, id.definition.0);
    assert!(found.iter().any(|f| f.to_string().contains("tag_prefixes") && f.to_string().contains(&shown(nosuch))));
    assert!(found.iter().any(|f| f.to_string().contains(&shown(gone))));
}

#[test]
fn registry_and_key_list_are_disjoint() {
    for e in ecad_electrical::defaults::data::DATA.entries() {
        assert!(keys::spec(e.key).is_none(), "{} is both a registry entry and in keys::KEYS", e.key);
        // A page's type is a page-level-only entry whose value is the page's field:
        // `setdefault` writes it with `ModifyPage`, so a bag holding it is an error.
        let field = e.key == ecad_model::document::sheet::PAGE_TYPE_KEY;
        assert!(field || !keys::is_reserved(e.key), "{} is both a registry entry and reserved", e.key);
        let area = keys::area_of(e.key);
        assert!(area.is_registry(), "{} classifies to {area:?}, not a registry area", e.key);
    }
    let words: Vec<&str> = keys::Area::REGISTRY.iter().map(|a| ecad_model::Word::word(*a)).collect();
    assert_eq!(words, ecad_model::registry::AREAS, "Area::REGISTRY has the registry's words in its order");
}

/// A key nothing reads is not carried along unseen: it is named, on a device and on a cable. How a text is shown and a
/// device's own value of the defaults are known.
#[test]
fn a_device_or_cable_key_nothing_reads_is_named() {
    let mut d = doc();
    let mut device = ecad_model::Device::default();
    let mut cable = ecad_model::Cable::default();
    for props in [&mut device.properties, &mut cable.properties] {
        props.insert("remark".into(), "x".into());
        props.insert("text.tag.show".into(), "no".into());
    }
    d.edit_parts(|parts| {
        parts.devices.insert(ecad_model::DeviceId(5), device);
        parts.cables.insert(ecad_model::CableId(5), cable);
    });
    let found = check(&d);
    let unknown = |place| UnknownWord::UnknownKey { place, key: "remark".into() };
    assert_eq!(found, [unknown(WordPlace::Device(ecad_model::DeviceId(5))), unknown(WordPlace::Cable(ecad_model::CableId(5)))]);
}
