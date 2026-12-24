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
