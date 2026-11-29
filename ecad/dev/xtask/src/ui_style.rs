//! ECAD's UI sources (App and Programs) take their look from the `ecad-widgets` tokens and their value
//! controls from `ecad_widgets::control`: no local styling, and no raw egui value control.

use super::*;

/// Styling written in place, which ECAD UI code may no longer use: colours, sizes and fonts come from the tokens of `ecad-widgets`.
/// `Tokens::get` reads CADCraft's theme colours directly; the `from_rgba` entries cover every RGBA
/// colour constructor (`Color32::from_rgba_unmultiplied`, `Rgba::from_rgba_premultiplied`, …), not an
/// image's pixels. A plain ban: no file may style locally.
pub(crate) const LOCAL_STYLE: &[&str] = &[
    "Color32::from_rgb",
    "Color32::from_gray",
    "Color32::from_rgba",
    "Rgba::from_rgba",
    "FontId::new",
    "FontId::proportional",
    "FontId::monospace",
    "CornerRadius",
    "Rounding::",
    "Tokens::get",
    // egui's named colours are local styling too.
    "Color32::WHITE",
    "Color32::GRAY",
    "Color32::RED",
    "Color32::YELLOW",
];

/// Raw egui value controls (`docs/developer/ui-components.md`), banned in every ECAD UI file: panels and
/// dialogs use `ecad_widgets::control` and `ecad_widgets::prim` (text entry, number with unit, selector,
/// toggle, value box, search field, in-place field, code view) instead. It prevents a panel drawing its own
/// input, which would look unlike the others and break the rule that anything the person can change looks
/// editable and a read value never looks like an input. A missing control is added to `ecad-widgets`.
pub(crate) const RAW_CONTROL: &[&str] = &["TextEdit::", "ComboBox::"];

/// The places in one ECAD UI source file (`rel`, `/` separated) that style locally
/// ([`LOCAL_STYLE`]), as `rel:line: text`; comment lines and `//` comments are skipped.
pub(crate) fn local_style_places(rel: &str, text: &str) -> Vec<String> {
    places_matching(rel, text, LOCAL_STYLE)
}

/// The places in one ECAD UI source file that use a raw egui value control ([`RAW_CONTROL`]),
/// as `rel:line: text`; comment lines and `//` comments are skipped.
pub(crate) fn raw_control_places(rel: &str, text: &str) -> Vec<String> {
    places_matching(rel, text, RAW_CONTROL)
}
