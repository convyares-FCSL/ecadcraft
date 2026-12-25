use super::line::typed;
use super::*;

#[test]
fn codes_in_a_text_are_read() {
    let said = |s: &str| typed(s).iter().map(|t| t.c).collect::<String>();
    assert_eq!(said("45%%d %%P0.1 %%c10 100%%%"), "45° ±0.1 ⌀10 100%");
    assert_eq!(said("%%065%%66x \\U+00B5F"), "ABx µF");
    // What is no code is text.
    assert_eq!(said("50% %%x %% \\U+00G5 \\U+12"), "50% %%x %% \\U+00G5 \\U+12");
    let under = typed("a%%ub%%uc");
    assert_eq!(under.iter().map(|t| t.under).collect::<Vec<_>>(), [false, true, false]);
}

#[test]
fn a_text_with_nothing_installed_is_still_drawn() {
    let fonts = Fonts::new(std::sync::Arc::new(craft_font_catalog::Catalog::of_files(Vec::new())));
    let mut d = Drawing::new_metric();
    d.text_styles.push(super::super::doc::TextStyle { name: "sheet".into(), font: "No Such Font".into(), ..Default::default() });
    let t = |value: &str| Text {
        insert: Default::default(),
        align_pt: None,
        height: 2.5,
        value: value.into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "sheet".into(),
        halign: HAlign::Left,
        valign: VAlign::Baseline,
        backwards: false,
        upside_down: false,
    };
    // A character nothing has is a box, not a gap.
    let (known, unknown) = (place(&fonts, &d, &t("A")), place(&fonts, &d, &t("\u{4E2D}")));
    assert!(!known.shaped.strokes.is_empty() && !unknown.shaped.strokes.is_empty());
    assert!(place(&fonts, &d, &t("\u{5E9}\u{5DC} x")).shaped.width > unknown.shaped.width);
}

