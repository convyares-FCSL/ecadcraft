// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The value boxes at the cursor while a command asks for a point.
//!
//! What is typed is one text, and the boxes show it:
//! - `40` is typed into the first box: X, or the distance for a point that has one before it. A rectangle's other corner
//!   is always X and Y ([`crate::own::session::Prompt::corner`]).
//! - `40,` locks X at 40 and goes on to Y; `40<` locks the distance and goes on to the angle. A locked value holds the
//!   cursor.
//! - Tab types that comma or `<`, so `40` Tab `90` reads `40<90`. After the second value Tab locks that one too, with the
//!   cursor on the point, and goes back to the first box; from there it goes on to the second again. In the first box
//!   typing and Backspace change only the first value ([`type_in_first`], [`backspace_in_first`]).
//! - Enter sends the entry with `@` before it when it is measured from the last point. An empty box takes the cursor's
//!   value.
//! - A number alone goes that far towards the cursor. `@` and `#` entries, options and command names are sent as typed.
//! - Lengths are the real ones of what is drawn: on a drawing at 1:10 they are ten times what they are on the paper.
//! - Arrow Down lists the prompt's options at the cursor ([`OptionsMenu`]).

use crate::own::geom::Vec2;
use crate::own::session::{TypedFrom, parse_angle, parse_distance, to_degrees};

/// How the boxes read the point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Format {
    /// X and Y.
    #[default]
    Cartesian,
    /// Distance and angle.
    Polar,
}

impl Format {
    /// The character that ends the first value.
    pub(super) fn separator(self) -> char {
        match self {
            Format::Cartesian => ',',
            Format::Polar => '<',
        }
    }
}

/// The prompt the boxes are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    /// The point before this one, if there is one: values are measured from it.
    pub base: Option<Vec2>,
    /// X and Y are asked for, also when there is a point before this one.
    pub cartesian: bool,
    /// Where X and Y are counted from with no point before this one, and how long the thing drawn is for each unit of the
    /// drawing.
    pub from: TypedFrom,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { base: None, cartesian: false, from: TypedFrom { zero: Vec2::ZERO, scale: 1.0 } }
    }
}

impl Frame {
    /// The format the boxes show before a separator is typed.
    pub(super) fn default_format(&self) -> Format {
        if self.relative() && !self.cartesian { Format::Polar } else { Format::Cartesian }
    }
    /// Where the values are measured from.
    pub(super) fn origin(&self) -> Vec2 {
        self.base.unwrap_or(self.from.zero)
    }
    /// Whether values are measured from the last point.
    pub(super) fn relative(&self) -> bool {
        self.base.is_some()
    }

    /// X and Y, or distance and angle, of `cursor`.
    pub(super) fn live(&self, format: Format, cursor: Vec2) -> (f64, f64) {
        let d = (cursor - self.origin()) * self.from.scale;
        match format {
            Format::Cartesian => (d.x, d.y),
            Format::Polar => (d.len(), d.y.atan2(d.x)),
        }
    }
}

/// What is typed, as the boxes read it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry<'a> {
    pub format: Format,
    /// Text in the first box (X or distance).
    pub first: &'a str,
    /// A separator was typed: the first box is done and the second box is active.
    pub split: bool,
    /// Text in the second box (Y or angle).
    pub second: &'a str,
}

impl Entry<'_> {
    /// The locked first value, once a separator follows it.
    pub(super) fn first_locked(&self) -> Option<f64> {
        if self.split { parse_distance(self.first) } else { None }
    }
    /// The value typed in the second box (radians for an angle).
    pub(super) fn second_value(&self) -> Option<f64> {
        let t = self.second.trim();
        if t.is_empty() {
            return None;
        }
        match self.format {
            Format::Cartesian => parse_distance(t),
            Format::Polar => parse_angle(t),
        }
    }
}

