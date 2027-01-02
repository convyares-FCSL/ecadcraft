//! What a person changes of a block's columns and rows: where a size comes from, a size as it is drawn, one made two and two made one.
//!
//! # Semantics
//! - A block with no columns has one, as wide as it is drawn, and so for its rows: it is stored only once more is said of it.
//! - Each change gives a block that keeps every rule ([`TitleBlockLayout::check`]), or says which one it would break and changes nothing.
//! - Where a size that is drawn changes, what lies in the column keeps its share of it and what lies beyond moves along. Where an edge between two
//!   is moved, or two are joined, nothing drawn moves in the block.
//! - `asks` has the size of each on the sheet where there is room for it, which one takes that stops coming from Settings or from what is left.

use super::fit::{NEAR, Span, moved};
use super::{LayoutError, MIN_BOX_MM, TitleBlockLayout, Track, TrackSize};

/// The columns of a block, or its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Columns,
    Rows,
}

/// The size of each of `tracks`, which share `all` millimetres of the block as it is drawn.
fn sizes(tracks: &[Track], all: f64) -> Vec<f64> {
    let to = tracks.iter().skip(1).map(|t| t.from).chain([all]);
    tracks.iter().zip(to).map(|(t, to)| to - t.from).collect()
}

fn thousandth(mm: f64) -> f64 {
    (mm * 1000.0).round() / 1000.0
}

impl TitleBlockLayout {
    /// Its columns or its rows; one for a block that says none.
    pub fn tracks(&self, axis: Axis) -> Vec<Track> {
        let tracks = match axis {
            Axis::Columns => &self.columns,
            Axis::Rows => &self.rows,
        };
        if tracks.is_empty() { vec![Track { from: 0.0, size: TrackSize::Drawn, least: None }] } else { tracks.clone() }
    }

    fn along(&self, axis: Axis) -> f64 {
        match axis {
            Axis::Columns => self.size.0,
            Axis::Rows => self.size.1,
        }
    }

    /// This block with `tracks`, each made `to` millimetres wide or high, and what is in them in its place.
    fn with(&self, axis: Axis, mut tracks: Vec<Track>, to: &[f64]) -> Result<TitleBlockLayout, LayoutError> {
        let was = sizes(&tracks, self.along(axis));
        let mut at = 0.0;
        let mut spans = Vec::with_capacity(tracks.len());
        for ((t, was), to) in tracks.iter_mut().zip(was).zip(to) {
            let from = at;
            at = thousandth(at + to);
            spans.push(Span { drawn: (t.from, t.from + was), now: (from, at), asks: None });
            t.from = from;
        }
        let mut now = self.clone();
        if spans.iter().any(|s| (s.drawn.0 - s.now.0).abs() > NEAR || (s.drawn.1 - s.now.1).abs() > NEAR) {
            let (still, along) = (|p: f64| p, |p: f64| thousandth(moved(&spans, p)));
            for item in &mut now.items {
                match axis {
                    Axis::Columns => item.place(along, still),
                    Axis::Rows => item.place(still, along),
                }
            }
        }
        // One that is as it is drawn says nothing.
        if let [Track { size: TrackSize::Drawn, .. }] = tracks.as_slice() {
            tracks.clear();
        }
        match axis {
            Axis::Columns => (now.size.0, now.columns) = (at, tracks),
            Axis::Rows => (now.size.1, now.rows) = (at, tracks),
        }
        now.check().map(|()| now)
    }

    /// Its tracks, and the size each is drawn with.
    fn drawn(&self, axis: Axis) -> (Vec<Track>, Vec<f64>) {
        let tracks = self.tracks(axis);
        let sizes = sizes(&tracks, self.along(axis));
        (tracks, sizes)
    }

