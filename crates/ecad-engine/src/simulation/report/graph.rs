//! The graph of a test on its page: a row for each thing under one scale of time, everything black.

use ecad_canvas::doc::HAlign;
use ecad_electrical::checks::Sentence;
use ecad_electrical::circuits::simulation::printed::{counted, measured_time, plain, strong};
use ecad_electrical::circuits::simulation::record::Shown;
use ecad_electrical::circuits::simulation::script::Measure;
use ecad_electrical::language::Prints;

use super::sheets::{FRAME, RULE, Sheets, TRACE};
use super::test::TestPages;
use crate::simulation::beside::{KeptGraph, KeptRow};
use crate::simulation::graph::{height, mark_every, range, seconds, trace};

/// How high a row is, as so many rows of a table.
const ROW: f64 = 2.3;
/// Where the scale of a row ends and its line begins, and where that ends, as parts of the width.
const SCALE: f64 = 0.215;
const LINE: f64 = 0.225;
const END: f64 = 0.97;
/// Places across for each millimetre: finer than a line is wide.
const FINE: f64 = 8.0;
/// How far a line stays from the edges of its row, as a part of its height.
const INSIDE: f64 = 0.2;

fn number(x: f64) -> String {
    ((x * 100.0).round() / 100.0 + 0.0).to_string()
}

/// What the edges of a row's scale say, the lower one first.
fn ends(row: &KeptRow, on: &str, off: &str) -> Option<([f64; 2], [String; 2])> {
    let own = range(&row.changes(), row.shown())?;
    Some(match row.figure {
        None => (own, [off.to_string(), on.to_string()]),
        // From a stand to the full speed, whatever of it was seen.
        Some(Measure::Speed) => ([own[0].min(0.0), own[1].max(100.0)], [number(own[0].min(0.0)), number(own[1].max(100.0))]),
        Some(Measure::Amps | Measure::Volts | Measure::Value) if own[0] == own[1] => (own, [String::new(), String::new()]),
        Some(Measure::Amps | Measure::Volts | Measure::Value) => (own, own.map(number)),
    })
}

impl TestPages<'_, '_> {
    /// The graph, and the step that failed at the time it did.
    pub(super) fn graph(&mut self, graph: &KeptGraph, failed: Option<(usize, u64)>) {
        let lang = self.lang;
        let high = self.on.row * ROW;
        let foot = self.on.row;
        // The heading with one row and the scale at least.
        self.need(2.0 * self.on.row + high + foot + self.on.row);
        self.heading(lang.say("Graph"));
        // A little more, so that what changed at the very end is seen.
        let until = graph.until_ms + graph.until_ms / 30 + 1;
        let mut at = 0;
        while at < graph.rows.len() {
            let label = if failed.is_some() { self.on.row } else { 0.0 };
            let room = self.room() - foot - label;
            let fit = ((room / high).floor() as usize).clamp(1, graph.rows.len() - at);
            if room < high {
                self.break_page();
                continue;
            }
            self.on.y -= label;
            self.rows(graph.rows.get(at..at + fit).unwrap_or_default(), [graph.until_ms, until], failed);
            at += fit;
        }
        let mut notes = Vec::new();
        if graph.is_coarser() {
            notes.push(
                lang.say("The lines are drawn coarser than they were recorded; the highest and the lowest of each moment are there.").to_string(),
            );
        }
        if let Some(from) = graph.from_ms() {
            notes.push(
                lang.said(&Sentence::new("The graph begins at {time}: what was before was more than is kept.").with("time", measured_time(from))),
            );
        }
        if graph.left_out > 0 {
            notes.push(counted(
                lang,
                graph.left_out,
                "1 more device of the test is not in the graph.",
                "{n} more devices of the test are not in the graph.",
            ));
        }
        if !notes.is_empty() {
            self.paragraph(&[plain(notes.join(" "))]);
        }
    }

