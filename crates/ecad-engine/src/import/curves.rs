//! The curves and paragraphs of a DXF file that a drawing has no shape for, as the points and lines of text they come in as.
//!
//! # Semantics
//! - A curve is placed first and cut into points after, so it is as smooth however much its block enlarges it.
//! - A smooth curve given only by the points it goes through is drawn as a cubic through them.
//!
//! Excluded: reading the file ([`super::dxf_file`]), what a paragraph's codes mean ([`super::dxf`]).

use ecad_canvas::geom::{Mat3, Vec2};
use std::f64::consts::TAU;

/// How far a straight piece may lie from the curve it stands for, in millimetres.
const CHORD_MM: f64 = 0.05;
/// Most points one curve is cut into.
const MAX_POINTS: usize = 4_000;

/// An ellipse or a piece of one, from `start` to `end` counter-clockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Ellipse {
    pub center: Vec2,
    /// From the centre to the end of its long axis.
    pub major: Vec2,
    /// The short axis over the long one.
    pub ratio: f64,
    pub start: f64,
    pub end: f64,
}

/// A smooth curve steered by control points.
#[derive(Debug, Clone, PartialEq)]
pub struct Spline {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub control: Vec<Vec2>,
    /// One for each control point, or none.
    pub weights: Vec<f64>,
    /// The points it goes through, when the file gives them.
    pub through: Vec<Vec2>,
    pub closed: bool,
}

/// Several lines of text in one box.
#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    /// The top left corner of its first line.
    pub at: Vec2,
    pub height: f64,
    pub rotation: f64,
    /// Its text with the file's codes in it.
    pub contents: String,
    /// The distance between its lines, of the usual one.
    pub line_spacing: f64,
}

/// A count from a size over the tolerance; nothing that is not a number gets through.
fn pieces(n: f64, least: usize) -> usize {
    if n.is_finite() { (n.clamp(0.0, MAX_POINTS as f64) as usize).max(least) } else { least }
}

/// `n + 1` numbers from `lo` to `hi`.
fn steps(lo: f64, hi: f64, n: usize) -> impl Iterator<Item = f64> {
    (0..=n).map(move |i| lo + (hi - lo) * i as f64 / n.max(1) as f64)
}

impl Ellipse {
    /// Whether it goes all the way round.
    pub fn whole(&self) -> bool {
        (self.sweep() - TAU).abs() < 1e-9
    }

    fn sweep(&self) -> f64 {
        let turn = (self.end - self.start).rem_euclid(TAU);
        if turn < 1e-9 { TAU } else { turn }
    }

    /// Its points where `m` puts it.
    pub fn points(&self, m: &Mat3) -> Vec<Vec2> {
        let minor = self.major.perp() * self.ratio;
        let radius = m.apply_vec(self.major).len().max(m.apply_vec(minor).len());
        // A chord of angle a lies r(1 - cos(a / 2)) from its arc.
        let chord = 2.0 * (1.0 - (CHORD_MM / radius.max(CHORD_MM)).min(1.0)).acos();
        let n = pieces((self.sweep() / chord.max(1e-6)).ceil(), 8);
        steps(self.start, self.start + self.sweep(), n).map(|t| m.apply(self.center + self.major * t.cos() + minor * t.sin())).collect()
    }
}

impl Spline {
    /// Its control points and knots fit together.
    fn steered(&self) -> bool {
        self.degree >= 1
            && self.control.len() > self.degree
            && self.knots.len() == self.control.len() + self.degree + 1
            && self.knots.is_sorted()
            && (self.weights.is_empty() || self.weights.len() == self.control.len())
    }

    /// Its points where `m` puts it; none for one the file does not say enough of.
    pub fn points(&self, m: &Mat3) -> Vec<Vec2> {
        if self.steered() {
            return self.along_control(m);
        }
        let through: Vec<Vec2> = self.through.iter().map(|p| m.apply(*p)).collect();
        if through.len() >= 2 {
            return cubic_through(&through, self.closed);
        }
        // Control points without usable knots: evenly spaced ones, held at both ends.
        let n = self.control.len();
        let degree = self.degree.clamp(1, 3).min(n.saturating_sub(1));
        if degree == 0 {
            return Vec::new();
        }
        let inner = n - degree;
        let knots = (0..n + degree + 1).map(|i| i.saturating_sub(degree).min(inner) as f64).collect();
        let held = Spline { degree, knots, weights: Vec::new(), ..self.clone() };
        if held.steered() { held.along_control(m) } else { Vec::new() }
    }

    fn along_control(&self, m: &Mat3) -> Vec<Vec2> {
        let placed: Vec<Vec2> = self.control.iter().map(|p| m.apply(*p)).collect();
        let length: f64 = placed.windows(2).filter_map(|w| Some(w.first()?.dist(*w.get(1)?))).sum();
        let (Some(lo), Some(hi)) = (self.knots.get(self.degree), self.knots.get(self.control.len())) else { return Vec::new() };
        let n = pieces((length / CHORD_MM).sqrt() * 2.0, 8).saturating_mul(self.degree).min(MAX_POINTS);
        steps(*lo, *hi, n).filter_map(|t| self.at(t, &placed)).collect()
    }

