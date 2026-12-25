//! A strip edited as a list: `stripnew` makes one with no drawing; `stripposition` inserts, deletes and moves a
//! position, and everything the strip holds by position follows its terminal.

use crate::common::{H, id, strip_value};
use crate::plc::contracts::refused;
use ecad_electrical::reports::Group;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::{Value, json};

/// `-X01`: six drawn terminals, 1…6 left to right on six wires, offering eight.
struct F {
    h: H,
    strip: DeviceId,
    terms: Vec<ConnectionPointId>,
}

fn fixture(seed: u64) -> F {
    let mut h = H::numbered(seed);
    h.first_page();
    for i in 0..6 {
        let x = 50.0 + 40.0 * f64::from(i);
        h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [30, 160], "to": [280, 160]})).unwrap();
    let terms = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let strip: DeviceId = id(&v, "strip");
    h.run("strip", json!({"strip": strip.hex(), "offer": "8"})).unwrap();
    F { h, strip, terms }
}

impl F {
    fn edit(&mut self, edit: &str, at: &str) -> Value {
        let v = self.h.run("stripposition", json!({"strip": self.strip.hex(), "edit": edit, "at": at})).unwrap();
        self.same_as_built();
        v
    }

    fn held(&mut self, key: &str) -> Option<String> {
        strip_value(&self.h.doc(), self.strip, key)
    }

    /// Each terminal's position, in the order they were drawn (`-`: deleted).
    fn labels(&mut self) -> String {
        let doc = self.h.doc();
        let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&doc, self.strip);
        let of = |t: &ConnectionPointId| at.iter().find(|p| p.connection_points().any(|x| x == *t)).map_or("-", |p| p.label.as_str());
        self.terms.iter().map(of).collect::<Vec<_>>().join(" ")
    }

    fn net(&mut self, i: usize) -> Option<Vec<ConnectionPointId>> {
        let doc = self.h.doc();
        let net = doc.connectivity().net_of_conductor(doc.ends_at(self.terms[i]).first()?.0)?;
        Some(
            self.terms
                .iter()
                .copied()
                .filter(|t| doc.ends_at(*t).first().and_then(|(w, _)| doc.connectivity().net_of_conductor(*w)) == Some(net))
                .collect(),
        )
    }

    fn same_as_built(&mut self) {
        let (kept, built) = self.h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
        assert!(kept.strips == built.strips, "strips differ:\nkept {:#?}\nbuilt {:#?}", kept.strips.strips, built.strips.strips);
        self.h.checks_as_built("strips");
        assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
    }
}

/// A strip with a jumper bar over 1…4, a partition after 3, a marker on 4 and a part line for 2 and 4.
fn dressed(seed: u64) -> F {
    let mut f = fixture(seed);
    let s = f.strip.hex();
    f.h.run("jumper", json!({"strip": s, "positions": "1-4"})).unwrap();
    f.h.run("accessory", json!({"strip": s, "at": "3", "items": ["partition"]})).unwrap();
    f.h.run("accessory", json!({"strip": s, "at": "4", "on": true, "items": ["marker"]})).unwrap();
    f.h.run("partline", json!({"device": s, "add": {"part_number": "SL-1", "for": "2, 4"}})).unwrap();
    f
}

#[test]
fn an_inserted_spare_makes_room_and_joins_no_jumper_bar() {
    let mut f = dressed(1);
    let nets: Vec<_> = (0..6).map(|i| f.net(i)).collect();
    let before = f.h.doc();
    let v = f.edit("insert", "2");
    assert_eq!(v["position"], "3", "{v}");
    assert_eq!(f.labels(), "1 2 4 5 6 7");
    assert_eq!(f.held("offer").as_deref(), Some("9"));
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-2, 4-5"), "the new position is not in it");
    assert_eq!(f.held("after.4").as_deref(), Some("partition"), "it stays after its terminal");
    assert_eq!(f.held("after.3"), None);
    let line = f.h.doc().devices()[&f.strip].accessories[0].applies_to.iter().map(|s| s.as_str().to_string()).collect::<Vec<_>>();
    assert_eq!(line, ["2", "5"], "the part line follows its terminals");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "no net changes");
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc() == before, "one undo takes it all back");
}

