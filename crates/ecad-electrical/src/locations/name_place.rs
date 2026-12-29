//! Where the name of a location box goes, in words: its corner, inside or outside the box, horizontal or vertical. The rows
//! of Properties and `setprop {aids}` go by these words; and the name of a box that is still being drawn.

use ecad_model::{BoxLabel, Compass8, Document, Pt, RepresentationId, TextTurn};

use super::designations::{self, Aspect};
use super::{BoxLabelText, UNSAID, name_words, placed_label};
use crate::error::CmdError;
use crate::properties::Row;

/// The keys of the three choices (`setprop {aids}`).
pub const CORNER_KEY: &str = "name_corner";
pub const SIDE_KEY: &str = "name_side";
pub const DIRECTION_KEY: &str = "name_direction";

/// The corners a name can go to, by their words.
pub const CORNERS: [(Compass8, &str); 4] =
    [(Compass8::Nw, "Top left"), (Compass8::Ne, "Top right"), (Compass8::Sw, "Bottom left"), (Compass8::Se, "Bottom right")];
/// The middles of the sides, where a typed command can put it.
const SIDES: [(Compass8, &str); 4] = [(Compass8::N, "Top"), (Compass8::E, "Right"), (Compass8::S, "Bottom"), (Compass8::W, "Left")];
const INSIDE: &str = "Inside";
const OUTSIDE: &str = "Outside";
const HORIZONTAL: &str = "Horizontal";
const VERTICAL: &str = "Vertical";

/// The rows of Properties for a name at `label` (`None`: its default place).
pub(crate) fn rows(label: Option<BoxLabel>) -> [Row; 3] {
    let l = label.unwrap_or_default();
    let corner = CORNERS.iter().chain(&SIDES).find(|(c, _)| *c == l.anchor).map_or("", |(_, w)| *w);
    let row = |key, name, value: &str, choices: &[&str]| Row {
        choices: choices.iter().map(ToString::to_string).collect(),
        ..Row::rw(key, name, value.to_string())
    };
    [
        row(CORNER_KEY, "Name corner", corner, &CORNERS.map(|(_, w)| w)),
        row(SIDE_KEY, "Name side", if l.outside { OUTSIDE } else { INSIDE }, &[INSIDE, OUTSIDE]),
        row(DIRECTION_KEY, "Name direction", if l.rotation.is_upright() { HORIZONTAL } else { VERTICAL }, &[HORIZONTAL, VERTICAL]),
    ]
}

/// Whether `key` is one of the three.
pub(crate) fn is_key(key: &str) -> bool {
    [CORNER_KEY, SIDE_KEY, DIRECTION_KEY].contains(&key)
}

/// `label` with the choice `key` set to `value` (`None` or empty: as the default place has it).
///
/// # Errors
/// A word that is none of its choices.
pub(crate) fn changed(label: Option<BoxLabel>, key: &str, value: Option<&str>) -> Result<Option<BoxLabel>, CmdError> {
    let (mut l, start) = (label.unwrap_or_default(), BoxLabel::default());
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    let is = |word: &str| value.is_some_and(|v| v.eq_ignore_ascii_case(word));
    let either = |first: &str, second: &str| match value {
        None => Ok(false),
        Some(_) if is(first) => Ok(false),
        Some(_) if is(second) => Ok(true),
        Some(v) => Err(CmdError::refused(format!("\"{v}\" is not `{}` or `{}`.", first.to_lowercase(), second.to_lowercase()))),
    };
    match key {
        CORNER_KEY => {
            l.anchor = match value {
                None => start.anchor,
                Some(v) => CORNERS.iter().chain(&SIDES).find(|(_, w)| is(w)).map(|(c, _)| *c).ok_or_else(|| {
                    CmdError::refused(format!("\"{v}\" is not a corner of the box: `top left`, `top right`, `bottom left` or `bottom right`."))
                })?,
            }
        }
        SIDE_KEY => l.outside = either(INSIDE, OUTSIDE)?,
        _ => l.rotation = if either(HORIZONTAL, VERTICAL)? { TextTurn::Quarter } else { TextTurn::Upright },
    }
    Ok(l.stored())
}

/// What a box still being drawn says: the designation chosen for it, which the project may not have yet, and the
/// description typed for a new one.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub aspect: Aspect,
    pub designation: Option<&'a str>,
    pub description: Option<&'a str>,
}

/// The name of a box with corners `vertices` that says `said`, at `label`, as it will be drawn in the project's own look.
pub fn name_before(doc: &Document, said: Said<'_>, vertices: &[Pt], label: BoxLabel) -> BoxLabelText {
    let text = said.designation.map_or_else(
        || UNSAID.to_string(),
        |t| match designations::find(doc, said.aspect, t) {
            Some(e) => name_words(crate::defaults::print::box_shows(doc), e.designation, e.description.as_deref()),
            None => name_words(crate::defaults::print::box_shows(doc), t.trim().to_string(), said.description),
        },
    );
    placed_label(RepresentationId(0), text, vertices, label.stored())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_changes_alone_and_the_default_place_is_stored_as_nothing() {
        let outside = changed(None, SIDE_KEY, Some("outside")).unwrap();
        assert_eq!(outside, Some(BoxLabel { outside: true, ..BoxLabel::default() }));
        let corner = changed(outside, CORNER_KEY, Some("Bottom right")).unwrap();
        assert_eq!(corner, Some(BoxLabel { anchor: Compass8::Se, outside: true, ..BoxLabel::default() }));
        let words = |l| rows(l).map(|r| r.value);
        assert_eq!(words(corner), ["Bottom right", "Outside", "Horizontal"]);
        assert_eq!(words(changed(corner, DIRECTION_KEY, Some("vertical")).unwrap()), ["Bottom right", "Outside", "Vertical"]);
        assert_eq!(changed(changed(corner, CORNER_KEY, None).unwrap(), SIDE_KEY, None).unwrap(), None);
        for key in [CORNER_KEY, SIDE_KEY, DIRECTION_KEY] {
            assert!(is_key(key) && changed(None, key, Some("somewhere")).is_err(), "{key}");
        }
    }
}
