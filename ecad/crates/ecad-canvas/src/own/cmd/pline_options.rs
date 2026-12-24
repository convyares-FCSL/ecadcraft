// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The options of PLINE that ask for more before a piece is drawn: in arcs Angle, CEnter, Direction, Radius and Second pt, in
//! straight pieces Length. Each ends in the next piece from the last corner: where it ends, and its bulge.

use super::arcs::{by_center_angle, by_center_chord, by_ends_angle, by_ends_direction, by_ends_radius};
use super::params::say;
use crate::own::geom::{Arc, TAU, Vec2, arc_to_bulge};
use crate::own::session::{Accept, Input, Prompt, Result, parse_angle, parse_distance, to_degrees};

/// Where the next piece starts and which way the polyline goes there.
#[derive(Clone, Copy)]
pub(super) struct From {
    pub(super) at: Vec2,
    pub(super) way: Vec2,
}

/// The end of a piece, and its bulge.
pub(super) type Piece = (Vec2, f64);

/// What an option asks for now, with what was answered before.
#[derive(Clone, Copy)]
pub(super) enum Ask {
    Angle,
    AngleEnd(f64),
    AngleCenter(f64),
    AngleRadius(f64),
    /// The way the chord goes, for an angle and a radius.
    Chord {
        angle: f64,
        radius: f64,
    },
    Center,
    CenterEnd(Vec2),
    CenterAngle(Vec2),
    CenterLength(Vec2),
    Direction,
    DirectionEnd(Vec2),
    Radius,
    RadiusEnd(f64),
    RadiusAngle(f64),
    Second,
    SecondEnd(Vec2),
    /// A straight piece this long, the way the last one went.
    Length,
}

/// What an answer leads to.
pub(super) enum Then {
    Ask(Ask),
    Draw(Piece),
    /// No piece: back to PLINE's own prompt.
    Back,
}

/// The arc as a piece from `start`. A whole circle can't be one.
fn piece(start: Vec2, arc: &Arc) -> Option<Piece> {
    let sweep = arc.sweep();
    let near = |p: Vec2| p.near(start, 1e-6 * arc.radius.max(1.0));
    if !(1e-9..TAU - 1e-9).contains(&sweep) {
        None
    } else if near(arc.start_point()) {
        Some((arc.end_point(), arc_to_bulge(sweep)))
    } else {
        near(arc.end_point()).then(|| (arc.start_point(), arc_to_bulge(-sweep)))
    }
}

/// The arc with this angle and radius whose chord goes that way.
fn along_chord(start: Vec2, angle: f64, radius: f64, way: f64) -> Option<Piece> {
    let chord = 2.0 * radius * (angle.abs() / 2.0).sin();
    piece(start, &by_ends_angle(start, start + Vec2::from_angle(way) * chord, angle)?)
}

impl From {
    /// The way a chord goes that carries on smoothly: the polyline's, turned by half the angle.
    fn chord(self, angle: f64) -> f64 {
        self.way.angle() + angle / 2.0
    }
}

impl Ask {
    /// The option a word opens.
    pub(super) fn option(word: &str, arcs: bool) -> Option<Ask> {
        Some(match (word, arcs) {
            ("Angle", true) => Ask::Angle,
            ("CEnter", true) => Ask::Center,
            ("Direction", true) => Ask::Direction,
            ("Radius", true) => Ask::Radius,
            ("Second pt", true) => Ask::Second,
            ("Length", false) => Ask::Length,
            _ => return None,
        })
    }

