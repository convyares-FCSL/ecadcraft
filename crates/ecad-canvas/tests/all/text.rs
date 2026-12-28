//! Awkward texts: codes, underlines, every justification, slanted, mirrored and fitted text, in the built-in font, in a font
//! file and in SHX fonts, and scripts that run right to left or join their letters.

use std::sync::Arc;

use ecad_canvas::doc::{Common, Drawing, EntityKind, HAlign, Text, TextStyle, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_canvas::text::{BUILTIN_FONT, Fonts, place};

use crate::picture::{SHEET_FACE, SHEET_FONT};
use crate::record::{same_as_recorded, sign};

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
                d.add(Common::default(), EntityKind::Text(text));
            }
        }
    }
    d
}

const AWKWARD: [&str; 8] = [
    "=A1+S1-X2:14",
    "%%uunder%%u %%oover%%o %%c12%%d \\U+00B5F 100%",
    "%%uall of it",
    "%%200%%%%%x\u{200B}%%",
    "gjpqy ÄÖÜß éè",
    " ",
    "",
    "\u{2205}50 \u{2300}",
];
/// Texts that run right to left or join their letters.
const OTHER_SCRIPTS: [&str; 4] =
    ["\u{5E9}\u{5DC}\u{5D5}\u{5DD}", "- \u{5E4}\u{5E8}\u{5D5}\u{5D9} (12)", "\u{645}\u{631}\u{62D}\u{628}\u{627} 25 mm", "\u{E19}\u{E49}\u{E33} 5"];

/// A line font of our own, by the source an SHX font is made from: `A` with an arc, `b` below the line, a space, and the
/// degree, plus or minus and diameter signs where old fonts have them.
const LINES: &str = "*0,4,OUR LINES\n6,2,0,0\n*32,5,spc\n2,8,(4,0),0\n*65,18,uca\n2,14,8,(0,0),1,8,(2,6),8,(2,-6),2,8,(-3,2),1,020,2,8,(3,-2),0\n\
*98,10,lcb\n1,064,10,(2,-044),02C,2,8,(3,2),0\n*196,7,adiaeresis\n1,044,040,2,8,(2,-4),0\n*127,6,deg\n1,10,(1,000),2,040,0\n\
*257,6,pm\n1,060,2,8,(2,0),0\n*258,6,dia\n1,10,(2,000),2,060,0\n";
/// The same by Unicode numbers.
const UNICODE: &str = "*UNIFONT,6,OUR UNICODE\n6,2,0,0,0,0\n*00020,5,spc\n2,8,(4,0),0\n*00041,6,uca\n1,064,2,8,(5,-6),0\n*000B0,6,deg\n1,10,(1,000),2,040,0\n\
*02205,6,dia\n1,10,(2,000),2,060,0\n*020AC,4,euro\n1,068,060,0\n";

const SHX_FONTS: [&str; 7] = ["ourlines.shx", "OURLINES", r"C:\elsewhere\ourlines.shx", "ouruni.shx", "torn.shx", "noshx.shx", "notthere.shx"];
const SHX_VALUES: [&str; 6] = ["A b A", "%%uAb%%u %%oA%%o", "Ä 5%%d %%p1 %%c10 €", "Zz \u{10D0}A", "", " "];

/// A folder with those of [`SHX_FONTS`] there are, two of them damaged.
fn shx_fonts() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let put = |name: &str, bytes: &[u8]| std::fs::write(folder.path().join(name), bytes).unwrap();
    let compiled = |source: &str| craft_shx::compile(source).unwrap();
    put("OurLines.SHX", &compiled(LINES));
    put("ouruni.shx", &compiled(UNICODE));
    put("torn.shx", compiled(LINES).get(..40).unwrap());
    put("noshx.shx", b"not a font");
    folder
}

/// Every text of `d` as `fonts` draws it, twelve to a line.
fn drawn(d: &Drawing, fonts: &Fonts) -> Vec<String> {
    let mut out = Vec::new();
    for e in d.model.iter() {
        let EntityKind::Text(t) = &e.kind else { continue };
        let p = place(fonts, d, t);
        let outlines: Vec<_> = p.shaped.glyphs.iter().map(|g| (&g.says, g.outlines())).collect();
        out.push((format!("{} {:?}", t.style, t.value), format!("{:?} {outlines:?} {:?} {:?} {:?}", p.shaped.strokes, p.corners, p.click, p.start)));
    }
    out.chunks(12).map(|some| format!("> {}\n  {}", some[0].0, sign(&some.iter().map(|(_, p)| p.as_str()).collect::<String>()))).collect()
}

#[test]
fn awkward_texts_are_drawn_as_they_were() {
    // Only the program's own fonts: those of the computer differ.
    let fonts = Fonts::new(Arc::new(craft_font_catalog::Catalog::of_files(Vec::new())));
    assert!(fonts.carry(&[SHEET_FACE]));
    let folder = shx_fonts();
    fonts.look_in(vec![folder.path().into()]);
    // The first five are found, or refused as they should be.
    let found = SHX_FONTS.map(|f| fonts.find(f).is_some());
    assert_eq!(found, [true, true, true, true, false, false, false]);
    let named = [BUILTIN_FONT, SHEET_FONT, "No Such Font"];
    let mut out = drawn(&texts(&named, &[&AWKWARD[..], &OTHER_SCRIPTS].concat()), &fonts);
    out.extend(drawn(&texts(&SHX_FONTS, &SHX_VALUES), &fonts));
    same_as_recorded("texts", &out.iter().flat_map(|l| l.split('\n').map(str::to_owned)).collect::<Vec<_>>());
}
