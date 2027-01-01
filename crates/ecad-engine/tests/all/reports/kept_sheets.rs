//! The pages drawn from the lists: what is laid out on sheets once and kept, what an edit leaves alone, and what is laid out
//! again once the lists are read.

use std::sync::Arc;

use ecad_electrical::pages::generated::{self, Laid};
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{DeviceId, Document, GenKind, PageId};
use serde_json::json;

use crate::common::{H, id};

/// The reports as a page is laid out from them.
type Reports = ReportModels;

/// A project with a strip of six terminals that offers fourteen, one bought coil, and a page of each: the strip drawn, and
/// the parts list. The drawing page is shown.
struct F {
    h: H,
    strip: DeviceId,
    drawn: PageId,
    parts: PageId,
}

fn fixture(seed: u64) -> F {
    let mut h = H::numbered(seed);
    let first = h.first_page();
    for i in 0..6 {
        let x = 50.0 + 40.0 * f64::from(i);
        h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
    }
    let strip: DeviceId = id(&h.run("terminalblocks", json!({"from": [30, 160], "to": [280, 160]})).unwrap(), "strip");
    h.run("strip", json!({"strip": strip.hex(), "offer": "12+2PE"})).unwrap();
    coil(&mut h, 0);
    let drawn = id(&h.run("newpage", json!({"generated": "terminal_blocks", "style": "graphic", "strip": strip.hex()})).unwrap(), "page");
    let parts = id(&h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    h.activate(first);
    F { h, strip, drawn, parts }
}

/// A coil with a part number of its own: one more line of the parts list.
fn coil(h: &mut H, i: u32) {
    let at = [20.0 + 30.0 * f64::from(i), 40.0];
    let device = h.run("place", json!({"symbol": "coil", "at": at})).unwrap()["device"].clone();
    h.run("partset", json!({"device": device, "manufacturer_part_no": format!("CT-{i}")})).unwrap();
}

/// The parts list as laid out from `o`.
fn laid(doc: &Document, page: PageId, o: &Reports) -> Arc<Laid> {
    Laid::shared(doc, page, GenKind::Report, Some(o))
}

/// What the sheets of `l` show.
fn shows(l: &Laid) -> String {
    format!("{l:?}")
}

impl F {
    /// The parts list as last laid out, and the sheets of the two pages, by the reports as last worked out.
    fn last(&mut self) -> (Arc<Laid>, [usize; 2]) {
        let (parts, pages) = (self.parts, [self.parts, self.drawn]);
        self.h.p(|p| {
            let (doc, o) = (p.ledger.document(), p.last_reports().expect("worked out before"));
            (laid(doc, parts, o), pages.map(|page| generated::sheets_of(doc, page, Some(o))))
        })
    }

    /// The same with the reports brought up to date.
    fn read(&mut self) -> (Arc<Laid>, [usize; 2]) {
        self.h.cfg(|p| _ = p.reports());
        self.last()
    }

    /// The same of reports worked out from nothing.
    fn from_nothing(&mut self) -> (Arc<Laid>, [usize; 2]) {
        let doc = self.h.doc();
        let o = Reports::build(&doc);
        (laid(&doc, self.parts, &o), [self.parts, self.drawn].map(|page| generated::sheets_of(&doc, page, Some(&o))))
    }
}

/// A page is laid out once however often it is read, an edit lays nothing out, and once the lists are read its sheets are
/// those of the project as it is.
#[test]
fn a_page_is_laid_out_once_until_the_lists_are_read_after_an_edit() {
    let mut f = fixture(0x5e37_0001);
    let (before, sheets) = f.read();
    assert!(Arc::ptr_eq(&before, &f.read().0), "read again, it is the one kept");
    assert_eq!(sheets, [1, 1]);

    // Run by itself: the harness reads the checks after a command, and those read the lists.
    f.h.s.execute("place", &json!({"symbol": "coil", "at": [20, 20]})).unwrap();
    let placed = f.h.doc();
    f.h.trail.push(placed);
    assert!(!f.h.p(|p| p.derived().reports_current()));
    let (kept, as_before) = f.last();
    assert!(Arc::ptr_eq(&before, &kept), "the edit laid nothing out");
    assert_eq!(as_before, sheets);

    coil(&mut f.h, 1);
    f.h.run("strip", json!({"strip": f.strip.hex(), "offer": "90"})).unwrap();
    let (after, grown) = f.read();
    assert!(!Arc::ptr_eq(&before, &after));
    assert!(shows(&after).contains("CT-1") && !shows(&before).contains("CT-1"));
    assert!(grown[1] > sheets[1], "the strip takes more sheets: {grown:?}");
    let (built, counted) = f.from_nothing();
    assert_eq!((shows(&after), grown), (shows(&built), counted));

    // Taken back, both are as they were.
    for _ in 0..4 {
        f.h.run("undo", json!({})).unwrap();
    }
    let (back, sheets_back) = f.read();
    assert_eq!((shows(&back), sheets_back), (shows(&before), sheets));
}

/// A page that runs onto the number of the next is told from the sheets as they are now.
#[test]
fn a_page_that_runs_onto_the_next_is_told_from_its_sheets_as_they_are() {
    let mut f = fixture(0x5e37_0002);
    let numbers = f.h.p(|p| [f.drawn, f.parts].map(|page| ecad_model::document::book::page_number(p.ledger.document(), page)));
    assert_eq!(generated::sheet_number(&numbers[0], 1), numbers[1], "the parts list comes right after the strip");
    let rows = |f: &mut F, kind: &str| {
        let v = f.h.run("checks", json!({"kinds": [kind]})).unwrap();
        v["rows"].as_array().or_else(|| v["checks"].as_array()).unwrap_or_else(|| panic!("no rows: {v}")).len()
    };
    assert_eq!(rows(&mut f, "continuation-clash"), 0);
    f.h.run("strip", json!({"strip": f.strip.hex(), "offer": "90"})).unwrap();
    assert!(rows(&mut f, "continuation-clash") > 0, "the drawn strip runs onto the parts list's number");
    f.h.run("undo", json!({})).unwrap();
    assert_eq!(rows(&mut f, "continuation-clash"), 0);
}