    /// The point at `t`, by repeated blending of the control points round it (de Boor).
    fn at(&self, t: f64, control: &[Vec2]) -> Option<Vec2> {
        let p = self.degree;
        let last = control.len().checked_sub(1)?;
        let span = self.knots.partition_point(|k| *k <= t).saturating_sub(1).clamp(p, last);
        let first = span - p;
        let mut blend: Vec<(Vec2, f64)> = (first..=span)
            .map(|i| {
                let w = self.weights.get(i).copied().unwrap_or(1.0);
                control.get(i).map(|c| (*c * w, w))
            })
            .collect::<Option<_>>()?;
        for round in 1..=p {
            for j in (round..=p).rev() {
                let i = first + j;
                let (from, to) = (*self.knots.get(i)?, *self.knots.get(i + p + 1 - round)?);
                let a = if to > from { (t - from) / (to - from) } else { 0.0 };
                let (before, here) = (*blend.get(j - 1)?, *blend.get(j)?);
                *blend.get_mut(j)? = (before.0 * (1.0 - a) + here.0 * a, before.1 * (1.0 - a) + here.1 * a);
            }
        }
        let (point, w) = *blend.last()?;
        Some(if w.abs() > 1e-300 { point / w } else { point })
    }
}

/// A smooth curve through `points`: between two of them a cubic that leaves each in the direction of its neighbours.
fn cubic_through(points: &[Vec2], closed: bool) -> Vec<Vec2> {
    let n = points.len();
    let at = |i: isize| {
        let len = n as isize;
        let i = if closed { i.rem_euclid(len) } else { i.clamp(0, len - 1) };
        points.get(i as usize).copied().unwrap_or_default()
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = vec![at(0)];
    for i in 0..spans as isize {
        let (a, b) = (at(i), at(i + 1));
        let (leave, arrive) = ((b - at(i - 1)) * 0.5, (at(i + 2) - a) * 0.5);
        let cuts = pieces((a.dist(b) / CHORD_MM).sqrt() * 2.0, 8).min((MAX_POINTS / spans.max(1)).max(1));
        out.extend(steps(0.0, 1.0, cuts).skip(1).map(|t| {
            let (t2, t3) = (t * t, t * t * t);
            a * (2.0 * t3 - 3.0 * t2 + 1.0) + leave * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + arrive * (t3 - t2)
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enlarged(by: f64) -> Mat3 {
        Mat3::scale(by, by)
    }

    #[test]
    fn an_ellipse_stays_round_when_its_block_enlarges_it() {
        let e = Ellipse { center: Vec2::new(1.0, 2.0), major: Vec2::new(3.0, 0.0), ratio: 0.5, start: 0.0, end: TAU };
        assert!(e.whole());
        let (small, large) = (e.points(&enlarged(1.0)), e.points(&enlarged(100.0)));
        assert!(large.len() > small.len());
        for p in large {
            let q = (p / 100.0) - e.center;
            assert!(((q.x / 3.0).powi(2) + (q.y / 1.5).powi(2) - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_steered_curve_is_the_curve_its_control_points_make() {
        // Four control points and held ends: one Bézier piece.
        let control = [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)].map(|(x, y)| Vec2::new(x, y));
        let s = Spline {
            degree: 3,
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            control: control.to_vec(),
            weights: Vec::new(),
            through: Vec::new(),
            closed: false,
        };
        let pts = s.points(&enlarged(1.0));
        assert!(pts.first().is_some_and(|p| p.near(control[0], 1e-9)) && pts.last().is_some_and(|p| p.near(control[3], 1e-9)));
        assert!(pts.iter().any(|p| p.near(Vec2::new(5.0, 7.5), 0.1)));
        // Without its knots it is held at both ends just the same.
        assert_eq!(Spline { knots: Vec::new(), ..s }.points(&enlarged(1.0)).last().copied(), pts.last().copied());
    }

    #[test]
    fn a_curve_given_by_its_points_goes_through_them() {
        let through = [(0.0, 0.0), (5.0, 5.0), (10.0, 0.0), (15.0, 5.0)].map(|(x, y)| Vec2::new(x, y));
        let s = Spline { degree: 3, knots: Vec::new(), control: Vec::new(), weights: Vec::new(), through: through.to_vec(), closed: true };
        let pts = s.points(&enlarged(1.0));
        assert!(through.iter().all(|q| pts.iter().any(|p| p.near(*q, 1e-9))));
        assert!(pts.first().is_some_and(|a| pts.last().is_some_and(|b| a.near(*b, 1e-9))));
    }

    #[test]
    fn a_damaged_curve_comes_to_an_end() {
        let s = Spline { degree: 9, knots: vec![f64::NAN; 4], control: vec![Vec2::ZERO], weights: vec![0.0], through: Vec::new(), closed: true };
        assert!(s.points(&enlarged(1.0)).is_empty());
        let e = Ellipse { center: Vec2::ZERO, major: Vec2::new(f64::INFINITY, 0.0), ratio: f64::NAN, start: 0.0, end: 1.0 };
        assert!(e.points(&enlarged(1.0)).len() <= MAX_POINTS + 1);
    }
}
