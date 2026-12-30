//! A strip edited as a list: `stripnew` makes one with no drawing; `stripposition` inserts, deletes and moves a
//! position, and everything the strip holds by position follows its terminal.

use crate::common::{H, id, strip_value};
use crate::plc::contracts::refused;
use ecad_electrical::reports::Group;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::{Value, json};

/// `-X01`: six drawn terminals, 1…6 left to right on six wires, offering eight.
pub(crate) struct F {
    pub(crate) h: H,
    pub(crate) strip: DeviceId,
    terms: Vec<ConnectionPointId>,
}

pub(crate) fn fixture(seed: u64) -> F {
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
    f.h.run("jumperbar", json!({"strip": s, "positions": "1-4"})).unwrap();
    f.h.run("accessory", json!({"strip": s, "at": "3", "items": ["partition"]})).unwrap();
    f.h.run("accessory", json!({"strip": s, "at": "4", "on": true, "items": ["marker"]})).unwrap();
    f.h.run("partline", json!({"device": s, "add": {"manufacturer_part_no": "SL-1", "for": "2, 4"}})).unwrap();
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

/// A spare goes in before a terminal: on its number, which counts up with those after it, or on a free number before it. What
/// is after the terminal before stays there.
#[test]
fn a_spare_goes_in_before_a_terminal() {
    let mut f = dressed(1);
    let nets: Vec<_> = (0..6).map(|i| f.net(i)).collect();
    let before = f.h.doc();
    let v = f.edit("insert_before", "3");
    assert_eq!((v["position"].as_str(), f.labels().as_str()), (Some("3"), "1 2 4 5 6 7"), "{v}");
    assert_eq!(f.held("after.4").as_deref(), Some("partition"), "it stays after its terminal");
    f.edit("insert_before", "1");
    assert_eq!(f.labels(), "2 3 5 6 7 8");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "no net changes");
    f.h.run("undo", json!({})).unwrap();
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc() == before, "each is one undo step");

    let s = f.strip.hex();
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "insert_before"}), &["Name the position"]);
    // Several together, each before its own terminal.
    f.h.run("stripposition", json!({"strip": s, "edit": "insert_before", "at": ["1", "3"]})).unwrap();
    assert_eq!(f.labels(), "2 3 5 6 7 8");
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

/// A copy of a strip has its terminals undrawn, each with its number, its type and what it held.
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

    // A fuse terminal between feed-through ones too.
    f.h.wire_pp(&[(400.0, 220.0), (400.0, 100.0)]).unwrap();
    f.h.run("terminalblocks", json!({"strip": s.hex(), "type": "FUSE", "from": [390, 160], "to": [410, 160]})).unwrap();
    f.edit("up", "7");
    f.edit("up", "6");
    let c = copy(&mut f.h);
    assert_eq!(read(&mut f.h, c), read(&mut f.h, s), "of mixed types: the same numbers");
    let types =
        |h: &mut H, c: DeviceId| -> Vec<_> { h.doc().devices()[&c].device_type.as_strip().unwrap().blocks().map(|(_, b)| b.terminal_type).collect() };
    assert_eq!(types(&mut f.h, c), types(&mut f.h, s));
    f.same_as_built();
}

/// A copy's undrawn terminals keep their number, fuse rating, level label, own part and new sheet; drawn, a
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
    f.h.run("strippart", json!({"strip": s, "at": "6", "manufacturer_part_no": "TB-F"})).unwrap();
    f.edit("new_sheet", "6");

    let v = f.h.run("ecadduplicate", json!({"device": s})).unwrap();
    let message = v["message"].as_str().unwrap();
    assert!(!message.contains("another number") && !message.contains("not copied"), "{message}");
    let c: DeviceId = serde_json::from_value(v["made"][0]["device"].clone()).unwrap();
    let held = |f: &mut F| {
        f.same_as_built();
        let doc = f.h.doc();
        let strip = doc.devices()[&c].device_type.as_strip().unwrap();
        let b = strip.blocks().map(|(_, b)| b).find(|b| b.fuse().is_some() || !b.levels.is_empty());
        b.map(|b| (b.label.to_string(), b.levels.len(), b.part.as_ref().and_then(|p| p.manufacturer_part_no().map(|n| n.to_string())), b.new_sheet))
    };
    let copied = held(&mut f).expect("the fuse terminal kept what it holds");
    assert_eq!(copied.0, "6");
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
    f.h.run("strippart", json!({"strip": s, "at": "1", "manufacturer_part_no": "TB-10"})).unwrap();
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
    f.h.run(
        "strippart",
        json!({"strip": s, "item": "feedthrough", "manufacturer_part_no": "TB-2", "manufacturer": "Acme", "supplier_part_no": "O-2"}),
    )
    .unwrap();
    let bought = |f: &mut F| -> Vec<(String, Option<String>, usize)> {
        f.same_as_built();
        let o = f.h.cfg(|p| p.reports().clone());
        let strip = o.strips.get(f.strip).unwrap();
        strip.bought().map(|t| (t.manufacturer_part_no.clone().unwrap(), t.supplier_part_no.clone(), t.bought())).collect()
    };
    let all = ("TB-2".to_string(), Some("O-2".to_string()), 8);
    assert_eq!(bought(&mut f), std::slice::from_ref(&all));

    let v = f.h.run("strippart", json!({"strip": s, "at": "3", "manufacturer_part_no": "TB-4"})).unwrap();
    assert_eq!((v["manufacturer"].as_str(), v["supplier_part_no"].as_str()), (Some("Acme"), None), "another part has another order code");
    let own = |n: usize| vec![("TB-2".to_string(), Some("O-2".to_string()), n), ("TB-4".to_string(), None, 1)];
    assert_eq!(bought(&mut f), own(7));
    f.edit("insert", "1");
    let doc = f.h.doc();
    let strip = ecad_electrical::terminal_strips::strip_of(&doc, f.strip).unwrap();
    assert_eq!(strip.blocks().filter(|(_, b)| b.part.is_some()).map(|(_, b)| b.label.as_str()).collect::<Vec<_>>(), ["4"]);

    refused(&mut f.h, "strippart", json!({"strip": s, "at": "99", "manufacturer_part_no": "X"}), &["no position 99"]);
    f.h.run("strippart", json!({"strip": s, "at": "4", "clear": true})).unwrap();
    assert_eq!(bought(&mut f).len(), 1);
}

