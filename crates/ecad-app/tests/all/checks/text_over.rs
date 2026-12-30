//! Text that prints over other text, a wire or an arrow is a row, with a jump, and a page that prints well has none
//! (docs/user/checks/pages.md, "Text prints over something else, or past the frame").

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_electrical::checks::{Check, Kind};
use ecad_electrical::pages::printed_texts::{self, Of, Printed};
use ecad_model::{Document, PageId, Pt};
use serde_json::{Value, json};

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// The rows the Checks list keeps, held against those of the document read afresh.
pub(crate) fn rows(h: &mut H) -> Vec<Check> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        let kept: Vec<Check> = p.checks().rows().filter(|c| c.kind == Kind::TextOver).cloned().collect();
        let fresh = ecad_engine::checks::all(p.ledger.document(), 1e-6).into_iter().filter(|c| c.kind == Kind::TextOver);
        let said = |c: &Check| (c.page, c.which(), c.at.map(|p| (p.x.to_bits(), p.y.to_bits())));
        let sorted = |mut v: Vec<_>| {
            v.sort();
            v
        };
        assert_eq!(sorted(kept.iter().map(said).collect()), sorted(fresh.map(|c| said(&c)).collect()), "the kept rows are the document's");
        kept
    })
    .unwrap()
}

pub(crate) fn said(rows: &[Check]) -> Vec<String> {
    rows.iter().map(Check::which).collect()
}

/// How many pages' texts were read since the project was opened.
fn read(h: &mut H) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        p.checks();
        p.views_mut().work().texts
    })
    .unwrap()
}

fn texts(d: &Document, page: PageId) -> Vec<Printed> {
    printed_texts::on_page(d, page, &ecad_engine::styles::draw::LOOK)
}

/// Page `n` of the demo, shown.
fn show(h: &mut H, n: usize) -> PageId {
    let page = doc(h).page_order()[n - 1];
    h.state_mut().show_page(page).unwrap();
    page
}

fn note(h: &mut H, at: Pt, text: &str) {
    run(h, "text", json!({"at": [at.x, at.y], "text": text, "height": 2.5, "justify": "MC"}));
}

/// The demo is what a new person opens first: every text on its drawn pages can be read. The check has nothing to say of them,
/// no two texts even touch, and no wire runs through a contact table.
#[test]
fn every_text_on_the_demos_pages_stands_clear() {
    let (_tmp, mut h, _) = demo("text-over-none");
    assert_eq!(said(&rows(&mut h)), Vec::<String>::new());
    let d = doc(&mut h);
    let of_rep = |t: &Printed| match t.of {
        Of::BoxLabel(rep) | Of::Symbol(rep, _) | Of::Part(rep, _) | Of::Wire(rep, ..) => Some(rep),
        Of::Drafted(..) | Of::Cable(..) => None,
    };
    let (mut pages, mut tables) = (0, 0);
    for (n, page) in d.page_order().iter().enumerate() {
        let on = texts(&d, *page);
        if on.len() <= 20 {
            continue;
        }
        pages += 1;
        for (i, a) in on.iter().enumerate() {
            for b in on[i + 1..].iter().filter(|b| of_rep(a).is_none() || of_rep(a) != of_rep(b)) {
                let apart = a.bx.1.x <= b.bx.0.x || b.bx.1.x <= a.bx.0.x || a.bx.1.y <= b.bx.0.y || b.bx.1.y <= a.bx.0.y;
                assert!(apart, "page {}: {:?} touches {:?}", n + 1, a.text, b.text);
            }
        }
        for (rep, _) in d.representations_on(*page) {
            let lines: Vec<&Printed> = on.iter().filter(|t| matches!(t.of, Of::Part(r, _) if r == rep)).collect();
            if !ecad_electrical::references::devices::classify::shows_contact_table(&d, rep) || lines.is_empty() {
                continue;
            }
            tables += 1;
            let edge = |f: fn(f64, f64) -> f64, of: fn(&Printed) -> f64| lines.iter().map(|t| of(t)).reduce(f).unwrap();
            let (x0, y0) = (edge(f64::min, |t| t.bx.0.x), edge(f64::min, |t| t.bx.0.y));
            let (x1, y1) = (edge(f64::max, |t| t.bx.1.x), edge(f64::max, |t| t.bx.1.y));
            // The demo's wires run straight up or across.
            let through = |w: &[Pt]| w[0].x.max(w[1].x) > x0 && w[0].x.min(w[1].x) < x1 && w[0].y.max(w[1].y) > y0 && w[0].y.min(w[1].y) < y1;
            let crossed = d.routes().values().any(|r| r.page == *page && r.points.windows(2).any(through));
            assert!(!crossed, "page {}: a wire runs through the contact table of {:?}", n + 1, lines[0].text);
        }
    }
    assert!(pages >= 4 && tables >= 4, "there is something to read: {pages} pages, {tables} contact tables");
}

