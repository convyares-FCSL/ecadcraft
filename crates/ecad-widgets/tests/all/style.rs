//! The egui style from the tokens: egui's two themes alike, in the theme in use.

use ecad_widgets::color;
use egui::Theme;

#[test]
fn both_egui_themes_get_the_theme_in_use() {
    let ctx = egui::Context::default();
    for t in ecad_widgets::Theme::all() {
        ecad_widgets::set_theme(t);
        ecad_widgets::style::apply(&ctx);
        let s = t.shell();
        for theme in [Theme::Dark, Theme::Light] {
            let v = ctx.style_of(theme).visuals.clone();
            assert_eq!(v.dark_mode, s.dark, "{t:?}");
            assert_eq!(v.panel_fill, color(s.panel), "{t:?} {theme:?}");
            assert_eq!(v.widgets.inactive.bg_fill, color(s.raised));
            assert_eq!(v.widgets.hovered.bg_fill, color(s.hover));
            assert_eq!(v.selection.bg_fill, color(s.accent_soft));
            assert_eq!(v.text_edit_bg_color, Some(color(s.raised)));
            assert_eq!(v.weak_text_color, Some(color(s.text_3)), "faint words are still read");
            assert_eq!(v.window_shadow.offset, [0, 8]);
            assert_eq!(v.window_shadow.blur, 24);
            assert_eq!(v.window_shadow.color, color(s.shadow));
            assert_eq!(v.text_cursor.stroke.width, ecad_widgets::tokens::line::FOCUS_RING_PX);
        }
        assert!(ctx.style_of(Theme::Dark).visuals == ctx.style_of(Theme::Light).visuals, "one appearance");
    }
    ecad_widgets::set_theme(ecad_widgets::Theme::DARK);
}
