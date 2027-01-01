//! The first page: what the tests are of, how many stand how, and where each is.

use ecad_canvas::doc::HAlign;
use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::{DRAWING_NUMBER, TITLE, project_text};
use ecad_model::Document;
use ecad_simulation::printed::{self as words, Run, measured_time, plain, strong};

use super::sheets::Sheets;
use super::{Entered, Report, Standing};
use crate::pages::frame::FrameInput;
use crate::simulation::drawn::Drawn;

/// Where the columns of the tests begin, as parts of the width, and the facts.
const NAME: f64 = 0.065;
const STEPS: f64 = 0.45;
const RESULT: f64 = 0.52;
const TOOK: f64 = 0.86;
const PAGE: f64 = 0.95;
const FACT: f64 = 0.19;
/// The place to sign: where each line begins and ends.
const LINES: [([f64; 2], &str); 3] = [([0.0, 0.36], "Name"), ([0.4, 0.76], "Signature"), ([0.8, 1.0], "Date")];

/// The summary of `report`, whose tests begin on the pages `begins`.
pub(super) fn fill<'a>(
    mut on: Sheets<'a>, (doc, input): (&'a Document, &FrameInput), report: &Report, begins: &[usize], drawn: &Drawn,
) -> Sheets<'a> {
    let lang = Language::of(doc);
    head(&mut on, lang, report);
    facts(&mut on, lang, (doc, input), report, drawn);
    counts(&mut on, lang, report);
    left_out(&mut on, lang, report);
    tests(&mut on, lang, doc, report, begins);
    if report.sign {
        sign(&mut on, lang);
    }
    on
}

fn paragraph(on: &mut Sheets<'_>, words: &[Run]) {
    let size = on.body.clone();
    for line in Sheets::lines(&size, words, on.wide()) {
        if !on.has(size.line()) {
            on.new_page();
        }
        on.write([on.left, on.y - size.line() / 2.0], &size, &[line]);
        on.y -= size.line();
    }
}

fn heading(on: &mut Sheets<'_>, words: &str) {
    let of = on.heading.strong.clone();
    on.y -= on.row * 1.2;
    on.text([on.left, on.y], &of, words, HAlign::Left);
    on.y -= on.row * 0.9;
}

/// The title, how the tests stand in all, and what they are no proof of.
fn head(on: &mut Sheets<'_>, lang: Language, report: &Report) {
    let all = report.tests.len();
    let counted = report.counted();
    let sentence = match (counted.failed, counted.not_proven) {
        (0, 0) => Sentence::new("{n} OF {all} PASSED").with("n", counted.passed),
        (0, m) => Sentence::new("{n} OF {all} NOT PROVEN").with("n", m),
        (n, 0) => Sentence::new("{n} OF {all} FAILED").with("n", n),
        (n, m) => Sentence::new("{n} OF {all} FAILED, {m} NOT PROVEN").with("n", n).with("m", m),
    };
    let sign = match (counted.failed, counted.not_proven) {
        (0, 0) => Some(true),
        (0, _) => None,
        _ => Some(false),
    };
    let mark = if all > 0 { on.mark([on.right, on.y], &lang.said(&sentence.with("all", all)), sign) } else { 0.0 };
    let title = on.title.clone();
    let lines = Sheets::lines(&title, &[strong(lang.say("Simulation test report"))], on.wide() - mark - 4.0);
    on.y -= title.line() * 0.6;
    on.write([on.left, on.y], &title, &lines);
    on.y -= title.line() * (lines.len().max(1) as f64 - 0.5) + on.row * 0.6;
    let size = on.body.clone();
    let words = strong(lang.say("This is a simulation of the drawing. It is not a test of the built panel."));
    let lines = Sheets::lines(&size, &[words], on.wide() - 6.0);
    let high = on.row * 1.5 + (lines.len().max(1) - 1) as f64 * size.line();
    on.frame([on.left, on.y], [on.right, on.y - high], on.weights.thin);
    on.write([on.left + 3.0, on.y - on.row * 0.75], &size, &lines);
    on.y -= high + on.row * 0.5;
}

