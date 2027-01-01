//! The pages of one test: its head, its steps, what else happened and its graph.
//!
//! # Semantics
//! - What is done stands with the checks that belong to it in one frame, that is not torn apart where a page has room for all of it.
//! - The head stands on every page of the test.
//! - Of a test that goes through its steps several times the first time is told, and the last or the one that failed. The page says so.
//! - A test that did not run has its steps too, with nothing beside them.

use ecad_canvas::doc::HAlign;
use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_simulation::model::Names;
use ecad_simulation::printed::{self as words, Run, measured_time, plain, strong};
use ecad_simulation::script::{Noted, Outcome, Step, StepResult};

use super::places::{Places, Spot};
use super::sheets::{FAINT, Sheets};
use super::{Entered, Report, Standing};
use crate::simulation::beside::Found;
use crate::simulation::drawn::Drawn;
use crate::simulation::results::Since;

/// Where the columns of the steps begin, as parts of the width.
const NUMBER: f64 = 0.042;
const WORDS: f64 = 0.055;
const CHECK: f64 = 0.085;
const WHERE: f64 = 0.44;
const ALLOWED: f64 = 0.525;
const TOOK: f64 = 0.715;
const AT: f64 = 0.795;
const RESULT: f64 = 0.875;
/// How wide the edge of a block is where something is done, in millimetres.
const EDGE: f64 = 1.2;
/// The same of what else happened, and of the facts under the title.
const ABOUT: f64 = 0.09;
const ABOUT_WHERE: f64 = 0.33;
const WHAT: f64 = 0.41;
const FACT: f64 = 0.13;
const SECOND: f64 = 0.5;
const SECOND_FACT: f64 = 0.61;

/// What a row says at its right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Came {
    Nothing,
    Done,
    Ok,
    Failed,
    NotReached,
}

/// A step as a row.
struct Row {
    number: usize,
    is_bar: bool,
    words: Vec<Run>,
    note: Option<String>,
    place: String,
    allowed: String,
    took: String,
    at: String,
    came: Came,
    /// Of the one that failed.
    why: Vec<Vec<Run>>,
}

/// The pages of a test being filled.
pub(super) struct TestPages<'a, 'b> {
    pub(super) on: Sheets<'a>,
    pub(super) lang: Language,
    of: &'b Entered,
    report: &'b Report,
    /// Its number, and how many tests there are.
    place: [usize; 2],
    /// How many pages it has, once that is known.
    pages: usize,
    /// The last step under each heading of steps, once those are known, and as they come.
    known: Vec<usize>,
    ends: Vec<usize>,
    doc: &'a ecad_model::Document,
    drawn: &'b Drawn,
}

impl<'a, 'b> TestPages<'a, 'b> {
    pub(super) fn new(
        on: Sheets<'a>, (doc, drawn): (&'a ecad_model::Document, &'b Drawn), (of, report): (&'b Entered, &'b Report), place: [usize; 2],
        (pages, known): (usize, Vec<usize>),
    ) -> Self {
        TestPages { on, lang: Language::of(doc), of, report, place, pages, known, ends: Vec::new(), doc, drawn }
    }

    /// The names of the drawing it ran on. `None`: that is another now, and does not say what was called so then.
    fn names(&self) -> Option<&dyn Names> {
        (!matches!(self.of.stands, Standing::Outdated { since: Since::Drawing, .. })).then(|| self.drawn.names())
    }

    /// How much is left of the page.
    pub(super) fn room(&self) -> f64 {
        self.on.left_over()
    }

    /// Goes on on the next page.
    pub(super) fn break_page(&mut self) {
        self.on.new_page();
        self.head();
    }

    /// Goes on on the next page where so much has no room on this one. Whether it did.
    pub(super) fn need(&mut self, high: f64) -> bool {
        let is_full = !self.on.has(high);
        if is_full {
            self.break_page();
        }
        is_full
    }

    pub(super) fn heading(&mut self, words: &str) {
        let of = self.on.heading.strong.clone();
        self.on.y -= self.on.row * 1.1;
        self.on.text([self.on.left, self.on.y], &of, words, HAlign::Left);
        self.on.y -= self.on.row * 0.9;
    }

