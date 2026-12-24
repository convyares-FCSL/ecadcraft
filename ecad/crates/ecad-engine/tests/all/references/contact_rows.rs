//! Which contacts a contact table lists (docs/design/references.md, "Which contacts it lists"): all of them or the used
//! ones, chosen for the project or one device, and a change-over contact in one row however much of it is drawn.

use crate::common::{H, id};
use ecad_electrical::references::devices::table::Shape;
use ecad_model::{DeviceId, PageId, RepresentationId};
use serde_json::{Value, json};

struct Relay {
    h: H,
    k: DeviceId,
    coil: RepresentationId,
    page: PageId,
}

/// A coil on the first page that offers `offer`.
fn relay(seed: u64, offer: &str) -> Relay {
    let mut h = H::new(seed);
    h.s.viewport_px = (1280.0, 800.0);
    let page = h.first_page();
    let v = h.run("place", json!({"symbol": "coil", "at": [60, 200]})).unwrap();
    let k = id(&v, "device");
    h.run("setprop", json!({"device": id::<DeviceId>(&v, "device").hex(), "key": "contacts", "value": offer})).unwrap();
    Relay { h, k, coil: id(&v, "representation"), page }
}

impl Relay {
    fn contact(&mut self, symbol: &str, x: f64) -> RepresentationId {
        id(&self.h.run("place", json!({"symbol": symbol, "at": [x, 200], "device": self.k.hex()})).unwrap(), "representation")
    }
    fn set(&mut self, key: &str, value: Value) {
        self.h.run("setprop", json!({"device": self.k.hex(), "key": key, "value": value})).unwrap();
    }
    fn project(&mut self, value: &str) {
        self.h.run("setdefault", json!({"key": "print.contact_table_rows", "level": "project", "value": value})).unwrap();
    }
    /// What the coil's table prints, as its page now holds it (not worked out afresh), row by row.
    fn printed(&mut self) -> Vec<Vec<String>> {
        let (coil, page) = (self.coil, self.page);
        self.h.p(|p| {
            let mut rows: Vec<Vec<String>> = Vec::new();
            for part in ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page) {
                if let (true, Some(i), Shape::Text { value, .. }) = (part.rep == coil, part.row, part.shape) {
                    rows.resize(rows.len().max(i + 1), Vec::new());
                    rows[i].push(value);
                }
            }
            rows
        })
    }
    fn labels(&mut self) -> Vec<String> {
        self.printed().into_iter().map(|r| r[..r.len() - 1].join("/")).collect()
    }
    fn contacts(&mut self) -> Value {
        self.h.run("contacts", json!({"device": self.k.hex()})).unwrap()
    }
}

#[test]
fn used_leaves_the_spare_contacts_out_and_all_brings_them_back() {
    let mut r = relay(7401, "3P+1NO+1NC+1CO");
    r.contact("no", 120.0);
    let all = r.printed();
    assert_eq!(r.labels(), ["1/2", "3/4", "5/6", "13/14", "21/22", "31/32/34"], "all is what a table prints unless told");
    r.set("contact_rows", json!("used"));
    assert_eq!(r.labels(), ["13/14"]);
    // What is spare is still known: the device's list, not its print.
    let c = r.contacts();
    assert_eq!(c["rows"].as_array().unwrap().len(), 6, "{c}");
    assert_eq!((&c["contact_rows"], &c["contact_rows_from"]), (&json!("used"), &json!("device")), "{c}");
    r.set("contact_rows", json!("all"));
    assert_eq!(r.printed(), all);
    r.set("contact_rows", json!("used"));
    r.h.run("undo", json!({})).unwrap();
    assert_eq!(r.printed(), all, "undo");
}

#[test]
fn a_device_with_nothing_drawn_has_no_table_of_used_contacts() {
    let mut r = relay(7402, "2NO");
    assert_eq!(r.labels(), ["13/14", "23/24"]);
    r.set("contact_rows", json!("used"));
    assert!(r.contacts()["table"].is_null());
    let (coil, page) = (r.coil, r.page);
    let left = r.h.p(|p| ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page).iter().any(|x| x.rep == coil));
    assert!(!left, "no bar and no title over nothing");
}

#[test]
fn the_project_chooses_and_a_device_may_say_otherwise() {
    let mut r = relay(7403, "2NO");
    r.contact("no", 120.0);
    r.project("used");
    assert_eq!(r.labels(), ["13/14"]);
    assert_eq!((&r.contacts()["contact_rows"], &r.contacts()["contact_rows_from"]), (&json!("used"), &json!("project")));
    r.set("contact_rows", json!("all"));
    assert_eq!(r.labels(), ["13/14", "23/24"]);
    r.set("contact_rows", Value::Null);
    assert_eq!(r.labels(), ["13/14"], "the project's again");
}

