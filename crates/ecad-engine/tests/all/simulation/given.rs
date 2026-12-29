//! The contacts of a kind that is being filled in, as they stand while they are tried in the form.

use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_electrical::circuits::simulation::setup::kinds::GivenKind;
use ecad_engine::simulation::given::{Stands, contacts, stands_of};

fn form(kind: &str) -> GivenKind {
    let setup = Setup::from_json(&format!(r#"{{ "kinds": [{{ "device": "-K1", {kind} }}] }}"#)).unwrap_or_else(|e| panic!("{kind}: {e}"));
    setup.kinds[0].clone()
}

/// What is joined, one after the other, in each of the ways it can stand.
fn joined(kind: &str) -> Vec<(Stands, String)> {
    let form = form(kind);
    let of = |stands| contacts(&form, stands).into_iter().filter(|c| c.closed).map(|c| c.ends.join("-")).collect::<Vec<_>>().join(" ");
    stands_of(&form).into_iter().map(|stands| (stands, of(stands))).collect()
}

#[test]
fn contacts_stand_as_the_kind_and_its_time_have_it() {
    const CONTACTS: &str =
        r#""ways": [{ "pole": "no", "points": ["13", "14"] }, { "pole": "co", "points": ["15", "16", "18"], "moves": "after_its_time" }]"#;
    let timer = |timing: &str| joined(&format!(r#""is": "timer", "coil": ["A1", "A2"], "timing": "{timing}", {CONTACTS}"#));
    let is = |all: &[(Stands, &str)]| all.iter().map(|(s, j)| (*s, j.to_string())).collect::<Vec<_>>();
    assert_eq!(timer("on_delay"), is(&[(Stands::Rest, "15-16"), (Stands::In, "13-14 15-16"), (Stands::InLater, "13-14 15-18")]));
    assert_eq!(timer("off_delay"), is(&[(Stands::Rest, "15-16"), (Stands::In, "13-14 15-18"), (Stands::LetGo, "15-18")]));
    assert_eq!(timer("pulse"), is(&[(Stands::Rest, "15-16"), (Stands::In, "13-14 15-18"), (Stands::InLater, "13-14 15-16")]));

    let breaker = r#""is": "breaker", "ways": [{ "pole": "no", "points": ["1", "2"], "power": true }, { "pole": "nc", "points": ["95", "96"], "moves": "on_trip" }]"#;
    assert_eq!(joined(breaker), is(&[(Stands::Off, "95-96"), (Stands::On, "1-2 95-96"), (Stands::Tripped, "")]));
    let overload = r#""is": "overload_relay", "ways": [{ "pole": "nc", "points": ["1", "2"], "power": true, "moves": "never" }, { "pole": "no", "points": ["97", "98"], "moves": "on_trip" }]"#;
    assert_eq!(joined(overload), is(&[(Stands::Rest, "1-2"), (Stands::Tripped, "1-2 97-98")]));
    let selector = r#""is": "selector", "positions": 3, "ways": [{ "pole": "no", "points": ["1", "2"], "closed_in": [0, 2] }, { "pole": "co", "points": ["3", "4", "5"], "closed_in": [1] }]"#;
    assert_eq!(joined(selector), is(&[(Stands::Position(0), "1-2 3-4"), (Stands::Position(1), "3-5"), (Stands::Position(2), "1-2 3-4")]));
    assert_eq!(joined(r#""is": "passthrough", "joins": [["1", "2", "3"]]"#), is(&[(Stands::Always, "1-2 2-3")]));
}
