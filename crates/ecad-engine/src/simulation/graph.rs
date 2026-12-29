//! What the things of a trial did over time: the rows a person picked, a row made ready to paint, and the graph as a picture file.
//!
//! # Semantics
//! - The trial takes its [`Record`] at every step, of a test too, and after every act. With no rows it takes nothing.
//! - A row is kept by what the project keeps of its thing ([`GraphRow`]), so that the next trial finds it again.
//! - **A row is thinned, and no pulse is lost** ([`trace`]): of more changes than there is room for, the least and the most stay.
//! - What is not known is a gap.
//! - A trial that is over leaves what its rows did ([`Recorded`]), to be read, measured and saved as before ([`Graphed`]).
//!
//! Excluded: how the panel looks and what the mouse does there.

use std::collections::BTreeSet;

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::doc::{Common, Drawing, EntityKind, HAlign, LwPolyline, VAlign};
use ecad_canvas::geom::{PolyVertex, Vec2};
use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::record::{Change, Record, Row, Shown, shown_of};
use ecad_electrical::circuits::simulation::script::Measure;
use ecad_electrical::reports::{Cell, Table, csv};
use ecad_model::Pt;
use serde::{Deserialize, Serialize};

use super::Trial;
use super::things::Kept;
use crate::ProjectError;
use crate::devices::draw::text_entity_with;
use crate::pages::preview::{PreviewView, rasterise};

/// A row of the graph, as it is kept for the next trial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphRow {
    pub thing: Kept,
    /// `None`: whether it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<Measure>,
}

impl GraphRow {
    pub fn new(thing: Kept, shown: Shown) -> GraphRow {
        GraphRow { thing, figure: if let Shown::Figure(of) = shown { Some(of) } else { None } }
    }

    pub fn shown(&self) -> Shown {
        self.figure.map_or(Shown::OnOff, Shown::Figure)
    }
}

impl Trial {
    /// What of `thing` can be a row, the one that says most of it first.
    pub fn can_show(&self, thing: Thing) -> Vec<Shown> {
        shown_of(self.run(), thing)
    }

    /// Has the record these rows and no other. One that is new begins now; one whose thing the drawing has no more is left out.
    pub fn follow_rows(&mut self, rows: &[GraphRow]) {
        let wanted: Vec<(Thing, Shown)> = rows.iter().filter_map(|r| Some((self.thing_of(&r.thing)?, r.shown()))).collect();
        let is_gone = |r: &Row| !wanted.contains(&(r.thing, r.shown));
        let gone: Vec<usize> = self.record.rows().iter().enumerate().filter(|(_, r)| is_gone(r)).map(|(i, _)| i).collect();
        for place in gone.into_iter().rev() {
            self.record.remove(place);
        }
        let Trial { record, named, run, test, .. } = self;
        let run = test.as_ref().map_or(&*run, |t| t.run());
        for (thing, shown) in wanted {
            record.add(run, named, thing, Some(shown));
        }
        record.take(run);
    }

    /// What `rows` did, to be kept when the trial is over. `None`: nothing was recorded of them.
    pub fn recorded(&self, rows: &[GraphRow]) -> Option<Recorded> {
        let place = |row: &GraphRow| {
            let of = self.row_of(row)?;
            Some((row.clone(), self.record.rows().iter().position(|r| (r.thing, r.shown) == (of.thing, of.shown))?))
        };
        let places: Vec<(GraphRow, usize)> = rows.iter().filter_map(place).collect();
        (!places.is_empty()).then(|| Recorded { record: self.record.clone(), places })
    }

    /// Looks at the circuit as it stands now, where something is recorded.
    pub(super) fn note(&mut self) {
        let Trial { record, run, test, .. } = self;
        if !record.rows().is_empty() {
            record.take(test.as_ref().map_or(&*run, |t| t.run()));
        }
    }

    /// Begins the record again with the circuit.
    pub(super) fn record_anew(&mut self) {
        let Trial { record, run, test, .. } = self;
        record.reset(test.as_ref().map_or(&*run, |t| t.run()));
    }
}

/// What the rows of a graph did: of a trial, or of one that is over.
pub trait Graphed {
    /// What the rows did since each was added.
    fn record(&self) -> &Record;

    /// The row of the record that `row` stands for.
    fn row_of(&self, row: &GraphRow) -> Option<&Row>;