#[test]
fn a_deleted_position_goes_from_the_page_and_leaves_its_wires_open() {
    let mut f = dressed(2);
    let (routes, items) = (f.h.doc().routes().len(), f.h.doc().items().len());
    let v = f.edit("delete", "3");
    assert!(v["message"].as_str().unwrap().contains("open"), "{v}");
    assert!(v["message"].as_str().unwrap().contains("off page 1 "), "it names the page the symbol went from: {v}");
    assert_eq!(f.labels(), "1 2 - 3 4 5");
    assert_eq!(f.held("offer").as_deref(), Some("7"));
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-3"));
    assert_eq!(f.held("after.2").as_deref(), Some("partition"), "the partition stays where it is on the rail");
    let doc = f.h.doc();
    assert_eq!(doc.routes().len(), routes, "its wires stay");
    assert!(doc.items().len() < items, "its symbol goes");
    assert_eq!(f.net(0).map(|n| n.len()), Some(3), "the bar still joins the other three");

    // A spare goes too, and a jumper bar left with one position goes with the other.
    let v = f.edit("delete", "7");
    assert!(!v["message"].as_str().unwrap().contains("page"), "a spare has no symbol: {v}");
    assert_eq!(f.held("offer").as_deref(), Some("6"));
    f.edit("delete", "1");
    f.edit("delete", "1");
    assert_eq!(f.held("jumper_bar.1"), None);
}

#[test]
fn a_moved_terminal_takes_its_accessories_and_jumper_bar_with_it() {
    let mut f = dressed(3);
    let nets: Vec<_> = (0..6).map(|i| f.net(i)).collect();
    let v = f.edit("down", "4");
    assert_eq!(v["position"], "5", "{v}");
    assert_eq!(f.labels(), "1 2 3 5 4 6");
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-3, 5"));
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "no net changes");
    f.edit("up", "5");
    assert_eq!(f.labels(), "1 2 3 4 5 6");
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-4"));
    // Past a spare: the drawn terminal takes its number.
    f.edit("down", "6");
    assert_eq!(f.labels(), "1 2 3 4 5 7");
    assert_eq!(f.held("offer").as_deref(), Some("8"));
}

#[test]
fn an_edit_that_cannot_come_out_as_asked_is_refused() {
    let mut f = fixture(4);
    let s = f.strip.hex();
    let ask = |edit: &str, at: &str| json!({"strip": s, "edit": edit, "at": at});
    refused(&mut f.h, "stripposition", ask("up", "1"), &["already the first position"]);
    refused(&mut f.h, "stripposition", ask("down", "7"), &["both spare"]);
    refused(&mut f.h, "stripposition", ask("delete", "99"), &["has no position 99"]);
    // Feed-through spares are given out before PE ones, so a PE spare cannot stand between them.
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "insert", "at": "2", "type": "x3"}), &["by type"]);
}

#[test]
fn a_new_strip_needs_no_drawing() {
    let mut f = fixture(5);
    let v = f.h.run("stripnew", json!({"offer": "3+1PE"})).unwrap();
    f.same_as_built();
    let made: DeviceId = id(&v, "strip");
    assert_ne!(v["tag"], "-X01");
    assert_eq!(strip_value(&f.h.doc(), made, "offer").as_deref(), Some("3+1PE"));
    let plan = f.h.run("stripplan", json!({"strip": made.hex()})).unwrap();
    assert_eq!(plan["strips"][0]["rows"].as_array().unwrap().len(), 4, "a row for each spare: {plan}");
    let taken = v["tag"].clone();
    refused(&mut f.h, "stripnew", json!({"tag": taken}), &["already a terminal strip"]);
    // Its first terminal drawn is its first position.
    f.h.wire_pp(&[(400.0, 220.0), (400.0, 100.0)]).unwrap();
    let v = f.h.run("terminalblocks", json!({"strip": made.hex(), "from": [390, 160], "to": [410, 160]})).unwrap();
    assert_eq!(v["connection_points"][0]["position"], "1", "{v}");
    f.same_as_built();
}

