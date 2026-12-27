//! ECAD's UI sources (App and Programs) take their look from the `ecad-widgets` tokens and their value
//! controls from `ecad_widgets::control`: no local styling, and no raw egui value control. The UI kit and the canvas
//! write no colour in either, outside their tables ([`COLOUR_TABLES`]).

use super::*;

/// Styling written in place, which ECAD UI code may no longer use: colours, sizes and fonts come from the tokens of `ecad-widgets`.
/// `Colours::get` reads the page view's colours directly; the `from_rgba` entries cover every RGBA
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
    "Colours::get",
    // egui's named colours are local styling too.
    "Color32::WHITE",
    "Color32::GRAY",
    "Color32::RED",
    "Color32::YELLOW",
];

/// Where the colours are written: the UI kit's tokens, and in the canvas the colours it starts with and a drawing's own
/// (the numbered colours). Everything else in those two crates takes a colour from there or from who calls it.
pub(crate) const COLOUR_TABLES: &[&str] =
    &["crates/ecad-widgets/src/tokens/", "crates/ecad-canvas/src/view/theme.rs", "crates/ecad-canvas/src/own/doc/color.rs"];

/// Calls that make a colour of numbers: written in when one of the numbers is. Colours made of what another holds pass.
const COLOUR_CALLS: &[&str] = &[
    "Color32::from_rgb(",
    "Color32::from_gray(",
    "Color32::from_rgba_premultiplied(",
    "Color32::from_rgba_unmultiplied(",
    "Color32::from_rgba_unmultiplied_const(",
    "Color32::from_rgb_additive(",
    "Rgba::from_rgb(",
    "Rgba::from_gray(",
    "Rgba::from_rgba_premultiplied(",
    "Rgba::from_rgba_unmultiplied(",
    "Hsva::new(",
    "Color::hex(",
    "Rgb(",
];

/// Black, white and their shades by name: written in however strong they are.
const SHADE_CALLS: &[&str] =
    &["from_black_alpha(", "from_white_alpha(", "from_additive_luminance(", "from_luminance_alpha(", "Color32::from_hex", "hex_color!"];

/// Calls that fade a colour. How strong is a step of `ecad_widgets::tokens::fade`, or a named `const` of one drawing.
const FADE_CALLS: &[&str] = &["gamma_multiply(", "linear_multiply(", "multiply_opacity(", "set_opacity(", "at_percent("];

/// The places in one source file of the UI (`rel`, `/` separated) that write a colour in or fade one by a plain number, as
/// `rel:line: text`. Comments, tests in the crate and [`COLOUR_TABLES`] are skipped.
pub(crate) fn written_colour_places(rel: &str, text: &str) -> Vec<String> {
    if COLOUR_TABLES.iter().any(|t| rel.starts_with(t)) || rel.ends_with("/tests.rs") {
        return Vec::new();
    }
    let code = strip_line_comments(types_guards::product_part(text));
    let mut lines: BTreeSet<usize> =
        code.lines().enumerate().filter(|(_, l)| names_a_colour(l) || SHADE_CALLS.iter().any(|c| l.contains(c))).map(|(i, _)| i).collect();
    lines.extend(calls_with(&code, COLOUR_CALLS, is_number));
    lines.extend(calls_with(&code, FADE_CALLS, is_size_number));
    lines.into_iter().map(|i| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim())).collect()
}

/// Whether `line` uses one of egui's named colours. No colour at all and "the colour given when it is painted" are not
/// colours.
fn names_a_colour(line: &str) -> bool {
    line.split("Color32::").skip(1).any(|rest| {
        let name = rest.split(|c: char| !c.is_ascii_uppercase() && c != '_').next().unwrap_or_default();
        name.len() > 1 && !matches!(name, "TRANSPARENT" | "PLACEHOLDER")
    })
}

