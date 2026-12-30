//! The words and codes of cables and wires: core-label and colour-code
//! limits, IEC 60757 colour codes and the colours they draw in, shortened text, and which
//! wires of several colours on a page get their dashes. Pure rules over the document; the cable fan
//! drawing that uses them stays in `draw`.

use ecad_model::geometry::colour::ConductorColour;
use ecad_model::objects::wire::Colours;
use ecad_model::{Document, PageId, Pt, WireId};

/// Longest core label accepted (Unicode scalar values, after trimming).
pub const MAX_CORE_CHARS: usize = 32;

/// `text` as drawn: control characters become `?`, and text longer than `max` characters is cut
/// to `max - 1` characters and `…`. The stored value is never changed.
pub fn shorten(text: &str, max: usize) -> String {
    let clean: Vec<char> = text.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    if clean.len() <= max {
        return clean.into_iter().collect();
    }
    let mut out: String = clean.into_iter().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// `ecad.wire_colour.*`: the colour each conductor colour draws in, on the
/// paper and the dark sheet, in [`ConductorColour::ALL`]'s order (so a colour's index is
/// `colour as usize`). Black draws in ink, so it shows on both sheets; white draws as a warm grey
/// on paper. A colour's words come from [`ConductorColour::forms`], never from here.
pub const CODE_COLOURS: [(ConductorColour, ecad_model::palette::Color, ecad_model::palette::Color); 14] = {
    use ConductorColour as K;
    use ecad_model::palette::Color as C;
    [
        (K::Black, ecad_model::palette::sheet::PAPER.ink, ecad_model::palette::sheet::DARK.ink),
        (K::Brown, C::hex(0x8A4B1F), C::hex(0xC9895A)),
        (K::Red, C::hex(0xC62828), C::hex(0xFF7A70)),
        (K::Orange, C::hex(0xD96800), C::hex(0xFFA34D)),
        (K::Yellow, C::hex(0xE3B800), C::hex(0xF2D34B)),
        (K::Green, C::hex(0x2F8F3A), C::hex(0x6FD67A)),
        (K::Blue, C::hex(0x23408F), C::hex(0x8FB0FF)),
        (K::Violet, C::hex(0x7B3FA0), C::hex(0xC392F0)),
        (K::Grey, C::hex(0x7C8591), C::hex(0xA3ABB6)),
        (K::White, C::hex(0xB9B4A6), C::hex(0xF2F3F5)),
        (K::Pink, C::hex(0xD9528F), C::hex(0xFF9CC8)),
        (K::Gold, C::hex(0xA8851C), C::hex(0xE3C463)),
        (K::Turquoise, C::hex(0x14948F), C::hex(0x54D3CC)),
        (K::Silver, C::hex(0x98A0A8), C::hex(0xC9CED4)),
    ]
};

/// Longest colour code looked at (characters after trimming).
pub(crate) const MAX_CODE_CHARS: usize = 16;

/// The colours of a colour code: one colour (`BU`, `BLU`, `blue`), or two, the first solid and
/// the second laid over it as dashes (`GNYE`, `GN/YE`, `GRN/YEL`, `RDBU`, `YEBN`), as indexes into
/// [`CODE_COLOURS`]. Read by [`Colours::parse`], the one reader of colour words. `None` for a code
/// the app does not know (it draws in ink and raises an information check), for an empty one and
/// for three colours.
///
/// # Example
/// ```
/// use ecad_electrical::cables::words::colour_code;
/// assert_eq!(colour_code("GNYE"), colour_code("grn/yel"));
/// assert!(colour_code("GNYE").is_some_and(|(_, dashes)| dashes.is_some()));
/// assert_eq!(colour_code("PURPLISH"), None);
/// ```
pub fn colour_code(code: &str) -> Option<(usize, Option<usize>)> {
    match read_code(code)?.list() {
        [a] => Some((*a as usize, None)),
        [a, b] => Some((*a as usize, Some(*b as usize))),
        _ => None,
    }
}

/// The one to three colours a core's label or a colour code names; `None` for any other text.
pub(crate) fn read_code(code: &str) -> Option<Colours> {
    let c = code.trim();
    if c.chars().count() > MAX_CODE_CHARS || !c.is_ascii() { None } else { Colours::parse(c) }
}

/// How a wire of colours `colours` is drawn on `sheet`: its solid colour, and the dashes of the second and the third.
pub fn wire_colours(colours: &Colours, sheet: &ecad_model::palette::Sheet) -> Option<ecad_model::palette::wire::WireColors> {
    ecad_model::palette::wire::WireColors::of(colours.list().iter().map(|c| drawn(*c, sheet)))
}

/// The colour `c` is drawn in on `sheet`.
pub fn drawn(c: ConductorColour, sheet: &ecad_model::palette::Sheet) -> ecad_model::palette::Color {
    code_drawn(c as usize, sheet).unwrap_or(sheet.ink)
}

/// The colour the conductor colour at `index` in [`CODE_COLOURS`] is drawn in on `sheet`: its
/// on-dark shade on the dark sheet ([`ecad_model::palette::Sheet::dark`]), its paper shade
/// otherwise. `None` past the table.
///
/// # Example
/// ```
/// use ecad_electrical::cables::words::{code_drawn, CODE_COLOURS};
/// use ecad_model::palette::sheet::{DARK, PAPER};
/// assert_eq!(code_drawn(1, &PAPER), Some(CODE_COLOURS[1].1));
/// assert_eq!(code_drawn(1, &DARK), Some(CODE_COLOURS[1].2));
/// assert_eq!(code_drawn(99, &DARK), None);
/// ```
pub fn code_drawn(index: usize, sheet: &ecad_model::palette::Sheet) -> Option<ecad_model::palette::Color> {
    CODE_COLOURS.get(index).map(|(_, paper, on_dark)| if sheet.dark { *on_dark } else { *paper })
}

/// The colour code a conductor's route is drawn in: its wire
/// wire type's line colour (`wire`: the insulation colour, its own or the wire type's; `ink`: none;
/// or a code). `None` when it is drawn in ink.
pub fn conductor_colour(doc: &Document, c: WireId) -> Option<Colours> {
    crate::styles::wire::wire_draw(doc, c).route_code()
}

/// [`conductor_colour`] with the project's wire types read once (`draws`).
pub fn conductor_colour_in(doc: &Document, draws: &crate::styles::wire::WireDraws, c: WireId) -> Option<Colours> {
    draws.draw(doc, c).route_code()
}

/// Most dashes [`dash_segments`] makes for one route.
pub const MAX_DASHES: usize = 4_000;

/// The dashes laid along `points` over the solid first colour of a wire of `colours`, each with its colour: the second
/// colour's from the first point, the third's straight after each of them, then as much of the first colour. Each is
/// [`DASH_ON_MM`] long. None for a wire of one colour.
///
/// # Example
/// ```
/// use ecad_electrical::cables::words::{dashes_along, wire_colours};
/// use ecad_model::{Pt, objects::wire::Colours, palette::sheet::PAPER};
/// let of = wire_colours(&Colours::parse("WH/BU/RD").unwrap(), &PAPER).unwrap();
/// let dashes = dashes_along(&[Pt::new(0.0, 0.0), Pt::new(6.0, 0.0)], &of);
/// assert_eq!(dashes.iter().map(|(a, b, _)| (a.x, b.x)).collect::<Vec<_>>(), [(0.0, 2.0), (2.0, 4.0)]);
/// ```
///
/// [`DASH_ON_MM`]: ecad_model::palette::wire::DASH_ON_MM
pub fn dashes_along(points: &[Pt], colours: &ecad_model::palette::wire::WireColors) -> Vec<(Pt, Pt, ecad_model::palette::Color)> {
    let over: Vec<_> = colours.list().skip(1).collect();
    let (on, off) = dash_lengths(over.len());
    let of = |(i, c): (usize, ecad_model::palette::Color)| dashes_from(points, on * i as f64, on, off).into_iter().map(move |(a, b)| (a, b, c));
    over.into_iter().enumerate().flat_map(of).collect()
}

/// How long each dash of a wire with `over` colours over its first is, and how far apart those of one colour are.
fn dash_lengths(over: usize) -> (f64, f64) {
    let (on, off) = (f64::from(ecad_model::palette::wire::DASH_ON_MM), f64::from(ecad_model::palette::wire::DASH_OFF_MM));
    (on, off + on * over.saturating_sub(1) as f64)
}

/// Dashes along `points`: `on` long, `off` apart, starting with a dash at the first point. At most [`MAX_DASHES`];
/// none when a length is not positive and finite.
pub fn dash_segments(points: &[Pt], on: f64, off: f64) -> Vec<(Pt, Pt)> {
    dashes_from(points, 0.0, on, off)
}

/// [`dash_segments`], the first dash `start` along (less than a dash and its gap).
fn dashes_from(points: &[Pt], start: f64, on: f64, off: f64) -> Vec<(Pt, Pt)> {
    let mut out = Vec::new();
    if !(on.is_finite() && off.is_finite() && on > 0.0 && off > 0.0) {
        return out;
    }
    let period = on + off;
    // How far along the dash pattern the current segment starts.
    let mut phase = (period - start) % period;
    for w in points.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let len = a.dist(*b);
        if !len.is_finite() || len <= 0.0 {
            continue;
        }
        let at = |t: f64| Pt::new(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
        // Distance along this segment of the next dash start.
        let mut t = if phase < on { -phase } else { period - phase };
        while t < len {
            let (s, e) = (t.max(0.0), (t + on).min(len));
            if e > s {
                out.push((at(s), at(e)));
                if out.len() >= MAX_DASHES {
                    return out;
                }
            }
            t += period;
        }
        phase = (phase + len) % period;
    }
    out
}

/// Most dashes of the wires of several colours one page draws (all its wires together). A hostile file could ask for
/// tens of millions; beyond this the remaining ones are drawn in their first colour
/// only, and Checks lists the page ([`dash_budget`], `checks::Kind::DashesLeftOut`).
pub const MAX_PAGE_DASHES: usize = 20_000;

/// An upper bound of the dashes [`dash_segments`] makes along `points` (`on` + `off` apart): per
/// segment its whole periods and two more. Saturates; a length that is not finite counts as
/// `usize::MAX`.
pub(crate) fn dash_count(points: &[Pt], on: f64, off: f64) -> usize {
    let period = on + off;
    if !(period.is_finite() && period > 0.0) {
        return 0;
    }
    let mut n: usize = 0;
    for w in points.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let k = a.dist(*b) / period;
        if !k.is_finite() || k >= (MAX_PAGE_DASHES as f64) * 2.0 {
            return usize::MAX;
        }
        n = n.saturating_add(k as usize).saturating_add(2);
    }
    n
}

