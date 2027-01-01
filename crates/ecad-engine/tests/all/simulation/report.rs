//! The results of the tests as pages: what they say, how they count, and that nothing on them lies over something else.

use std::sync::Arc;
use std::time::Duration;

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Drawing, EntityKind, HAlign, Text, VAlign, entity_bounds};
use ecad_canvas::fonts::{TextFont, text_width};
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_electrical::checks::Sentence;
use ecad_electrical::devices::tags::tag_shown_of;
use ecad_engine::simulation::batch::Batch;
use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::graph::GraphRow;
use ecad_engine::simulation::report::{Counted, Entered, Pages, Report, Standing};
use ecad_engine::simulation::results::{Ran, Since};
use ecad_simulation::record::Shown;
use ecad_simulation::script::Script;
use ecad_simulation::setup::Setup;
use serde_json::{Value, json};

use super::trial::Starter;

const GENERATED: &str = "ECAD-GENERATED";
/// A line of text is drawn no higher than this beside the size it says, in millimetres.
const SLACK: f64 = 0.05;

struct Bench {
    s: Starter,
    start: String,
    contactor: String,
    motor: String,
    settings: Setup,
}

fn script(name: &str, steps: &[Value], more: &Value) -> Script {
    let mut test = json!({"format": "ecad-test/1", "test": name, "steps": steps});
    test.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    Script::from_json(&test.to_string()).unwrap()
}

impl Bench {
    fn new(seed: u64) -> Bench {
        let mut s = Starter::drawn(seed);
        let doc = s.h.doc();
        let [start, contactor, motor] = [s.start, s.contactor, s.motor].map(|c| tag_shown_of(&doc, c).unwrap());
        Bench { s, start, contactor, motor, settings: Setup::default() }
    }

    /// A start by the button, that is let go of again.
    fn pressed(&self) -> Vec<Value> {
        vec![
            json!({"do": "press", "what": self.start}),
            json!({"check": self.contactor, "is": "on", "within_ms": 200}),
            json!({"do": "let_go", "what": self.start}),
        ]
    }

    fn passes(&self) -> Script {
        let mut steps = self.pressed();
        steps.push(json!({"check": self.motor, "above": 99, "of": "speed", "within_ms": 2000, "note": "At full speed"}));
        script("It holds itself", &steps, &json!({"notes": "Started by its button it goes on."}))
    }

    fn fails(&self) -> Script {
        let mut steps = self.pressed();
        steps.push(json!({"check": self.contactor, "is": "off", "for_ms": 1000}));
        steps.push(json!({"check": self.motor, "is": "off"}));
        script("It stands", &steps, &json!({}))
    }

    fn drawn(&mut self) -> Drawn {
        Drawn::new(self.s.h.p(|p| p.ledger.shared()), self.settings.supply, &self.settings.kinds)
    }

    /// Runs `tests` together, with `rows` on the graph.
    fn run(&mut self, tests: &[Script], rows: &[GraphRow]) -> Arc<Ran> {
        let (drawn, settings) = (self.drawn(), self.settings.clone());
        let mut batch = Batch::all(drawn, tests, &settings, rows);
        let came = (0..1_000).find_map(|_| batch.go_on(Duration::from_millis(50)).unwrap()).expect("they end");
        let on = self.s.h.p(|p| p.tests_on(batch.tests(), &settings));
        Arc::new(Ran { when_ms: 1_780_000_000_000, on, came, beside: batch.take_beside() })
    }

    /// Runs `test` alone: how it went.
    fn ran(&mut self, test: &Script) -> Entered {
        let ran = self.run(std::slice::from_ref(test), &[]);
        let stands = if ran.came.tests()[0].passed { Standing::Passed } else { Standing::Failed };
        Entered::new(test, stands, Some((ran, 0)))
    }

    fn pages(&mut self, report: &Report) -> Pages {
        let drawn = self.drawn();
        self.s.h.p(|p| p.report_pages(report, &drawn))
    }