/// A note over a contact's reference, over a wire away from its number, and over an arrow: each a row that names both, at the place.
#[test]
fn text_over_text_a_wire_and_an_arrow_are_rows_with_a_jump() {
    let (_tmp, mut h, _) = demo("text-over");
    let page = show(&mut h, 2);
    let place = texts(&doc(&mut h), page).into_iter().find(|t| matches!(t.of, Of::Part(..)) && t.text.contains('/')).unwrap();
    let middle = |t: &Printed| Pt::new((t.bx.0.x + t.bx.1.x) / 2.0, (t.bx.0.y + t.bx.1.y) / 2.0);
    note(&mut h, middle(&place), "XX");
    let found = rows(&mut h);
    assert_eq!(found.len(), 1, "two texts over each other are one row: {:?}", said(&found));
    assert!(found[0].which().contains("XX") && found[0].which().contains(&place.text), "{}", found[0].which());
    let at = found[0].at.unwrap();
    assert!(at.dist(middle(&place)) < 5.0, "{at:?}");
    // Gone to from another page.
    show(&mut h, 1);
    h.state_mut().goto_check(&found[0]).unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    assert_eq!(p.read(&mut t.cad.session, |p, _| p.active_page()).unwrap(), Some(page));
    run(&mut h, "u", json!({}));
    assert!(rows(&mut h).is_empty(), "undone");

    // A new wire and a new arrow on a page of their own.
    let far = PageId::parse(run(&mut h, "newpage", json!({"title": "Notes"}))["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(far).unwrap();
    run(&mut h, "wire", json!({"points": [[100, 150], [200, 150]]}));
    run(&mut h, "place", json!({"symbol": "continuation", "at": [300, 150], "name": "FAR"}));
    assert!(rows(&mut h).is_empty(), "{:?}", said(&rows(&mut h)));
    note(&mut h, Pt::new(115.0, 150.0), "ON WIRE");
    let found = said(&rows(&mut h));
    assert!(found.len() == 1 && found[0].starts_with("ON WIRE prints over a wire"), "{found:?}");
    note(&mut h, Pt::new(300.0, 150.0), "ON ARROW");
    let found = said(&rows(&mut h));
    assert!(found.iter().any(|r| r.contains("ON ARROW") && r.contains("the arrow FAR")), "{found:?}");
    // One that joins two points has a name.
    let on = {
        let d = doc(&mut h);
        let r = d.routes().values().find(|r| r.page == page && r.points.windows(2).any(|w| w[0].dist(w[1]) > 14.0)).unwrap();
        let w = r.points.windows(2).find(|w| w[0].dist(w[1]) > 14.0).unwrap();
        Pt::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0)
    };
    h.state_mut().show_page(page).unwrap();
    note(&mut h, on, "ON WIRE");
    let found = said(&rows(&mut h));
    assert!(found.iter().any(|r| r.contains("ON WIRE") && r.contains("the wire ")), "{found:?}");
    run(&mut h, "u", json!({}));
    // Beside them there is nothing to say.
    h.state_mut().show_page(far).unwrap();
    run(&mut h, "u", json!({}));
    run(&mut h, "u", json!({}));
    note(&mut h, Pt::new(115.0, 170.0), "CLEAR");
    assert!(rows(&mut h).is_empty(), "{:?}", said(&rows(&mut h)));
}

/// A change reads the texts of the pages it reaches and no other, and what is kept stays what the document says.
#[test]
fn a_change_reads_the_pages_it_reaches_again_and_the_rows_stay_right() {
    let (_tmp, mut h, _) = demo("text-over-kept");
    let page = show(&mut h, 2);
    assert!(rows(&mut h).is_empty());
    let before = read(&mut h);
    note(&mut h, Pt::new(20.0, 20.0), "N");
    assert_eq!(read(&mut h) - before, 1, "a note is on one page");
    let before = read(&mut h);
    run(&mut h, "newpage", json!({"title": "Notes"}));
    assert!(read(&mut h) - before <= 1, "a new page alone");

    // A note over each text of the page, so that whatever moves or reads otherwise changes a row.
    h.state_mut().show_page(page).unwrap();
    for t in texts(&doc(&mut h), page).iter().filter(|t| !matches!(t.of, Of::Drafted(..))) {
        note(&mut h, t.bx.0, "o");
    }
    assert!(rows(&mut h).len() > 20);
    let d = doc(&mut h);
    let coil = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.ends_with("K01"))).map(|(c, _)| *c).unwrap();
    // A wire with no number is called by the point it starts at, which another page may rename.
    let far = run(&mut h, "newpage", json!({"title": "Lamps"}))["page"].as_str().unwrap().to_string();
    h.state_mut().show_page(PageId::parse(&far).unwrap()).unwrap();
    let lamp = |h: &mut H, y: i32| run(h, "place", json!({"symbol": "lamp", "at": [100, y]}))["device"].as_str().unwrap().to_string();
    let lamps = [lamp(&mut h, 200), lamp(&mut h, 100)];
    run(&mut h, "wire", json!({"points": [[100, 195], [100, 105]]}));
    note(&mut h, Pt::new(100.0, 115.0), "ON WIRE");
    assert!(said(&rows(&mut h)).iter().any(|r| r.contains("ON WIRE")));
    for (i, l) in lamps.iter().enumerate() {
        run(&mut h, "setprop", json!({"device": l, "key": "tag", "value": format!("-H9{i}")}));
        rows(&mut h);
    }
    let steps: [(&str, Value); 6] = [
        ("setprop", json!({"device": coil.hex(), "key": "tag", "value": "-K77777"})),
        ("setdefault", json!({"key": "wiring.label_form", "value": "inline"})),
        ("setdefault", json!({"key": "text.tag.form", "value": "full"})),
        ("u", json!({})),
        ("u", json!({})),
        ("u", json!({})),
    ];
    for (cmd, p) in steps {
        run(&mut h, cmd, p);
        rows(&mut h);
    }
}

