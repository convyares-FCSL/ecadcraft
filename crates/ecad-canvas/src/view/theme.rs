// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The page's colours and letter sizes.

use std::cell::Cell;
use std::sync::Arc;

use egui::{Color32, FontFamily, FontId, Theme};
use serde::{Deserialize, Serialize};

/// The interface theme a person chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    /// Follow the computer's light or dark appearance.
    System,
    Light,
    #[default]
    Dark,
}

impl ThemePref {
    /// The theme to show, given what the computer reports (dark when it reports nothing).
    pub fn resolve(self, system: Option<Theme>) -> Theme {
        match self {
            ThemePref::System => system.unwrap_or(Theme::Dark),
            ThemePref::Light => Theme::Light,
            ThemePref::Dark => Theme::Dark,
        }
    }
}

/// The colours a person chose for the drawing area; `None` keeps the theme's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Canvas {
    pub(super) background: Option<Color32>,
    /// The colour selected objects are highlighted in.
    pub(super) selection: Option<Color32>,
}

thread_local! {
    static ACTIVE: Cell<Theme> = const { Cell::new(Theme::Dark) };
    static CANVAS: Cell<Canvas> = const { Cell::new(Canvas { background: None, selection: None }) };
}

/// The theme and drawing area colours [`Tokens::get`] answers with on this thread.
pub(super) fn set_active(theme: Theme, canvas: Canvas) {
    ACTIVE.set(theme);
    CANVAS.set(canvas);
}

/// The colours the page is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tokens {
    pub(super) canvas: Color32,
    pub(super) grid_minor: Color32,
    pub(super) grid_major: Color32,
    pub(super) axis_x: Color32,
    pub(super) axis_y: Color32,
    pub(super) crosshair: Color32,
    pub(super) selection: Color32,
    pub(super) hover: Color32,
    pub(super) grip: Color32,
    pub(super) grip_hot: Color32,
    /// The grip under the pointer.
    pub(super) grip_warm: Color32,
    pub(super) grip_outline: Color32,
    pub(super) snap: Color32,
    pub(super) window_stroke: Color32,
    pub(super) crossing_stroke: Color32,
    /// The notes beside the cursor.
    pub(super) tip: Color32,
    pub(super) tip_text: Color32,
    /// The words of a note that says why a click does nothing.
    pub(super) refused: Color32,
    pub(super) field: Color32,
    pub(super) text: Color32,
    pub(super) text_dim: Color32,
    pub(super) text_faint: Color32,
    pub(super) accent: Color32,
    pub(super) prompt: Color32,
    pub(super) prompt_border: Color32,
    pub(super) prompt_row: Color32,
}

impl Tokens {
    const DARK: Tokens = Tokens {
        canvas: Color32::from_rgb(0x22, 0x28, 0x2f),
        grid_minor: Color32::from_rgb(0x29, 0x30, 0x3a),
        grid_major: Color32::from_rgb(0x31, 0x39, 0x45),
        axis_x: Color32::from_rgb(0x56, 0x28, 0x29),
        axis_y: Color32::from_rgb(0x28, 0x4a, 0x2e),
        crosshair: Color32::from_rgb(0xe8, 0xe8, 0xe8),
        selection: Color32::from_rgb(0x4a, 0x8f, 0xff),
        hover: Color32::from_rgb(0x9c, 0xc6, 0xff),
        grip: Color32::from_rgb(0x2f, 0x6b, 0xff),
        grip_hot: Color32::from_rgb(0xff, 0x3b, 0x3b),
        grip_warm: Color32::from_rgb(0xff, 0x7f, 0x9f),
        grip_outline: Color32::from_rgb(0x10, 0x30, 0x80),
        snap: Color32::from_rgb(0x2f, 0xd0, 0x62),
        window_stroke: Color32::from_rgb(0x6f, 0xa8, 0xff),
        crossing_stroke: Color32::from_rgb(0x7f, 0xe0, 0x7f),
        tip: Color32::from_rgb(0xf4, 0xf4, 0xf4),
        tip_text: Color32::from_rgb(0x20, 0x20, 0x20),
        refused: Color32::from_rgb(0xb4, 0x1f, 0x1f),
        field: Color32::from_rgb(0x31, 0x38, 0x44),
        text: Color32::from_rgb(0xd7, 0xdb, 0xe0),
        text_dim: Color32::from_rgb(0xa3, 0xaa, 0xb4),
        text_faint: Color32::from_rgb(0x87, 0x8d, 0x96),
        accent: Color32::from_rgb(0x3d, 0x8b, 0xfd),
        prompt: Color32::from_rgba_premultiplied(0x34, 0x3c, 0x4a, 0xf0),
        prompt_border: Color32::from_rgb(0x55, 0x5f, 0x70),
        prompt_row: Color32::from_rgb(0x2f, 0x5e, 0xa8),
    };