/// Reads `text` as values for the boxes; `None` when it is something else (an `@` or `#` entry, an option, a command name,
/// three numbers).
pub(super) fn parse<'a>(text: &'a str, frame: &Frame) -> Option<Entry<'a>> {
    let t = text.trim();
    if t.starts_with('@') || t.starts_with('#') {
        return None;
    }
    let entry = if let Some((a, b)) = t.split_once(',') {
        Entry { format: Format::Cartesian, first: a.trim(), split: true, second: b.trim() }
    } else if let Some((a, b)) = t.split_once('<') {
        Entry { format: Format::Polar, first: a.trim(), split: true, second: b.trim() }
    } else {
        Entry { format: frame.default_format(), first: t, split: false, second: "" }
    };
    let number_or_empty = |s: &str| s.is_empty() || parse_distance(s).is_some();
    if !number_or_empty(entry.first) || entry.second.contains([',', '<']) {
        return None;
    }
    if !entry.second.is_empty() && entry.second_value().is_none() {
        return None;
    }
    Some(entry)
}

/// What Tab types: the separator for the format on show, when the first box is still active.
pub(super) fn tab_separator(text: &str, frame: &Frame) -> Option<char> {
    parse(text, frame).filter(|e| !e.split).map(|e| e.format.separator())
}

/// Whether `text` has a separator typed (both boxes are on show).
pub(super) fn is_split(text: &str, frame: &Frame) -> bool {
    parse(text, frame).is_some_and(|e| e.split)
}

/// The text of a split entry around its separator: (first value, separator, second value), or
/// `None` when no separator is typed.
fn split_raw(text: &str) -> Option<(&str, char, &str)> {
    let at = text.find([',', '<'])?;
    let sep = text.get(at..)?.chars().next()?;
    Some((text.get(..at)?, sep, text.get(at + sep.len_utf8()..)?))
}

/// The result of typing in the first box once Tab has moved back to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FirstEdit {
    /// The new text.
    pub text: String,
    /// A separator was typed: the first value is done and the second box is active again.
    pub done: bool,
}

/// Type `typed` in the first box of the split entry `text`: the characters go before the
/// separator and the second value is kept. A separator (`,` or `<`) ends the first value again,
/// picks the format, and anything typed after it goes to the second box. `None` when `text` has no
/// separator (the first box is the end of the text, so plain typing already edits it). A separator
/// that switches the format is refused when the second value does not read in the new format
/// (`40<90d` to `,`: `90d` is an angle, not a distance): the entry and the first box stay as they were.
pub(super) fn type_in_first(text: &str, typed: &str, frame: &Frame) -> Option<FirstEdit> {
    let (first, sep0, second) = split_raw(text)?;
    let mut sep = sep0;
    let mut first = first.to_owned();
    let mut second = second.to_owned();
    let mut done = false;
    for c in typed.chars() {
        match c {
            ',' | '<' if !done => {
                sep = c;
                done = true;
            }
            _ if done => second.push(c),
            _ => first.push(c),
        }
    }
    let edited = format!("{first}{sep}{second}");
    if sep != sep0 && parse(&edited, frame).is_none() {
        return Some(FirstEdit { text: text.to_owned(), done: false });
    }
    Some(FirstEdit { text: edited, done })
}

/// Backspace in the first box of the split entry `text`: erase the first value's last character
/// and keep the separator and the second value (an empty first box stays empty). `None` when
/// `text` has no separator.
pub(super) fn backspace_in_first(text: &str) -> Option<String> {
    let (first, sep, second) = split_raw(text)?;
    let mut first = first.trim_end().to_owned();
    first.pop();
    Some(format!("{first}{sep}{second}"))
}

/// Whether Tab locks the second value too: both values are typed.
pub(super) fn can_lock_second(text: &str, frame: &Frame) -> bool {
    parse(text, frame).is_some_and(|e| e.split && e.first_locked().is_some() && e.second_value().is_some())
}

/// Whether the entry holds the cursor: a first value is locked, or Tab locked the second value
/// (`second_locked`) and it is still typed while the first box is empty (`<90` after the first
/// value was erased).
pub(super) fn holds_cursor(entry: &Entry<'_>, second_locked: bool) -> bool {
    entry.first_locked().is_some() || (second_locked && entry.second_value().is_some())
}

