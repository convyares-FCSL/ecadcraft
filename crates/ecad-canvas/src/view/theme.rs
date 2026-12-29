// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The page's colours and letter sizes.

use std::cell::Cell;
use std::sync::Arc;

use egui::{Color32, FontFamily, FontId};

/// The colours the page is drawn with, and those of the boxes by the pointer. The program that shows the page gives them
/// from its theme ([`Options::colours`](super::Options)); the page view has none of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    /// Whether the interface round the page is dark.
    pub dark: bool,
    pub sheet: Color32,
    /// The crosshair, the edge of a grip, and what the grid and axes are a faint tint of.
    pub ink: Color32,
    /// What is selected or under the pointer, its grips, and the rectangle that selects what is inside it.
    pub selection: Color32,
    /// A grip that is held.
    pub held: Color32,
    /// The grip under the pointer.
    pub near: Color32,
    /// The mark of the point the cursor takes, its paths, and the rectangle that selects what it touches.
    pub attached: Color32,
    /// The line of a measure, its parts and their lengths.
    pub measure: Color32,
    /// The ground of the boxes and notes by the pointer.
    pub ground: Color32,
    /// Their edge.
    pub edge: Color32,
    /// The ground of a value typed in them.
    pub field: Color32,
    /// The ground of the option chosen in their list.
    pub chosen: Color32,
    pub text: Color32,
    /// What a command asks.
    pub text_2: Color32,
    /// A value nobody has typed, and labels.
    pub text_3: Color32,
    /// The value being typed.
    pub accent: Color32,
    /// The words of a note that says why a click does nothing.
    pub refused: Color32,
}

impl Colours {
    /// Black on white: what is drawn until the program gives its theme's.
    const PLAIN: Colours = {
        let (paper, ink) = (Color32::WHITE, Color32::BLACK);
        Colours {
            dark: false,
            sheet: paper,
            ink,
            selection: ink,
            held: ink,
            near: ink,
            attached: ink,
            measure: ink,
            ground: paper,
            edge: ink,
            field: paper,
            chosen: paper,
            text: ink,
            text_2: ink,
            text_3: ink,
            accent: ink,
            refused: ink,
        }
    };

    /// The colours in use on this thread.
    pub(super) fn get() -> Colours {
        ACTIVE.get()
    }

    /// The sheet's colour moved the fraction `f` towards its ink, so that it is seen on any sheet.
    pub(super) fn tint(&self, f: f32) -> Color32 {
        mix(self.sheet, self.ink, f)
    }
}

impl Default for Colours {
    fn default() -> Self {
        Colours::PLAIN
    }
}

thread_local! {
    static ACTIVE: Cell<Colours> = const { Cell::new(Colours::PLAIN) };
}

/// The colours [`Colours::get`] answers with on this thread.
pub(super) fn set_active(colours: Colours) {
    ACTIVE.set(colours);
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
    fn the_grid_stands_out_on_a_light_and_on_a_dark_sheet() {
        for (sheet, ink) in [(Color32::WHITE, Color32::BLACK), (Color32::BLACK, Color32::WHITE)] {
            let c = Colours { sheet, ink, ..Colours::PLAIN };
            assert_ne!(c.tint(super::super::grid::MAJOR), sheet);
            assert_ne!(c.tint(super::super::grid::MINOR), c.tint(super::super::grid::MAJOR));
        }
    }
}