    /// This block with the size of track `i` from `size`. The one that took what is left is as it is drawn from then on, when `i` takes that.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn track_from(&self, axis: Axis, i: usize, size: TrackSize, asks: &[f64]) -> Result<TitleBlockLayout, LayoutError> {
        let (mut tracks, mut to) = self.drawn(axis);
        for (k, (t, mm)) in tracks.iter_mut().zip(&mut to).enumerate() {
            let now = match t.size {
                _ if k == i => size,
                TrackSize::Rest if size == TrackSize::Rest => TrackSize::Drawn,
                as_it_was => as_it_was,
            };
            if now == t.size {
                continue;
            }
            (t.size, t.least) = (now, None);
            if now == TrackSize::Drawn {
                *mm = asks.get(k).copied().filter(|a| *a >= MIN_BOX_MM).unwrap_or(*mm);
            }
        }
        self.with(axis, tracks, &to)
    }

    /// This block with track `i` drawn `mm` wide or high.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn track_drawn(&self, axis: Axis, i: usize, mm: f64) -> Result<TitleBlockLayout, LayoutError> {
        let (tracks, mut to) = self.drawn(axis);
        if let Some(size) = to.get_mut(i) {
            *size = mm.max(MIN_BOX_MM);
        }
        self.with(axis, tracks, &to)
    }

    /// This block with column `i`, which takes what is left, left out below `least` millimetres, or never.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn column_least(&self, i: usize, least: Option<f64>) -> Result<TitleBlockLayout, LayoutError> {
        let (mut tracks, to) = self.drawn(Axis::Columns);
        if let Some(t) = tracks.get_mut(i) {
            t.least = least;
        }
        self.with(Axis::Columns, tracks, &to)
    }

    /// This block with track `i` made two in its middle. The second is as it is drawn; the first goes on taking what is left if it did, and is as
    /// it is drawn if its size came from Settings.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn track_split(&self, axis: Axis, i: usize, asks: &[f64]) -> Result<TitleBlockLayout, LayoutError> {
        let first = match self.tracks(axis).get(i).map(|t| t.size) {
            Some(size) if size.is_of_row().is_some() => self.track_from(axis, i, TrackSize::Drawn, asks)?,
            _ => self.clone(),
        };
        let (mut tracks, mut to) = first.drawn(axis);
        if let (Some(from), Some(size)) = (tracks.get(i).map(|t| t.from), to.get(i).copied()) {
            let half = (size / 2.0).round().clamp(MIN_BOX_MM, size);
            tracks.insert(i + 1, Track { from: from + half, size: TrackSize::Drawn, least: None });
            to.splice(i..=i, [half, size - half]);
        }
        first.with(axis, tracks, &to)
    }

    /// This block with track `i` joined to the one before it, or the first to the one after it: as they are drawn, or taking what is left if one of
    /// them did.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn track_joined(&self, axis: Axis, i: usize) -> Result<TitleBlockLayout, LayoutError> {
        let (mut tracks, mut to) = self.drawn(axis);
        let second = i.max(1);
        if second < tracks.len() {
            let (gone, more) = (tracks.remove(second), to.remove(second));
            if let (Some(t), Some(size)) = (tracks.get_mut(second - 1), to.get_mut(second - 1)) {
                *size += more;
                match (t.size, gone.size) {
                    (TrackSize::Rest, _) => {}
                    (_, TrackSize::Rest) => (t.size, t.least) = (gone.size, gone.least),
                    _ => t.size = TrackSize::Drawn,
                }
            }
        }
        self.with(axis, tracks, &to)
    }

    /// This block with the edge before track `i` at `at`, in its own millimetres, between its two neighbours.
    ///
    /// # Errors
    /// The rule it would break.
    pub fn track_edge(&self, axis: Axis, i: usize, at: f64) -> Result<TitleBlockLayout, LayoutError> {
        let (mut tracks, to) = self.drawn(axis);
        let lo = i.checked_sub(1).and_then(|k| tracks.get(k)).map(|t| t.from + MIN_BOX_MM);
        let hi = tracks.get(i).zip(to.get(i)).map(|(t, size)| t.from + size - MIN_BOX_MM);
        if let (Some(lo), Some(hi), Some(t)) = (lo, hi, tracks.get_mut(i)) {
            t.from = at.max(lo).min(hi);
        }
        let as_drawn = sizes(&tracks, self.along(axis));
        self.with(axis, tracks, &as_drawn)
    }
}