    /// `rows` as CSV, a column for each in this order, else as [`Record::to_csv`] has it.
    fn csv(&self, rows: &[GraphRow], excel_safe: bool) -> String {
        let rows: Vec<&Row> = rows.iter().filter_map(|row| self.row_of(row)).collect();
        let times: BTreeSet<u64> = rows.iter().flat_map(|r| r.between(0, u64::MAX)).map(|c| c.at_ms).collect();
        let plain = |text: String| Cell { text, flag: None, said: None };
        let cell = |row: &&Row, ms: u64| {
            let is = row.at(ms).filter(|c| !c.at_least).and_then(|c| c.is);
            plain(is.map(|v| v.to_string()).unwrap_or_default())
        };
        let line = |ms: u64| std::iter::once(plain(ms.to_string())).chain(rows.iter().map(|r| cell(r, ms))).collect();
        let table = |rows_of: Vec<Vec<Cell>>| Table {
            headers: vec![""; rows.len() + 1],
            rows: rows_of,
            names: std::iter::once("time (ms)".to_string()).chain(rows.iter().map(|r| r.title())).map(Some).collect(),
            units: Vec::new(),
        };
        // Only a name can be a formula: a figure below nothing is none. So the names are written guarded, and the figures as they are.
        let names = csv(&table(Vec::new()), excel_safe);
        let whole = csv(&table(times.into_iter().map(line).collect()), false);
        let figures = whole.strip_prefix(csv(&table(Vec::new()), false).as_str()).unwrap_or_default();
        names + figures
    }
}

impl Graphed for Trial {
    fn record(&self) -> &Record {
        &self.record
    }

    fn row_of(&self, row: &GraphRow) -> Option<&Row> {
        let thing = self.thing_of(&row.thing)?;
        self.record.rows().iter().find(|r| r.thing == thing && r.shown == row.shown())
    }
}

/// What the rows of a trial did that is over.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    record: Record,
    /// Where each row is in the record.
    places: Vec<(GraphRow, usize)>,
}

impl Graphed for Recorded {
    fn record(&self) -> &Record {
        &self.record
    }

    fn row_of(&self, row: &GraphRow) -> Option<&Row> {
        let (_, place) = self.places.iter().find(|(kept, _)| kept == row)?;
        self.record.rows().get(*place)
    }
}

/// The least and the most of what `changes` have. `None`: none of them is known. On and off go from 0 to 1.
pub fn range(changes: &[Change], shown: Shown) -> Option<[f64; 2]> {
    if shown == Shown::OnOff {
        return Some([0.0, 1.0]);
    }
    let known = changes.iter().filter_map(|c| c.is);
    known.fold(None, |r: Option<[f64; 2]>, x| Some(r.map_or([x, x], |[lo, hi]| [lo.min(x), hi.max(x)])))
}

/// How high `value` stands between the two of `range`, from 0 to 1. One that never changed stands in the middle.
pub fn height(value: f64, range: [f64; 2]) -> f64 {
    let wide = range[1] - range[0];
    if wide > 0.0 { ((value - range[0]) / wide).clamp(0.0, 1.0) } else { 0.5 }
}

/// The lines a row draws from `from_ms` to `to_ms` over `width`: each a run of places across and values, with a gap between two where
/// nothing is known. `changes` are those of that time ([`Row::between`]), and the last holds until `until_ms`.
pub fn trace(changes: &[Change], [from_ms, to_ms]: [u64; 2], until_ms: u64, width: f64) -> Vec<Vec<[f64; 2]>> {
    let span = to_ms.saturating_sub(from_ms).max(1) as f64;
    let across = |ms: u64| ms.saturating_sub(from_ms) as f64 / span * width;
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut line: Vec<[f64; 2]> = Vec::new();
    let to = |line: &mut Vec<[f64; 2]>, x: f64, value: f64| {
        line.extend(line.last().map(|last| [x, last[1]]));
        line.push([x, value]);
    };
    let end = |line: &mut Vec<[f64; 2]>, x: f64| {
        line.extend(line.last().map(|last| [x, last[1]]));
        std::mem::take(line)
    };
    let mut at = 0;
    while let Some(first) = changes.get(at) {
        // Those that fall on one point across.
        let x = across(first.at_ms);
        let same = changes.iter().skip(at).take_while(|c| across(c.at_ms).floor() == x.floor()).count().max(1);
        let group = changes.get(at..at + same).unwrap_or_default();
        at += same;
        if let [one] = group {
            match one.is {
                Some(value) => to(&mut line, x, value),
                None => out.push(end(&mut line, x)),
            }
            continue;
        }
        let known: Vec<f64> = group.iter().filter_map(|c| c.is).collect();
        let last = group.last().and_then(|c| c.is);
        if let (Some(first), Some([least, most])) = (known.first(), range(group, Shown::Figure(Measure::Value))) {
            to(&mut line, x, *first);
            line.extend([[x, least], [x, most]]);
            line.extend(last.map(|value| [x, value]));
        }
        if last.is_none() {
            out.push(end(&mut line, x));
        }
    }
    out.push(end(&mut line, across(until_ms.min(to_ms))));
    out.retain(|l| !l.is_empty());
    out
}