/// A terminal dragged along the rail takes the place it is dropped on in one step, and what each terminal holds goes with
/// it, to any place on the strip.
#[test]
fn a_position_moves_to_any_place_in_one_step() {
    let mut f = dressed(0x5e_09);
    let nets: Vec<_> = (0..6).map(|i| f.net(i)).collect();
    let before = f.h.doc();
    let go = |f: &mut F, at: Value, to: &str| f.h.run("stripposition", json!({"strip": f.strip.hex(), "edit": "move", "at": at, "to": to})).unwrap();
    let v = go(&mut f, json!("4"), "1");
    assert_eq!(v["position"], "1", "{v}");
    f.same_as_built();
    assert_eq!(f.labels(), "2 3 4 1 5 6");
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-4"));
    assert_eq!(f.held("after.4").as_deref(), Some("partition"), "it stays after its terminal");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "no net changes");
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc() == before, "one undo takes it all back");

    // Two together, past the spares: they come last.
    go(&mut f, json!(["1", "3"]), "8");
    f.same_as_built();
    assert_eq!(f.labels(), "7 1 8 2 3 4");
    let s = f.strip.hex();
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "move", "at": "5", "to": "6"}), &["all spare"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "move", "at": "7", "to": "7"}), &["there already"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "move", "at": "7", "to": "40"}), &["no position 40"]);
}

/// The clamp each wire of strip `c`'s drawn terminals lands on: position, clamp, wire number, and where on the page.
fn landings(h: &mut H, c: DeviceId) -> Vec<(String, u8, Option<String>, [i64; 2])> {
    let d = h.doc();
    let mut out = Vec::new();
    for (t, x) in d.connection_points_of(c) {
        for (w, _) in d.ends_at(t) {
            let page = d.representations_showing(t).next().unwrap().1.page;
            let at = ecad_model::connectivity::derive::connection_point_position(&d, page, t).unwrap();
            let n = d.wires()[&w].number.as_ref().map(|n| n.text.to_string());
            let clamp = ecad_electrical::terminal_strips::terminal_blocks::level_of(&d, t).1;
            out.push((x.label.as_ref().unwrap().to_string(), clamp, n, [at.x.round() as i64, at.y.round() as i64]));
        }
    }
    out.sort();
    out
}

/// Swapped, a terminal's wires are on its other clamp and nothing on the page moves; a whole multi-level terminal and one
/// on a wire that runs across are swapped too, and a second swap puts it back.
#[test]
fn a_swapped_terminals_wires_land_on_its_other_clamp() {
    let mut f = fixture(0x5e_10);
    f.h.wire_pp(&[(20.0, 60.0), (120.0, 60.0)]).unwrap();
    f.h.wire_pp(&[(400.0, 220.0), (400.0, 100.0)]).unwrap();
    let s = f.strip.hex();
    f.h.run("terminalblocks", json!({"strip": s, "from": [70, 50], "to": [70, 70]})).unwrap();
    let v = f.h.run("terminalblocks", json!({"strip": s, "type": "x2", "level": "All", "from": [390, 160], "to": [410, 160]})).unwrap();
    let whole = v["connection_points"][0]["position"].as_str().unwrap().to_string();
    let (was, nets, doc) = (landings(&mut f.h, f.strip), (0..6).map(|i| f.net(i)).collect::<Vec<_>>(), f.h.doc());
    let all = ["2", "7", &whole];
    let v = f.h.run("stripposition", json!({"strip": s, "edit": "swap", "at": all})).unwrap();
    f.same_as_built();
    let mut other = was.clone();
    for x in other.iter_mut().filter(|x| all.contains(&x.0.as_str())) {
        x.1 = 3 - x.1;
    }
    other.sort();
    assert!(all.iter().all(|a| was.iter().any(|x| x.0 == *a)), "each has wires: {was:?}");
    assert_eq!(landings(&mut f.h, f.strip), other, "{v}");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "no net changes");
    assert!(f.h.doc().wires() == doc.wires() && f.h.doc().routes() == doc.routes(), "each wire is as it was, with its number, type and core");
    f.h.run("stripposition", json!({"strip": s, "edit": "swap", "at": all})).unwrap();
    assert_eq!(landings(&mut f.h, f.strip), was);
    let v = f.h.run("stripposition", json!({"strip": s, "edit": "insert"})).unwrap();
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "swap", "at": v["position"]}), &["not drawn"]);
}