/// Raw egui value controls (`docs/developer/ui-components.md`), banned in every ECAD UI file: panels and
/// dialogs use `ecad_widgets::control` and `ecad_widgets::prim` (text entry, number with unit, selector,
/// toggle, value box, search field, in-place field, code view) instead. It prevents a panel drawing its own
/// input, which would look unlike the others and break the rule that anything the person can change looks
/// editable and a read value never looks like an input. A missing control is added to `ecad-widgets`.
pub(crate) const RAW_CONTROL: &[&str] = &["TextEdit::", "ComboBox::", "Checkbox::without_text", "egui::Checkbox", ".checkbox("];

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

/// Calls that size or space ECAD UI, banned with a plain number as an argument (`add_space(4.0)`,
/// `Stroke::new(1.0, ..)`, `vec2(12.0, ..)`). It prevents sizes drifting apart panel by panel: a size with a role
/// shared across the app (a gap, a row, a control, a line weight) is an `ecad-widgets` token (`space`, `size`,
/// `line`), and a size of one drawing (a glyph's points, a card's height) is a named `const` in its file, which the
/// guard does not read. Zero is not a size and is allowed. A plain ban: no file is exempt.
pub(crate) const LITERAL_SIZE: &[&str] = &["Stroke::new(", "add_space(", "vec2(", "Vec2::new(", "Vec2::splat("];

/// The places in one ECAD UI source file that give a [`LITERAL_SIZE`] call a plain non-zero number, as
/// `rel:line: text`. Comments, `const` items and the trailing `#[cfg(test)]` module are skipped.
pub(crate) fn literal_size_places(rel: &str, text: &str) -> Vec<String> {
    let code = without_consts(&strip_line_comments(types_guards::product_part(text)));
    let lines = calls_with(&code, LITERAL_SIZE, is_size_number);
    lines.into_iter().map(|i| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim())).collect()
}

/// The lines of `code` with a call of `calls` that has an argument `hit` answers yes to.
fn calls_with(code: &str, calls: &[&str], hit: fn(&str) -> bool) -> BTreeSet<usize> {
    let mut lines = BTreeSet::new();
    for pattern in calls {
        let mut from = 0;
        while let Some(found) = code.get(from..).and_then(|rest| rest.find(pattern)) {
            let start = from + found;
            from = start + pattern.len();
            // `vec2(` alone, not the end of a longer name such as `my_vec2(`.
            if code[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            if call_args(&code[from..]).iter().any(|a| hit(a)) {
                lines.insert(code[..start].matches('\n').count());
            }
        }
    }
    lines
}

/// `code` with every `const` item blanked to empty lines, so line numbers stay.
fn without_consts(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut in_const = false;
    for line in code.lines() {
        let t = line.trim_start();
        let t = t.strip_prefix("pub(crate) ").or_else(|| t.strip_prefix("pub ")).unwrap_or(t);
        if !in_const && t.starts_with("const ") {
            in_const = true;
        }
        if !in_const {
            out.push_str(line);
        }
        if in_const && line.trim_end().ends_with(';') {
            in_const = false;
        }
        out.push('\n');
    }
    out
}

/// The top-level arguments of a call whose text starts just after its `(`.
fn call_args(rest: &str) -> Vec<&str> {
    let (mut depth, mut start, mut args) = (0usize, 0, Vec::new());
    for (i, c) in rest.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                args.push(rest[start..i].trim());
                return args;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(rest[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args
}

/// Whether an argument is a plain non-zero number (`4.0`, `-1.5`, `12.0_f32`).
fn is_size_number(arg: &str) -> bool {
    let digits = arg.trim_start_matches('-').trim_end_matches("f32").trim_end_matches("f64").trim_end_matches('_').replace('_', "");
    digits.starts_with(|c: char| c.is_ascii_digit()) && digits.parse::<f64>().is_ok_and(|n| n != 0.0)
}

/// Whether an argument is a plain number, nought and `0x2f` included.
fn is_number(arg: &str) -> bool {
    arg.starts_with(|c: char| c.is_ascii_digit())
}
