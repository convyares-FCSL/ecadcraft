//! The user fields of every type of object: their stored words, names and order, and those of every list of columns or texts
//! that has them. The words are what files hold, so each is written out here.

use std::collections::BTreeMap;

use ecad_model::look::ShownText;
use ecad_model::naming::words::__schemars as schemars;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::report::{CableColumn, ChannelColumn, ConnectorColumn, DeviceColumn, PartColumn, TerminalColumn, WireColumn};
use ecad_model::objects::title_block::{Binding, PageField};
use ecad_model::{UserFieldNo, Word};

/// Each type that has user fields: how their words begin, and the field before its first.
const TYPES: [(Object, &str, &str); 10] = [
    (Object::Device, "device", "device.datasheet"),
    (Object::Item, "item", "item.function"),
    (Object::PanelPart, "enclosure", "panel.pack_size"),
    (Object::Wire, "wire", "wire.potential"),
    (Object::Cable, "cable", "cable.gland"),
    (Object::TerminalBlock, "terminal_block", "strip.accessory_manufacturer_part_no"),
    (Object::Connector, "connector", "connector.half_location"),
    (Object::Plc, "plc", "plc.channel_safe_state"),
    (Object::Page, "page", "page.function"),
    (Object::Designation, "location", "designation.description"),
];

fn words_of(prefix: &str) -> Vec<String> {
    ["1", "2", "3", "4", "5"].iter().map(|n| format!("{prefix}.user_{n}")).collect()
}

#[test]
fn every_type_has_its_fields_by_word_name_and_place() -> Result<(), serde_json::Error> {
    let all: Vec<&str> = FieldId::ALL.iter().map(|f| f.word()).collect();
    for (object, prefix, before) in TYPES {
        let first = all.iter().position(|w| *w == before).map_or(0, |i| i + 1);
        assert_eq!(all[first..first + 5], words_of(prefix), "{prefix}: where they stand");
        for (n, word) in UserFieldNo::ALL.iter().zip(words_of(prefix)) {
            let f = n.field(object).unwrap_or_else(|| panic!("{word}"));
            assert_eq!((f.word(), f.object(), f.user_no()), (word.as_str(), object, Some(*n)));
            assert_eq!((f.label().to_string(), f.builtin_required(), f.item()), (format!("User field {}", n.word()), false, None));
            assert_eq!(FieldId::parse(&word), Some(f));
            assert_eq!(serde_json::to_string(&f)?, format!("\"{word}\""));
            assert_eq!(serde_json::from_str::<FieldId>(&format!("\"{word}\""))?, f);
        }
    }
    assert_eq!(all.iter().filter(|w| w.contains(".user_")).count(), 50);
    assert_eq!(all.len(), 138, "with the 88 fields that are no user field");
    assert_eq!(UserFieldNo::One.field(Object::Strip), None);
    for bad in ["wire.user_0", "wire.user_6", "strip.user_1", "wire.user_", "user_1", "WIRE.user_1", "designation.user_1"] {
        assert_eq!(FieldId::parse(bad), None, "{bad}");
    }
    // A map by field is written in the order of the list.
    let kept: BTreeMap<FieldId, ()> = FieldId::ALL.iter().rev().map(|f| (*f, ())).collect();
    assert!(kept.into_keys().eq(FieldId::ALL));
    Ok(())
}

/// The words of `C` end with the user fields of `prefixes`, in order, and an agent is offered them all.
fn ends_with<C: Word + PartialEq + std::fmt::Debug + serde::Serialize + schemars::JsonSchema>(
    before: &str, prefixes: &[&str],
) -> Result<(), serde_json::Error> {
    let name = std::any::type_name::<C>();
    let own: Vec<String> = prefixes.iter().flat_map(|p| words_of(p)).collect();
    let from = C::WORDS.len() - own.len();
    assert_eq!(C::WORDS[from..], own, "{name}");
    assert_eq!(C::WORDS[from - 1], before, "{name}");
    assert!(C::WORDS[..from].iter().all(|w| !w.contains("user")), "{name}");
    assert_eq!(C::ALL.len(), C::WORDS.len(), "{name}");
    for (c, w) in C::ALL.iter().zip(C::WORDS) {
        assert_eq!((c.word(), C::parse(w)), (*w, Some(*c)), "{name}");
        assert_eq!(serde_json::to_string(c)?, format!("\"{w}\""), "{name}");
    }
    assert_eq!(serde_json::to_value(schemars::schema_for!(C))?["enum"], serde_json::json!(C::WORDS), "{name}");
    Ok(())
}

#[test]
fn every_list_of_columns_ends_with_its_user_fields() -> Result<(), serde_json::Error> {
    ends_with::<WireColumn>("page", &["wire"])?;
    ends_with::<CableColumn>("drawn", &["cable"])?;
    ends_with::<PartColumn>("rating_voltages", &["device", "item", "enclosure", "cable", "connector", "plc"])?;
    ends_with::<ConnectorColumn>("page", &["connector"])?;
    ends_with::<DeviceColumn>("link", &["device", "connector", "plc"])?;
    ends_with::<TerminalColumn>("page", &["terminal_block"])?;
    ends_with::<ChannelColumn>("terminals_from", &["plc"])
}

#[test]
fn the_texts_at_a_symbol_and_the_fields_of_a_title_block_have_them_by_number() {
    let numbers = ["user_1", "user_2", "user_3", "user_4", "user_5"];
    let texts = ShownText::WORDS;
    assert_eq!(texts[texts.len() - 5..], numbers);
    assert_eq!(ShownText::AT_SYMBOL.map(|t| t.word())[6..], ["function", "user_1", "user_2", "user_3", "user_4", "user_5", "point_label"]);
    let fields = PageField::WORDS;
    assert_eq!(fields, ["title", "number", "next", "total", "sheet", "function", "location", "user_1", "user_2", "user_3", "user_4", "user_5"]);
    for (n, word) in UserFieldNo::ALL.iter().zip(numbers) {
        let t = ShownText::parse(word).unwrap_or_else(|| panic!("{word}"));
        assert_eq!((t.word(), t.show_key()), (word, format!("text.{word}.show")));
        assert_eq!((t.words().to_string(), t.shown_name()), (format!("user field {}", n.word()), format!("User field {}", n.word())));
        assert_eq!(t.kind(), ShownText::ManufacturerPartNo.kind());
        let of_page = PageField::parse(word);
        assert_eq!(of_page.and_then(PageField::user_no), Some(*n));
        assert_eq!(Binding::parse(&format!("page:{word}")).map(|b| b.text()), Ok(format!("page:{word}")));
    }
}