/// A jumper bar on fuse terminals follows the wires it joins, and one row of them is swapped together or not at all.
#[test]
fn a_bar_on_swapped_fuse_terminals_keeps_the_circuit() {
    let mut f = fixture(0x5e_11);
    for x in [300.0, 340.0] {
        f.h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
    }
    let s = f.strip.hex();
    f.h.run("strip", json!({"strip": s, "offer": null})).unwrap();
    f.h.run("terminalblocks", json!({"strip": s, "type": "FUSE", "from": [290, 160], "to": [350, 160]})).unwrap();
    f.h.run("jumperbar", json!({"strip": s, "positions": "7-8"})).unwrap();
    let nets = |h: &mut H| {
        let d = h.doc();
        let mut n: Vec<Vec<_>> = Vec::new();
        for w in d.wires().keys() {
            let on = d.connectivity().net_of_conductor(*w);
            n.push(d.wires().keys().filter(|x| d.connectivity().net_of_conductor(**x) == on).copied().collect());
        }
        n
    };
    let was = nets(&mut f.h);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "swap", "at": "7"}), &["Swap all its terminals together"]);
    f.h.run("stripposition", json!({"strip": s, "edit": "swap", "at": ["7", "8"]})).unwrap();
    f.same_as_built();
    assert_eq!(nets(&mut f.h), was);
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("7.1/2-8.1/2"));
}

/// The strip's positions as `label type`, in rail order.
fn types(h: &mut H, c: DeviceId) -> Vec<String> {
    let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&h.doc(), c);
    at.iter().map(|p| format!("{} {}", p.label, p.ty.type_word())).collect()
}

/// A terminal made a level of the one before it keeps its wires, bar, accessories and part line, the rest count down, and
/// made a terminal again all is as it was.
#[test]
fn a_terminal_becomes_a_level_of_the_one_before_it_and_back() {
    let mut f = dressed(0x5e_20);
    let (was, nets, doc) = (types(&mut f.h, f.strip), (0..6).map(|i| f.net(i)).collect::<Vec<_>>(), f.h.doc());
    let v = f.edit("demote", "4");
    assert_eq!(v["position"], "3");
    assert_eq!(types(&mut f.h, f.strip), ["1 feed-through", "2 feed-through", "3 x2", "4 feed-through", "5 feed-through"]);
    assert!(f.h.doc().wires() == doc.wires(), "each wire is as it was");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "the bar joins the same terminals");
    let line = f.h.doc().devices()[&f.strip].accessories[0].applies_to.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(line, ["2", "3"]);
    assert_eq!(f.held("after.3").as_deref(), Some("partition"));
    assert_eq!(f.held("offer").as_deref(), Some("6+1x2"));
    assert_eq!(f.edit("promote", "3")["position"], "4");
    assert_eq!(types(&mut f.h, f.strip), was);
    assert!(f.h.doc().wires() == doc.wires() && f.h.doc().routes() == doc.routes());
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets);
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-4"));
    assert_eq!(f.held("offer").as_deref(), Some("8"));
}

/// A third terminal makes three levels, a PE one an L/N/PE; the first level taken off leaves the others numbered from 1.
#[test]
fn levels_are_added_to_three_and_any_taken_off() {
    let mut f = fixture(0x5e_21);
    let s = f.strip.hex();
    f.h.run("strip", json!({"strip": s, "offer": null})).unwrap();
    let wires = f.h.doc().wires().clone();
    f.edit("demote", "2");
    f.edit("demote", "2");
    assert_eq!(f.labels(), "1 1 1 2 3 4");
    let v = f.h.run("stripposition", json!({"strip": s, "edit": "promote", "at": "1", "level": 1})).unwrap();
    f.same_as_built();
    assert_eq!(v["position"], "2");
    assert_eq!(f.labels(), "2 1 1 3 4 5");
    assert!(*f.h.doc().wires() == wires);
    f.h.wire_pp(&[(340.0, 220.0), (340.0, 100.0)]).unwrap();
    f.h.run("terminalblocks", json!({"strip": s, "type": "PE", "position": "6", "from": [330, 160], "to": [350, 160]})).unwrap();
    f.edit("demote", "5");
    f.edit("demote", "5");
    assert_eq!(types(&mut f.h, f.strip), ["1 x2", "2 feed-through", "3 feed-through", "4 lnpe"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "promote", "at": "4", "level": 1}), &["PE"]);
    f.edit("promote", "4");
    assert_eq!(types(&mut f.h, f.strip), ["1 x2", "2 feed-through", "3 feed-through", "4 x2", "5 pe"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "demote", "at": "1"}), &["first"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "promote", "at": "2"}), &["one level"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "demote", "at": "4"}), &["feed-through", "two-level"]);
}

