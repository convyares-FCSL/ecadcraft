//! Contracts of the token table.

use {ecad_model::palette::Color, ecad_widgets::tokens::SLATE};

/// Every stated text colour reaches 4.5:1 on its background, and the spec's quoted ratios hold.
#[test]
fn every_text_colour_meets_4_5_to_1_on_its_background() {
    let pairs = SLATE.text_pairs();
    assert!(pairs.len() >= 30, "the pairs table is complete ({} pairs)", pairs.len());
    let failing: Vec<String> =
        pairs.iter().filter(|(_, t, _, g)| t.contrast(*g) < 4.5).map(|(tn, t, gn, g)| format!("{tn} on {gn}: {:.2}", t.contrast(*g))).collect();
    assert!(failing.is_empty(), "below 4.5:1: {failing:?}");
    // Labels sit on fields, and the primary button's white label on the accent.
    assert!(SLATE.text_3.contrast(SLATE.raised) >= 4.5, "text_3 on raised");
    assert!(ecad_widgets::tokens::WHITE.contrast(SLATE.accent) >= 4.5, "white on accent");
    // Labels are never text on a pressed control: the pairs table leaves them out there.
    assert!(!pairs.iter().any(|(t, _, g, _)| *t == "text_3" && (*g == "hover" || *g == "active")));
}

/// The light shell's text colours reach 4.5:1 on their backgrounds too,
/// and every token is a colour of its own set (none left at Slate Dark's value), except the white
/// ink on the accent, which is the same in both.
#[test]
fn the_light_shell_meets_4_5_to_1_on_its_backgrounds() {
    let light = ecad_widgets::tokens::LIGHT;
    let failing: Vec<String> = light
        .text_pairs()
        .iter()
        .filter(|(_, t, _, g)| t.contrast(*g) < 4.5)
        .map(|(tn, t, gn, g)| format!("{tn} on {gn}: {:.2}", t.contrast(*g)))
        .collect();
    assert!(failing.is_empty(), "below 4.5:1: {failing:?}");
    assert!(light.text.contrast(light.panel) > 12.0, "dark text on a light panel");
    for ((name, d), (_, l)) in SLATE.rows().into_iter().zip(light.rows()) {
        assert!(name == "shell.on_accent" || d != l, "{name} has a light value of its own");
    }
}

/// Colour arithmetic: alpha percentages and the token spelling.
#[test]
fn colours_spell_and_scale() {
    assert_eq!(SLATE.accent_soft.to_token(), "#2F6BE0 at 18 %");
    assert_eq!(SLATE.accent_soft.a, 46);
    assert_eq!(Color::hex(0x123456).at_percent(200).a, 255);
    assert_eq!(ecad_widgets::tokens::shadow::COLOR.to_token(), "#000000 at 45 %");
}

/// The agent status marks' colours (grey `text_3` off, blue `accent_text` available, green `ok`
/// connected, yellow `warning` for a problem) reach 3:1, the non-text contrast, on the top bar's
/// ground (`panel`) and the pill's (`raised`), in both themes.
#[test]
fn the_status_marks_reach_3_to_1_in_both_themes() {
    for (theme, s) in [("dark", SLATE), ("light", ecad_widgets::tokens::LIGHT)] {
        let inks = [("text_3", s.text_3), ("accent_text", s.accent_text), ("ok", s.ok), ("warning", s.warning)];
        for (gn, g) in [("panel", s.panel), ("raised", s.raised)] {
            for (n, ink) in inks {
                let c = ink.contrast(g);
                assert!(c >= 3.0, "{theme}: {n} on {gn} is {c:.2}:1");
            }
        }
    }
}

/// A hue marks a slot's tile, a button and a row, so it reaches 3:1, the non-text contrast, on every ground those have,
/// and no two hues of a theme are one colour.
#[test]
fn every_hue_is_seen_on_every_ground_in_both_themes() {
    use ecad_widgets::tokens::hue;
    for (theme, s) in [("dark", SLATE), ("light", ecad_widgets::tokens::LIGHT)] {
        let of = |h: hue::Hue| if theme == "dark" { h.dark } else { h.light };
        for h in hue::ALL {
            for (n, g) in [("panel", s.panel), ("raised", s.raised), ("hover", s.hover), ("active", s.active)] {
                let c = of(h).contrast(g);
                assert!(c >= 3.0, "{theme}: {} on {n} is {c:.2}:1", h.name);
            }
            assert_eq!(hue::ALL.iter().filter(|o| of(**o) == of(h)).count(), 1, "{theme}: {}", h.name);
        }
    }
}
