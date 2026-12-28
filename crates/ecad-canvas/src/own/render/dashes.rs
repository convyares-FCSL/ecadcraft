// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Dashes: where a line type's pattern falls along a line.
//!
//! # Semantics
//! - A line shorter than one repeat of the pattern is drawn whole. A longer one has the pattern centred on it, so it
//!   starts and ends alike; the first dash starts where the line does and the last ends where it does.
//! - Round a closed line the pattern is stretched to a whole number of repeats from its start.
//! - A pattern that starts with a gap leaves room for a piece of dash at each end where there is some.
//! - A pattern of gaps only draws nothing.

use super::Room;
use crate::own::doc::Linetype;
use crate::own::geom::Vec2;

/// How a pattern is laid along a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Layout {
    /// Centred.
    Open,
    /// Stretched round it.
    Closed,
}

/// The most repeats on one line on the screen; a longer line is drawn whole. In print there is no such limit.
const MAX_REPEATS: f64 = 50_000.0;

/// The most dashes, gaps and dots of one line.
const MAX_ELEMENTS: f64 = 2_000_000.0;

/// A line type at its scale, as one shape is drawn with it.
#[derive(Clone, Copy)]
pub(super) struct Dashes<'a> {
    pub linetype: &'a Linetype,
    pub scale: f64,
    /// A pattern shorter than this is drawn as a solid line; 0 in print.
    pub smallest: f64,
}

impl Dashes<'_> {
    /// The pattern at its scale; `None` when it is drawn solid whatever the line's length.
    fn pattern(&self) -> Option<Vec<f64>> {
        let scale = if self.scale.is_finite() && self.scale > 0.0 { self.scale } else { 1.0 };
        let total = self.linetype.pattern_length() * scale;
        (total > 1e-12 && total >= self.smallest).then(|| self.linetype.pattern.iter().map(|d| d * scale).collect())
    }

    /// The drawn stretches of a line `len` long, as start and end along it, equal for a dot; `None`: all of it.
    pub(super) fn along(&self, len: f64, how: Layout, room: &mut Room) -> Option<Vec<(f64, f64)>> {
        if !self.linetype.pattern.is_empty() && self.linetype.pattern.iter().all(|d| *d < 0.0) {
            return Some(Vec::new());
        }
        let pattern = self.pattern().filter(|_| len > 0.0 && len.is_finite())?;
        let period: f64 = pattern.iter().map(|d| d.abs()).sum();
        if len < period || (self.smallest > 0.0 && len / period > MAX_REPEATS) {
            return None;
        }
        let elements = (len / period + 3.0) * pattern.len() as f64;
        if elements > MAX_ELEMENTS || !room.dashes(elements as usize) {
            room.undashed += 1;
            return None;
        }
        Some(match how {
            Layout::Closed => closed(len, &pattern, period),
            Layout::Open if pattern.first().is_some_and(|d| *d < 0.0) => gap_first(len, &pattern, period),
            Layout::Open => open(len, &pattern, period),
        })
    }

    /// The pieces of the line `pts` that are drawn, a dot as one point; `None`: all of it.
    pub(super) fn cut(&self, pts: &[Vec2], how: Layout, room: &mut Room) -> Option<Vec<Vec<Vec2>>> {
        let len = pts.iter().zip(pts.iter().skip(1)).map(|(a, b)| a.dist(*b)).sum();
        self.along(len, how, room).map(|ranges| cut(pts, &ranges))
    }
}

/// The dashes and dots of one repeat: where each starts and how long it is.
fn drawn(pattern: &[f64]) -> Vec<(f64, f64)> {
    let mut at = 0.0;
    let mut out = Vec::new();
    for d in pattern {
        if *d >= 0.0 {
            out.push((at, *d));
        }
        at += d.abs();
    }
    out
}

fn closed(len: f64, pattern: &[f64], period: f64) -> Vec<(f64, f64)> {
    let n = (len / period).round().max(1.0);
    let stretch = len / (n * period);
    let mut out = Vec::new();
    for k in -1..=(n as i64) {
        for (start, dash) in drawn(pattern) {
            let from = k as f64 * period * stretch + start * stretch;
            let to = from + dash * stretch;
            if dash == 0.0 {
                if (0.0..len).contains(&from) {
                    out.push((from, from));
                }
            } else if to.min(len) > from.max(0.0) {
                out.push((from.max(0.0), to.min(len)));
            }
        }
    }
    out
}