    /// Words over the whole width.
    pub(super) fn paragraph(&mut self, words: &[Run]) {
        let size = self.on.body.clone();
        for line in Sheets::lines(&size, words, self.on.wide()) {
            self.need(size.line());
            self.on.write([self.on.left, self.on.y - size.line() / 2.0], &size, &[line]);
            self.on.y -= size.line();
        }
        self.on.y -= self.on.row * 0.3;
    }

    /// All of it, and the last step under each heading of steps.
    pub(super) fn fill(mut self, places: &mut Places<'_>) -> (Sheets<'a>, Vec<usize>) {
        self.head();
        let of = self.of;
        let outcome = of.outcome();
        // A thing can be elsewhere in the drawing that the test ran on.
        let is_elsewhere = matches!(of.stands, Standing::Outdated { since: Since::Drawing, .. });
        let mut spot = |what: &ecad_simulation::held::Held| if is_elsewhere { None } else { places.of(what) };
        let steps = &of.script.steps;
        let rounds = self.rounds(outcome);
        for (nth, round) in rounds.iter().enumerate() {
            let results = outcome.map(|o| o.steps.get(round * steps.len()..(round + 1) * steps.len()).unwrap_or_default()).unwrap_or_default();
            let began = round.checked_mul(steps.len()).and_then(|n| n.checked_sub(1)).and_then(|last| outcome?.steps.get(last)?.at_ms).unwrap_or(0);
            let rows = self.rows_of(steps, results, began, &mut spot);
            let title = if of.script.repeat > 1 {
                let sentence = Sentence::new("Steps, time {n} of {all}").with("n", round + 1).with("all", of.script.repeat);
                self.lang.said(&sentence)
            } else {
                self.lang.say("Steps").to_string()
            };
            self.steps(&title, &rows);
            let next = rounds.get(nth + 1).copied().unwrap_or(round + 1);
            if next > round + 1 {
                self.on.y -= self.on.row * 0.5;
                let sentence = Sentence::new("Times {from} to {to} went as expected and are not listed.").with("from", round + 2).with("to", next);
                self.paragraph(&[plain(self.lang.said(&sentence))]);
            }
        }
        if is_elsewhere {
            let words = self.lang.say("The drawing was changed after this run, so the places of its devices are left empty.").to_string();
            self.on.y -= self.on.row * 0.4;
            self.paragraph(&[plain(words)]);
        }
        if let Some(outcome) = outcome {
            self.notices(outcome, places, is_elsewhere);
            let failed = outcome.steps.iter().position(|step| step.ok == Some(false));
            let failed = failed.and_then(|i| Some((i.checked_rem(steps.len())? + 1, outcome.steps.get(i)?.at_ms?)));
            if self.report.graphs {
                match of.beside().and_then(|beside| beside.graph.as_ref()) {
                    Some(graph) => self.graph(graph, failed),
                    None => {
                        self.on.y -= self.on.row * 0.5;
                        self.paragraph(&[plain(self.lang.say("No graph was kept of this run.").to_string())]);
                    }
                }
            }
        }
        (self.on, self.ends)
    }

    /// The times through the steps that are told.
    fn rounds(&self, outcome: Option<&Outcome>) -> Vec<usize> {
        let all = self.of.script.repeat as usize;
        let last = match (outcome, self.of.script.steps.len()) {
            (Some(outcome), steps) if steps > 0 => {
                outcome.steps.iter().position(|step| step.ok == Some(false)).map_or(all.saturating_sub(1), |failed| failed / steps)
            }
            (Some(_) | None, _) => 0,
        };
        if last == 0 { vec![0] } else { vec![0, last] }
    }