    /// `end`: when the test was over, `until`: where the scale ends.
    fn rows(&mut self, rows: &[KeptRow], [end, until]: [u64; 2], failed: Option<(usize, u64)>) {
        let lang = self.lang;
        let (left, wide, high) = (self.on.left, self.on.wide(), self.on.row * ROW);
        let (from, to) = (left + LINE * wide, left + END * wide);
        let across = |ms: u64| from + ms as f64 / until as f64 * (to - from);
        let (top, low) = (self.on.y, self.on.y - high * rows.len() as f64);
        let step = mark_every(until);
        // As many marks as have room for what stands under them.
        let small = self.on.body.plain.clone();
        let widest = small.wide(&seconds(until, step)) + 2.0;
        let every = (widest / ((to - from) * step as f64 / until as f64)).ceil().max(1.0) as u64 * step;
        let mut mark = 0;
        while mark <= until {
            let x = across(mark);
            self.on.dots(x, [low, top]);
            self.on.text([x, low - self.on.row * 0.5], &small, &seconds(mark, step), HAlign::Center);
            mark += every;
        }
        let [on, off] = ["on", "off"].map(|word| lang.say(word).to_string());
        for row in rows {
            let (high_at, low_at) = (self.on.y - high * INSIDE, self.on.y - high * (1.0 - INSIDE));
            let middle = f64::midpoint(high_at, low_at);
            let what = what(row).map(|(word, unit)| [lang.say(word), unit].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", "));
            let line = self.on.body.line();
            let scale = ends(row, &on, &off).map(|(_, words)| words.iter().map(|word| small.wide(word)).fold(0.0, f64::max));
            let room = SCALE * wide - scale.unwrap_or(0.0) - 2.0;
            let names = Sheets::lines(&self.on.body, &[strong(row.name.clone())], room);
            let more = what.map(|what| Sheets::lines(&self.on.body, &[plain(what)], room)).unwrap_or_default();
            // As many lines as the row has room for.
            let most = (high / line).floor().max(1.0) as usize;
            let all: Vec<_> = names.into_iter().chain(more).take(most).collect();
            let size = self.on.body.clone();
            self.on.write([left, middle + line * (all.len() - 1) as f64 / 2.0], &size, &all);
            if let Some((range, [least, highest])) = ends(row, &on, &off) {
                self.on.text([left + SCALE * wide, low_at], &small, &least, HAlign::Right);
                self.on.text([left + SCALE * wide, high_at], &small, &highest, HAlign::Right);
                let fine = (to - from) * FINE;
                for line in trace(&row.changes(), [0, until], end, fine) {
                    let place = |p: &[f64; 2]| [from + p[0] / FINE, low_at + height(p[1], range) * (high_at - low_at)];
                    self.on.line(&line.iter().map(place).collect::<Vec<_>>(), TRACE);
                }
            } else {
                self.on.text([from, middle], &small, lang.say("not known"), HAlign::Left);
            }
            self.on.y -= high;
        }
        self.on.rule([from, low], [to, low], RULE);
        if let Some((step, ms)) = failed {
            let x = across(ms.min(until));
            self.on.dashes(x, [low, top], FRAME);
            let words = lang.said(&Sentence::new("step {n}").with("n", step));
            let type_ = self.on.body.strong.clone();
            let mark = type_.draw.mm * 1.4;
            let whole = mark + type_.wide(&words);
            // Over the line, and inside the frame.
            let begin = (x - whole / 2.0).clamp(from, self.on.right - whole);
            let y = top + self.on.row * 0.5;
            self.on.cross([begin, y], type_.draw.mm);
            self.on.text([begin + mark, y], &type_, &words, HAlign::Left);
        }
        self.on.y = low - self.on.row;
    }
}

/// What a row shows of its thing, where that is a figure.
fn what(row: &KeptRow) -> Option<(&'static str, &str)> {
    match row.shown() {
        Shown::OnOff => None,
        Shown::Figure(Measure::Amps) => Some(("amps", &row.unit)),
        Shown::Figure(Measure::Volts) => Some(("volts", &row.unit)),
        Shown::Figure(Measure::Speed) => Some(("speed", &row.unit)),
        Shown::Figure(Measure::Value) => Some(("value", &row.unit)),
    }
}