fn facts(on: &mut Sheets<'_>, lang: Language, (doc, input): (&Document, &FrameInput), report: &Report, drawn: &Drawn) {
    let of = |key: &str| project_text(doc, key).unwrap_or_default();
    let has_issue = doc.project().revisions.iter().any(|r| r.issued);
    let revision = match (has_issue, input.pending) {
        (false, _) => Sentence::new("no revision issued yet"),
        (true, true) => Sentence::new("{rev}, changed since the last issue").with("rev", input.rev.as_str()),
        (true, false) => Sentence::new("{rev}, not changed since it was issued").with("rev", input.rev.as_str()),
    };
    let supply = report.settings.supply.map(|supply| supply.to_string()).or_else(|| {
        // What the drawing says comes in, where something does.
        let own =
            ecad_model::registry::resolve(doc, &ecad_electrical::defaults::wires::INCOMING_SUPPLY, ecad_model::registry::Scope::project()).text();
        Some(own).filter(|own| !own.trim().is_empty() && own != "none")
    });
    let supply = supply.unwrap_or_else(|| {
        let has_mains = !drawn.run().circuit().mains.is_empty();
        lang.say(if has_mains { "as the drawing says" } else { "none" }).to_string()
    });
    let wide = on.wide();
    let ran = report.ran_ms.map(|at| ("Ran on", words::day_and_time(doc, &super::moment(at))));
    let first = [("Project", of(TITLE)), ("Drawing number", of(DRAWING_NUMBER)), ("Revision", lang.said(&revision))];
    let rest = [
        ("Made on", words::day_and_time(doc, &crate::history::full_time(Some(report.made_ms)))),
        ("Made with", format!("ECADCraft {}", env!("CARGO_PKG_VERSION"))),
        ("Supply", supply),
        ("At the start", words::at_the_start(lang, &report.settings, drawn.names())),
    ];
    for (name, is) in first.into_iter().chain(ran).chain(rest) {
        on.fact([0.0, FACT * wide, wide], lang.say(name), &is);
    }
}

/// How many tests stand how, each in a field of its own.
fn counts(on: &mut Sheets<'_>, lang: Language, report: &Report) {
    heading(on, lang.say("Result"));
    let counted = report.counted();
    let fields = [
        (report.tests.len(), None, "in this report"),
        (counted.passed, Some(true), "passed"),
        (counted.failed, Some(false), "failed"),
        (counted.not_proven, None, "not proven"),
    ];
    let (wide, high) = (on.wide() / fields.len() as f64, on.row * 2.6);
    let (size, large) = (on.body.clone(), on.title.strong.clone());
    let top = on.y;
    for (i, (n, sign, words)) in fields.into_iter().enumerate() {
        let left = on.left + i as f64 * wide;
        on.frame([left, top], [left + wide, top - high], on.weights.fine);
        let n = n.to_string();
        on.text([left + 3.0, top - on.row * 0.95], &large, &n, HAlign::Left);
        let after = [left + 3.0 + large.wide(&n) + 1.5, top - on.row * 0.95];
        match sign {
            Some(true) => _ = on.tick(after, large.draw.mm * 0.8),
            Some(false) => _ = on.cross(after, large.draw.mm * 0.8),
            None => {}
        }
        on.text([left + 3.0, top - on.row * 2.0], &size.plain, lang.say(words), HAlign::Left);
    }
    on.y = top - high - on.row * 0.6;
}

/// The tests of the project, or of the run it is of, that are not in the report, each by its name.
fn left_out(on: &mut Sheets<'_>, lang: Language, report: &Report) {
    let missing = report.left_out.len();
    let all = report.tests.len() + missing;
    let has = match report.ran_ms {
        Some(_) => words::counted(lang, all, "The run had 1 test.", "The run had {n} tests."),
        None => words::counted(lang, all, "The project has 1 test.", "The project has {n} tests."),
    };
    if missing == 0 {
        let words = words::counted(lang, all, "It is in this report.", "All of them are in this report.");
        paragraph(on, &[strong(format!("{has} ")), plain(words)]);
        return;
    }
    let not = words::counted(lang, missing, "1 is not in this report:", "{n} are not in this report:");
    let names: Vec<&str> = report.left_out.iter().map(|name| words::named(lang, name)).collect();
    paragraph(on, &[strong(format!("{has} {not} ")), plain(names.join("; "))]);
}