    fn report(&self, tests: Vec<Entered>) -> Report {
        let (settings, left_out) = (self.settings.clone(), Vec::new());
        Report { tests, ran_ms: None, left_out, settings, made_ms: 1_780_000_100_000, graphs: true, sign: true }
    }
}

fn words(pages: &Pages) -> Vec<String> {
    (0..pages.count()).map(|i| pages.words(i)).collect()
}

/// What stands in the title block and the frame of a page.
fn framed(pages: &Pages, page: usize) -> Vec<String> {
    let text = |e: &ecad_canvas::doc::Entity| match &e.kind {
        EntityKind::Text(text) if e.common.layer != GENERATED => Some(text.value.clone()),
        _ => None,
    };
    pages.drawing(page).model.iter().filter_map(|e| text(e)).collect()
}

/// Where a text of one line is drawn, as wide as it is in its own font.
fn text_box(d: &Drawing, text: &Text) -> Bounds2 {
    let style = d.text_styles.iter().find(|style| style.name == text.style).unwrap_or_else(|| panic!("no style {}", text.style));
    let wide = text_width(&TextFont::resolve(&style.font), &text.value, text.height, text.width_factor);
    let at = text.align_pt.unwrap_or(text.insert);
    let left = match text.halign {
        HAlign::Left => at.x,
        HAlign::Center | HAlign::Middle => at.x - wide / 2.0,
        _ => at.x - wide,
    };
    let low = if text.valign == VAlign::Middle { at.y - text.height / 2.0 } else { at.y };
    Bounds2::new(Vec2::new(left, low), Vec2::new(left + wide, low + text.height))
}

/// Nothing on a page is outside its frame, no two texts lie over each other, and all of it is black.
fn is_neat(pages: &Pages, what: &str) {
    for page in 0..pages.count() {
        let d = pages.drawing(page);
        let mut texts: Vec<(String, Bounds2)> = Vec::new();
        let own = || d.model.iter().filter(|e| e.common.layer == GENERATED);
        // Inside the margins, and over the title block.
        let [wide, high] = pages.size();
        let frame = Bounds2::new(Vec2::new(10.0, 50.0), Vec2::new(wide - 10.0, high - 7.0));
        let place = |e: &ecad_canvas::doc::Entity| match &e.kind {
            EntityKind::Text(text) => text_box(&d, text),
            _ => entity_bounds(&d, e, 0),
        };
        for e in own() {
            assert_eq!(e.common.color, Color::Index(7), "{what}, page {page}: all is black");
            let at = place(e);
            let is_in = at.min.x >= frame.min.x && at.min.y >= frame.min.y && at.max.x <= frame.max.x && at.max.y <= frame.max.y;
            assert!(is_in, "{what}, page {page}: {:?} is outside {frame:?}", e.kind);
            if let EntityKind::Text(text) = &e.kind {
                texts.push((text.value.clone(), at));
            }
        }
        let foot = d.model.iter().filter(|e| e.common.layer != GENERATED);
        texts.extend(foot.filter_map(|e| if let EntityKind::Text(text) = &e.kind { Some((text.value.clone(), place(e))) } else { None }));
        for (i, (a, at)) in texts.iter().enumerate() {
            for (b, other) in texts.iter().skip(i + 1) {
                let over = |a: [f64; 2], b: [f64; 2]| a[1].min(b[1]) - a[0].max(b[0]) > SLACK;
                let is_over = over([at.min.x, at.max.x], [other.min.x, other.max.x]) && over([at.min.y, at.max.y], [other.min.y, other.max.y]);
                assert!(!is_over, "{what}, page {page}: {a:?} lies over {b:?}");
            }
        }
    }
}