/// Terminals with their wires at their left and right become levels with the same wires.
#[test]
fn terminals_wired_at_their_sides_become_levels() {
    let mut f = fixture(0x5e_22);
    let s = f.strip.hex();
    f.h.run("strip", json!({"strip": s, "offer": null})).unwrap();
    for x in [320.0, 380.0] {
        f.h.run("place", json!({"symbol": "terminal_block", "at": [x, 60], "device": s})).unwrap();
        f.h.wire_pp(&[(x - 20.0, 60.0), (x - 1.0, 60.0)]).unwrap();
        f.h.wire_pp(&[(x + 1.0, 60.0), (x + 20.0, 60.0)]).unwrap();
    }
    let (wires, was) = (f.h.doc().wires().clone(), landings(&mut f.h, f.strip));
    assert_eq!(was.iter().filter(|x| x.0 == "7" || x.0 == "8").count(), 4, "{was:?}");
    f.edit("demote", "8");
    assert_eq!(types(&mut f.h, f.strip).last().unwrap(), "7 x2");
    assert!(*f.h.doc().wires() == wires);
    let sides = |v: &[(String, u8, Option<String>, [i64; 2])]| v.iter().filter(|x| x.3[1] == 60).map(|x| x.1).collect::<Vec<_>>();
    let now = landings(&mut f.h, f.strip);
    assert_eq!(sides(&now).iter().filter(|c| **c == 1).count(), 2, "left is clamp 1: {now:?}");
    f.edit("promote", "7");
    assert_eq!(landings(&mut f.h, f.strip), was);
}

/// A fuse terminal taken off its strip is a device with the same wires, rating and part, and goes back.
#[test]
fn a_fuse_terminal_becomes_a_device_and_goes_back() {
    let mut f = fixture(0x5e_23);
    let s = f.strip.hex();
    f.h.run("strip", json!({"strip": s, "offer": null})).unwrap();
    for x in [300.0, 340.0] {
        f.h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
    }
    f.h.run("terminalblocks", json!({"strip": s, "type": "FUSE", "from": [290, 160], "to": [350, 160]})).unwrap();
    f.h.run("setprop", json!({"device": s, "key": "rating.7", "value": "4 A"})).unwrap();
    f.h.run("strippart", json!({"strip": s, "item": "fuse", "manufacturer_part_no": "FT-4"})).unwrap();
    let (wires, routes) = (f.h.doc().wires().clone(), f.h.doc().routes().clone());
    let v = f.h.run("todevice", json!({"strip": s, "position": "7"})).unwrap();
    f.same_as_built();
    assert_eq!(types(&mut f.h, f.strip).last().unwrap(), "7 fuse", "8 counts down");
    let (d, doc) = (id::<DeviceId>(&v, "device"), f.h.doc());
    assert_eq!(doc.devices()[&d].rating_shown().as_deref(), Some("4 A"));
    assert_eq!(doc.devices()[&d].manufacturer_part_no(), Some("FT-4"));
    assert!(*doc.wires() == wires && *doc.routes() == routes);
    f.h.run("toposition", json!({"device": d.hex(), "strip": s})).unwrap();
    f.same_as_built();
    assert_eq!(f.held("rating.8").as_deref(), Some("4 A"));
    f.h.run("jumperbar", json!({"strip": s, "positions": "7-8"})).unwrap();
    refused(&mut f.h, "todevice", json!({"strip": s, "position": "7"}), &["umper bar"]);
    refused(&mut f.h, "todevice", json!({"strip": s, "position": "1"}), &["fuse"]);
}

/// Every terminal of the strip as `label type`, drawn or not, in rail order.
fn rail(h: &mut H, c: DeviceId) -> Vec<String> {
    let plan = h.run("stripplan", json!({"strip": c.hex(), "accessories": false})).unwrap()["strips"][0].clone();
    let rows = plan["rows"].as_array().unwrap().iter().filter(|r| r["level"] == 1);
    rows.map(|r| format!("{} {}", r["position"].as_str().unwrap(), r["type"].as_str().unwrap())).collect()
}

/// A spare keeps its type between spares of other types, whatever goes in beside it.
#[test]
fn a_spare_of_another_type_stands_where_it_is_put() {
    let mut f = fixture(0x5e_30);
    let s = f.strip.hex();
    f.h.run("stripposition", json!({"strip": s, "edit": "insert", "at": "7", "type": "FUSE"})).unwrap();
    f.h.run("stripposition", json!({"strip": s, "edit": "insert", "at": "6", "type": "PE"})).unwrap();
    f.same_as_built();
    assert_eq!(rail(&mut f.h, f.strip)[6..], ["7 pe", "8 feed-through", "9 fuse", "10 feed-through"]);
}

