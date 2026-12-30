//! Types and values: what fits, what is refused, and the bytes.

use ecad_plc_link::value::{Value, ValueType};

const ALL: [ValueType; 12] = [
    ValueType::Bool,
    ValueType::Bit,
    ValueType::Sint,
    ValueType::Usint,
    ValueType::Int,
    ValueType::Uint,
    ValueType::Dint,
    ValueType::Udint,
    ValueType::Lint,
    ValueType::Ulint,
    ValueType::Real,
    ValueType::Lreal,
];

#[test]
fn the_ends_of_each_whole_number_type_fit_and_one_more_does_not() {
    let ends: [(ValueType, i128, i128); 8] = [
        (ValueType::Sint, i8::MIN.into(), i8::MAX.into()),
        (ValueType::Usint, 0, u8::MAX.into()),
        (ValueType::Int, i16::MIN.into(), i16::MAX.into()),
        (ValueType::Uint, 0, u16::MAX.into()),
        (ValueType::Dint, i32::MIN.into(), i32::MAX.into()),
        (ValueType::Udint, 0, u32::MAX.into()),
        (ValueType::Lint, i64::MIN.into(), i64::MAX.into()),
        (ValueType::Ulint, 0, u64::MAX.into()),
    ];
    for (kind, low, high) in ends {
        for number in [low, high] {
            assert_eq!(kind.whole(number).unwrap().to_string(), number.to_string(), "{kind}");
        }
        assert!(kind.whole(low - 1).is_err(), "{kind}");
        assert!(kind.whole(high + 1).is_err(), "{kind}");
    }
}

#[test]
fn a_fraction_or_no_number_is_refused_and_never_cut() {
    assert_eq!(ValueType::Int.decimal(12.0), Ok(Value::Int(12)));
    for number in [12.5, 32768.0, 1e300, f64::NAN, f64::INFINITY] {
        assert!(ValueType::Int.decimal(number).is_err(), "{number}");
    }
    assert_eq!(ValueType::Real.decimal(0.1), Ok(Value::Real(0.1)));
    assert!(ValueType::Real.decimal(1e39).is_err());
    assert!(ValueType::Lreal.decimal(1e39).is_ok());
    assert!(ValueType::Lreal.decimal(f64::NAN).is_err());
    let said = ValueType::Int.whole(40000).unwrap_err().to_string();
    assert_eq!(said, "40000 does not fit INT, which holds whole numbers from -32768 to 32767");
}

#[test]
fn on_and_off_are_no_numbers_and_numbers_are_not_on_or_off() {
    for kind in ALL {
        let switches = matches!(kind, ValueType::Bool | ValueType::Bit);
        assert_eq!(kind.switched(true).is_ok(), switches, "{kind}");
        assert_eq!(kind.whole(1).is_ok(), !switches, "{kind}");
        assert_eq!(kind.decimal(1.0).is_ok(), !switches, "{kind}");
    }
}

#[test]
fn bytes_are_as_many_as_the_type_has_and_read_back_the_same() {
    for kind in ALL {
        let value = kind.whole(100).or_else(|_| kind.switched(true)).unwrap();
        let bytes = value.to_bytes();
        assert_eq!(bytes.len(), kind.size(), "{kind}");
        assert_eq!(kind.from_bytes(&bytes), Some(value));
        assert_eq!(kind.from_bytes(&bytes[1..]), None, "{kind} from too few");
        assert_eq!(kind.from_bytes(&[bytes, vec![0]].concat()), None, "{kind} from too many");
    }
    assert_eq!(Value::Int(12345).to_bytes(), [57, 48]);
}

#[test]
fn a_type_is_known_by_its_name_and_any_other_is_not_guessed() {
    for kind in ALL {
        assert_eq!(ValueType::from_plc_name(kind.plc_name()), Some(kind));
    }
    assert_eq!(ValueType::from_plc_name("word"), Some(ValueType::Uint));
    for name in ["STRING(80)", "TIME", "E_Mode", "ST_Pump", "POINTER TO INT", "ARRAY [0..3] OF INT", ""] {
        assert_eq!(ValueType::from_plc_name(name), None, "{name}");
    }
}
