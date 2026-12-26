//! What a measuring tool reads, in words: beside the pointer, and wherever the window around the page shows it.

use super::CadApp;
use super::i18n;
use crate::own::session::Measured;

/// What the running tool measures at the cursor, in the language shown; `None` while nothing is measured.
pub fn words(app: &CadApp) -> Option<String> {
    let (measured, unit) = app.session.measured(app.canvas.cursor.unwrap_or(app.session.cursor))?;
    let n = |v: f64| number(v, unit);
    Some(match measured {
        Measured::Distance { length, horizontal, vertical } => i18n::fill(
            "Distance {length} {unit}, horizontal {horizontal}, vertical {vertical}",
            &[("length", &n(length)), ("unit", unit), ("horizontal", &n(horizontal)), ("vertical", &n(vertical))],
        ),
        Measured::Path { length } => i18n::fill("Total length {length} {unit}", &[("length", &n(length)), ("unit", unit)]),
        Measured::Area { area, perimeter } => {
            i18n::fill("Area {area} {unit}\u{b2}, perimeter {perimeter} {unit}", &[("area", &n(area)), ("unit", unit), ("perimeter", &n(perimeter))])
        }
        Measured::TotalArea { area } => i18n::fill("Total area {area} {unit}\u{b2}", &[("area", &n(area)), ("unit", unit)]),
    })
}

/// To a hundredth of a millimetre or a thousandth of an inch, without the zeros at the end.
fn number(v: f64, unit: &str) -> String {
    let s = if unit == "in" { format!("{v:.3}") } else { format!("{v:.2}") };
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_has_no_zeros_at_its_end() {
        let of = |v, unit| number(v, unit);
        assert_eq!([of(100.0, "mm"), of(12.5, "mm"), of(0.0, "mm"), of(1.23456, "mm"), of(1.2346, "in")], ["100", "12.5", "0", "1.23", "1.235"]);
    }
}