/// A copy of a strip has its terminals undrawn, and what each one held goes with it, to its new number where types mix.
#[test]
fn a_copied_strip_keeps_what_its_terminals_hold() {
    let mut f = dressed(0x0360_0c01);
    let s = f.strip;
    let copy = |h: &mut H| -> DeviceId {
        let v = h.run("ecadduplicate", json!({"device": s.hex()})).unwrap();
        serde_json::from_value(v["made"][0]["device"].clone()).unwrap()
    };
    let read = |h: &mut H, c: DeviceId| {
        let d = h.doc();
        let strip = d.devices()[&c].device_type.as_strip().unwrap().clone();
        let bars: Vec<String> = strip.jumper_bars.values().map(|j| format!("{:?}", strip.positions_of(j))).collect();
        let marked: Vec<String> = strip.blocks().filter(|(_, b)| b.marker).map(|(_, b)| b.label.to_string()).collect();
        let lines = d.devices()[&c].accessories.clone();
        (strip.blocks().map(|(_, b)| b.label.to_string()).collect::<Vec<_>>(), bars, marked, lines)
    };
    let c = copy(&mut f.h);
    assert_eq!(read(&mut f.h, c), read(&mut f.h, s), "all of one type: the same numbers");
    f.same_as_built();

    // With a fuse terminal first on the rail the copy numbers it after the feed-through ones.
    f.h.wire_pp(&[(400.0, 220.0), (400.0, 100.0)]).unwrap();
    f.h.run("terminalblocks", json!({"strip": s.hex(), "type": "FUSE", "from": [390, 160], "to": [410, 160]})).unwrap();
    f.edit("up", "7");
    f.edit("up", "6");
    let c = copy(&mut f.h);
    let (labels, bars, marked, _) = read(&mut f.h, c);
    assert_eq!(labels.len(), read(&mut f.h, s).0.len());
    let (d, joined) = (f.h.doc(), bars.concat());
    let strip = d.devices()[&c].device_type.as_strip().unwrap();
    let fuse = strip
        .blocks()
        .find(|(_, b)| matches!(b.function, ecad_model::objects::devices::BlockFunction::Fuse(_)))
        .expect("its fuse terminal")
        .1
        .label
        .to_string();
    assert_eq!(labels.last(), Some(&fuse), "spares are numbered by type");
    assert_eq!((marked.len(), joined.is_empty()), (1, false), "the marker and the jumper bar went along");
    f.same_as_built();
}

/// A copy's undrawn terminals keep their fuse rating, level label, own part and new sheet, at their new numbers; drawn, a
/// terminal still has them; its drawing erased, the rating and the label go.
#[test]
fn a_copied_strip_keeps_ratings_labels_parts_and_sheets() {
    let mut f = fixture(0x0360_0c05);
    let s = f.strip.hex();
    f.h.wire_pp(&[(400.0, 220.0), (400.0, 100.0)]).unwrap();
    f.h.run("terminalblocks", json!({"strip": s, "type": "FUSE", "from": [390, 160], "to": [410, 160]})).unwrap();
    f.edit("up", "7");
    let point = f.h.doc().connection_points_of(f.strip).find(|(_, p)| p.label.as_ref().is_some_and(|l| l.as_str() == "6")).unwrap().0;
    f.h.run("terminalblocklabel", json!({"connection_point": point.hex(), "text": "F6"})).unwrap();
    f.h.run("setprop", json!({"device": s, "key": "rating.6", "value": "2A"})).unwrap();
    f.h.run("strippart", json!({"strip": s, "at": "6", "part_number": "TB-F"})).unwrap();
    f.edit("new_sheet", "6");

    let v = f.h.run("ecadduplicate", json!({"device": s})).unwrap();
    let message = v["message"].as_str().unwrap();
    assert!(message.contains("another number") && !message.contains("not copied"), "{message}");
    let c: DeviceId = serde_json::from_value(v["made"][0]["device"].clone()).unwrap();
    let held = |f: &mut F| {
        f.same_as_built();
        let doc = f.h.doc();
        let strip = doc.devices()[&c].device_type.as_strip().unwrap();
        let b = strip.blocks().map(|(_, b)| b).find(|b| b.fuse().is_some() || !b.levels.is_empty());
        b.map(|b| (b.label.to_string(), b.levels.len(), b.part.as_ref().and_then(|p| p.part_number().map(|n| n.to_string())), b.new_sheet))
    };
    let copied = held(&mut f).expect("the fuse terminal kept what it holds");
    assert_ne!(copied.0, "6");
    assert_eq!((copied.1, copied.2.as_deref(), copied.3), (1, Some("TB-F"), true));

    f.h.wire_pp(&[(500.0, 220.0), (500.0, 100.0)]).unwrap();
    let ask = json!({"strip": c.hex(), "type": "FUSE", "position": copied.0, "from": [490, 160], "to": [510, 160]});
    let v = f.h.run("terminalblocks", ask).unwrap();
    assert_eq!(held(&mut f), Some(copied.clone()), "{v}");
    // Another of its terminals drawn: a strip whose last symbol goes is deleted with it.
    f.h.wire_pp(&[(540.0, 220.0), (540.0, 100.0)]).unwrap();
    f.h.run("terminalblocks", json!({"strip": c.hex(), "from": [530, 160], "to": [550, 160]})).unwrap();
    let doc = f.h.doc();
    let block = doc.connection_points_of(c).find(|(_, p)| p.label.as_ref().is_some_and(|l| l.as_str() == copied.0)).unwrap().0;
    let drawn = doc.representations_of(ecad_model::Subject::Device(c)).find(|(_, r)| r.connection_points.contains_key(&block)).unwrap().1;
    let item = f.h.cfg(|p| p.pages[&drawn.page].map.item(drawn.items[0]).unwrap().hex());
    f.h.run("erase", json!({"handles": [item]})).unwrap();
    assert_eq!(held(&mut f), None, "erased from the page");
}