/// What of the graph goes into its picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub from_ms: u64,
    pub to_ms: u64,
    /// The two cursors, each where it was set.
    pub cursors: [Option<u64>; 2],
    /// What stands over the rows.
    pub title: String,
    pub rows: Vec<ShotRow>,
}

/// One row of it, in words but for its line.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotRow {
    pub name: String,
    pub what: String,
    /// The value at the end, and at each cursor.
    pub values: [String; 3],
    pub range: Option<[f64; 2]>,
    pub lines: Vec<Vec<[f64; 2]>>,
}

/// The picture's width, and that of its lines and of each column of values, in its pixels.
const WIDE: f64 = 1600.0;
const NAME_W: f64 = 250.0;
const VALUE_W: f64 = 110.0;
/// How wide a line of a row is made for ([`trace`]).
pub const SHOT_LINE: f64 = WIDE - NAME_W - 3.0 * VALUE_W - 20.0;
const HEAD: f64 = 56.0;
const FOOT: f64 = 40.0;
const ROW: f64 = 56.0;
/// The highest picture that can be made.
const MOST_HIGH: f64 = 4000.0;
/// A digit's height, large and small.
const LARGE: f64 = 12.0;
const SMALL: f64 = 9.0;
const PAPER: [u8; 3] = [255, 255, 255];
const INK: Rgb = Rgb(33, 37, 41);
const FAINT: Rgb = Rgb(206, 212, 218);
const QUIET: Rgb = Rgb(110, 117, 125);
const ON_OFF: Rgb = Rgb(47, 158, 68);
const FIGURE: Rgb = Rgb(25, 113, 194);
const CURSORS: [Rgb; 2] = [Rgb(224, 49, 49), Rgb(103, 65, 217)];

/// The distance between two marks of a scale `span_ms` long, so that there are some five to ten: 1, 2 or 5 and noughts.
pub fn mark_every(span_ms: u64) -> u64 {
    let least = (span_ms / 10).max(1);
    let ten = 10_u64.pow(least.ilog10());
    [1, 2, 5, 10].into_iter().map(|n| n * ten).find(|step| *step >= least).unwrap_or(10 * ten)
}

/// A drawing of a page whose unit is a pixel.
struct Sheet(Drawing);

impl Sheet {
    fn line(&mut self, points: &[[f64; 2]], wide: f64, ink: Rgb) {
        let vertex = |p: &[f64; 2]| PolyVertex { p: Vec2::new(p[0], p[1]), bulge: 0.0, start_width: wide, end_width: wide };
        let vertices = points.iter().map(vertex).collect();
        let common = Common { color: Color::True(ink), ..Common::default() };
        self.0.add(common, EntityKind::LwPolyline(LwPolyline { vertices, closed: false, const_width: wide, fill: None }));
    }

    fn text(&mut self, text: &str, at: [f64; 2], height: f64, align: HAlign, ink: Rgb) {
        if text.is_empty() {
            return;
        }
        let handle = self.0.new_handle();
        let mut e = text_entity_with(text, Pt::new(at[0], at[1]), height, align, VAlign::Middle, handle, "0");
        e.common.color = Color::True(ink);
        self.0.model.push(e);
    }
}