    /// The number of the test, its name, how it stands, and what is to know of its run.
    fn head(&mut self) {
        let (lang, of) = (self.lang, self.of);
        let [n, all] = self.place;
        let page = self.on.count();
        let above = if page == 1 {
            Sentence::new("Test {n} of {all}").with("n", n).with("all", all)
        } else {
            Sentence::new("Test {n} of {all}, continued: page {page} of {pages}")
                .with("n", n)
                .with("all", all)
                .with("page", page)
                .with("pages", self.pages.max(page))
        };
        let size = self.on.body.clone();
        self.on.text([self.on.left, self.on.y - self.on.row * 0.5], &size.plain, &lang.said(&above), HAlign::Left);
        let mark = self.mark();
        let title = self.on.title.clone();
        let lines = Sheets::lines(&title, &[strong(words::named(lang, &of.script.test))], self.on.wide() - mark - 4.0);
        self.on.y -= self.on.row * 1.1 + title.line() / 2.0;
        self.on.write([self.on.left, self.on.y], &title, &lines);
        self.on.y -= title.line() * (lines.len().max(1) as f64 - 0.5);
        if let Some(notes) = of.script.notes.as_ref().filter(|notes| page == 1 && !notes.trim().is_empty()) {
            let lines = Sheets::lines(&size, &[plain(notes.replace(['\n', '\r'], " "))], self.on.wide());
            for line in lines {
                self.on.write([self.on.left, self.on.y - size.line() / 2.0], &size, &[line]);
                self.on.y -= size.line();
            }
        }
        self.on.y -= self.on.row * 0.4;
        self.facts();
    }

    /// The mark at the upper right: how it stands. How wide that is.
    fn mark(&mut self) -> f64 {
        let (words, sign) = match &self.of.stands {
            Standing::Passed => ("PASSED", Some(true)),
            Standing::Failed => ("FAILED", Some(false)),
            Standing::Outdated { since, .. } => (super::old(*since), None),
            Standing::NotRun { .. } => ("NOT RUN", None),
            Standing::RunsFirst => ("RUNS FIRST", None),
        };
        let (right, top) = (self.on.right, self.on.y);
        self.on.mark([right, top], self.lang.say(words), sign)
    }

    /// When it ran, on what, how long, and how it began.
    fn facts(&mut self) {
        let (lang, of) = (self.lang, self.of);
        let steps = of.script.steps.len();
        let whole = |n: usize| words::counted(lang, n, "1 step", "{n} steps");
        let mut left: Vec<(&str, String)> = Vec::new();
        let mut right: Vec<(&str, String)> = Vec::new();
        match (&of.stands, of.ran()) {
            (Standing::Passed | Standing::Failed | Standing::Outdated { .. }, Some((ran, _))) => {
                let revision = Some(ran.on.revision.as_str()).filter(|rev| *rev != "-" && !rev.is_empty());
                let revision = revision.map_or_else(
                    || lang.say("no revision issued yet").to_string(),
                    |rev| lang.said(&Sentence::new("Revision {rev}").with("rev", rev)),
                );
                left.extend([("Ran on", words::day_and_time(self.doc, &super::moment(ran.when_ms))), ("Drawing", revision)]);
                if let Some(outcome) = of.outcome() {
                    let all = outcome.steps.len();
                    let done = outcome.steps.iter().filter(|step| step.ok.is_some()).count();
                    let count =
                        if done == all { whole(all) } else { lang.said(&Sentence::new("{n} of {all} steps").with("n", done).with("all", all)) };
                    right.push(("Took", format!("{}, {count}", measured_time(outcome.took_ms))));
                }
            }
            (Standing::NotRun { .. } | Standing::RunsFirst, _) | (_, None) => left.push(("Steps", whole(steps))),
        }
        right.push(("Began", words::begins_otherwise(lang, &of.setup(), &self.report.settings, self.names())));
        if let Standing::Outdated { since, passed } = &of.stands {
            let day = of.ran().map(|(ran, _)| words::day(self.doc, &super::moment(ran.when_ms))).unwrap_or_default();
            left.push(("Result then", super::old_result(lang, *since, *passed, &day)));
        }
        if let Standing::NotRun { why } = &of.stands {
            let why: Vec<String> = why.iter().map(|why| lang.said(why)).collect();
            left.push(("Why", if why.is_empty() { lang.say("there is no result yet").to_string() } else { why.join("; ") }));
        }
        let wide = self.on.wide();
        let begin = self.on.y;
        let ends = [(left, 0.0, FACT, SECOND), (right, SECOND, SECOND_FACT, 1.0)].map(|(facts, label, value, end)| {
            self.on.y = begin;
            for (name, is) in facts {
                self.on.fact([label * wide, value * wide, end * wide - 2.0], lang.say(name), &is);
            }
            self.on.y
        });
        self.on.y = ends[0].min(ends[1]);
    }

