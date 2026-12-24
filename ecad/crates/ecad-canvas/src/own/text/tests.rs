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