#[test]
fn a_word_that_is_no_choice_is_refused_with_the_choices() {
    let mut r = relay(7404, "2NO");
    let head = r.h.head();
    let k = r.k.hex();
    let e = r.h.run("setprop", json!({"device": k, "key": "contact_rows", "value": "spare"})).unwrap_err();
    assert!(e.contains("used") && e.contains("all"), "{e}");
    let lamp: DeviceId = id(&r.h.run("place", json!({"symbol": "lamp", "at": [200, 200]})).unwrap(), "device");
    let before = r.h.head();
    assert_eq!(before, head + 1);
    assert!(r.h.run("setprop", json!({"device": lamp.hex(), "key": "contact_rows", "value": "used"})).is_err());
    assert_eq!(r.h.head(), before, "a refusal writes nothing");
}

/// The page's own drawing follows each choice, and so do the preview and the DXF file.
#[test]
fn the_page_the_preview_and_the_file_follow_the_choice() {
    let mut r = relay(7405, "13/14 NO, S23/S24 NO");
    r.contact("no", 120.0);
    let (coil, page) = (r.coil, r.page);
    let spare_in_preview = |r: &mut Relay| {
        r.h.p(|p| {
            let d = ecad_engine::pages::preview::preview_drawing(p, page).unwrap();
            format!("{:?}", d.model.iter().collect::<Vec<_>>()).contains("\"S23\"")
        })
    };
    let spare_in_dxf = |r: &mut Relay| {
        let dir = tempfile::tempdir().unwrap();
        r.h.run("exportdxf", json!({"folder": dir.path().to_string_lossy()})).unwrap();
        let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
        files.iter().any(|f| String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).lines().any(|l| l.trim() == "S23"))
    };
    // Another page is the one open while the choice changes: the coil's is drawn again when it is shown.
    let other: PageId = id(&r.h.run("newpage", json!({"title": "Other"})).unwrap(), "page");
    let drawn = |r: &mut Relay| {
        r.h.activate(page);
        let n = r.h.p(|p| (0u32..400).map_while(|i| p.pages[&page].map.reference(coil, i)).count());
        r.h.activate(other);
        n
    };
    let all = drawn(&mut r);
    assert!(spare_in_preview(&mut r) && spare_in_dxf(&mut r));
    let named = |r: &mut Relay, f: &dyn Fn(&mut Relay)| {
        let mark = r.h.p(|p| p.change_count());
        f(r);
        r.h.p(|p| p.changes_since(mark)).is_none_or(|pages| pages.contains(&page))
    };
    assert!(named(&mut r, &|r| r.set("contact_rows", json!("used"))));
    assert!(drawn(&mut r) < all, "the device's choice");
    assert!(!spare_in_preview(&mut r) && !spare_in_dxf(&mut r));
    r.set("contact_rows", Value::Null);
    assert_eq!(drawn(&mut r), all);
    assert!(named(&mut r, &|r| r.project("used")));
    assert!(drawn(&mut r) < all, "the project's choice");
    assert!(!spare_in_preview(&mut r) && !spare_in_dxf(&mut r));
}

/// One side of a change-over contact drawn as a plain contact takes the change-over's one row.
#[test]
fn a_change_over_drawn_by_one_side_is_one_row_with_its_three_numbers() {
    for (seed, side, offer, x) in [(7406, "nc", "11/12 NC", "12"), (7407, "no", "11/14 NO", "14")] {
        let mut r = relay(seed, offer);
        let rep = r.contact(side, 120.0);
        r.set("contacts", json!("11/12/14 CO, 23/24 NO"));
        assert_eq!(r.labels(), ["11/12/14", "23/24"], "{x}");
        let c = r.contacts();
        let row = &c["rows"][0];
        assert_eq!((&row["kind"], &row["state"], &row["representation"]), (&json!("CO"), &json!("drawn"), &json!(rep.hex())), "{c}");
        assert_eq!(c["over"], 0, "{c}");
        let place = r.printed()[0].last().unwrap().clone();
        assert!(place.contains('/'), "its place: {place}");
        r.set("contact_rows", json!("used"));
        assert_eq!(r.labels(), ["11/12/14"]);
        // It is that contact, not one too many.
        let checks = r.h.run("checks", json!({"kinds": ["too-many-contacts"]})).unwrap();
        assert!(checks["checks"].as_array().unwrap().is_empty(), "{checks}");
    }
}

/// A contact with other numbers is not a side of the change-over, and with no list nothing is guessed.
#[test]
fn two_numbers_alone_never_make_a_change_over() {
    let mut r = relay(7408, "11/12 NC");
    r.contact("nc", 120.0);
    r.set("contacts", json!("21/22/24 CO"));
    assert_eq!(r.labels(), ["11/12", "21/22/24"]);
    r.set("contacts", Value::Null);
    assert_eq!(r.labels(), ["11/12"]);
    r.set("contact_rows", json!("used"));
    assert_eq!(r.labels(), ["11/12"]);
}
