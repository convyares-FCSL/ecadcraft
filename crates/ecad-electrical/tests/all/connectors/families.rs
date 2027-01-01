//! Rules of `connectors` (moved from its unit tests): a document or text in, a result out.

use ecad_electrical::connectors::*;
use ecad_electrical::symbols::{self, Side};
use ecad_model::objects::devices::ConnectorFamily;

#[test]
fn families_name_their_halves() {
    let family = |t: &str| families::read(t).unwrap();
    let half_key = |t: &str, side, n| family(t).half_key(side, n);
    assert_eq!(half_key("dsub", Side::Plug, 9).as_deref(), Some("dsub9p"));
    assert_eq!(half_key("M12", Side::Socket, 5).as_deref(), Some("m12s5"));
    assert_eq!(half_key("plain", Side::Socket, 5), None);
    assert_eq!(family("D-sub"), ConnectorFamily::listed("dsub"));
    for (t, sizes) in [("dsub", [9, 15, 25].as_slice()), ("m12", &[4, 5, 8]), ("plain", &[4])] {
        for n in sizes {
            for side in [Side::Socket, Side::Plug] {
                let key = half_key(t, side, *n).unwrap_or_else(|| panic!("{t} {n}"));
                let s = symbols::catalogue::by_key(&key).unwrap_or_else(|| panic!("{key}"));
                assert_eq!((family_of(s), size_of(s), s.side()), (Some(family(t)), Some(*n), Some(side)), "{key}");
            }
        }
    }
}

/// Every listed family can be typed by its word and its name, names its pins once each, and says what its halves are.
#[test]
fn the_list_of_families_is_sound() {
    assert!(families::families().len() > 30, "the list was read");
    for f in families::families() {
        let (stored, word) = (families::stored(f), &f.row.key);
        assert_eq!(families::read(word), Ok(stored.clone()), "{word}");
        assert_eq!(families::read(&f.name), Ok(stored.clone()), "{}", f.name);
        assert_eq!(stored.word(), word, "a key is a word a project can store");
        if let Some(key) = stored.bulkhead() {
            assert!(symbols::catalogue::by_key(key).is_some(), "{word}: there is no symbol {key}");
        }
        for n in stored.sizes() {
            assert!((1..=MAX_PINS).contains(n), "{word}: {n} pins");
            let names = names_for(&Names::Usual.of(&stored, *n), *n).unwrap_or_else(|e| panic!("{word} {n}: {e}"));
            assert_eq!(names.len(), *n, "{word}");
            for side in [Side::Socket, Side::Plug] {
                assert!(!stored.description(side, *n).to_string().contains('{'), "{word} {n}");
            }
        }
    }
    assert_eq!(Names::Usual.of(&ConnectorFamily::listed("dsub"), 9), Names::Numbers, "a type without names of its own numbers its pins");
}

#[test]
fn a_type_of_ones_own_is_typed_after_custom() {
    let own = families::read("custom:Hopper plug").unwrap();
    assert!(matches!(&own, ConnectorFamily::Custom(n) if n == "Hopper plug"));
    assert_eq!(families::read(&families::typed(&own)), Ok(own.clone()));
    assert_eq!(own.description(Side::Plug, 6).to_string(), "Hopper plug plug, 6-pin");
    assert!(families::read("Hopper plug").is_err(), "a name not on the list is no silent guess");
    assert!(families::read("custom:  ").is_err());
}

#[test]
fn names_are_checked() {
    assert_eq!(names_for(&Names::Letters, 3), Ok(vec!["A".into(), "B".into(), "C".into()]));
    assert!(names_for(&Names::Letters, 27).is_err());
    assert_eq!(parse_list("L, N ,PE"), Ok(vec!["L".into(), "N".into(), "PE".into()]));
    assert!(parse_list("P E").is_err_and(|e| e.to_string().contains("spaces")));
    assert!(parse_list("L,L").is_err());
    assert!(parse_list(&"x,".repeat(5_000)).is_err());
    assert!(check_name("a\u{1}").is_err());
    assert!(check_name("123456789").is_err());
    assert!(names_for(&Names::List(vec!["L".into()]), 3).is_err_and(|e| e.to_string() == "Give 3 pin names; got 1."));
}