/// Pasted rows make spares of new numbers and change the ones there; a row that cannot be is left out with why, and one
/// undo takes the lot back.
#[test]
fn pasted_rows_make_and_change_terminals() {
    let mut f = fixture(0x5e_31);
    let s = f.strip.hex();
    let before = f.h.doc();
    let rows = [
        "Terminal\tType\tManufacturer Part No\tNote",
        "1\t\tWDU-6\tincoming",
        "3\tFUSE",
        "7\tPE",
        "-X01:9\tx2",
        "10\tFUSE",
        "12",
        "7\tDIS",
        "L1",
        "11\tnonsense",
        "2\tfeed-through",
        "L 2",
    ];
    let head = f.h.head();
    let v = f.h.run("strippaste", json!({"strip": s, "text": rows.join("\r\n")})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!((&v["made"], &v["changed"], &v["same"]), (&json!(["9", "10", "12", "L1"]), &json!(["1", "7"]), &json!(1)), "{v}");
    let left: Vec<(u64, &str)> = v["left_out"].as_array().unwrap().iter().map(|l| (l["row"].as_u64().unwrap(), l["why"].as_str().unwrap())).collect();
    let why = [(3, "is drawn as feed-through"), (8, "in row 4 already"), (10, "no type of terminal"), (12, "no terminal number or name")];
    assert!(left.len() == why.len() && left.iter().zip(why).all(|(l, w)| l.0 == w.0 && l.1.contains(w.1)), "{left:?}");
    assert!(v["message"].as_str().unwrap().contains("Not read: column D (Note)"), "{v}");
    f.same_as_built();
    assert_eq!(rail(&mut f.h, f.strip)[6..], ["7 pe", "8 feed-through", "9 x2", "10 fuse", "12 feed-through", "L1 feed-through"]);
    let part = ecad_electrical::terminal_strips::parts::own(
        &f.h.doc(),
        ecad_electrical::terminal_strips::parts::Owner::Strip(f.strip),
        &ecad_electrical::terminal_strips::parts::Slot::Terminal("1"),
    );
    assert_eq!(part.manufacturer_part_no(), Some("WDU-6"));
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc() == before, "one undo takes it all back");
}

/// A terminal that is not drawn has any number or name, typed or pasted, and keeps it: through other edits, on a copy, when
/// others are drawn, and until it is drawn itself.
#[test]
fn a_spare_keeps_the_number_or_name_it_is_given() {
    let mut f = fixture(0x5e_37);
    let s = f.strip.hex();
    let name = |f: &mut F, at: &str, to: &str| f.h.run("terminalblocklabel", json!({"strip": s, "at": at, "position": to}));
    f.h.run("strippart", json!({"strip": s, "at": "7", "manufacturer_part_no": "TB-BU"})).unwrap();
    let v = name(&mut f, "7", "N").unwrap();
    assert_eq!(v["message"], "-X01:7 is now -X01:N.");
    name(&mut f, "8", "20").unwrap();
    f.h.run("strippaste", json!({"strip": s, "text": "PE1\tPE\nF9\tFUSE"})).unwrap();
    f.same_as_built();
    let spares = |h: &mut H, c: DeviceId| rail(h, c).into_iter().filter(|r| !r.starts_with(['1', '3', '4', '5', '6'])).collect::<Vec<_>>();
    let named = ["2 feed-through", "20 feed-through", "F9 fuse", "N feed-through", "PE1 pe"];
    assert_eq!(spares(&mut f.h, f.strip), named);
    let e = name(&mut f, "20", "N").unwrap_err();
    assert!(e.contains("already has a position N"), "{e}");
    // Another inserted and taken off, and a copy.
    f.edit("insert", "2");
    f.edit("delete", "3");
    assert_eq!(spares(&mut f.h, f.strip), named);
    let v = f.h.run("ecadduplicate", json!({"device": s})).unwrap();
    let copy: DeviceId = serde_json::from_value(v["made"][0]["device"].clone()).unwrap();
    assert_eq!(rail(&mut f.h, copy), rail(&mut f.h, f.strip));
    // A terminal drawn with no number given is the next spare of its type.
    for (i, (ty, takes)) in [("PE", "PE1"), ("FUSE", "F9"), ("1", "20"), ("1", "N")].into_iter().enumerate() {
        let x = 400.0 + 40.0 * i as f64;
        f.h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
        let mut ask = json!({"strip": s, "from": [x - 10.0, 160], "to": [x + 10.0, 160]});
        if ty != "1" {
            ask["type"] = json!(ty);
        }
        let v = f.h.run("terminalblocks", ask).unwrap();
        assert_eq!(v["connection_points"][0]["position"], takes, "{v}");
    }
    f.same_as_built();
    assert_eq!(spares(&mut f.h, f.strip), named);
    let strip = f.h.doc().devices()[&f.strip].device_type.as_strip().unwrap().clone();
    assert_eq!(strip.block("N").unwrap().part.as_ref().unwrap().manufacturer_part_no(), Some("TB-BU"));
}

/// With no headings the columns are the number and the type, on a strip with nothing drawn and on one with a terminal that
/// has a name for a number.
#[test]
fn rows_with_no_headings_are_numbers_and_types() {
    let mut h = H::numbered(0x5e_35);
    let c: DeviceId = id(&h.run("stripnew", json!({})).unwrap(), "strip");
    let paste = |h: &mut H, c: DeviceId, text: &str| h.run("strippaste", json!({"strip": c.hex(), "text": text})).unwrap();
    paste(&mut h, c, "1\tPE\n2\tFUSE\n3\tPE\n4\n");
    assert_eq!(rail(&mut h, c), ["1 pe", "2 fuse", "3 pe", "4 feed-through"]);
    let doc = h.doc();
    paste(&mut h, c, "1\tPE\n2\tFUSE");
    assert!(h.doc() == doc, "the same again changes nothing");
    refused(&mut h, "strippaste", json!({"strip": c.hex(), "text": "Type\tManufacturer\nPE\tA"}), &["headed Terminal"]);

    let mut f = fixture(0x5e_33);
    f.h.run("strip", json!({"strip": f.strip.hex(), "offer": null})).unwrap();
    f.h.run("terminalblocklabel", json!({"connection_point": f.terms[5].hex(), "position": "N"})).unwrap();
    let v = paste(&mut f.h, f.strip, "6\n7\tPE");
    assert_eq!(v["made"], json!(["6", "7"]), "{v}");
    f.same_as_built();
    let mut rail = rail(&mut f.h, f.strip);
    rail.retain(|r| !r.starts_with(['1', '2', '3', '4', '5']));
    assert_eq!(rail, ["6 feed-through", "7 pe", "N feed-through"]);
}