    pub(super) fn prompt(self, from: From) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT).base(from.at);
        let size = |m: &str| Prompt::new(m, Accept::POINT_OR_NUMBER).base(from.at);
        let end = |options: &[&str]| point("Specify endpoint of arc").kw(options);
        match self {
            Ask::Angle | Ask::CenterAngle(_) | Ask::RadiusAngle(_) => Prompt::new("Specify included angle", Accept::NUMBER),
            Ask::AngleEnd(_) => end(&["CEnter", "Radius"]),
            Ask::AngleCenter(_) | Ask::Center => point("Specify center point of arc"),
            Ask::AngleRadius(_) | Ask::Radius => size("Specify radius of arc").distance(),
            Ask::Chord { angle, .. } => size("Specify direction of chord for arc").default(format!("{:.0}", to_degrees(from.chord(angle)))),
            Ask::CenterEnd(_) => end(&["Angle", "Length"]),
            Ask::CenterLength(_) => size("Specify length of chord").distance(),
            Ask::Direction => size("Specify the tangent direction for the start point of arc"),
            Ask::DirectionEnd(_) => point("Specify endpoint of the arc"),
            Ask::RadiusEnd(_) => end(&["Angle"]),
            Ask::Second => point("Specify second point on arc"),
            Ask::SecondEnd(_) => point("Specify end point of arc"),
            Ask::Length => size("Specify length of line").distance(),
        }
    }

    /// The piece that `p` gives as the answer, when the option draws one with it.
    pub(super) fn piece_at(self, from: From, p: Vec2) -> Option<Piece> {
        let start = from.at;
        let arc = match self {
            Ask::AngleEnd(angle) => by_ends_angle(start, p, angle),
            Ask::AngleCenter(angle) => by_center_angle(start, p, angle),
            Ask::CenterEnd(c) => (!p.near(c, 1e-12) && start.dist(c) > 1e-12).then(|| Arc::from_start_center_end(start, c, p)),
            Ask::DirectionEnd(way) => by_ends_direction(start, p, way),
            Ask::RadiusEnd(radius) => by_ends_radius(start, p, radius),
            Ask::SecondEnd(m) => Arc::from_3_points(start, m, p),
            Ask::Chord { angle, radius } => return along_chord(start, angle, radius, start.angle_to(p)),
            Ask::Length => return Some((start + from.way * start.dist(p), 0.0)),
            _ => None,
        }?;
        piece(start, &arc)
    }

    pub(super) fn input(self, from: From, i: Input) -> Result<Then> {
        let start = from.at;
        let draw = |p: Option<Piece>| p.map(Then::Draw).ok_or_else(|| say("Invalid arc for these values."));
        let arc = |a: Option<Arc>| draw(a.and_then(|a| piece(start, &a)));
        // A size, typed or picked as a distance from the last corner.
        let size = |i: &Input, wanted: &str| {
            let v = match i {
                Input::Point(p) => Some(start.dist(*p)),
                Input::Text(t) => parse_distance(t),
                _ => None,
            };
            v.filter(|v| v.is_finite()).ok_or_else(|| say(wanted))
        };
        let angle = |t: &str| parse_angle(t).ok_or_else(|| say("Requires an angle."));
        let above = |v: f64, wanted: &str| if v > 1e-12 { Ok(v) } else { Err(say(wanted)) };
        Ok(Then::Ask(match (self, i) {
            (Ask::Chord { angle, radius }, Input::Enter) => return draw(along_chord(start, angle, radius, from.chord(angle))),
            (_, Input::Enter) => return Ok(Then::Back),
            (Ask::Angle | Ask::CenterAngle(_) | Ask::RadiusAngle(_), Input::Text(t)) => {
                let angle = angle(&t)?;
                if !(1e-9..TAU - 1e-9).contains(&angle.abs()) {
                    return Err(say("The included angle must be between 0 and 360 degrees."));
                }
                match self {
                    Ask::CenterAngle(c) => return arc(by_center_angle(start, c, angle)),
                    Ask::RadiusAngle(radius) => Ask::Chord { angle, radius },
                    _ => Ask::AngleEnd(angle),
                }
            }
            (Ask::AngleEnd(angle), Input::Keyword(k)) if k == "CEnter" => Ask::AngleCenter(angle),
            (Ask::AngleEnd(angle), Input::Keyword(k)) if k == "Radius" => Ask::AngleRadius(angle),
            (Ask::CenterEnd(c), Input::Keyword(k)) if k == "Angle" => Ask::CenterAngle(c),
            (Ask::CenterEnd(c), Input::Keyword(k)) if k == "Length" => Ask::CenterLength(c),
            (Ask::RadiusEnd(radius), Input::Keyword(k)) if k == "Angle" => Ask::RadiusAngle(radius),
            (Ask::Center | Ask::Second, Input::Point(p)) if p.near(start, 1e-12) => return draw(None),
            (Ask::Center, Input::Point(c)) => Ask::CenterEnd(c),
            (Ask::Second, Input::Point(m)) => Ask::SecondEnd(m),
            (Ask::Direction, Input::Point(p)) if !p.near(start, 1e-12) => Ask::DirectionEnd((p - start).normalized()),
            (Ask::Direction, Input::Text(t)) => Ask::DirectionEnd(Vec2::from_angle(angle(&t)?)),
            (Ask::AngleRadius(angle), i) => {
                let wanted = "Requires a positive radius.";
                Ask::Chord { angle, radius: above(size(&i, wanted)?, wanted)? }
            }
            // Below 0: the longer of the two arcs.
            (Ask::Radius, i) => {
                let wanted = "Requires a nonzero radius.";
                let radius = size(&i, wanted)?;
                above(radius.abs(), wanted)?;
                Ask::RadiusEnd(radius)
            }
            (Ask::CenterLength(c), i) => return arc(by_center_chord(start, c, size(&i, "Requires a distance.")?)),
            (Ask::Chord { angle: a, radius }, Input::Text(t)) => return draw(along_chord(start, a, radius, angle(&t)?)),
            (Ask::Chord { angle, radius }, Input::Point(p)) if !p.near(start, 1e-12) => {
                return draw(along_chord(start, angle, radius, start.angle_to(p)));
            }
            (Ask::Chord { .. } | Ask::Direction, _) => return Err(say("Requires a direction.")),
            (Ask::Length, i) => {
                let wanted = "Requires a positive length.";
                return Ok(Then::Draw((start + from.way * above(size(&i, wanted)?, wanted)?, 0.0)));
            }
            (_, Input::Point(p)) => return draw(self.piece_at(from, p)),
            _ => return Err(say("Point or option keyword required.")),
        }))
    }
}
