//! Awkward texts drawn by our canvas and by CADCraft's: codes, underlines, every justification, slanted, mirrored and
//! fitted text, in the built-in font and in installed ones, and scripts that run right to left or join their letters.
//! The demo's texts go the same way in `ecad-app`.

use ecad_canvas::cadcraft::doc::{Common, Drawing, EntityKind, HAlign, Space, Text, TextStyle, VAlign};
use ecad_canvas::cadcraft::geom::Vec3;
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
            // A Thai letter no font on this computer has is drawn as a box. In slanted text ours slants it with the letters
            // and CADCraft draws it upright, so such a text is compared unslanted.
            let boxed = value.chars().any(|c| ('\u{E00}'..='\u{E7F}').contains(&c) && Fonts::shared().with_char(c).is_none());
            for (halign, valign) in ALIGNS.iter().flat_map(|h| VALIGNS.map(|v| (*h, v))) {
                i += 1;
                let text = Text {
                    insert: Vec3::new(5.0, 5.0, 0.0),
                    align_pt: (i % 7 != 0).then(|| Vec3::new(40.0, 12.0, 0.0)),
                    height: [2.5, 3.5, 0.18][i % 3],
                    value: (*value).into(),
                    rotation: (i % 5) as f64,
                    width_factor: [1.0, 0.8][i % 2],
                    oblique: if boxed { 0.0 } else { [0.0, 0.2][i / 2 % 2] },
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

/// A line font of our own, by the source an SHX font is made from: `A` with an arc, `b` below the line, a space, and the
/// degree, plus or minus and diameter signs where old fonts have them.
const LINES: &str = "*0,4,OUR LINES\n6,2,0,0\n*32,5,spc\n2,8,(4,0),0\n*65,18,uca\n2,14,8,(0,0),1,8,(2,6),8,(2,-6),2,8,(-3,2),1,020,2,8,(3,-2),0\n\
*98,10,lcb\n1,064,10,(2,-044),02C,2,8,(3,2),0\n*196,7,adiaeresis\n1,044,040,2,8,(2,-4),0\n*127,6,deg\n1,10,(1,000),2,040,0\n\
*257,6,pm\n1,060,2,8,(2,0),0\n*258,6,dia\n1,10,(2,000),2,060,0\n";
/// The same by Unicode numbers.
const UNICODE: &str = "*UNIFONT,6,OUR UNICODE\n6,2,0,0,0,0\n*00020,5,spc\n2,8,(4,0),0\n*00041,6,uca\n1,064,2,8,(5,-6),0\n*000B0,6,deg\n1,10,(1,000),2,040,0\n\
*02205,6,dia\n1,10,(2,000),2,060,0\n*020AC,4,euro\n1,068,060,0\n";

#[test]
fn texts_in_shx_fonts_are_drawn_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let put = |name: &str, bytes: &[u8]| std::fs::write(folder.path().join(name), bytes).unwrap();
    let compiled = |source: &str| craft_shx::compile(source).unwrap();
    put("OurLines.SHX", &compiled(LINES));
    put("ouruni.shx", &compiled(UNICODE));
    put("torn.shx", compiled(LINES).get(..40).unwrap());
    put("noshx.shx", b"not a font");
    ecad_canvas::own::compare::look_in(folder.path());
    let fonts = ["ourlines.shx", "OURLINES", r"C:\elsewhere\ourlines.shx", "ouruni.shx", "torn.shx", "noshx.shx", "notthere.shx"];
    let values = ["A b A", "%%uAb%%u %%oA%%o", "Ä 5%%d %%p1 %%c10 €", "Zz \u{10D0}A", "", " "];
    let d = texts(&fonts, &values);
    check(&d);
    // The first five were really found or refused as they should be.
    let found = fonts.map(|f| Fonts::shared().find(f).is_some());
    assert_eq!(found, [true, true, true, true, false, false, false]);
}