/// Hold the cursor to the locked values: the first one once a separator follows it, and both
/// when Tab has locked the second one too (`second_locked`), which pins the cursor to the point.
/// With the first box empty, a locked second value alone holds the cursor: Y stays at the typed
/// value, or the cursor's distance is laid along the typed angle.
pub(super) fn constrain(entry: &Entry<'_>, frame: &Frame, p: Vec2, second_locked: bool) -> Vec2 {
    let o = frame.origin();
    let Some(v) = entry.first_locked() else {
        let held = match (second_locked, entry.second_value()) {
            (true, Some(w)) => match entry.format {
                Format::Cartesian => Vec2::new(p.x, o.y + w / frame.from.scale),
                Format::Polar => o + Vec2::from_angle(w) * (p - o).len(),
            },
            _ => return p,
        };
        return if held.is_finite() { held } else { p };
    };
    let v = v / frame.from.scale;
    if second_locked && let Some(w) = entry.second_value() {
        let q = match entry.format {
            Format::Cartesian => o + Vec2::new(v, w / frame.from.scale),
            Format::Polar => o + Vec2::from_angle(w) * v,
        };
        if q.is_finite() {
            return q;
        }
    }
    match entry.format {
        Format::Cartesian => Vec2::new(o.x + v, p.y),
        Format::Polar => {
            let d = p - o;
            let l = d.len();
            let dir = if l > 1e-12 { d * (1.0 / l) } else { Vec2::X };
            o + dir * v
        }
    }
}

/// The text to send for a finished entry; `None`: send it as typed (a number alone). Empty boxes take the cursor's
/// value. An entry measured from the last point (`last`, which `@` means) is sent with `@`. Any other is sent as the finished
/// point, so what was shown is what is placed.
pub(super) fn complete(entry: &Entry<'_>, frame: &Frame, cursor: Vec2, last: Vec2) -> Option<String> {
    if !entry.split {
        return None;
    }
    let (live_first, live_second) = frame.live(entry.format, constrain(entry, frame, cursor, false));
    let first = entry.first_locked().unwrap_or(live_first);
    let second = entry.second_value().unwrap_or(live_second);
    if frame.relative() && frame.base == Some(last) {
        return Some(match entry.format {
            Format::Cartesian => format!("@{first},{second}"),
            Format::Polar => format!("@{first}<{}", to_degrees(second)),
        });
    }
    let origin = frame.from.to_typed(frame.origin());
    let p = match entry.format {
        Format::Cartesian => origin + Vec2::new(first, second),
        Format::Polar => origin + Vec2::from_angle(second) * first,
    };
    p.is_finite().then(|| format!("#{},{}", p.x, p.y))
}

/// The list of a prompt's options at the cursor. The arrows move the highlight, and Enter or a click sends the option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OptionsMenu {
    /// The prompt's keywords, as they were when the menu opened.
    pub keywords: Vec<String>,
    /// The highlighted keyword.
    pub index: usize,
}