/// Which wires of two or three colours on `page` get their dashes, within [`MAX_PAGE_DASHES`] (and
/// [`MAX_DASHES`] per wire), in the page's route order; the rest are drawn in their first colour
/// only. The same answer for the projection and for Checks: it reads the document only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DashBudget {
    pub dashed: std::collections::BTreeSet<ecad_model::RepresentationId>,
    /// The conductors whose dashes are left out, in route order.
    pub left_out: Vec<WireId>,
}

/// The [`DashBudget`] of `page`, with the project's wire types `draws` and the wires of its `lines` read once for the
/// page.
pub fn dash_budget(doc: &Document, lines: &crate::wires::routes::LineWires<'_>, page: PageId, draws: &crate::styles::wire::WireDraws) -> DashBudget {
    let mut out = DashBudget::default();
    let mut total: usize = 0;
    // Each route on the page (the page index), in the colour of the wire it stands for.
    for route in doc.routes_on(page) {
        let (Some(points), Some((rep, _, _)), Some(c)) =
            (doc.routes().get(&route).map(|x| x.points.clone()), crate::wires::routes::route_item(doc, route), lines.wire(route))
        else {
            continue;
        };
        // The colours over the first are its dashes; a wire of one colour has none.
        let Some(over) = conductor_colour_in(doc, draws, c).map(|code| code.list().len() - 1).filter(|n| *n > 0) else { continue };
        let (on, off) = dash_lengths(over);
        let n = dash_count(&points, on, off).saturating_mul(over);
        if n > MAX_DASHES || total.saturating_add(n) > MAX_PAGE_DASHES {
            if !out.left_out.contains(&c) {
                out.left_out.push(c);
            }
            continue;
        }
        total += n;
        out.dashed.insert(rep);
    }
    out
}