/// The weights of Settings ▸ Sheets ▸ Frames are those of the test results too.
#[test]
fn the_lines_have_the_weights_of_the_project() {
    let mut b = Bench::new(0x9a);
    let fails = b.fails();
    let (ran, graph) = (b.ran(&fails), b.report(Vec::new()));
    let report = Report { tests: vec![ran], ..graph };
    let weights = |b: &mut Bench| -> std::collections::BTreeSet<u16> {
        let pages = b.pages(&report);
        let of = |e: &std::sync::Arc<ecad_canvas::doc::Entity>| match e.common.lineweight {
            ecad_canvas::doc::Lineweight::Mm100(w) if e.common.layer == GENERATED => Some(w),
            _ => None,
        };
        (0..pages.count()).flat_map(|i| pages.drawing(i).model.iter().filter_map(of).collect::<Vec<_>>()).collect()
    };
    let before = weights(&mut b);
    for (key, was, now) in [("fine", 13, 18), ("thin", 25, 30), ("thick", 50, 60), ("heavy", 70, 90)] {
        assert!(before.contains(&was) && !before.contains(&now), "{key}: {before:?}");
        let value = format!("0.{now}");
        b.s.h.run("setdefault", json!({"key": format!("page.line.{key}"), "value": value})).unwrap();
        let after = weights(&mut b);
        assert!(after.contains(&now), "{key}: {after:?}");
    }
}

#[test]
fn the_summary_counts_only_what_is_proven_and_names_what_is_not_in_it() {
    let mut b = Bench::new(0x91);
    let (passes, fails) = (b.passes(), b.fails());
    let ran = b.run(&[passes.clone(), fails.clone()], &[]);
    let old = |since: Since, passed: bool, place: usize, of: &Script, name: &str| {
        Entered::new(&Script { test: name.into(), ..of.clone() }, Standing::Outdated { since, passed }, Some((ran.clone(), place)))
    };
    let why = Sentence::new("it has no steps yet");
    let tests = vec![
        Entered::new(&passes, Standing::Passed, Some((ran.clone(), 0))),
        Entered::new(&fails, Standing::Failed, Some((ran.clone(), 1))),
        old(Since::Drawing, true, 0, &passes, "Before the drawing"),
        old(Since::Test, true, 0, &passes, "Before the test"),
        old(Since::Settings, false, 1, &fails, "Before the settings"),
        Entered::new(&script("Empty", &[], &json!({})), Standing::NotRun { why: vec![why] }, None),
        // It is said to have passed, and nothing of that is there any more.
        Entered::new(&Script { test: "Long ago".into(), ..passes.clone() }, Standing::Passed, None),
    ];
    let mut report = b.report(tests);
    report.left_out = vec!["The sump level".into()];
    assert_eq!(report.counted(), Counted { passed: 1, failed: 1, not_proven: 5 });
    let pages = b.pages(&report);
    let all = words(&pages);
    let first: Vec<&str> = all[0].lines().collect();
    let says = |words: &str| assert!(all[0].contains(words), "no {words:?} in {first:#?}");
    says("1 OF 7 FAILED, 5 NOT PROVEN");
    says("This is a simulation of the drawing. It is not a test of the built panel.");
    says("The project has 8 tests. 1 is not in this report:");
    says("The sump level");
    says("FAILED at step 4");
    says("Signature");
    for (mark, why) in [
        ("OLD DRAWING", "before the drawing was changed"),
        ("OLD TEST", "before the test was changed"),
        ("OLD SETTINGS", "before the settings were changed"),
        ("NOT RUN", "it has no steps yet"),
        ("NOT RUN", "its result is not kept any more"),
    ] {
        says(mark);
        let one_line = first.join(" ");
        assert!(one_line.contains(why), "{why}: {one_line}");
    }
    // One line says it passed, and one page.
    assert_eq!(first.iter().filter(|line| **line == "passed").count(), 2, "the field that counts them, and one test: {first:#?}");
    assert_eq!(all.iter().skip(1).filter(|page| page.lines().any(|line| line == "PASSED")).count(), 1);
    // Each test is where the summary says, in the order of the list.
    for (i, (test, begin)) in ["It holds itself", "It stands", "Before the drawing"].iter().zip(pages.begins()).enumerate() {
        assert!(all[*begin].contains(&format!("Test {} of 7", i + 1)) && all[*begin].contains(test), "{}", all[*begin]);
        assert!(first.contains(&(begin + 1).to_string().as_str()));
    }
    // The places of a drawing that was changed are not those of today.
    assert!(all[pages.begins()[2]].contains("The drawing was changed after this run"));
    is_neat(&pages, "every way to stand");

    report.sign = false;
    assert!(!b.pages(&report).words(0).contains("Signature"));
}