impl OptionsMenu {
    /// The menu for a prompt's keywords, or `None` when it has none.
    pub(super) fn open(keywords: &[String]) -> Option<Self> {
        (!keywords.is_empty()).then(|| OptionsMenu { keywords: keywords.to_vec(), index: 0 })
    }
    /// Move the highlight down (`step` = 1) or up (-1), wrapping around.
    pub(super) fn step(&mut self, step: isize) {
        let n = self.keywords.len();
        if n > 0 {
            self.index = (self.index % n).checked_add_signed(step).unwrap_or(n - 1) % n;
        }
    }
    /// The highlighted keyword.
    pub(super) fn current(&self) -> Option<&str> {
        self.keywords.get(self.index).map(String::as_str)
    }
    /// Whether the menu still belongs to a prompt with these keywords (it closes when the prompt
    /// moves on).
    pub(super) fn fits(&self, keywords: &[String]) -> bool {
        self.keywords == keywords
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn second_point(base: Vec2) -> Frame {
        Frame { base: Some(base), ..Frame::default() }
    }

    fn sent(text: &str, frame: &Frame, cursor: Vec2, last: Vec2) -> Option<Vec2> {
        let e = parse(text, frame)?;
        let t = complete(&e, frame, cursor, last)?;
        crate::own::session::parse_point(&t, last)
    }

    fn close(a: Option<Vec2>, b: Vec2) -> bool {
        a.is_some_and(|a| a.dist(b) < 1e-9)
    }

    #[test]
    fn values_in_a_unit_of_the_prompts_own_are_shown_and_held_in_it() {
        // A view at 1:5: a millimetre typed is 0.2 on the page.
        let base = Vec2::new(100.0, 50.0);
        let f = Frame { from: TypedFrom { zero: base, scale: 5.0 }, ..second_point(base) };
        assert!((f.live(Format::Cartesian, Vec2::new(103.0, 50.0)).0 - 15.0).abs() < 1e-9);
        let held = |text: &str| constrain(&parse(text, &f).unwrap(), &f, Vec2::new(120.0, 50.0), true);
        assert!(close(Some(held("15<0")), Vec2::new(103.0, 50.0)));
        assert!(close(Some(held("15,10")), Vec2::new(103.0, 52.0)));
        // Sent as typed, whatever the last point was: the session measures it from the base, in the same unit.
        assert_eq!(complete(&parse("15<0", &f).unwrap(), &f, base, base).as_deref(), Some("@15<0"));
        assert_eq!(complete(&parse("15<0", &f).unwrap(), &f, base, Vec2::ZERO).as_deref(), Some("#15,0"));
    }

    #[test]
    fn rectangle_corner_with_comma_is_relative() {
        // Corner snapped at (0,60); `40,40` Enter -> (40,100).
        let base = Vec2::new(0.0, 60.0);
        let f = second_point(base);
        assert!(close(sent("40,40", &f, Vec2::ZERO, base), Vec2::new(40.0, 100.0)));
    }

    #[test]
    fn lengths_are_the_real_ones_on_a_drawing_to_scale() {
        let base = Vec2::new(10.0, 10.0);
        let from = TypedFrom { zero: Vec2::new(5.0, 5.0), scale: 10.0 };
        let f = Frame { base: Some(base), cartesian: false, from };
        let at = Vec2::new(40.0, 50.0);
        assert_eq!(f.live(Format::Polar, at).0, 500.0);
        assert_eq!(Frame { base: None, ..f }.live(Format::Cartesian, at), (350.0, 450.0), "X and Y from the zero point");
        let e = parse("200<", &f).unwrap();
        assert_eq!(constrain(&e, &f, Vec2::new(90.0, 10.0), false), Vec2::new(30.0, 10.0), "200 holds the pointer at 20");
        let e = parse("200<0", &f).unwrap();
        assert_eq!(complete(&e, &f, at, base).as_deref(), Some("@200<0"));
        // From a base that is not the last point it is sent as X and Y from the zero point.
        assert_eq!(complete(&e, &f, at, Vec2::ZERO).as_deref(), Some("#250,50"));
    }

    #[test]
    fn tab_types_the_separator_for_the_format_on_show() {
        let base = Vec2::new(10.0, 10.0);
        let polar = second_point(base);
        assert_eq!(tab_separator("40", &polar), Some('<'));
        // `40` Tab `90` Enter: 40 units straight up.
        assert!(close(sent("40<90", &polar, Vec2::ZERO, base), Vec2::new(10.0, 50.0)));
        // Already split: Tab types no second separator.
        assert_eq!(tab_separator("40<", &polar), None);
        let cart = Frame { cartesian: true, ..polar };
        assert_eq!(tab_separator("40", &cart), Some(','));
        // First point: always X then Y.
        assert_eq!(tab_separator("3", &Frame::default()), Some(','));
        // Not a number: Tab falls back to AutoComplete.
        assert_eq!(tab_separator("rec", &polar), None);
    }

    #[test]
    fn typing_in_the_first_box_keeps_the_second_value() {
        // Back in the first box of `40<90`, Backspace twice and `50` gives `50<90`.
        let t = backspace_in_first("40<90");
        assert_eq!(t.as_deref(), Some("4<90"));
        let t = backspace_in_first("4<90");
        assert_eq!(t.as_deref(), Some("<90"));
        // An empty first box stays empty; the separator and the angle are not erased.
        assert_eq!(backspace_in_first("<90").as_deref(), Some("<90"));
        let f = second_point(Vec2::ZERO);
        let e = type_in_first("<90", "50", &f);
        assert_eq!(e, Some(FirstEdit { text: "50<90".into(), done: false }));
        // A separator ends the first value again; what follows goes to the second box.
        let e = type_in_first("50<90", ",3", &f);
        assert_eq!(e, Some(FirstEdit { text: "50,903".into(), done: true }));
        // Nothing split: plain typing already edits the first box.
        assert_eq!(type_in_first("40", "5", &f), None);
        assert_eq!(backspace_in_first("40"), None);
        assert!(is_split("40<", &second_point(Vec2::ZERO)));
        assert!(!is_split("40", &second_point(Vec2::ZERO)));
    }

    #[test]
    fn a_format_switch_that_breaks_the_second_value_is_refused() {
        // `40<90d` keeps its angle; `,` would make `40,90d`, which reads as nothing.
        let f = second_point(Vec2::ZERO);
        let e = type_in_first("40<90d", ",", &f);
        assert_eq!(e, Some(FirstEdit { text: "40<90d".into(), done: false }));
        // A second value that reads in both formats still switches.
        let e = type_in_first("40<90", ",", &f);
        assert_eq!(e, Some(FirstEdit { text: "40,90".into(), done: true }));
    }

    #[test]
    fn first_point_is_absolute() {
        let f = Frame::default();
        assert!(close(sent("0,60", &f, Vec2::new(9.0, 9.0), Vec2::new(5.0, 5.0)), Vec2::new(0.0, 60.0)));
    }

    #[test]
    fn empty_box_takes_the_cursor() {
        let base = Vec2::new(1.0, 1.0);
        let f = second_point(base);
        // X locked at 3 (relative), Y from the cursor.
        assert!(close(sent("3,", &f, Vec2::new(-7.0, 9.0), base), Vec2::new(4.0, 9.0)));
        // Distance locked at 5, angle from the cursor (straight up).
        assert!(close(sent("5<", &f, Vec2::new(1.0, 100.0), base), Vec2::new(1.0, 6.0)));
    }

    #[test]
    fn locked_value_holds_the_cursor() {
        let base = Vec2::new(1.0, 1.0);
        let f = second_point(base);
        let e = parse("5<", &f).unwrap();
        assert!(close(Some(constrain(&e, &f, Vec2::new(1.0, 100.0), false)), Vec2::new(1.0, 6.0)));
        let e = parse("3,", &f).unwrap();
        assert_eq!(constrain(&e, &f, Vec2::new(-7.0, 9.0), false), Vec2::new(4.0, 9.0));
        // Still typing the first value: nothing is locked yet.
        let e = parse("3", &f).unwrap();
        assert_eq!(constrain(&e, &f, Vec2::new(-7.0, 9.0), false), Vec2::new(-7.0, 9.0));
    }

    #[test]
    fn tab_locks_the_second_value_and_pins_the_cursor() {
        let base = Vec2::new(1.0, 1.0);
        let f = second_point(base);
        // Only once both values are typed.
        assert!(!can_lock_second("5", &f));
        assert!(!can_lock_second("5<", &f));
        assert!(can_lock_second("5<90", &f));
        assert!(can_lock_second("3,4", &f));
        let e = parse("5<90", &f).unwrap();
        // Unlocked, the typed angle doesn't hold the cursor; locked, the cursor sits on the point.
        assert!(close(Some(constrain(&e, &f, Vec2::new(100.0, 1.0), false)), Vec2::new(6.0, 1.0)));
        assert!(close(Some(constrain(&e, &f, Vec2::new(100.0, 1.0), true)), Vec2::new(1.0, 6.0)));
        let e = parse("3,4", &f).unwrap();
        assert_eq!(constrain(&e, &f, Vec2::new(-7.0, 9.0), true), Vec2::new(4.0, 5.0));
    }

    #[test]
    fn a_locked_second_value_holds_the_cursor_with_the_first_box_empty() {
        // `40<90` locked by Tab, then the 40 erased: `<90` still holds the angle.
        let base = Vec2::new(1.0, 1.0);
        let f = second_point(base);
        let e = parse("<90", &f).unwrap();
        assert!(holds_cursor(&e, true));
        assert!(!holds_cursor(&e, false));
        // Pointer at (3,4) from the base: the live distance 5 is laid along 90 degrees.
        assert!(close(Some(constrain(&e, &f, Vec2::new(4.0, 5.0), true)), Vec2::new(1.0, 6.0)));
        // Not locked: a typed angle alone does not hold the cursor.
        assert_eq!(constrain(&e, &f, Vec2::new(4.0, 5.0), false), Vec2::new(4.0, 5.0));
        let e = parse(",7", &f).unwrap();
        assert_eq!(constrain(&e, &f, Vec2::new(4.0, 5.0), true), Vec2::new(4.0, 8.0));
        // Nothing typed in either box holds nothing.
        let e = parse("<", &f).unwrap();
        assert!(!holds_cursor(&e, true));
    }

    #[test]
    fn options_menu_cycles_the_keywords() {
        assert_eq!(OptionsMenu::open(&[]), None);
        let kws: Vec<String> = ["3P", "2P", "Ttr"].iter().map(|s| s.to_string()).collect();
        let mut m = OptionsMenu::open(&kws).unwrap();
        assert_eq!(m.current(), Some("3P"));
        m.step(1);
        assert_eq!(m.current(), Some("2P"));
        m.step(1);
        m.step(1);
        assert_eq!(m.current(), Some("3P"), "wraps past the last");
        m.step(-1);
        assert_eq!(m.current(), Some("Ttr"), "wraps before the first");
        assert!(m.fits(&kws));
        assert!(!m.fits(&kws[..2]));
    }

    #[test]
    fn plain_numbers_and_other_text_go_through_as_typed() {
        let f = second_point(Vec2::ZERO);
        // Direct distance entry.
        assert_eq!(parse("25", &f).and_then(|e| complete(&e, &f, Vec2::X, Vec2::ZERO)), None);
        for t in ["@40,40", "#0,0", "c", "rec", "1,2,3", "40,abc"] {
            assert!(parse(t, &f).and_then(|e| complete(&e, &f, Vec2::X, Vec2::ZERO)).is_none(), "{t}");
        }
    }

    #[test]
    fn relative_entries_use_at_only_when_the_base_is_the_last_point() {
        let base = Vec2::new(0.0, 60.0);
        let f = second_point(base);
        let e = parse("40,40", &f).unwrap();
        assert_eq!(complete(&e, &f, Vec2::ZERO, base).as_deref(), Some("@40,40"));
        // A prompt whose base is not the last point: send the finished point itself.
        let other_last = Vec2::new(500.0, 500.0);
        let t = complete(&e, &f, Vec2::ZERO, other_last).unwrap();
        assert!(t.starts_with('#'), "{t}");
        assert!(close(crate::own::session::parse_point(&t, other_last), Vec2::new(40.0, 100.0)));
        // Polar too.
        let e = parse("40<90", &f).unwrap();
        let t = complete(&e, &f, Vec2::ZERO, other_last).unwrap();
        assert!(close(crate::own::session::parse_point(&t, other_last), Vec2::new(0.0, 100.0)));
    }

    #[test]
    fn empty_text_is_an_empty_entry() {
        let f = second_point(Vec2::ZERO);
        let e = parse("", &f).unwrap();
        assert_eq!((e.format, e.split), (Format::Polar, false));
    }
}
