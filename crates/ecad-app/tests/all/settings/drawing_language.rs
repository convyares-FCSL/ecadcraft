//! The drawing language (docs/user/pages.md, "Drawing language"): the project says in which language its pages and
//! reports print, whatever language the app is shown in.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_app::text;
use ecad_canvas::doc::{Drawing, EntityKind};
use ecad_electrical::language::Prints;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::accessories::Acc;
use ecad_engine::HandleMap;
use ecad_model::objects::devices::GapItem;
use ecad_model::objects::report::{IO_LIST, PARTS_LIST};
use ecad_model::{Document, GenKind, PageId, ReportId, Word};
use serde_json::{Value, json};

use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::plc::counts_on_the_demo::{H, demo};
use crate::plc::iolist_on_the_demo::nodes;

fn run(h: &mut H, id: &str, params: Value) -> Value {
    crate::plc::counts_on_the_demo::run(h, id, params.clone()).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn draw_in(h: &mut H, language: &str) {
    run(h, "setdefault", json!({"key": "print.language", "level": "project", "value": language}));
}

/// Every text of every page as it prints, by page.
fn printed(d: &Document) -> BTreeMap<PageId, Vec<String>> {
    let reports = ReportModels::build_with(d, &ecad_engine::styles::draw::LOOK);
    let (base, none, paper) = (Drawing::default(), HandleMap::default(), &ecad_model::palette::sheet::PAPER);
    let page = |p: &PageId| {
        let (drawing, _) = ecad_engine::project::project_page_with(d, *p, &base, &none, &BTreeSet::new(), 0.01, Some(&reports), paper).unwrap();
        let text = |k: &EntityKind| if let EntityKind::Text(t) = k { Some(t.value.clone()) } else { None };
        (*p, drawing.model.iter().filter_map(|e| text(&e.kind)).collect())
    };
    d.page_order().iter().map(page).collect()
}

fn page_of(d: &Document, kind: GenKind) -> PageId {
    *d.page_order().iter().find(|p| d.pages()[*p].kind.generated_kind() == Some(kind)).expect("a page of the kind")
}

fn report_page(d: &Document, report: ReportId) -> PageId {
    *d.page_order().iter().find(|p| d.pages()[*p].kind.report() == Some(report)).expect("a page of the report")
}

fn bom_page(d: &Document) -> PageId {
    report_page(d, PARTS_LIST)
}

/// The demo with PLC nodes, fuses, a strip's accessories, consumables, a revision, and a page of every kind ECAD makes.
pub(crate) fn every_kind(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = demo(deltas.clone());
    nodes(&mut h);
    run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"}));
    run(&mut h, "bomitem", json!({"description": "Zip fixings", "qty": 2, "pack_size": 100}));
    run(&mut h, "revision", json!({"description": "Pump starter added", "drawn": "CVA"}));
    let strip = doc(&mut h).components_tagged("-X01")[0].hex();
    let every: Vec<&str> = GapItem::BUILT_IN.iter().map(|(_, word)| *word).collect();
    run(&mut h, "accessory", json!({"strip": strip, "at": "1", "add": every}));
    run(&mut h, "accessory", json!({"strip": strip, "at": "1", "on": true, "add": [Acc::Marker.to_string()]}));
    run(&mut h, "jumperbar", json!({"strip": strip, "positions": "1-2"}));
    for kind in GenKind::WORDS {
        if *kind == "report" {
            for report in ecad_model::objects::report::READY_MADE {
                run(&mut h, "newpage", json!({"report": report.hex()}));
            }
        } else if !doc(&mut h).pages().values().any(|p| p.kind.generated_kind().is_some_and(|k| k.word() == *kind)) {
            run(&mut h, "newpage", json!({"generated": kind}));
        }
    }
    run(&mut h, "newpage", json!({"generated": "terminal_blocks", "style": "graphic", "strip": strip}));
    (tmp, h)
}

/// The BOM and the I/O list as printed, and the app showing the BOM page (only when `ECAD_TESTER_SHOTS` names a folder).
fn pictures(h: &mut H, deltas: &Deltas, d: &Document) {
    let Some(dir) = crate::pages::project_panel::shots() else { return };
    for (page, name) in [
        (bom_page(d), "bom"),
        (report_page(d, IO_LIST), "iolist"),
        (page_of(d, GenKind::TerminalBlocks), "strips"),
        (page_of(d, GenKind::Cover), "cover"),
    ] {
        let number = ecad_electrical::references::cables::page_number(d, page);
        run(h, "printbook", json!({"scope": {"pages": number}, "path": dir.join(format!("language-{name}.pdf")).to_string_lossy()}));
    }
    h.state_mut().show_page(bom_page(d)).unwrap();
    h.run_steps(6);
    crate::pages::project_panel::take(h, deltas, "language-app.png");
}

#[test]
fn a_german_project_prints_in_german_under_an_app_in_english() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = every_kind(&deltas);
    let before = printed(&doc(&mut h));
    draw_in(&mut h, "german");
    let d = doc(&mut h);
    let german = printed(&d);
    pictures(&mut h, &deltas, &d);
    // ECAD's English, with a German of its own.
    let own: HashMap<&str, &str> = text::messages("de").into_iter().collect();
    let mut english: BTreeSet<&str> =
        text::messages("en").into_iter().filter(|(id, en)| own.get(id).is_some_and(|g| g != en)).map(|(_, en)| en).collect();
    // A connector's pin is "Pin" in German too; the word that differs is the button that pins a card open.
    assert_eq!(own.get("inspector.pin"), Some(&"Pin"));
    english.remove("Pin");
    // What the demo's engineer typed that ECAD has a word for too.
    let typed = [
        "Start",
        "Stop",
        "Control",
        "Field",
        "Generic",
        "PLC",
        "Pressure",
        "Digital outputs",
        "Digital inputs",
        "Analogue inputs",
        "Analogue outputs",
    ];
    let mut left = Vec::new();
    for (p, texts) in &german {
        let title = &d.pages()[p].title;
        left.extend(texts.iter().filter(|t| english.contains(t.as_str()) && !typed.contains(&t.as_str())).map(|t| format!("{title}: {t}")));
        let cut = |t: &[String]| t.iter().filter(|t| t.ends_with('\u{2026}')).count();
        assert!(cut(texts) <= cut(&before[p]), "{title}: a longer word is cut: {texts:?}");
    }
    assert!(left.is_empty(), "still English: {left:#?}");
    let bom = &german[&bom_page(&d)];
    for word in ["Menge", "Bestellmenge", "Kein Artikel gewählt", "1 Packung zu 100", "Gehäuse +CP1", "Seite", "Zeichnungsnr."] {
        assert!(bom.iter().any(|t| t == word), "{word}: {bom:?}");
    }
    assert!(bom.iter().any(|t| t == "Zip fixings"), "what a person typed stays: {bom:?}");
    let listed = &german[&report_page(&d, IO_LIST)];
    for word in ["Kanal", "Sicherer Zustand", "Aus (fest)", "Reserve"] {
        assert!(listed.iter().any(|t| t == word), "{word}: {listed:?}");
    }
    // The app is still in English, and so is what a command answers.
    assert_eq!(text::label("Qty"), "Qty");
    let answer = run(&mut h, "bom", json!({})).to_string();
    assert!(!answer.contains("Kein Artikel") && !answer.contains("Packung"), "{answer}");
    draw_in(&mut h, "english");
    assert_eq!(printed(&doc(&mut h)), before, "and back");
}

