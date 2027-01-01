//! The contact grammar and ordering rules of device references.

use ecad_electrical::devices::traits::DeviceKind;
use ecad_electrical::references::devices::parse::{Placement, parse_mirror, parse_offer, table_of_typed, with_contacts};
use ecad_electrical::references::devices::read::table_text_key;
use ecad_electrical::references::devices::table::natural_key;
use ecad_model::Pt;
use ecad_model::objects::devices::ContactTable;

#[test]
fn the_offer_grammar() {
    let labels = |t: &str| {
        parse_offer(t).map(|v| {
            v.iter().map(|o| format!("{}/{} {}{}", o.labels[0], o.labels[1], if o.power { "P" } else { "" }, o.kind.upper())).collect::<Vec<_>>()
        })
    };
    assert_eq!(labels("3P+1NO+1NC").unwrap(), ["1/2 PNO", "3/4 PNO", "5/6 PNO", "13/14 NO", "21/22 NC"]);
    assert_eq!(labels("3p, 2no ,1nc").unwrap(), ["1/2 PNO", "3/4 PNO", "5/6 PNO", "13/14 NO", "23/24 NO", "31/32 NC"]);
    assert_eq!(labels("13/14 NO, 21/22 NC").unwrap(), ["13/14 NO", "21/22 NC"]);
    assert_eq!(labels("L1/T1 P").unwrap(), ["L1/T1 PNO"]);
    assert_eq!(labels("3P+1PNC").unwrap(), ["1/2 PNO", "3/4 PNO", "5/6 PNO", "7/8 PNC"]);
    for bad in ["3X", "", "+", "0NO", "NO", "/14 NO", "33NO+", "1NO++1NC"] {
        assert!(parse_offer(bad).is_err(), "{bad:?}");
    }
    assert_eq!(
        parse_offer("3X").unwrap_err().to_string(),
        "\"3X\" is not a contact list. Write it like 3P+1NO+1NC+1CO, or 13/14 NO, 21/22 NC, 11/12/14 CO."
    );
    assert!(parse_offer("32NO").is_ok());
    assert!(parse_offer("33NO").is_err());
    assert!(parse_offer("30NO+3NC").is_err());
    assert!(parse_offer(&"1NO+".repeat(5000)).is_err());
    assert!(parse_offer("99999999999999999999NO").is_err());
}

/// `text` read and written back, and its poles numbered.
fn offered(text: &str) -> (String, Vec<String>) {
    let coil = ecad_model::DeviceType::Switching(ecad_model::objects::devices::OperatorKind::Coil.empty());
    let d = ecad_model::Device { device_type: coil, ..Default::default() };
    let set = with_contacts(&d, "-K1", Some(text)).unwrap().device_type.as_contacts().unwrap().contacts().to_string();
    let poles = parse_offer(text).unwrap();
    (set, poles.iter().map(|o| format!("{} {}{}", o.labels.join("/"), o.kind.upper(), if o.delayed { " delayed" } else { "" })).collect())
}

#[test]
fn a_contact_of_a_list_can_be_said_to_be_delayed() {
    for (typed, kept, numbered) in [
        ("17/18 NO delayed", "17/18 NO delayed", vec!["17/18 NO delayed"]),
        ("1co DELAYED", "1CO delayed", vec!["15/16/18 CO delayed"]),
        // A counted one has the digits of a delayed contact and a place of its own.
        ("1NO+1NO delayed+1NC delayed+1NC", "1NO+1NO delayed+1NC delayed+1NC", vec!["13/14 NO", "27/28 NO delayed", "35/36 NC delayed", "41/42 NC"]),
        ("2CO delayed, 1CO", "2CO delayed+1CO", vec!["15/16/18 CO delayed", "25/26/28 CO delayed", "31/32/34 CO"]),
        ("17/18 NO delayed, 1NO", "17/18 NO delayed, 1NO", vec!["17/18 NO delayed", "23/24 NO"]),
        // The digits alone say nothing.
        ("17/18 NO, 15/16/18 CO", "17/18 NO, 15/16/18 CO", vec!["17/18 NO", "15/16/18 CO"]),
    ] {
        let (words, poles) = offered(typed);
        assert_eq!(poles, numbered, "{typed}");
        assert_eq!(offered(&words), (words.clone(), poles), "{typed} is read back as it is written");
        assert_eq!(words.replace(", ", "+"), kept.replace(", ", "+"), "{typed}");
    }
    for (bad, why) in [
        ("3P delayed", "\"3P delayed\" is a main contact: only an auxiliary contact can be delayed."),
        ("1NO delay", "delayed"),
        ("delayed", "delayed"),
        ("delayed 1NO", "delayed"),
    ] {
        let said = parse_offer(bad).unwrap_err().to_string();
        assert!(said.contains(why), "{bad}: {said}");
    }
}

#[test]
fn the_mirror_values() {
    assert_eq!(parse_mirror("Below").unwrap(), Placement::Below);
    assert_eq!(parse_mirror(" at 12, -30.5 ").unwrap(), Placement::At(Pt::new(12.0, -30.5)));
    assert_eq!(parse_mirror("at 12,-30.5").unwrap().word(), "at 12,-30.5");
    for bad in ["at NaN,1", "at 1", "at inf,2", "at 99999,0", "auto", "sideways", ""] {
        assert!(parse_mirror(bad).is_err(), "{bad:?}");
    }
    assert_eq!(table_of_typed(Some("Project default (below)")).unwrap(), None);
    assert_eq!(table_of_typed(Some("OFF")).unwrap(), Some(ContactTable::Off));
}

#[test]
fn the_table_text_keys_are_the_wide_case() {
    for k in ["text.table.style", "text.font"] {
        assert!(table_text_key(k), "{k}");
    }
    assert!(!table_text_key("text.tag.style"));
}

#[test]
fn natural_order() {
    let mut v = vec!["13", "2", "A10", "A2", "1"];
    v.sort_by_key(|s| natural_key(s));
    assert_eq!(v, ["1", "2", "13", "A2", "A10"]);
}

#[test]
fn change_over_offers_read_and_number_with_three_labels() {
    let labels = |t: &str| parse_offer(t).unwrap().iter().map(|p| p.labels.join("/")).collect::<Vec<_>>();
    assert_eq!(labels("1NO+2CO"), ["13/14", "21/22/24", "31/32/34"]);
    assert_eq!(labels("11/12/14 CO"), ["11/12/14"]);
    for bad in ["11/12 CO", "11/12/14 NO", "1/2/3 P"] {
        assert!(parse_offer(bad).is_err(), "{bad}");
    }
}