#[test]
fn a_test_that_failed_says_what_was_expected_what_was_found_and_where_to_look() {
    let mut b = Bench::new(0x92);
    let fails = b.fails();
    b.s.h.run("setprop", json!({"device": b.s.contactor.hex(), "key": "description", "value": "Pump contactor"})).unwrap();
    let test = b.ran(&fails);
    let report = b.report(vec![test]);
    let pages = b.pages(&report);
    let page = pages.words(1);
    let lines: Vec<&str> = page.lines().collect();
    let at = |words: &str| lines.iter().position(|line| line.trim() == words).unwrap_or_else(|| panic!("no {words:?} in {lines:#?}"));
    let expected = at("Expected:");
    assert_eq!((lines[expected + 1], lines[expected + 2].trim()), ("OFF", "for 1 s"));
    let found = at("Found:");
    assert_eq!(lines[found + 1], "pulled in");
    let look = at("Look at:");
    assert_eq!(lines[look + 1], b.contactor);
    // As the project writes a place: the page, then the zone.
    let doc = b.s.h.doc();
    let style = doc.settings().reference_style();
    assert!(lines[look + 2].starts_with(", Pump contactor, page 2, column "), "{}", lines[look + 2]);
    assert!(lines.iter().any(|line| line.starts_with("2/")), "{style:?}: {lines:#?}");
    assert_eq!(lines.iter().filter(|line| **line == "not reached").count(), 1);
    assert!(lines.contains(&"FAILED") && !lines.contains(&"PASSED"));
    for heading in ["Steps", "What else happened", "Graph", "step 4"] {
        at(heading);
    }
    is_neat(&pages, "one that failed");
}

#[test]
fn a_long_test_runs_on_with_its_head_and_no_block_is_torn() {
    let mut b = Bench::new(0x93);
    let steps: Vec<Value> = (0..40).flat_map(|_| b.pressed()).collect();
    let long = script(
        "A long one with a name that has to go on on a second line because it says all that it is for, and then some more",
        &steps,
        &json!({}),
    );
    let tests = vec![b.ran(&long), b.ran(&b.passes())];
    let report = b.report(tests);
    let pages = b.pages(&report);
    let own = pages.begins()[1] - pages.begins()[0];
    assert!(own > 2, "{own}");
    let mut numbers: Vec<usize> = Vec::new();
    for page in pages.begins()[0]..pages.begins()[1] {
        let (nth, says) = (page - pages.begins()[0] + 1, pages.words(page));
        let lines: Vec<&str> = says.lines().collect();
        let steps: Vec<usize> = lines.iter().filter_map(|line| line.parse().ok()).collect();
        let title = format!("Steps {} to {}", steps[0], steps[steps.len() - 1]);
        assert!(lines.contains(&title.as_str()), "{title}: {lines:#?}");
        if nth > 1 {
            assert!(says.contains(&format!("Test 1 of 2, continued: page {nth} of {own}")), "{says}");
        }
        assert!(says.contains("A long one with a name") && says.contains("PASSED"));
        // A number alone on its line is that of a step. The first of a page is no check: that stays with what was done before it.
        let here = lines.iter().enumerate().filter_map(|(i, line)| Some((i, line.parse::<usize>().ok()?))).collect::<Vec<_>>();
        if let Some((i, _)) = here.first() {
            assert!(!lines[i + 1].starts_with('-'), "page {nth} begins with a check: {}", lines[i + 1]);
        }
        numbers.extend(here.into_iter().map(|(_, n)| n));
    }
    assert_eq!(numbers, (1..=120).collect::<Vec<_>>(), "every step is there once, in order");
    let last = pages.count() - 1;
    let frame = framed(&pages, last);
    assert!(frame.contains(&format!("{0} of {0}", pages.count())) && frame.contains(&"Simulation test report".to_string()), "{frame:?}");
    is_neat(&pages, "a long one");
}