/// Terminals copied from one strip and pasted on another keep their numbers, types, ratings, level labels, parts and
/// accessories, and the jumper bars between those copied; what belongs to the first strip's terminals alone stays there. One
/// undo takes it back.
#[test]
fn terminals_copied_to_another_strip_bring_what_goes_with_them() {
    use ecad_electrical::terminal_strips::accessories::Acc;
    use ecad_electrical::terminal_strips::commands::cells::copied;
    let mut f = dressed(0x5e_41);
    let s = f.strip.hex();
    f.h.run("strippaste", json!({"strip": s, "text": "Terminal\tType\tRating\n9\tFUSE\t4 A\n10\tLNPE\n11\tDIS\n12\tDIS"})).unwrap();
    f.h.run("terminalblocklabel", json!({"strip": s, "at": "10", "level": 2, "text": "Neutral; = \"N\""})).unwrap();
    f.h.run("strippart", json!({"strip": s, "at": "3", "manufacturer_part_no": "TB-3"})).unwrap();
    f.h.run("jumperbar", json!({"strip": s, "positions": "11.1/2, 12.1/2"})).unwrap();
    f.h.run("accessory", json!({"strip": s, "at": "end", "items": ["end_stop"]})).unwrap();
    let labels: Vec<String> = ["2", "3", "4", "9", "10", "11", "12"].map(String::from).into();
    let closing = [("end".to_string(), Acc::parse("end_stop").unwrap())];
    let rows = copied(&f.h.doc(), f.strip, &labels, &closing).unwrap();
    let to: DeviceId = id(&f.h.run("stripnew", json!({})).unwrap(), "strip");
    // The one spare a new strip has is `1`.
    let before = f.h.doc();
    let v = f.h.run("strippaste", json!({"strip": to.hex(), "text": rows, "numbers_on": true})).unwrap();
    assert_eq!((&v["made"], &v["left_out"], &v["numbered"]), (&json!(labels), &json!([]), &json!({})), "{v}");
    let on = |f: &mut F| f.h.doc().devices()[&to].device_type.as_strip().unwrap().clone();
    let strip = on(&mut f);
    assert_eq!(rail(&mut f.h, to)[1..], ["2 feed-through", "3 feed-through", "4 feed-through", "9 fuse", "10 lnpe", "11 dis", "12 dis"]);
    assert_eq!(strip.fuse_rating("9").as_deref(), Some("4 A"));
    assert_eq!(strip.level_label("10", 2).unwrap().as_str(), "Neutral; = \"N\"");
    assert_eq!(strip.block("3").unwrap().part.as_ref().unwrap().manufacturer_part_no(), Some("TB-3"));
    assert!(strip.block("4").unwrap().marker);
    let bars: Vec<String> = strip.jumper_bars.values().map(|j| strip.positions_of(j).text()).collect();
    assert_eq!(bars, ["2-4", "11.1/2-12.1/2"], "only between those copied");
    let mut after = |l: &str| strip_value(&f.h.doc(), to, l);
    assert_eq!((after("after.3").as_deref(), after("end").as_deref()), (Some("partition"), Some("end_stop")));
    f.same_as_built();

    // The same again: the numbers go on from the highest, together, and the strip still ends with one end stop.
    let v = f.h.run("strippaste", json!({"strip": to.hex(), "text": rows, "numbers_on": true})).unwrap();
    assert_eq!(v["made"], json!(["13", "14", "15", "20", "21", "22", "23"]), "{v}");
    assert!(v["message"].as_str().unwrap().contains("2 to 4, 9 to 12 are now 13 to 15, 20 to 23"), "{v}");
    let strip = on(&mut f);
    assert_eq!(strip.jumper_bars.len(), 4);
    assert_eq!(strip.items.iter().filter(|i| i.closes()).count(), 1);
    f.same_as_built();
    f.h.run("undo", json!({})).unwrap();
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc() == before, "each paste is one undo");
}

/// A row whose rating, level or jumper bar does not read or does not fit its type is left out and said, and joins nothing.
#[test]
fn a_pasted_cell_that_does_not_fit_is_told() {
    let mut f = fixture(0x5e_42);
    let s = f.strip.hex();
    let rows = ["Terminal\tType\tRating\tJumper bars\tAccessories", "20\tPE\t4 A", "21\t\t\t1.2", "22\t\t\t1", "23\t\t\tx", "24\t\t\t\tlid"];
    let v = f.h.run("strippaste", json!({"strip": s, "text": rows.join("\n")})).unwrap();
    let left: Vec<(u64, &str)> = v["left_out"].as_array().unwrap().iter().map(|l| (l["row"].as_u64().unwrap(), l["why"].as_str().unwrap())).collect();
    let why = [(2, "fuse terminal"), (3, "no level 2"), (5, "no jumper bar"), (6, "not an accessory")];
    assert!(left.len() == why.len() && left.iter().zip(why).all(|(l, w)| l.0 == w.0 && l.1.contains(w.1)), "{left:?}");
    assert!(f.h.doc().devices()[&f.strip].device_type.as_strip().unwrap().jumper_bars.is_empty());
}