fn open(len: f64, pattern: &[f64], period: f64) -> Vec<(f64, f64)> {
    let drawn = drawn(pattern);
    let first = pattern.first().copied().unwrap_or(0.0);
    // A length at a multiple of the period: 6.0 / 3 is 2, not 1.
    let n = (len / period + 1e-9).floor();
    let before = (n * period + first - len) / 2.0;
    let count = n as usize * drawn.len() + 1;
    let repeats = (0..=n as usize).flat_map(|k| drawn.iter().map(move |(start, dash)| (k as f64 * period + start - before, *dash)));
    let mut out: Vec<(f64, f64)> = repeats.take(count).map(|(from, dash)| (from, from + dash)).collect();
    // The ends are dashes to the very end, or dots on it.
    if let Some(start) = out.first_mut() {
        *start = (0.0, if first == 0.0 { 0.0 } else { start.1 });
    }
    if let Some(end) = out.last_mut() {
        *end = (if first == 0.0 { len } else { end.0 }, len);
    }
    out
}

/// An open line with a pattern that starts with a gap.
fn gap_first(len: f64, pattern: &[f64], period: f64) -> Vec<(f64, f64)> {
    let first = pattern.first().copied().unwrap_or(0.0);
    let n = (len / period + 1e-9).floor();
    let x = (len - n * period + first) / 2.0;
    let mut out = Vec::new();
    if x < 0.0 {
        let p0 = (n * period + first - len) / 2.0;
        let mut u = 0.0;
        for _ in 0..(n as usize + 2) {
            for &e in pattern {
                let (a, b) = (u, u + e.abs());
                u = b;
                if e < 0.0 {
                    continue;
                }
                let b = b.min(p0 + len);
                if b > a.max(p0) || (e == 0.0 && (p0..=p0 + len).contains(&a)) {
                    out.push((a.max(p0) - p0, b - p0));
                }
            }
        }
    } else {
        out.push((0.0, x));
        let mut pos = x;
        let whole = pattern.iter().cycle().take(pattern.len() * (n as usize).saturating_sub(1));
        for &e in pattern.iter().skip(1).chain(whole) {
            if e >= 0.0 {
                out.push((pos, pos + e));
            }
            pos += e.abs();
        }
        if x > 0.0 {
            out.push((pos, (pos + 2.0 * x).min(len)));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The pieces of `pts` over `ranges` (in order along it), a dot as a single point.
fn cut(pts: &[Vec2], ranges: &[(f64, f64)]) -> Vec<Vec<Vec2>> {
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    cum.push(0.0);
    for w in pts.windows(2) {
        acc += w.first().zip(w.get(1)).map(|(a, b)| a.dist(*b)).unwrap_or(0.0);
        cum.push(acc);
    }
    let last = pts.len().saturating_sub(1).max(1);
    // The point `s` along, and the index of the first vertex past it.
    let at = |s: f64| -> (Vec2, usize) {
        let j = cum.partition_point(|&c| c <= s).clamp(1, last);
        let (Some(&a), Some(&b), Some(&ca), Some(&cb)) = (pts.get(j - 1), pts.get(j), cum.get(j - 1), cum.get(j)) else {
            return (pts.first().copied().unwrap_or(Vec2::ZERO), j);
        };
        let t = if cb > ca { ((s - ca) / (cb - ca)).clamp(0.0, 1.0) } else { 0.0 };
        (a + (b - a) * t, j)
    };
    let mut out = Vec::with_capacity(ranges.len());
    for &(s0, s1) in ranges {
        let (p, j) = at(s0);
        if s1 <= s0 {
            out.push(vec![p]);
            continue;
        }
        let mut piece = vec![p];
        let mut k = j;
        while let (Some(&c), Some(&q)) = (cum.get(k), pts.get(k)) {
            if c >= s1 {
                break;
            }
            piece.push(q);
            k += 1;
        }
        piece.push(at(s1).0);
        out.push(piece);
    }
    out
}
