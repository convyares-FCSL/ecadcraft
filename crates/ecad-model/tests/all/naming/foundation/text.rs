//! `Text<N>` and `LongText<N>` refuse every hidden and bidi character, and
//! keep to their length and line rules.

use ecad_model::naming::text::{LongText, Text, TextError};
use ecad_model::naming::words::{HIDDEN_RANGES, is_hidden};

#[test]
fn every_hidden_character_is_refused() {
    let mut hidden: Vec<char> = HIDDEN_RANGES.iter().flat_map(|(lo, hi)| (*lo..=*hi).filter_map(char::from_u32)).collect();
    hidden.extend(['\u{0}', '\t', '\u{1B}', '\u{7F}', '\u{85}', '\u{9F}']);
    for c in hidden {
        assert!(is_hidden(c), "U+{:04X} is hidden", u32::from(c));
        let text = format!("a{c}b");
        assert_eq!(Text::<8>::new(&text), Err(TextError::Hidden { at: 1, char: c }), "Text refuses U+{:04X}", u32::from(c));
        assert!(LongText::<8>::new(&text).is_err(), "LongText refuses U+{:04X}", u32::from(c));
        assert!(
            serde_json::from_str::<Text<8>>(&serde_json::to_string(&text).unwrap_or_default()).is_err(),
            "a file holding U+{:04X} is refused",
            u32::from(c)
        );
    }
    for c in ['a', 'é', 'Ω', '€', '中', ' ', '-', '/', '\u{2013}'] {
        assert!(!is_hidden(c), "{c:?} is not hidden");
    }
}

#[test]
fn lengths_and_lines() {
    let table: &[(&str, Result<&str, TextError>)] = &[
        ("  Motor  ", Ok("Motor")),
        ("12345678", Ok("12345678")),
        ("123456789", Err(TextError::TooLong { max: 8 })),
        ("ééééééé", Ok("ééééééé")),
        ("", Err(TextError::Empty)),
        ("   ", Err(TextError::Empty)),
        ("a\nb", Err(TextError::Lines)),
        ("a\r\nb", Err(TextError::Lines)),
    ];
    for (text, want) in table {
        assert_eq!(Text::<8>::new(text).as_ref().map(Text::as_str).map_err(|e| *e), *want, "Text::<8>::new({text:?})");
    }
    assert_eq!(LongText::<8>::new(" a\nb ").as_ref().map(LongText::as_str), Ok("a\nb"));
    assert!(LongText::<8>::new("a\r\nb").is_err(), "a carriage return is a control character");
    assert_eq!(Text::<8>::MAX, 8);
}

#[test]
fn files_hold_text_already_in_its_form() -> Result<(), Box<dyn std::error::Error>> {
    let t = Text::<16>::new("Pump")?;
    assert_eq!(serde_json::to_string(&t)?, "\"Pump\"");
    assert_eq!(serde_json::from_str::<Text<16>>("\"Pump\"")?, t);
    for bad in [r#"" Pump""#, r#""""#, r#""12345678901234567""#, r#""a\nb""#] {
        let err = serde_json::from_str::<Text<16>>(bad).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(!err.is_empty(), "{bad} is refused");
    }
    let err = serde_json::from_str::<Text<16>>(r#""a\u202eb""#).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("U+202E"), "the error names the character: {err}");
    Ok(())
}

#[test]
fn built_in_literals_follow_the_rule() {
    use ecad_model::naming::text::is_literal;
    let table: &[(&str, usize, bool)] = &[
        ("ByLayer", 255, true),
        ("Two-point coil", 128, true),
        ("", 8, false),
        (" A1", 8, false),
        ("A1 ", 8, false),
        ("abcdefghi", 8, false),
        ("a\u{e9}", 8, false),
        ("a\tb", 8, false),
    ];
    for (text, max, want) in table {
        assert_eq!(is_literal(text, *max), *want, "{text:?} within {max}");
    }
    let layer: ecad_model::LayerName = ecad_model::text!(ecad_model::LayerName, "0");
    assert_eq!(layer, "0");
}

#[test]
fn a_name_made_from_another_is_cut_to_fit() {
    let long: Text<10> = Text::new("Spare part").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(long.with_suffix(" (2)").map(|t| t.to_string()), Ok("Spare (2)".to_string()));
    let short: Text<10> = Text::new("A").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(short.with_suffix(" (2)").map(|t| t.to_string()), Ok("A (2)".to_string()));
}

/// Every free-text field of the stored model keeps its bound in a file: a value that breaks the
/// rule is a read error, and a transaction's label is refused when it is committed.
#[test]
fn stored_free_text_is_bounded() {
    use ecad_model::connectivity::wiring::{PotentialDef, WiringSettings};
    let over = |n: usize| "x".repeat(n + 1);
    let long_folder = format!(r#"{{"name":"{}","parent":null}}"#, over(ecad_model::MAX_FOLDER_NAME));
    for (json, refused) in [(long_folder.as_str(), true), (r#"{"name":"Spare","parent":null}"#, false), (r#"{"name":" Spare","parent":null}"#, true)]
    {
        assert_eq!(serde_json::from_str::<ecad_model::Folder>(json).is_err(), refused, "folder {json}");
    }
    assert!(serde_json::from_str::<ecad_model::Layer>(&format!(r#"{{"name":"{}"}}"#, over(ecad_model::MAX_LAYER_NAME))).is_err());
    assert!(
        serde_json::from_str::<PotentialDef>(r#"{"id":"0000000000000000000000000000002a","name":"L1","prefix":"","numbered":true}"#).is_err(),
        "an empty prefix is left out, never stored"
    );
    assert!(
        serde_json::from_str::<PotentialDef>(r#"{"id":"0000000000000000000000000000002a","name":"L1","numbered":true}"#)
            .is_ok_and(|p| p.prefix.is_none())
    );
    assert!(serde_json::from_str::<WiringSettings>(r#"{"label_rule":"both"}"#).is_err(), "the label rule is net or each");
    assert!(serde_json::from_str::<WiringSettings>(r#"{"label_rule":"each"}"#).is_ok());

    let mut ledger = ecad_model::Ledger::new(7);
    let layer = ecad_model::LayerId(7);
    let op = || vec![ecad_model::Op::AddLayer { id: layer, layer: ecad_model::Layer { name: ecad_model::text!(ecad_model::LayerName, "L") } }];
    assert_eq!(
        ledger.commit(ecad_model::Author::User, &over(ecad_model::MAX_TX_LABEL), op()),
        Err(ecad_model::ModelError::Label(TextError::TooLong { max: ecad_model::MAX_TX_LABEL }))
    );
    assert_eq!(ledger.commit(ecad_model::Author::User, "", op()), Err(ecad_model::ModelError::Label(TextError::Empty)));
    assert!(ledger.log().is_empty(), "a refused label records nothing");
    assert!(ledger.commit(ecad_model::Author::User, "Add layer", op()).is_ok());
}