/// An app shown in German prints an English project word for word as an app in English does.
#[test]
fn the_language_of_the_app_changes_nothing_that_prints() {
    let (_tmp, mut h) = demo(Deltas::default());
    let before = printed(&doc(&mut h));
    h.state_mut().language_command("ui.language de");
    h.run_steps(2);
    let d = doc(&mut h);
    let under = |language: &'static str| text::scope(language, || printed(&d));
    assert_eq!(under("de"), before);
    assert_eq!(under("fr"), before);
    assert_eq!(text::scope("de", || text::label("Qty").to_string()), "Menge", "the app's own words are German");
}

/// Two projects open side by side each print in their own language, on one thread or on two at once.
#[test]
fn two_open_projects_each_print_in_their_own_language() {
    let ((_a, mut a), (_b, mut b)) = (demo(Deltas::default()), demo(Deltas::default()));
    draw_in(&mut b, "german");
    let (en, de) = (doc(&mut a), doc(&mut b));
    let heading = |d: &Document, word: &str| printed(d)[&bom_page(d)].iter().any(|t| t == word);
    for _ in 0..2 {
        assert!(heading(&en, "Qty") && !heading(&en, "Menge"));
        assert!(heading(&de, "Menge") && !heading(&de, "Qty"));
    }
    std::thread::scope(|s| {
        let (x, y) = (s.spawn(|| heading(&en, "Qty")), s.spawn(|| heading(&de, "Menge")));
        assert!(x.join().unwrap() && y.join().unwrap());
    });
}