    fn rows_of(
        &self, steps: &[Noted], results: &[StepResult], began_ms: u64, spot: &mut dyn FnMut(&ecad_simulation::held::Held) -> Option<Spot>,
    ) -> Vec<Row> {
        let lang = self.lang;
        let mut last = began_ms;
        let mut out = Vec::new();
        for (i, noted) in steps.iter().enumerate() {
            let result = results.get(i);
            let is_bar = !matches!(noted.step, Step::Check(_));
            let place = noted.step.what().and_then(&mut *spot);
            let at = result.and_then(|r| r.at_ms);
            let took = at.map(|at| at - last.min(at));
            last = at.unwrap_or(last);
            let came = match result.map(|r| r.ok) {
                None => Came::Nothing,
                Some(None) => Came::NotReached,
                Some(Some(false)) => Came::Failed,
                Some(Some(true)) if is_bar => Came::Done,
                Some(Some(true)) => Came::Ok,
            };
            out.push(Row {
                number: i + 1,
                is_bar,
                words: words::step(lang, &noted.step, self.names()),
                note: noted.note.clone().filter(|note| !note.trim().is_empty()),
                allowed: if let Step::Check(check) = &noted.step { words::allowed(lang, check) } else { String::new() },
                // What takes no time needs no figure.
                took: took.filter(|ms| !is_bar || *ms > 0).map(measured_time).unwrap_or_default(),
                at: at.map(measured_time).unwrap_or_default(),
                why: if came == Came::Failed { self.why(&noted.step, result, place.as_ref()) } else { Vec::new() },
                place: place.map(|spot| spot.text).unwrap_or_default(),
                came,
            });
        }
        out
    }

    /// What was expected at the step that failed, what was found, and where to look.
    fn why(&self, step: &Step, result: Option<&StepResult>, spot: Option<&Spot>) -> Vec<Vec<Run>> {
        let lang = self.lang;
        let label = |words: &str| plain(format!("{} ", lang.said(&Sentence::new("{name}:").with("name", lang.say(words)))));
        let mut out = Vec::new();
        if let Step::Check(check) = step {
            out.push(std::iter::once(label("Expected")).chain(words::wanted(lang, check)).collect());
        }
        let found = match self.of.beside().and_then(|beside| beside.found.as_ref()) {
            Some(Found::Stood { how, after_ms }) => {
                let after = after_ms.map(|ms| format!(" {}", lang.said(&Sentence::new("after {time}").with("time", measured_time(ms)))));
                vec![label("Found"), strong(how.get(lang).to_string()), plain(after.unwrap_or_default())]
            }
            Some(Found::Refused(why)) => vec![label("Found"), strong(why.get(lang).to_string())],
            None => vec![label("Found"), strong(result.and_then(|r| r.found.clone()).unwrap_or_default())],
        };
        out.push(found);
        if let Some(what) = step.what() {
            let mut look = vec![label("Look at"), strong(what.name.clone())];
            if let Some(spot) = spot {
                if !spot.words.trim().is_empty() {
                    look.push(plain(format!(", {}", spot.words)));
                }
                let place = Sentence::new("page {page}, column {column}, row {row}").with("page", spot.page.as_str());
                let place = place.with("column", spot.column.as_str()).with("row", spot.row.as_str());
                look.push(plain(format!(", {}", lang.said(&place))));
            }
            out.push(look);
        }
        out
    }

    /// The titles over the columns.
    fn heads(&mut self) {
        let wide = self.on.wide();
        let of = self.on.body.strong.clone();
        let y = self.on.y - self.on.row * 0.5;
        for (x, words) in [(WORDS, "Do and expect"), (WHERE, "Where"), (ALLOWED, "Time allowed"), (TOOK, "Took"), (AT, "Done at"), (RESULT, "Result")]
        {
            self.on.text([self.on.left + x * wide, y], &of, self.lang.say(words), HAlign::Left);
        }
        self.on.y -= self.on.row;
        self.on.rule([self.on.left, self.on.y], [self.on.right, self.on.y], self.on.weights.thin);
        self.on.y -= self.on.row * 0.25;
    }