#[test]
fn a_test_that_repeats_tells_its_first_time_and_its_last_or_the_one_that_failed() {
    let mut b = Bench::new(0x94);
    let again = script("Again", &b.pressed(), &json!({"repeat": 9}));
    let test = b.ran(&again);
    let report = b.report(vec![test]);
    let page = b.pages(&report).words(1);
    for words in ["Steps, time 1 of 9", "Times 2 to 8 went as expected and are not listed.", "Steps, time 9 of 9"] {
        assert!(page.contains(words), "{words}: {page}");
    }
}

#[test]
fn the_graph_of_a_test_has_the_rows_of_the_person_else_what_its_steps_are_about() {
    let mut b = Bench::new(0x95);
    let passes = b.passes();
    let rows = |ran: &Ran| {
        let graph = ran.beside[0].graph.as_ref().unwrap();
        graph.rows.iter().map(|row| (row.name.clone(), row.shown())).collect::<Vec<_>>()
    };
    let [start, contactor, motor] = [&b.start, &b.contactor, &b.motor].map(Clone::clone);
    use ecad_simulation::script::Measure;
    let ran = b.run(std::slice::from_ref(&passes), &[]);
    let speed = Shown::Figure(Measure::Speed);
    assert_eq!(rows(&ran), [(start, Shown::OnOff), (contactor.clone(), Shown::OnOff), (motor, speed)]);
    // The motor ran up from a stand.
    let last = ran.beside[0].graph.as_ref().unwrap().rows[2].changes();
    let [first, last] = [last.first(), last.last()].map(|change| change.unwrap().is.unwrap());
    assert!(first == 0.0 && last >= 99.0, "{first} to {last}");

    let drawn = b.drawn();
    let thing = drawn.names().find(&contactor).unwrap();
    let row = GraphRow::new(drawn.names().id(thing).unwrap(), Shown::Figure(Measure::Volts));
    let ran = b.run(std::slice::from_ref(&passes), std::slice::from_ref(&row));
    assert_eq!(rows(&ran), [(contactor.clone(), Shown::Figure(Measure::Volts))]);
    // It is there again after the program was closed, and so is the test as it ran.
    let back: Ran = serde_json::from_str(&serde_json::to_string(ran.as_ref()).unwrap()).unwrap();
    assert_eq!((&back.beside, back.beside[0].script().unwrap().steps.len()), (&ran.beside, 4));

    // On the page as in the batch.
    let done = b.s.h.cfg(|p| {
        let trial = p.start_trial().unwrap();
        trial.follow_rows(std::slice::from_ref(&row));
        trial.begin_test(&passes).unwrap();
        while trial.is_testing() {
            trial.advance(20.0);
        }
        trial.beside().cloned()
    });
    assert_eq!(done.unwrap().graph.unwrap().rows[0].name, contactor);

    let mut report = b.report(vec![Entered::new(&passes, Standing::Passed, Some((ran, 0)))]);
    assert!(b.pages(&report).words(1).lines().any(|line| line == "Graph"));
    report.graphs = false;
    assert!(!b.pages(&report).words(1).lines().any(|line| line == "Graph"));
}