/// A page ECAD named is named in the drawing language and follows it; one a person renamed keeps its name.
#[test]
fn the_titles_ecad_gave_follow_the_language_and_a_typed_one_stays() {
    let (_tmp, mut h) = demo(Deltas::default());
    let title = |h: &mut H, p: PageId| doc(h).pages()[&p].title.to_string();
    let bom = bom_page(&doc(&mut h));
    let wires = PageId::parse(run(&mut h, "newpage", json!({"report": "Wire list"}))["page"].as_str().unwrap()).unwrap();
    run(&mut h, "renamepage", json!({"page": wires.hex(), "title": "Loom 1"}));
    let was = title(&mut h, bom);
    draw_in(&mut h, "german");
    assert_eq!(title(&mut h, bom), "Teileliste");
    assert_eq!(title(&mut h, wires), "Loom 1");
    let io = PageId::parse(run(&mut h, "newpage", json!({"report": "I/O list"}))["page"].as_str().unwrap()).unwrap();
    assert_eq!(title(&mut h, io), "E/A-Liste", "a new page is named in it");
    draw_in(&mut h, "french");
    assert_eq!(title(&mut h, io), "Liste des E/S");
    draw_in(&mut h, "english");
    assert_eq!(title(&mut h, bom), was);
    // The language and the titles are one step: one undo takes both back.
    run(&mut h, "undo", json!({}));
    assert_eq!(title(&mut h, io), "Liste des E/S");
}

/// A report written to a file reads in the drawing language, as its page does; the rows a command answers stay English.
#[test]
fn a_reports_csv_is_in_the_drawing_language_and_the_answer_is_not() {
    let (tmp, mut h) = demo(Deltas::default());
    let csv = |h: &mut H, id: &str| {
        let path = tmp.path().join(format!("{id}.csv"));
        run(h, id, json!({"path": path.to_string_lossy()}));
        std::fs::read_to_string(path).unwrap()
    };
    let (rows, english) = (run(&mut h, "bom", json!({})), csv(&mut h, "bom"));
    draw_in(&mut h, "german");
    assert_eq!(run(&mut h, "bom", json!({})), rows);
    let german = csv(&mut h, "bom");
    assert!(english.contains("Qty"), "{english}");
    assert!(german.contains("Menge") && german.contains("Hersteller") && !german.contains("Manufacturer"), "{german}");
    assert_eq!(german.lines().count(), english.lines().count());
    assert!(csv(&mut h, "wirelist").contains("Drahtnummer"));
}

/// A location prints its description in the drawing language, else the first there is.
#[test]
fn a_location_prints_its_description_in_the_drawing_language() {
    let (_tmp, mut h) = demo(Deltas::default());
    let bank = run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"}))["device"].clone();
    run(&mut h, "setlocation", json!({"device": bank, "value": "+FIELD"}));
    run(&mut h, "newpage", json!({"report": "Fuses"}));
    let mut d = doc(&mut h);
    let says = |language: Option<&str>, d: &mut Document, words: &[(ecad_model::Language, &str)]| {
        d.edit_parts(|parts| {
            let field = parts.project.locations.iter_mut().find(|l| l.tag.as_str() == "+FIELD").expect("+FIELD");
            field.descriptions = words.iter().map(|(l, w)| (*l, w.parse().unwrap())).collect();
            parts.display.remove("print.language");
            if let Some(l) = language {
                parts.display.insert("print.language".into(), l.into());
            }
        });
        let pages = printed(d);
        ["Pump skid", "Pumpenrahmen"].map(|w| pages.values().flatten().any(|t| t.contains(w)))
    };
    use ecad_model::Language::{English, German};
    let both = [(English, "Pump skid"), (German, "Pumpenrahmen")];
    assert_eq!(says(None, &mut d, &both), [true, false]);
    assert_eq!(says(Some("german"), &mut d, &both), [false, true]);
    assert_eq!(says(Some("french"), &mut d, &both), [true, false], "none in French: the first");
    assert_eq!(says(Some("german"), &mut d, &both[..1]), [true, false]);
    assert_eq!(says(None, &mut d, &both[1..]), [false, true], "German alone is shown in an English project");
}

/// Settings ▸ Sheet and frame lists the languages and sets the project's; a company standard can hold one, which its
/// projects print in until they set their own.
#[test]
fn it_is_set_in_settings_and_held_by_a_standard() {
    use ecad_app::settings::{Section, topic};
    let (_tmp, mut h) = demo(Deltas::default());
    let prints = |h: &mut H| ecad_electrical::language::Language::of(&doc(h)).word();
    run(&mut h, "standard", json!({"new": "House"}));
    run(&mut h, "setdefault", json!({"key": "print.language", "level": "standard", "value": "french"}));
    assert_eq!(prints(&mut h), "french");
    h.state_mut().open_settings(Section::Sheet);
    h.run_steps(4);
    let list = format!("{}.print.language", topic::VALUE);
    h.get_by_id(&list).scroll_to_me();
    h.run_steps(2);
    h.get_by_id(&list).click();
    h.run_steps(3);
    h.get_by_label("german").click();
    h.run_steps(3);
    assert_eq!(prints(&mut h), "german", "the project's own");
}