/// A field set on a part keeps the part lines of the strip that uses it, and every other part of the strip: on one
/// terminal's part, on a terminal type's and an accessory's, and on a part the strip and one of its lines both are.
#[test]
fn a_field_of_a_part_leaves_the_strips_part_lines_as_they_are() {
    let mut f = fixture(0x0360_0c07);
    let s = f.strip.hex();
    f.h.run("partset", json!({"device": s, "manufacturer_part_no": "TB-1"})).unwrap();
    f.h.run("strippart", json!({"strip": s, "at": "1", "manufacturer_part_no": "TB-10"})).unwrap();
    f.h.run("strippart", json!({"strip": s, "item": "end_stop", "manufacturer_part_no": "ES-1"})).unwrap();
    for pn in ["EP-1", "TB-1"] {
        f.h.run("partline", json!({"device": s, "add": {"manufacturer_part_no": pn, "qty": "2", "for": "1"}})).unwrap();
    }
    let device = |f: &mut F| f.h.doc().devices()[&f.strip].clone();
    let suppliers = |d: &ecad_model::Device| {
        let strip = d.device_type.as_strip().unwrap();
        let of = |p: Option<&ecad_model::objects::parts::PartLine>| p.and_then(|p| p.supplier()).unwrap_or("-").to_string();
        let mut v = vec![of(d.main.as_deref()), of(strip.blocks().find_map(|(_, b)| b.part.as_deref())), of(strip.parts.values().next())];
        v.extend(d.accessories.iter().map(|a| of(Some(&a.line))));
        v.join(" ")
    };
    let before = device(&mut f);
    assert_eq!(before.accessories.len(), 2);
    for (pn, now) in [("TB-10", "- S - - -"), ("ES-1", "- S S - -"), ("TB-1", "S S S - S"), ("EP-1", "S S S S S")] {
        f.h.run("partfield", json!({"manufacturer_part_no": pn, "field": "supplier", "value": "S"})).unwrap();
        assert_eq!(suppliers(&device(&mut f)), now, "{pn}");
    }
    for pn in ["TB-10", "ES-1", "TB-1", "EP-1"] {
        f.h.run("partfield", json!({"manufacturer_part_no": pn, "field": "supplier", "value": Value::Null})).unwrap();
    }
    assert_eq!(device(&mut f), before, "cleared again, the strip is as it was");
    f.h.check();
}

/// Several terminals side by side all become levels of the one before them, others elsewhere at the same time, and one level
/// of each is taken off again: one undo each, and the strip is as it was.
#[test]
fn several_terminals_become_levels_and_terminals_again_together() {
    let mut f = dressed(0x5e_30);
    let s = f.strip.hex();
    f.h.run("terminalblocklabel", json!({"strip": s, "at": "5", "text": "24V"})).unwrap();
    let doc = f.h.doc();
    let (was, nets) = (types(&mut f.h, f.strip), (0..6).map(|i| f.net(i)).collect::<Vec<_>>());
    let v = f.h.run("stripposition", json!({"strip": s, "edit": "demote", "at": ["2", "5"]})).unwrap();
    f.same_as_built();
    assert_eq!(v["position"], "1", "{v}");
    assert_eq!(types(&mut f.h, f.strip), ["1 x2", "2 feed-through", "3 x2", "4 feed-through"]);
    assert_eq!(f.labels(), "1 1 2 3 3 4");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets);
    assert!(f.h.doc().wires() == doc.wires());
    assert_eq!(f.held("level_label.3.2").as_deref(), Some("24V"), "a level's own label goes with it");
    f.h.run("stripposition", json!({"strip": s, "edit": "promote", "at": ["1", "3"]})).unwrap();
    f.same_as_built();
    assert_eq!(types(&mut f.h, f.strip), was);
    assert_eq!(f.labels(), "1 2 3 4 5 6");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets);
    assert_eq!((f.held("offer").as_deref(), f.held("level_label.5.1").as_deref()), (Some("8"), Some("24V")));
    f.h.run("undo", json!({})).unwrap();
    f.h.run("undo", json!({})).unwrap();
    assert!(f.h.doc().devices() == doc.devices(), "one undo each");
    // Two after one are its second and third level.
    f.h.run("stripposition", json!({"strip": s, "edit": "demote", "at": ["2", "3"]})).unwrap();
    f.same_as_built();
    assert_eq!(f.labels(), "1 1 1 2 3 4");
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "demote", "at": ["2", "3"]}), &["No terminal type"]);
}

