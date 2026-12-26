//! The walk through a long reply that takes only the values asked for.

use ecad_solidcraft_plugin::scan::Scan;

/// Every `at` of the list `faces`, and every `area`.
fn read(text: &str) -> Option<Vec<(f64, Option<[f64; 3]>)>> {
    let mut all = Vec::new();
    Scan::new(text).object(|s, key| {
        if key != b"faces" {
            return s.skip();
        }
        s.list(|s| {
            let mut face = (0.0, None);
            s.object(|s, key| {
                match key {
                    b"area" => face.0 = s.number()?,
                    b"at" => face.1 = s.maybe(Scan::point)?,
                    _ => s.skip()?,
                }
                Some(())
            })?;
            all.push(face);
            Some(())
        })
    })?;
    Some(all)
}

#[test]
fn it_takes_what_is_asked_for_and_passes_over_the_rest() {
    let text = r#" { "body" : "a \"]}, \\", "n": -1.5e3, "faces": [
        {"area": 12.5, "name": "x:{[0", "inner": {"a": [1, {"b": null}], "area": 7}, "at": [1, -2.25, 0.001]},
        {"at": null, "flat": true, "area": -0}, {} ], "more": [] } "#;
    assert_eq!(read(text), Some(vec![(12.5, Some([1.0, -2.25, 0.001])), (0.0, None), (0.0, None)]));
    assert_eq!(read(r#"{"faces":[]}"#), Some(vec![]));
}

#[test]
fn numbers_of_any_form_are_right_to_the_seventeenth_digit() {
    let numbers = ["0", "-3", "45.0", "120.34828767405777", "12.901999999999989", "-0.00019999999999997797", "340043.84920367337", "1e-7", "-2.5E+3"];
    for n in numbers.into_iter().chain(["123456789012345678901.5", "0.1234567890123456789012"]) {
        let (read, exact) = (Scan::new(n).number().unwrap(), n.parse::<f64>().unwrap());
        assert!((read - exact).abs() <= 4.0 * f64::EPSILON * exact.abs(), "{n}: {read}");
    }
}

#[test]
fn a_reply_that_ends_too_soon_or_is_no_json_is_not_read() {
    let whole = r#"{"faces":[{"area":1.5,"at":[1,2,3]}]}"#;
    assert!(read(whole).is_some());
    assert!((0..whole.len()).all(|n| read(&whole[..n]).is_none()));
    for wrong in [r#"{"faces":[{"area":"1"}]}"#, r#"{"faces":[{"area":1.5.2}]}"#, r#"{"faces":[{"at":[1,2]}]}"#, r#"{"faces":{}}"#, "[]", ""] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
}
