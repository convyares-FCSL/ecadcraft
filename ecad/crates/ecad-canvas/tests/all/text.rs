//! Awkward texts drawn by our canvas and by CADCraft's: codes, underlines, every justification, slanted, mirrored and
//! fitted text, in the built-in font and in installed ones, and scripts that run right to left or join their letters.
//! The demo's texts go the same way in `ecad-app`.

use ecad_canvas::doc::{Common, Drawing, EntityKind, HAlign, Space, Text, TextStyle, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_canvas::own::compare::{same_stand_ins, text_differences};
use ecad_canvas::own::text::Fonts;

const ALIGNS: [HAlign; 6] = [HAlign::Left, HAlign::Center, HAlign::Right, HAlign::Aligned, HAlign::Middle, HAlign::Fit];
const VALIGNS: [VAlign; 4] = [VAlign::Baseline, VAlign::Bottom, VAlign::Middle, VAlign::Top];

/// A drawing of `values` in each of `fonts`, justified, turned, slanted and mirrored in turn.
fn texts(fonts: &[&str], values: &[&str]) -> Drawing {
    let mut d = Drawing::new_metric();
    let mut i = 0;
    for font in fonts {
        d.text_styles.push(TextStyle { name: format!("in {font}"), font: (*font).into(), ..TextStyle::default() });
        for value in values {
            for (halign, valign) in ALIGNS.iter().flat_map(|h| VALIGNS.map(|v| (*h, v))) {
                i += 1;
                let text = Text {
                    insert: Vec3::new(5.0, 5.0, 0.0),
                    align_pt: (i % 7 != 0).then(|| Vec3::new(40.0, 12.0, 0.0)),
                    height: [2.5, 3.5, 0.18][i % 3],
                    value: (*value).into(),
                    rotation: (i % 5) as f64,
                    width_factor: [1.0, 0.8][i % 2],
                    oblique: [0.0, 0.2][i / 2 % 2],
                    style: format!("in {font}"),
                    halign,
                    valign,
                    backwards: i % 4 == 1,
                    upside_down: i % 6 == 1,
                };
                d.add(&Space::Model, Common::default(), EntityKind::Text(text)).unwrap();
            }
        }
    }
    d
}

/// How far apart two points may be, as a part of the text's height: CADCraft rounds a font's points to a 64th of a
/// thousandth of its em, ours takes them as they are.
const ROUNDED: f64 = 5e-5;

fn check(d: &Drawing) {
    same_stand_ins();
    let mut found = text_differences(d, Fonts::shared(), ROUNDED);
    found.truncate(8);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Fonts most computers have one of; a name none has is drawn in the built-in font by both.
const FONTS: [&str; 6] = ["CADCraft Stroke", "Arial", "arial.ttf", "Arial Bold", "DejaVu Sans", "No Such Font"];

#[test]
fn awkward_texts_are_drawn_the_same() {
    let values = [
        "=A1+S1-X2:14",
        "%%uunder%%u %%oover%%o %%c12%%d \\U+00B5F 100%",
        "%%uall of it",
        "%%200%%%%%x\u{200B}%%",
        "gjpqy ÄÖÜß éè",
        " ",
        "",
        "\u{2205}50 \u{2300}",
    ];
    check(&texts(&FONTS, &values));
}

#[test]
fn right_to_left_and_joined_text_is_drawn_the_same() {
    let values = [
        "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
        "- \u{5E4}\u{5E8}\u{5D5}\u{5D9} (12)",
        "\u{645}\u{631}\u{62D}\u{628}\u{627} 25 mm",
        "\u{E19}\u{E49}\u{E33} 5",
    ];
    check(&texts(&FONTS[..2], &values));
}