    /// The drawing area's own colours are the dark theme's: only a person's choice of background changes them.
    const LIGHT: Tokens = Tokens {
        field: Color32::from_rgb(0xd5, 0xd9, 0xdf),
        text: Color32::from_rgb(0x1d, 0x23, 0x2b),
        text_dim: Color32::from_rgb(0x47, 0x50, 0x5c),
        text_faint: Color32::from_rgb(0x62, 0x6a, 0x76),
        accent: Color32::from_rgb(0x2f, 0x7c, 0xf6),
        prompt: Color32::from_rgba_unmultiplied_const(0xf9, 0xfa, 0xfb, 0xf0),
        prompt_border: Color32::from_rgb(0xa9, 0xb0, 0xba),
        prompt_row: Color32::from_rgb(0xcf, 0xe0, 0xfa),
        ..Tokens::DARK
    };

    /// The colours in use on this thread.
    pub(super) fn get() -> Tokens {
        let tokens = match ACTIVE.get() {
            Theme::Dark => Tokens::DARK,
            Theme::Light => Tokens::LIGHT,
        };
        let canvas = CANVAS.get();
        let tokens = canvas.background.map_or(tokens, |b| tokens.on_background(b));
        Tokens { selection: canvas.selection.unwrap_or(tokens.selection), ..tokens }
    }

    /// These colours on a drawing area of colour `bg`: the grid, axes and crosshair stay visible on it.
    fn on_background(self, bg: Color32) -> Tokens {
        let light = luminance(bg) > 0.5;
        let ink = if light { Color32::BLACK } else { Color32::WHITE };
        Tokens {
            canvas: bg,
            grid_minor: mix(bg, ink, 0.05),
            grid_major: mix(bg, ink, 0.11),
            axis_x: mix(bg, Color32::from_rgb(0xd0, 0x30, 0x30), 0.3),
            axis_y: mix(bg, Color32::from_rgb(0x30, 0xb0, 0x40), 0.3),
            crosshair: if light { Color32::from_rgb(0x20, 0x20, 0x20) } else { Tokens::DARK.crosshair },
            ..self
        }
    }
}

/// The fonts of the interface: egui's own, and before them the computer's interface font.
#[must_use]
pub fn font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    // Letters of even width have signs the others lack (⇧, ⌄).
    let even: Vec<String> = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    if let Some(names) = fonts.families.get_mut(&FontFamily::Proportional) {
        let more: Vec<String> = even.into_iter().filter(|name| !names.contains(name)).collect();
        names.extend(more);
    }
    let Some(bytes) = SYSTEM_FONTS.iter().find_map(|path| read_font(path)) else { return fonts };
    fonts.font_data.insert(SYSTEM_FONT.into(), Arc::new(egui::FontData::from_owned(bytes)));
    for (family, names) in &mut fonts.families {
        // In the monospace family it only fills in what the first one lacks.
        let at = usize::from(*family == FontFamily::Monospace).min(names.len());
        names.insert(at, SYSTEM_FONT.into());
    }
    fonts
}

const SYSTEM_FONT: &str = "system-ui";

/// Where computers keep their interface font.
const SYSTEM_FONTS: [&str; 9] = [
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
    "/Library/Fonts/Arial.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
];

/// A font file, unless it is larger than an interface font can be.
fn read_font(path: &str) -> Option<Vec<u8>> {
    const MOST: u64 = 32 * 1024 * 1024;
    let size = std::fs::metadata(path).ok()?.len();
    if size == 0 || size > MOST {
        return None;
    }
    std::fs::read(path).ok()
}

/// Gives the interface `fonts`. Letters none of them has come from the computer's other fonts when they are first shown.
pub fn load_fonts(ctx: &egui::Context, fonts: egui::FontDefinitions) {
    craft_ui::fonts::load(ctx, fonts);
    craft_ui::fonts::OnDemandFonts::new(Arc::new(craft_ui::fonts::SystemCandidates), None).install(ctx);
}

/// The tint that draws a picture as it is, `alpha` strong.
pub(super) fn untinted(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

/// How light `c` looks (0 black, 1 white).
fn luminance(c: Color32) -> f32 {
    (0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b())) / 255.0
}

/// `a` moved the fraction `f` towards `b`.
fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub(super) fn small() -> FontId {
    FontId::new(11.5, FontFamily::Proportional)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crosshair_and_grid_stand_out_on_any_background() {
        for bg in [Color32::WHITE, Color32::BLACK, Color32::from_rgb(0xf5, 0xf0, 0xe0), Color32::from_rgb(0x10, 0x20, 0x40)] {
            let t = Tokens::DARK.on_background(bg);
            assert!((luminance(t.crosshair) - luminance(bg)).abs() > 0.4, "{bg:?}");
            assert_ne!(t.grid_major, bg);
            assert_ne!(t.grid_minor, t.grid_major);
        }
    }
}