#[test]
fn a_text_of_several_lines_stands_where_a_text_of_one_line_would() {
    let (fonts, d) = (Fonts::new(std::sync::Arc::new(craft_font_catalog::Catalog::of_files(Vec::new()))), Drawing::new_metric());
    let at = crate::own::geom::Vec3::new(30.0, 40.0, 0.0);
    let t = |value: &str, halign, valign, rotation| Text {
        insert: at,
        align_pt: Some(at),
        height: 2.5,
        value: value.into(),
        rotation,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign,
        valign,
        backwards: false,
        upside_down: false,
    };
    for rotation in [0.0, 1.0] {
        let back = |p: Vec2| (p - at.xy()).rotate(-rotation);
        let ink = |value: &str, h, v| {
            let placed = place(&fonts, &d, &t(value, h, v, rotation));
            (Bounds2::from_points(placed.shaped.strokes.iter().flatten().map(|p| back(*p))), Bounds2::from_points(placed.corners.map(back)))
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        for h in [HAlign::Left, HAlign::Center, HAlign::Right] {
            let (one, two) = (ink("HHH", h, VAlign::Top).0, ink("HHH\nH", h, VAlign::Top));
            assert!(near(one.max.y, two.0.max.y) && two.0.min.y < one.min.y, "the first line is at the top");
            assert!(near(one.min.x, two.0.min.x) && near(one.max.x, two.0.max.x), "as wide as its widest line");
            assert!(two.1.expand(1e-6).contains_box(&two.0), "the box holds both lines");
            let low = ink("HHH\nH", h, VAlign::Bottom).0;
            assert!(near(low.min.y, ink("H", h, VAlign::Bottom).0.min.y) && low.max.y > one.max.y, "the last line is at the bottom");
        }
    }
    assert_eq!(width(&fonts, None, "wide words\nx", 2.5, 1.0), width(&fonts, None, "wide words", 2.5, 1.0));
}

#[test]
fn bytes_that_are_no_font_are_refused() {
    assert!(Face::new(craft_font_catalog::FaceData::from_static(b"not a font", 0)).is_none());
}

#[test]
fn an_shx_font_is_found_in_the_folders_given_and_nowhere_else() {
    let folder = tempfile::tempdir().unwrap();
    let inner = folder.path().join("inner");
    std::fs::create_dir(&inner).unwrap();
    let font = craft_shx::compile("*0,4,OURS\n6,2,0,0\n*65,6,uca\n1,064,2,8,(5,-6),0\n").unwrap();
    std::fs::write(folder.path().join("Outside.shx"), &font).unwrap();
    std::fs::write(inner.join("Office.SHX"), &font).unwrap();
    let fonts = Fonts::new(std::sync::Arc::new(craft_font_catalog::Catalog::of_files(Vec::new())));
    assert!(fonts.find("office.shx").is_none());
    fonts.look_in(vec![inner.clone()]);
    let found = fonts.find("office.shx").unwrap();
    assert_eq!(fonts.find(r"D:\cad\fonts\OFFICE"), Some(found.clone()));
    for elsewhere in ["../Outside.shx", "outside", "", ".shx", "inner", "office.ttf"] {
        assert!(!matches!(fonts.find(elsewhere), Some(Font::Shx(_))), "{elsewhere}");
    }
    // As high as the text, and the built-in font draws what it lacks.
    let line = |text: &str| set_line(&fonts, Some(&found), text, Set::new(12.0, 1.0, 0.0)).strokes;
    let top = |text: &str| line(text).iter().flatten().map(|p| p.y).fold(0.0, f64::max);
    assert!((top("A") - 12.0).abs() < 1e-9);
    assert!(line("AZ").len() > line("A").len());
}

#[test]
fn damaged_shx_fonts_are_no_font_or_draw_without_harm() {
    let whole = craft_shx::compile("*0,4,OURS\n6,2,0,0\n*65,18,uca\n2,14,8,(0,0),1,8,(2,6),8,(2,-6),2,8,(-3,2),1,020,2,8,(3,-2),0\n").unwrap();
    let mut broken: Vec<Vec<u8>> = (0..whole.len()).filter_map(|n| whole.get(..n).map(<[u8]>::to_vec)).collect();
    for i in 0..whole.len() {
        for flip in [0xFF, 0x01, 0x80] {
            let mut b = whole.clone();
            b[i] ^= flip;
            broken.push(b);
        }
    }
    let fonts = Fonts::new(std::sync::Arc::new(craft_font_catalog::Catalog::of_files(Vec::new())));
    for font in broken.iter().filter_map(|b| ShxFont::new(b)).map(Font::Shx) {
        let s = set_line(&fonts, Some(&font), "A°A", Set::new(10.0, 1.0, 0.2));
        assert!(s.width.is_finite() && s.strokes.iter().flatten().all(|p| p.is_finite()));
    }
}

/// Listing the installed fonts reads every font file: opening a project must not wait for it to learn that nobody
/// installed another style of the program's own font.
#[test]
fn the_installed_fonts_are_listed_for_a_carried_family_only_when_a_file_is_named_after_it() {
    use craft_font_catalog::{Catalog, FontEnv, Os};
    let face = super::fonts::OwnFace {
        family: "Barlow Semi Condensed",
        style: "Regular",
        bytes: include_bytes!("../../../../../assets/fonts/barlow-semi-condensed/BarlowSemiCondensed-Regular.ttf"),
    };
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join(".fonts/deeper");
    std::fs::create_dir_all(&folder).unwrap();
    let listed = |name: &str| {
        let env = FontEnv { os: Os::Unix, root: home.path().into(), home: Some(home.path().into()), ..FontEnv::default() };
        let catalog = std::sync::Arc::new(Catalog::new(env).with_font_service(false));
        let fonts = Fonts::new(catalog.clone());
        fonts.carry(&[face]);
        assert!(fonts.find("Barlow Semi Condensed").is_some());
        fonts.find(name);
        catalog.is_ready()
    };
    std::fs::write(folder.join("Another.ttf"), face.bytes).unwrap();
    assert!(!listed("Barlow Semi Condensed Bold"));
    assert!(listed("Another"), "any other font is looked for in the list");
    std::fs::write(folder.join("BarlowSemiCondensed-Bold.ttf"), face.bytes).unwrap();
    assert!(listed("Barlow Semi Condensed Bold"), "an installed style is still found");
}