#[test]
fn the_pages_are_in_the_language_of_the_project_on_its_paper_and_nothing_overlaps() {
    let mut b = Bench::new(0x96);
    let (passes, fails) = (b.passes(), b.fails());
    let ran = b.run(&[passes.clone(), fails.clone()], &[]);
    // As after the program was closed.
    let ran: Arc<Ran> = Arc::new(serde_json::from_str(&serde_json::to_string(ran.as_ref()).unwrap()).unwrap());
    let tests = vec![
        Entered::new(&passes, Standing::Passed, Some((ran.clone(), 0))),
        Entered::new(&fails, Standing::Failed, Some((ran.clone(), 1))),
        Entered::new(&fails, Standing::Outdated { since: Since::Settings, passed: false }, Some((ran, 1))),
        Entered::new(&passes, Standing::RunsFirst, None),
    ];
    let mut report = b.report(tests);
    report.left_out = (0..30).map(|i| format!("One more test, number {i}, that is not in the report")).collect();
    let english = b.pages(&report);
    assert_eq!(english.size(), [210.0, 297.0]);
    is_neat(&english, "English");
    let english = words(&english);
    for (language, says) in [
        ("german", ["Bericht der Simulationstests", "FEHLGESCHLAGEN", "angezogen", "AUS", "nicht erreicht"]),
        ("french", ["Rapport des tests de simulation", "ÉCHOUÉ", "collé", "ARRÊT", "non atteinte"]),
    ] {
        b.s.h.run("setdefault", json!({"key": "print.language", "value": language})).unwrap();
        let pages = b.pages(&report);
        is_neat(&pages, language);
        let all = words(&pages).join("\n");
        for words in says {
            assert!(all.contains(words), "{language}: no {words:?} in {all}");
        }
        // What is the same in both is a name, a number or a word of both languages.
        let both = ["Name", "Page", "Revision", "Signature", "ok", "Test", "Date", "Graph", "OK"];
        let names = [&passes.test, &fails.test, passes.notes.as_ref().unwrap(), &"At full speed".to_string()].map(Clone::clone);
        for line in english.iter().flat_map(|page| page.lines()).map(str::trim) {
            let is_said = line.split(|c: char| !c.is_alphabetic()).any(|word| word.chars().count() > 3);
            let is_name = both.contains(&line)
                || names.iter().any(|name| name.contains(line) || line.contains(name.as_str()))
                || line.contains("One more test");
            let is_name = is_name || line.contains("number ") || line.contains("in the report") || line.starts_with("ECADCraft");
            assert!(!is_said || is_name || !all.lines().any(|own| own.trim() == line), "{language}: {line:?} is English");
        }
    }

    // The report pages of the project are A3 lying down, and this is A4 upright all the same.
    b.s.h.run("newpage", json!({"generated": "revisions"})).unwrap();
    let pages = b.pages(&report);
    assert_eq!(pages.size(), [210.0, 297.0]);
    is_neat(&pages, "beside A3");
    let before = (b.s.h.head(), b.s.h.doc().page_order().len());
    let pdf = pages.pdf().unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!((b.s.h.head(), b.s.h.doc().page_order().len()), before, "nothing of it is in the project");
}

/// A title block that a person made for A3 is wider than A4 upright.
#[test]
fn a_title_block_that_is_too_wide_gives_way_to_the_built_in_one() {
    let mut b = Bench::new(0x98);
    let made = b.s.h.run("titleblock", json!({"new": {"from": "sheet", "sheet": "A3", "name": "Mine"}})).unwrap();
    b.s.h.run("setdefault", json!({"key": "print.frame.style", "value": made["id"]})).unwrap();
    let passes = b.passes();
    let test = b.ran(&passes);
    let report = b.report(vec![test]);
    let pages = b.pages(&report);
    assert_eq!(pages.size(), [210.0, 297.0]);
    assert!(framed(&pages, 0).contains(&"Simulation test report".to_string()));
    is_neat(&pages, "a wide title block");
}

#[test]
fn a_project_on_us_paper_gets_letter() {
    let mut b = Bench::new(0x97);
    let page = b.s.h.run("newpage", json!({"generated": "revisions"})).unwrap();
    b.s.h.run("pageprops", json!({"page": page["page"], "sheet": "Tabloid"})).unwrap();
    let passes = b.passes();
    let test = b.ran(&passes);
    let report = b.report(vec![test]);
    let pages = b.pages(&report);
    assert_eq!(pages.size(), [216.0, 279.0]);
    is_neat(&pages, "Letter");
}