/// The height the cable look is laid out for (label spacing, box pitch and padding, flags, and the
/// width measured in the stroke font): the `CableText` text style's, in drawing units
/// (the cable look never has a text size of its own).
pub fn label_height(doc: &ecad_model::Document, look: &dyn ecad_model::look::Look) -> f64 {
    look.text_style(doc, ecad_model::look::TextKind::CableText).height
}

/// `ecad.wire-weight`: bends, tails, label box frame, reference flag (wire section).
pub const WIRE_WEIGHT: u16 = 25;

/// The side of its reference point a reference end's flag sits on, pointing away from the cable's
/// wires (with direction u: the opposite of the mean direction in
/// which the member routes on the page run away from the point). The flat end faces the wires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagSide {
    /// Wires come from the left: the flag reaches right of the point (fixture R's page 1).
    Right,
    /// Wires come from the right: the flag reaches left of the point (fixture R's page 2).
    Left,
    /// Wires come from below: the flag sits above the point, pointing up.
    Up,
    /// Wires come from above: the flag sits below the point, pointing down.
    Down,
}

impl FlagSide {
    /// The side for direction `u` (away from the wires), by its larger component; a tie, a zero or
    /// a non-finite direction is horizontal, and `u.x = 0` horizontal is `Right` (the
    /// left-aligned text when `u.x ≥ 0`).
    pub fn away(u: Pt) -> FlagSide {
        if !u.is_finite() || u.x.abs() >= u.y.abs() {
            if u.x < 0.0 { FlagSide::Left } else { FlagSide::Right }
        } else if u.y > 0.0 {
            FlagSide::Up
        } else {
            FlagSide::Down
        }
    }
}