/// The printed terminal plan says which terminal is another part, so its number never reads as a quantity.
#[test]
fn the_terminal_plan_says_terminal_before_the_number_of_another_part() {
    let mut f = fixture(0x0360_0c06);
    let s = f.strip.hex();
    f.h.run("strippart", json!({"strip": s, "at": "1", "part_number": "TB-10"})).unwrap();
    let page = f.h.run("newpage", json!({"generated": "terminal_blocks", "strip": s})).unwrap();
    let page = serde_json::from_value(page["page"].clone()).unwrap();
    let (texts, _) = crate::pages::shown_sheet::shown(&mut f.h, page);
    assert!(texts.iter().any(|t| t.contains("terminal 1 (part: TB-10)")), "{texts:?}");
}

/// Several positions in one edit come out as one after another would, in one transaction.
#[test]
fn several_positions_are_deleted_and_inserted_in_one_edit() {
    let edit_all = |f: &mut F, edit: &str, at: &[&str]| f.h.run("stripposition", json!({"strip": f.strip.hex(), "edit": edit, "at": at})).unwrap();
    for (edit, at) in [("delete", ["2", "5"]), ("insert", ["1", "3"])] {
        let (mut together, mut apart) = (dressed(0x0360_0c02), dressed(0x0360_0c02));
        let steps = together.h.cfg(|p| p.ledger.log().len());
        edit_all(&mut together, edit, &at);
        assert_eq!(together.h.cfg(|p| p.ledger.log().len()), steps + 1, "one undo step");
        together.same_as_built();
        for one in at.iter().rev() {
            edit_all(&mut apart, edit, &[one]);
        }
        assert_eq!(together.labels(), apart.labels(), "{edit}");
        let holds = |f: &mut F| {
            let strip = f.h.doc().devices()[&f.strip].device_type.as_strip().unwrap().clone();
            (strip.items.into_iter().map(|i| i.kind).collect::<Vec<_>>(), strip.jumper_bars, strip.offer)
        };
        assert_eq!(holds(&mut together), holds(&mut apart), "{edit}: what the terminals hold follows them");
    }
}

/// A part typed for one terminal is bought in place of its type's, goes with the terminal, and is its type's again when
/// cleared.
#[test]
fn a_terminal_with_a_part_of_its_own_is_bought_as_that_part() {
    let mut f = fixture(0x5e_08);
    let s = f.strip.hex();
    f.h.run("strippart", json!({"strip": s, "item": "feedthrough", "part_number": "TB-2", "maker": "Acme", "order_code": "O-2"})).unwrap();
    let bought = |f: &mut F| -> Vec<(String, Option<String>, usize)> {
        f.same_as_built();
        let o = f.h.cfg(|p| p.reports().clone());
        let strip = o.strips.get(f.strip).unwrap();
        strip.bought().map(|t| (t.part_number.clone().unwrap(), t.article_number.clone(), t.bought())).collect()
    };
    let all = ("TB-2".to_string(), Some("O-2".to_string()), 8);
    assert_eq!(bought(&mut f), std::slice::from_ref(&all));

    let v = f.h.run("strippart", json!({"strip": s, "at": "3", "part_number": "TB-4"})).unwrap();
    assert_eq!((v["maker"].as_str(), v["order_code"].as_str()), (Some("Acme"), None), "another part has another order code");
    let own = |n: usize| vec![("TB-2".to_string(), Some("O-2".to_string()), n), ("TB-4".to_string(), None, 1)];
    assert_eq!(bought(&mut f), own(7));
    f.edit("insert", "1");
    let doc = f.h.doc();
    let strip = ecad_electrical::terminal_strips::strip_of(&doc, f.strip).unwrap();
    assert_eq!(strip.blocks().filter(|(_, b)| b.part.is_some()).map(|(_, b)| b.label.as_str()).collect::<Vec<_>>(), ["4"]);

    refused(&mut f.h, "strippart", json!({"strip": s, "at": "99", "part_number": "X"}), &["no position 99"]);
    f.h.run("strippart", json!({"strip": s, "at": "4", "clear": true})).unwrap();
    assert_eq!(bought(&mut f).len(), 1);
}
