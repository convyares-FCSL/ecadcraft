//! Contracts of the token table.

use {ecad_model::palette::Color, ecad_model::palette::sheet, ecad_widgets::tokens::DARK, ecad_widgets::tokens::THEMES};

/// The pairs of `of` that are under `least` to one, in every theme.
fn under(least: f32, of: fn(&ecad_widgets::tokens::Shell) -> Vec<(&'static str, Color, &'static str, Color)>) -> Vec<String> {
    THEMES
        .iter()
        .flat_map(|s| of(s).into_iter().map(move |pair| (s.name, pair)))
        .filter(|(_, (_, c, _, g))| c.contrast(*g) < least)
        .map(|(theme, (n, c, on, g))| format!("{theme}: {n} on {on}: {:.2}", c.contrast(g)))
        .collect()
}

/// Every theme's words reach 4.5:1 on every ground they are used on.
#[test]
fn every_text_colour_meets_4_5_to_1_on_its_background() {
    for s in THEMES {
        let pairs = s.text_pairs();
        assert!(pairs.len() >= 60, "{}: the pairs table is complete ({} pairs)", s.name, pairs.len());
        // Labels are never text on a pressed control: the pairs table leaves them out there.
        assert!(!pairs.iter().any(|(t, _, g, _)| *t == "text_3" && *g == "active"), "{}", s.name);
    }
    let failing = under(4.5, |s| s.text_pairs());
    assert!(failing.is_empty(), "below 4.5:1: {failing:#?}");
}

/// Every theme's lines that say something (a field's edge, a ticked box, the bar on a picked row) reach 3:1.
#[test]
fn every_line_that_says_something_meets_3_to_1() {
    let failing = under(3.0, |s| s.line_pairs());
    assert!(failing.is_empty(), "below 3:1: {failing:#?}");
}

/// The page's inks reach 3:1 on the page of every theme, so a mark on it is seen: the grid alone is faint on purpose.
#[test]
fn every_mark_on_the_page_is_seen_on_it() {
    for s in THEMES {
        for meaning in sheet::Meaning::ALL {
            if matches!(meaning, sheet::Meaning::Sheet | sheet::Meaning::Grid) {
                continue;
            }
            let c = s.page.color(meaning).contrast(s.page.sheet);
            assert!(c >= 3.0, "{}: {} is {c:.2}:1", s.name, meaning.name());
        }
    }
}

/// What each theme is, is stated and holds: a word and a name of its own, light words on a dark theme and dark ones on a
/// light, one of each to begin with, and a white page or a dark one.
#[test]
fn every_theme_states_what_it_is() {
    for s in THEMES {
        assert_eq!(THEMES.iter().filter(|o| o.word == s.word || o.name == s.name).count(), 1, "{}", s.name);
        assert_eq!(s.text.contrast(Color::hex(0)) > s.bg.contrast(Color::hex(0)), s.dark, "{}", s.name);
        assert_eq!(ecad_widgets::Theme::named(s.word).map(|t| t.shell().name), Some(s.name));
    }
    let pages: Vec<(&str, &str)> = THEMES.iter().map(|s| (s.name, s.page.word)).collect();
    assert_eq!(pages, [("Light", "white"), ("Dark", "white"), ("Full dark", "dark")]);
    assert!(!ecad_widgets::Theme::LIGHT.shell().dark && ecad_widgets::Theme::DARK.shell().dark);
    assert_eq!(ecad_widgets::Theme::named("FULL-DARK").map(ecad_widgets::Theme::word), Some("full-dark"));
    assert_eq!(ecad_widgets::Theme::named("no such theme"), None);
}

/// Colour arithmetic: alpha percentages and the token spelling.
#[test]
fn colours_spell_and_scale() {
    assert_eq!(DARK.accent_soft.to_token(), "#3570E4 at 22 %");
    assert_eq!(DARK.accent_soft.a, 56);
    assert_eq!(Color::hex(0x123456).at_percent(200).a, 255);
    assert_eq!(ecad_widgets::tokens::shadow::SCRIM.to_token(), "#000000 at 45 %");
}

/// The agent status marks' colours (grey `text_3` off, blue `accent_text` available, green `ok`
/// connected, yellow `warning` for a problem) reach 3:1, the non-text contrast, on the top bar's
/// ground (`panel`) and the pill's (`raised`), in every theme.
#[test]
fn the_status_marks_reach_3_to_1_in_every_theme() {
    for s in THEMES {
        let theme = s.name;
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
fn every_hue_is_seen_on_every_ground_in_every_theme() {
    use ecad_widgets::tokens::hue;
    for s in THEMES {
        let theme = s.name;
        let of = |h: hue::Hue| if s.dark { h.dark } else { h.light };
        for h in hue::ALL {
            for (n, g) in [("panel", s.panel), ("raised", s.raised), ("hover", s.hover), ("active", s.active)] {
                let c = of(h).contrast(g);
                assert!(c >= 3.0, "{theme}: {} on {n} is {c:.2}:1", h.name);
            }
            assert_eq!(hue::ALL.iter().filter(|o| of(**o) == of(h)).count(), 1, "{theme}: {}", h.name);
        }
    }
}