    /// The words of a row in their lines, its note after them, and how high it is.
    fn laid(&self, row: &Row) -> (Vec<Vec<Run>>, Vec<Vec<Run>>, f64) {
        let (size, wide) = (&self.on.body, self.on.wide());
        let from = if row.is_bar { WORDS } else { CHECK };
        let mut lines = Sheets::lines(size, &row.words, (WHERE - from) * wide - 1.5);
        if let Some(note) = &row.note {
            lines.extend(Sheets::lines(size, &[plain(note.clone())], (WHERE - from) * wide - 1.5));
        }
        let time = Sheets::lines(size, &[plain(row.allowed.clone())], (TOOK - ALLOWED) * wide - 1.0);
        let most = lines.len().max(time.len()).max(1);
        let mut high = self.on.row + (most - 1) as f64 * size.line();
        if !row.why.is_empty() {
            let of = |words: &Vec<Run>| Sheets::lines(size, words, (1.0 - CHECK) * wide - 6.0).len();
            high += row.why.iter().map(of).sum::<usize>() as f64 * size.line() + self.on.row * 0.5;
        }
        (lines, time, high)
    }

    fn steps(&mut self, title: &str, rows: &[Row]) {
        self.need(self.on.row * 6.0);
        let last = self.last_under_heading(rows);
        if last < rows.len() && self.of.script.repeat == 1 {
            self.heading_of_steps(1, last);
        } else {
            self.heading(title);
        }
        self.heads();
        if rows.is_empty() {
            let words = words::capital(&self.lang.said(&Sentence::new("it has no steps yet")));
            self.paragraph(&[plain(words)]);
            return;
        }
        let gap = self.on.row * 0.25;
        let mut at = 0;
        while let Some(first) = rows.get(at) {
            let more = rows.iter().skip(at + 1).take_while(|row| !row.is_bar).count();
            let group = rows.get(at..at + 1 + more).unwrap_or_default();
            at += group.len();
            // Checks before anything was done stand under a line of their own.
            let start = if first.is_bar { 0.0 } else { self.on.row };
            let high = start + group.iter().map(|row| self.laid(row).2).sum::<f64>();
            let head = self.on.row * 8.0;
            if !self.on.has(high) && high < self.on.most() - head {
                self.next_page_of_steps(first.number, rows);
            }
            let mut top = self.on.y;
            if start > 0.0 {
                let (y, of) = (self.on.y - self.on.row * 0.5, self.on.body.plain.clone());
                self.on.text([self.on.left + WORDS * self.on.wide(), y], &of, self.lang.say("At the start"), HAlign::Left);
                self.on.y -= self.on.row;
            }
            for (n, row) in group.iter().enumerate() {
                if !self.on.has(self.laid(row).2) && self.on.y < top {
                    self.close(top, first.is_bar);
                    self.next_page_of_steps(row.number, rows);
                    top = self.on.y;
                }
                self.row(row, group.get(n + 1).is_some());
                if let Some(end) = self.ends.last_mut() {
                    *end = row.number;
                }
            }
            self.close(top, first.is_bar);
            self.on.y -= gap;
        }
    }

    /// Begins a new heading of steps: the last that stands under it, or the last of all while that is not known.
    fn last_under_heading(&mut self, rows: &[Row]) -> usize {
        let last = self.known.get(self.ends.len()).copied().unwrap_or(rows.len());
        self.ends.push(rows.len());
        last
    }

    fn heading_of_steps(&mut self, from: usize, to: usize) {
        let title = self.lang.said(&Sentence::new("Steps {from} to {to}").with("from", from).with("to", to));
        self.heading(&title);
    }

    fn next_page_of_steps(&mut self, from: usize, rows: &[Row]) {
        self.break_page();
        let last = self.last_under_heading(rows);
        self.heading_of_steps(from, last);
        self.heads();
    }

    /// The frame round a block that began at `top`, with its strong edge.
    fn close(&mut self, top: f64, is_bar: bool) {
        let (left, right, y) = (self.on.left, self.on.right, self.on.y);
        self.on.frame([left, top], [right, y], self.on.weights.fine);
        self.on.bar([left, top], [left + if is_bar { EDGE } else { EDGE / 3.0 }, y]);
    }

