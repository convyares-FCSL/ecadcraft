//! The panel drawing file's text, held to the example in `docs/reference/panel-drawing.md`.

use ecad_solidcraft_plugin::panel_drawing::{PART_BYTES, ending, lengths, parts, rounded, sealed, text};
use ecad_solidcraft_plugin::part_view::PartView;
use serde_json::{Value, json};

const REFERENCE: &str = include_str!("../../../../../docs/reference/panel-drawing.md");

fn example() -> Value {
    let start = REFERENCE.find("<!-- panel drawing example -->").unwrap();
    let json = REFERENCE[start..].split("```json").nth(1).unwrap().split("```").next().unwrap();
    serde_json::from_str(json).unwrap()
}

#[test]
fn the_references_example_gets_its_own_fingerprint_and_every_view_its_own_name() {
    let example = example();
    let mut bare = example.clone();
    let made_by = bare["made_by"].as_str().unwrap().to_string();
    bare.as_object_mut().unwrap().retain(|k, _| k != "fingerprint" && k != "made_by");
    let (text, fingerprint) = sealed(&bare, &made_by);
    assert_eq!(fingerprint, example["fingerprint"]);
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), example);
    assert!(text.ends_with("}\n") && !text.contains(": ") && text.contains("\"size\":[45.0,90.0,75.0]"));
    let views = example["views"].as_object().unwrap();
    assert_eq!(views.len(), 5, "the plate, two devices from in front and the two from the left");
    for (name, view) in views {
        let kept = PartView::kept(&view.to_string()).unwrap();
        assert_eq!((kept.name(), kept.canonical()), (name.clone(), view.to_string()));
    }
}

#[test]
fn lengths_lose_the_noise_of_their_last_digits_and_never_are_minus_zero() {
    assert_eq!(rounded(594.5000000000042), 594.5);
    assert_eq!(rounded(-594.4999999999958), -594.5);
    // Half a thousandth, with noise on either side of it, goes one way.
    assert_eq!(rounded(1.0005 - 1e-12), rounded(1.0005 + 1e-12));
    assert_eq!(lengths(&[-0.0001, 45.0]).to_string(), "[0.0,45.0]");
}

#[test]
fn a_text_is_one_line_with_nothing_hidden_and_at_most_256_characters() {
    assert_eq!(text(" Relay\t\u{202e}and\nsocket\u{feff} ").as_deref(), Some("Relay and socket"));
    assert_eq!((text(" \u{200b} "), text("")), (None, None));
    assert_eq!(text(&"é".repeat(300)).unwrap().chars().count(), 256);
}

/// SolidCraft lets a plugin write 1 MiB to a file, so the last part is always the one that is shorter: a reader knows where to end.
#[test]
fn a_long_file_is_cut_into_parts_and_the_last_is_shorter() {
    assert_eq!([1, 2, 3].map(ending), [".panel-drawing.json", ".panel-drawing.2.json", ".panel-drawing.3.json"]);
    for (bytes, lengths) in [(10, vec![10]), (PART_BYTES, vec![PART_BYTES, 0]), (2 * PART_BYTES + 7, vec![PART_BYTES, PART_BYTES, 7])] {
        let whole = json!("x".repeat(bytes - 2)).to_string();
        let parts = parts(&whole);
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), lengths);
        assert_eq!(parts.concat(), whole.as_bytes());
    }
}