impl Shot {
    /// The graph as a PNG file, dark on white.
    ///
    /// # Errors
    /// It cannot be drawn.
    pub fn png(&self) -> Result<Vec<u8>, ProjectError> {
        let row = ROW.min((MOST_HIGH - HEAD - FOOT) / self.rows.len().max(1) as f64);
        let high = (HEAD + FOOT + row * self.rows.len() as f64).ceil();
        let mut sheet = Sheet(Drawing::new_metric());
        let (left, right) = (NAME_W, NAME_W + SHOT_LINE);
        let foot = FOOT;
        let head = high - HEAD;
        sheet.text(&self.title, [12.0, high - HEAD / 2.0], LARGE, HAlign::Left, INK);
        let span = self.to_ms.saturating_sub(self.from_ms).max(1);
        let across = |ms: u64| left + ms.saturating_sub(self.from_ms) as f64 / span as f64 * SHOT_LINE;
        let step = mark_every(span);
        let mut mark = self.from_ms.div_ceil(step) * step;
        while mark <= self.to_ms {
            let x = across(mark);
            sheet.line(&[[x, foot], [x, head]], 1.0, FAINT);
            sheet.text(&seconds(mark, step), [x, foot / 2.0], SMALL, HAlign::Center, QUIET);
            mark += step;
        }
        for (i, r) in self.rows.iter().enumerate() {
            let low = head - row * (i + 1) as f64;
            let middle = low + row / 2.0;
            sheet.line(&[[0.0, low], [WIDE, low]], 1.0, FAINT);
            sheet.text(&r.name, [12.0, middle + row * 0.17], LARGE.min(row * 0.3), HAlign::Left, INK);
            sheet.text(&r.what, [12.0, middle - row * 0.2], SMALL.min(row * 0.25), HAlign::Left, QUIET);
            let ink = if r.what.is_empty() || r.range == Some([0.0, 1.0]) { ON_OFF } else { FIGURE };
            for line in &r.lines {
                let place = |p: &[f64; 2]| [left + p[0], low + row * (0.14 + 0.72 * height(p[1], r.range.unwrap_or_default()))];
                sheet.line(&line.iter().map(place).collect::<Vec<_>>(), 2.0, ink);
            }
            for (n, value) in r.values.iter().enumerate() {
                let ink = n.checked_sub(1).and_then(|c| CURSORS.get(c)).copied().unwrap_or(INK);
                sheet.text(value, [right + VALUE_W * (n + 1) as f64, middle], LARGE.min(row * 0.3), HAlign::Right, ink);
            }
        }
        for (cursor, ink) in self.cursors.iter().zip(CURSORS) {
            if let Some(ms) = cursor.filter(|ms| (self.from_ms..=self.to_ms).contains(ms)) {
                sheet.line(&[[across(ms), foot], [across(ms), head]], 2.0, ink);
            }
        }
        // From 1 to `MOST_HIGH` and a pixel.
        let (width, height) = (WIDE as u32, high as u32);
        let view = PreviewView { center: Pt::new(WIDE / 2.0, high / 2.0), height: high };
        let drawn = rasterise(&sheet.0, view, width, height, PAPER, 0.0)?;
        let rgb: Vec<u8> = drawn.rgba.as_chunks::<4>().0.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect();
        let failed = |e: craft_image_codecs::CodecError| ProjectError::refused(e.to_string());
        let image = Image::from_u8(width, height, ChannelLayout::Rgb, rgb).map_err(failed)?;
        encode(&image, Format::Png, &EncodeOptions::default()).map_err(failed)
    }
}

/// `1.25 s`, as fine as marks `step_ms` apart need it.
pub fn seconds(ms: u64, step_ms: u64) -> String {
    let digits = if step_ms.is_multiple_of(1000) { 0 } else { 3 - step_ms.ilog10().min(2) as usize };
    format!("{:.digits$} s", ms as f64 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(at_ms: u64, is: Option<f64>) -> Change {
        Change { at_ms, is, at_least: false }
    }

    #[test]
    fn a_pulse_between_two_pixels_is_drawn_and_what_is_not_known_is_a_gap() {
        // Forty pulses of 5 ms on ten points across: each is seen, and there are not more places than that needs.
        let pulses: Vec<Change> = (0..80).map(|i| change(100 + i * 5, Some(f64::from(u8::from(i % 2 == 0))))).collect();
        let first = std::iter::once(change(0, Some(0.0)));
        let all: Vec<Change> = first.chain(pulses).collect();
        let lines = trace(&all, [0, 10_000], 10_000, 10.0);
        let [line] = lines.as_slice() else { panic!("{lines:?}") };
        assert!(line.iter().any(|p| p[1] == 1.0) && line.len() < 12, "{line:?}");
        assert_eq!((line.first(), line.last()), (Some(&[0.0, 0.0]), Some(&[10.0, 0.0])));

        let gap = [change(0, Some(2.0)), change(400, None), change(600, Some(3.0))];
        assert_eq!(trace(&gap, [0, 1000], 1000, 100.0), [vec![[0.0, 2.0], [40.0, 2.0]], vec![[60.0, 3.0], [100.0, 3.0]]]);
        assert!(trace(&[change(0, None)], [0, 1000], 1000, 100.0).is_empty());
    }

    #[test]
    fn the_marks_of_a_scale_are_round() {
        assert_eq!([500, 2_000, 12_000, 60_000].map(mark_every), [50, 200, 2_000, 10_000]);
        assert_eq!([seconds(1_250, 50), seconds(1_200, 200), seconds(12_000, 2_000)], ["1.25 s", "1.2 s", "12 s"]);
    }
}