/// A reference end's flag laid out at `at` around a text `w` wide, on `side`: the rectangle
/// `(lo, hi)`, where the text starts (bottom left, height `h`, [`label_height`]), the closed outline
/// (rectangle plus a point of depth h on `side`) and the attach point M (middle of the flat side).
/// Before it takes in its cores ([`FlagShape::taking`]) the reference point is inside the rectangle, h/2 from the flat side.
pub struct FlagShape {
    pub lo: Pt,
    pub hi: Pt,
    pub text_at: Pt,
    pub outline: Vec<Pt>,
    pub attach: Pt,
}

/// Lay out a flag (see [`FlagShape`]). Midpoints are `lo + (hi - lo) / 2`, finite for any finite
/// rectangle.
pub fn flag_shape(at: Pt, w: f64, side: FlagSide, h: f64) -> FlagShape {
    let (lo, hi, text_at) = match side {
        FlagSide::Right => (Pt::new(at.x - 0.5 * h, at.y - 0.5 * h), Pt::new(at.x + w + 0.5 * h, at.y + 1.5 * h), at),
        FlagSide::Left => (Pt::new(at.x - w - 0.5 * h, at.y - 0.5 * h), Pt::new(at.x + 0.5 * h, at.y + 1.5 * h), Pt::new(at.x - w, at.y)),
        FlagSide::Up => {
            (Pt::new(at.x - 0.5 * w - 0.5 * h, at.y - 0.5 * h), Pt::new(at.x + 0.5 * w + 0.5 * h, at.y + 1.5 * h), Pt::new(at.x - 0.5 * w, at.y))
        }
        FlagSide::Down => {
            (Pt::new(at.x - 0.5 * w - 0.5 * h, at.y - 1.5 * h), Pt::new(at.x + 0.5 * w + 0.5 * h, at.y + 0.5 * h), Pt::new(at.x - 0.5 * w, at.y - h))
        }
    };
    outlined(lo, hi, text_at, side, h)
}

/// The flag of rectangle `lo`..`hi`, its point on `side`.
fn outlined(lo: Pt, hi: Pt, text_at: Pt, side: FlagSide, h: f64) -> FlagShape {
    let xm = lo.x + 0.5 * (hi.x - lo.x);
    let ym = lo.y + 0.5 * (hi.y - lo.y);
    let (outline, attach) = match side {
        FlagSide::Right => (vec![lo, Pt::new(hi.x, lo.y), Pt::new(hi.x + h, ym), hi, Pt::new(lo.x, hi.y)], Pt::new(lo.x, ym)),
        FlagSide::Left => (vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y), Pt::new(lo.x - h, ym)], Pt::new(hi.x, ym)),
        FlagSide::Up => (vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(xm, hi.y + h), Pt::new(lo.x, hi.y)], Pt::new(xm, lo.y)),
        FlagSide::Down => (vec![lo, Pt::new(xm, lo.y - h), Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)], Pt::new(xm, hi.y)),
    };
    FlagShape { lo, hi, text_at, outline, attach }
}