    fn row(&mut self, row: &Row, has_next: bool) {
        let (lines, time, high) = self.laid(row);
        let (size, wide, left) = (self.on.body.clone(), self.on.wide(), self.on.left);
        let is_failed = row.came == Came::Failed;
        let (top, y) = (self.on.y, self.on.y - self.on.row * 0.5);
        let own = size.of(row.is_bar || is_failed).clone();
        self.on.text([left + NUMBER * wide, y], &own, &row.number.to_string(), HAlign::Right);
        if row.is_bar {
            self.on.write([left + WORDS * wide, y], &size, &lines);
        } else {
            let x = left + (WORDS + 0.008) * wide;
            self.on.rule([x, top - 0.2], [x, y], self.on.weights.fine);
            self.on.rule([x, y], [x + 0.014 * wide, y], self.on.weights.fine);
            self.on.write([left + CHECK * wide, y], &size, &lines);
        }
        self.on.write([left + ALLOWED * wide, y], &size, &time);
        for (x, text) in [(WHERE, &row.place), (TOOK, &row.took), (AT, &row.at)] {
            self.on.text([left + x * wide, y], &own, text, HAlign::Left);
        }
        let x = left + RESULT * wide;
        match row.came {
            Came::Nothing => {}
            Came::Done | Came::Ok => {
                let word = if row.came == Came::Done { "done" } else { "ok" };
                let mark = self.on.tick([x, y], size.plain.draw.mm);
                self.on.text([x + mark, y], &own, self.lang.say(word), HAlign::Left);
            }
            Came::Failed => {
                let mark = self.on.cross([x, y], size.plain.draw.mm);
                self.on.text([x + mark, y], &size.strong, self.lang.say("FAILED"), HAlign::Left);
            }
            Came::NotReached => self.on.text([x, y], &size.plain, self.lang.say("not reached"), HAlign::Left),
        }
        let mut below = y - (lines.len().max(time.len()).max(1) as f64 - 0.5) * size.line() - self.on.row * 0.2;
        for words in &row.why {
            let lines = Sheets::lines(&size, words, (1.0 - CHECK) * wide - 6.0);
            self.on.write([left + CHECK * wide, below - size.line() / 2.0], &size, &lines);
            below -= lines.len() as f64 * size.line();
        }
        self.on.y -= high;
        if is_failed {
            self.on.frame([left, top], [self.on.right, self.on.y], self.on.weights.heavy);
        } else if has_next {
            self.on.rule([left + 1.2, self.on.y], [self.on.right, self.on.y], FAINT);
        }
    }

    /// What went wrong in the circuit without a check asking for it.
    fn notices(&mut self, outcome: &Outcome, places: &mut Places<'_>, is_elsewhere: bool) {
        self.need(self.on.row * 3.5);
        self.heading(self.lang.say("What else happened"));
        if outcome.notices.is_empty() {
            self.paragraph(&[plain(self.lang.say("Nothing").to_string())]);
            return;
        }
        let (size, wide) = (self.on.body.clone(), self.on.wide());
        for (i, told) in outcome.notices.iter().enumerate() {
            let own = self.of.beside().and_then(|beside| beside.notices.get(i));
            let what = own.map_or(told.what.as_str(), |own| own.get(self.lang));
            let about = Sheets::lines(&size, &[strong(told.about.clone())], (ABOUT_WHERE - ABOUT) * wide - 1.5);
            let what = Sheets::lines(&size, &[plain(what.to_string())], (1.0 - WHAT) * wide);
            let high = self.on.row + (about.len().max(what.len()).max(1) - 1) as f64 * size.line();
            if self.need(high) {
                self.heading(self.lang.say("What else happened"));
            }
            let (left, y) = (self.on.left, self.on.y - self.on.row * 0.5);
            self.on.text([left, y], &size.plain, &measured_time(told.at_ms), HAlign::Left);
            self.on.write([left + ABOUT * wide, y], &size, &about);
            let spot = if is_elsewhere { None } else { places.named(&told.about) };
            self.on.text([left + ABOUT_WHERE * wide, y], &size.plain, &spot.map(|spot| spot.text).unwrap_or_default(), HAlign::Left);
            self.on.write([left + WHAT * wide, y], &size, &what);
            self.on.y -= high;
            self.on.rule([left, self.on.y], [self.on.right, self.on.y], FAINT);
        }
    }
}