fn tests(on: &mut Sheets<'_>, lang: Language, doc: &Document, report: &Report, begins: &[usize]) {
    if !on.has(on.row * 5.0) {
        on.new_page();
    }
    heading(on, lang.say("The tests in this report"));
    heads(on, lang);
    let size = on.body.clone();
    let wide = on.wide();
    for (i, test) in report.tests.iter().enumerate() {
        let is_failed = test.stands == Standing::Failed;
        let own = size.of(is_failed).clone();
        let names = Sheets::lines(&size, &[(words::named(lang, &test.script.test).to_string(), is_failed)], (STEPS - NAME) * wide - 2.0);
        let (sign, result) = result(lang, doc, test);
        let before = if sign.is_some() { size.plain.draw.mm * 1.4 } else { 0.0 };
        let results = Sheets::lines(&size, &result, (TOOK - RESULT) * wide - 2.0 - before);
        let high = on.row * 1.15 + (names.len().max(results.len()).max(1) - 1) as f64 * size.line();
        if !on.has(high) {
            on.new_page();
            heading(on, lang.say("The tests in this report"));
            heads(on, lang);
        }
        let (left, top, y) = (on.left, on.y, on.y - on.row * 0.575);
        on.text([left + 1.5, y], &own, &(i + 1).to_string(), HAlign::Left);
        on.write([left + NAME * wide, y], &size, &names);
        on.text([left + STEPS * wide, y], &own, &test.script.steps.len().to_string(), HAlign::Left);
        let x = left + RESULT * wide;
        match sign {
            Some(true) => _ = on.tick([x, y], size.plain.draw.mm),
            Some(false) => _ = on.cross([x, y], size.plain.draw.mm),
            None => {}
        }
        on.write([x + before, y], &size, &results);
        let took = test.outcome().map(|outcome| measured_time(outcome.took_ms)).unwrap_or_default();
        on.text([left + TOOK * wide, y], &own, &took, HAlign::Left);
        on.text([left + PAGE * wide, y], &own, &begins.get(i).copied().unwrap_or_default().to_string(), HAlign::Left);
        on.y -= high;
        if is_failed {
            on.frame([left, top], [on.right, on.y], on.weights.heavy);
        } else {
            on.rule([left, on.y], [on.right, on.y], on.weights.fine);
        }
    }
    on.y -= on.row * 0.4;
    paragraph(on, &[plain(lang.say("Times are those of the circuit, not of a clock."))]);
}

fn heads(on: &mut Sheets<'_>, lang: Language) {
    let (of, wide, y) = (on.body.strong.clone(), on.wide(), on.y - on.row * 0.5);
    for (x, words) in [(0.0, "No."), (NAME, "Name"), (STEPS, "Steps"), (RESULT, "Result"), (TOOK, "Took"), (PAGE, "Page")] {
        let x = if x == 0.0 { 1.5 } else { x * wide };
        on.text([on.left + x, y], &of, lang.say(words), HAlign::Left);
    }
    on.y -= on.row;
    on.rule([on.left, on.y], [on.right, on.y], on.weights.thin);
}

/// How a test stands, in its line of the summary: its sign, and words.
fn result(lang: Language, doc: &Document, test: &Entered) -> (Option<bool>, Vec<Run>) {
    match &test.stands {
        Standing::Passed => (Some(true), vec![plain(lang.say("passed"))]),
        Standing::Failed => {
            let words =
                test.failed_at().map_or_else(|| lang.say("FAILED").to_string(), |at| lang.said(&Sentence::new("FAILED at step {n}").with("n", at)));
            (Some(false), vec![strong(words)])
        }
        Standing::Outdated { since, passed } => {
            let day = test.ran().map(|(ran, _)| words::day(doc, &super::moment(ran.when_ms))).unwrap_or_default();
            let then = super::old_result(lang, *since, *passed, &day);
            (None, vec![strong(format!("{} ", lang.say(super::old(*since)))), plain(then)])
        }
        Standing::NotRun { why } => {
            let why: Vec<String> = why.iter().map(|why| lang.said(why)).collect();
            let why = if why.is_empty() { Vec::new() } else { vec![plain(why.join("; "))] };
            (None, std::iter::once(strong(format!("{} ", lang.say("NOT RUN")))).chain(why).collect())
        }
        Standing::RunsFirst => (None, vec![plain(lang.say("runs first"))]),
    }
}

/// Lines to sign on, at the foot of the last page of the summary.
fn sign(on: &mut Sheets<'_>, lang: Language) {
    let high = on.row * 3.5;
    if !on.has(high) {
        on.new_page();
    }
    on.at_foot(on.row * 1.4);
    let (size, wide) = (on.body.plain.clone(), on.wide());
    for ([from, to], words) in LINES {
        on.rule([on.left + from * wide, on.y], [on.left + to * wide, on.y], on.weights.fine);
        on.text([on.left + from * wide, on.y - on.row * 0.6], &size, lang.say(words), HAlign::Left);
    }
}