/// The pages the program makes for PLC slots, with long descriptions and wires on their channels, print well too.
#[test]
fn the_pages_made_for_plc_slots_have_no_row() {
    let (_tmp, mut h) = crate::plc::counts_on_the_demo::demo(Default::default());
    crate::plc::iolist_on_the_demo::nodes(&mut h);
    // The analogue channels, drawn there by hand in one row past the frame, come off: their page is made as the others' are.
    run(&mut h, "u", json!({}));
    let d = doc(&mut h);
    let analogue = |c: &ecad_model::DeviceId| ecad_electrical::plc::draw::type_text(&d, *c) == "AI 4";
    // The demo's own card of the type is drawn.
    let is_open = |c: &ecad_model::DeviceId| analogue(c) && ecad_electrical::plc::channels::points(&d, *c).is_empty();
    let ai = d.devices().keys().copied().find(is_open).expect("no channel of it is drawn");
    let slots: Vec<_> = d.devices().keys().copied().filter(|c| ecad_electrical::plc::slot_kind_of(&d, *c).is_some()).collect();
    for s in slots {
        // The demo's own slots are drawn already.
        if d.representations_of(ecad_model::Subject::Device(s)).all(|(_, r)| r.form.footprint().is_some()) {
            run(&mut h, "plcpage", json!({"slot": s.hex()}));
        }
    }
    for form in ["above", "inline"] {
        run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": form}));
        let d = doc(&mut h);
        assert!(d.page_order().iter().skip(11).map(|p| texts(&d, *p).len()).sum::<usize>() > 200, "the slots' texts");
        assert_eq!(ecad_electrical::plc::channels::points(&d, ai).len(), 4, "every analogue channel is drawn");
        let found = rows(&mut h);
        assert!(found.is_empty(), "{form}: {:?}", found.iter().map(|r| (r.page, r.at, r.which())).collect::<Vec<_>>());
    }
}

/// The row in the Checks panel with its place on the page, and its topic in Help
/// (pictures when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_row_and_its_topic() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = Default::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let page = show(&mut h, 2);
    let d = doc(&mut h);
    let place = texts(&d, page).into_iter().find(|t| matches!(t.of, Of::Part(..)) && t.text.contains('/')).unwrap();
    note(&mut h, Pt::new((place.bx.0.x + place.bx.1.x) / 2.0, (place.bx.0.y + place.bx.1.y) / 2.0), "Spare");
    let found = rows(&mut h);
    h.state_mut().show_checks();
    h.run_steps(6);
    drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("row.png")));
    h.state_mut().open_check(&found[0]).unwrap();
    h.run_steps(6);
    drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("place.png")));
    h.state_mut().open_help_on(Kind::TextOver);
    h.run_steps(8);
    drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("help.png")));
}