/// Terminals numbered past 9 keep what they hold when one before them is parted.
#[test]
fn levels_taken_off_across_ten_keep_what_each_terminal_holds() {
    let mut f = fixture(0x5e_31);
    let s = f.strip.hex();
    f.h.run("strip", json!({"strip": s, "offer": null})).unwrap();
    f.h.run("terminalblocklabel", json!({"strip": s, "at": ["1", "2", "3", "4", "5", "6"], "position": "6"})).unwrap();
    f.h.run("stripposition", json!({"strip": s, "edit": "demote", "at": ["7", "9", "11"]})).unwrap();
    assert_eq!(f.labels(), "6 6 7 7 8 8");
    f.h.run("accessory", json!({"strip": s, "at": "8", "on": true, "items": "marker"})).unwrap();
    f.h.run("terminalblocklabel", json!({"strip": s, "at": "8", "level": 1, "text": "L+"})).unwrap();
    f.h.run("stripposition", json!({"strip": s, "edit": "promote", "at": ["6", "7", "8"]})).unwrap();
    f.same_as_built();
    assert_eq!(f.labels(), "6 7 8 9 10 11");
    assert_eq!(f.held("level_label.10.1").as_deref(), Some("L+"), "the first level stays with its terminal");
    assert_eq!(f.held("level_label.11.1"), None);
}

/// Several terminals are numbered on from one number, in one undo; a number another has is refused.
#[test]
fn several_terminals_are_numbered_on() {
    let mut f = dressed(0x5e_32);
    let s = f.strip.hex();
    let line = |f: &mut F, at: &[&str], to: &str| f.h.run("terminalblocklabel", json!({"strip": s, "at": at, "position": to}));
    let nets: Vec<_> = (0..6).map(|i| f.net(i)).collect();
    let v = line(&mut f, &["2", "1", "3"], "20").unwrap();
    assert_eq!(v["message"], "-X01:1, 2, 3 are now -X01:20, 21, 22.");
    f.same_as_built();
    assert_eq!(f.labels(), "20 21 22 4 5 6");
    assert_eq!((0..6).map(|i| f.net(i)).collect::<Vec<_>>(), nets, "the bar goes with them");
    assert!(line(&mut f, &["20", "21"], "4").unwrap_err().contains("already has a position 4"));
    assert!(line(&mut f, &["20", "21"], "PE").unwrap_err().contains("ends in a number"));
    line(&mut f, &["20", "21"], "PE1").unwrap();
    assert_eq!(f.labels(), "PE1 PE2 22 4 5 6");
    // Onto each other's numbers, and the spares 7 and 8.
    line(&mut f, &["5", "6", "7"], "6").unwrap_err();
    line(&mut f, &["4", "5", "6"], "3").unwrap();
    assert_eq!(f.labels(), "PE1 PE2 22 3 4 5");
}

/// A terminal's type changes where it is, with its wires: one or several, drawn or spare, in one undo.
#[test]
fn a_terminals_type_changes_where_it_is() {
    let mut f = dressed(0x5e_33);
    let s = f.strip.hex();
    let kind = |f: &mut F, at: Value, ty: &str| f.h.run("stripposition", json!({"strip": s, "edit": "type", "at": at, "type": ty}));
    f.h.run("strippart", json!({"strip": s, "at": "2", "manufacturer_part_no": "TB-2"})).unwrap();
    let (doc, wired) = (f.h.doc(), landings(&mut f.h, f.strip));
    let v = kind(&mut f, json!(["2", "5", "7"]), "FUSE").unwrap();
    f.same_as_built();
    assert!(v["message"].as_str().unwrap().contains("Not kept: its own part"), "{v}");
    assert_eq!(types(&mut f.h, f.strip), ["1 feed-through", "2 fuse", "3 feed-through", "4 feed-through", "5 fuse", "6 feed-through"]);
    assert_eq!(f.held("offer").as_deref(), Some("5+3FUSE"), "the spare too");
    let ends =
        |d: &ecad_model::Document| d.wires().iter().map(|(w, x)| (*w, x.end(ecad_model::End::A), x.end(ecad_model::End::B))).collect::<Vec<_>>();
    assert_eq!(ends(&f.h.doc()), ends(&doc), "each wire is on the points it was on");
    assert_eq!(f.held("jumper_bar.1").as_deref(), Some("1-4"));
    f.h.run("setprop", json!({"device": s, "key": "rating.2", "value": "4 A"})).unwrap();
    // Back: the drawing is as it was, and the rating goes with the fuse.
    let v = kind(&mut f, json!(["2", "5", "7"]), "feed-through").unwrap();
    f.same_as_built();
    assert!(v["message"].as_str().unwrap().contains("rating"), "{v}");
    assert_eq!(landings(&mut f.h, f.strip), wired);
    assert_eq!(f.held("offer").as_deref(), Some("8"));
    // What it is already: nothing to record.
    let n = f.h.head();
    kind(&mut f, json!("1"), "feed-through").unwrap();
    assert_eq!(f.h.head(), n);
    // More levels: the terminal is the first of them; fewer than are drawn is refused.
    kind(&mut f, json!("6"), "x2").unwrap();
    f.edit("demote", "2");
    assert_eq!(types(&mut f.h, f.strip).last().unwrap(), "5 x2");
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "type", "at": "1", "type": "PE"}), &["Level 2", "one level"]);
    refused(&mut f.h, "stripposition", json!({"strip": s, "edit": "type", "at": "1"}), &["type"]);
    kind(&mut f, json!("1"), "x2b").unwrap();
    kind(&mut f, json!("5"), "PE").unwrap();
    f.same_as_built();
    assert_eq!((types(&mut f.h, f.strip).first().unwrap().as_str(), types(&mut f.h, f.strip).last().unwrap().as_str()), ("1 x2b", "5 pe"));
}