impl FlagShape {
    /// The flag taking in the cores that end at `ends`: its flat side reaches past the outermost of them and stands where
    /// the furthest one stops (or where it stood, when they all stop short of it), the text in its middle.
    pub fn taking(self, ends: &[Pt], side: FlagSide, h: f64) -> FlagShape {
        if ends.is_empty() {
            return self;
        }
        let (mut lo, mut hi) = (self.lo, self.hi);
        let pad = 0.5 * h;
        let across = |v: fn(&Pt) -> f64, lo: f64, hi: f64| ends.iter().map(v).fold((lo, hi), |(a, b), x| (a.min(x - pad), b.max(x + pad)));
        let most = |v: fn(&Pt) -> f64, at: f64| ends.iter().map(v).fold(at, f64::max) - at;
        let least = |v: fn(&Pt) -> f64, at: f64| ends.iter().map(v).fold(at, f64::min) - at;
        let out = match side {
            FlagSide::Right => Pt::new(most(|p| p.x, lo.x), 0.0),
            FlagSide::Left => Pt::new(least(|p| p.x, hi.x), 0.0),
            FlagSide::Up => Pt::new(0.0, most(|p| p.y, lo.y)),
            FlagSide::Down => Pt::new(0.0, least(|p| p.y, hi.y)),
        };
        // The text keeps its place in the rectangle along the flag, and stands in the middle across it.
        let mut text_at = Pt::new(self.text_at.x + out.x, self.text_at.y + out.y);
        match side {
            FlagSide::Right | FlagSide::Left => {
                (lo.y, hi.y) = across(|p| p.y, lo.y, hi.y);
                (lo.x, hi.x) = (lo.x + out.x, hi.x + out.x);
                text_at.y = lo.y + 0.5 * (hi.y - lo.y) - 0.5 * h;
            }
            FlagSide::Up | FlagSide::Down => {
                let w = hi.x - lo.x - h;
                (lo.x, hi.x) = across(|p| p.x, lo.x, hi.x);
                (lo.y, hi.y) = (lo.y + out.y, hi.y + out.y);
                text_at.x = lo.x + 0.5 * (hi.x - lo.x) - 0.5 * w;
            }
        }
        outlined(lo, hi, text_at, side, h)
    }

    /// Where the flat side meets a core that ends at `end`.
    pub fn meets(&self, end: Pt, side: FlagSide) -> Pt {
        match side {
            FlagSide::Right | FlagSide::Left => Pt::new(self.attach.x, end.y),
            FlagSide::Up | FlagSide::Down => Pt::new(end.x, self.attach.y),
        }
    }

    /// Where its mark on screen stands: a text height `h` past its point, clear of its text.
    pub fn mark_at(&self, side: FlagSide, h: f64) -> Pt {
        let (lo, hi) = self.covers();
        let mid = Pt::new(lo.x + 0.5 * (hi.x - lo.x), lo.y + 0.5 * (hi.y - lo.y));
        match side {
            FlagSide::Right => Pt::new(hi.x + h, mid.y),
            FlagSide::Left => Pt::new(lo.x - h, mid.y),
            FlagSide::Up => Pt::new(mid.x, hi.y + h),
            FlagSide::Down => Pt::new(mid.x, lo.y - h),
        }
    }

    /// The box it covers, its point included: what a pick of the marker hits.
    pub fn covers(&self) -> (Pt, Pt) {
        let lo = self.outline.iter().fold(self.lo, |a, p| Pt::new(a.x.min(p.x), a.y.min(p.y)));
        let hi = self.outline.iter().fold(self.hi, |a, p| Pt::new(a.x.max(p.x), a.y.max(p.y)));
        (lo, hi)
    }

    /// Where a text `w` wide and `h` high starts (bottom left) that stands `gap` in front of the flag's point on `side`.
    pub fn before(&self, side: FlagSide, w: f64, h: f64, gap: f64) -> Pt {
        let (lo, hi) = self.covers();
        let middle = Pt::new(lo.x + 0.5 * (hi.x - lo.x), lo.y + 0.5 * (hi.y - lo.y));
        match side {
            FlagSide::Right => Pt::new(hi.x + gap, middle.y - 0.5 * h),
            FlagSide::Left => Pt::new(lo.x - gap - w, middle.y - 0.5 * h),
            FlagSide::Up => Pt::new(middle.x - 0.5 * w, hi.y + gap),
            FlagSide::Down => Pt::new(middle.x - 0.5 * w, lo.y - gap - h),
        }
    }
}

/// The colour code of core `i` of a cable (in its core order) labelled `label`: the label itself when it is a
/// colour code (`GNYE`), else the cable type's colour at that place (`colours`, from
/// [`crate::styles::cable::core_colours`]). `None` when neither says one.
///
/// # Example
/// ```
/// use ecad_electrical::cables::words::core_colour;
/// let type_colours = ["BN".to_string(), "BK".to_string()];
/// assert_eq!(core_colour("2", 1, &type_colours).as_deref(), Some("BK"));
/// assert_eq!(core_colour("gnye", 0, &type_colours).as_deref(), Some("GNYE"));
/// assert_eq!(core_colour("5", 4, &type_colours), None);
/// ```
pub fn core_colour(label: &str, i: usize, colours: &[String]) -> Option<String> {
    let l = label.trim();
    if l.chars().any(|c| c.is_ascii_alphabetic()) && read_code(l).is_some() {
        return Some(l.to_ascii_uppercase());
    }
    colours.get(i).cloned()
}
