//! A core whose line has one end landed stays on the
//! line and the checks say so; reading never works a core's place out, so a stored place the line
//! no longer gives (a file made elsewhere) is reported, not changed.

use ecad_model::{Author, CableId, ConnectionPointId, Core, CorePosition, Op, Purpose, RouteId, WireId};
use serde_json::{Value, json};

use crate::common::{H, id};

fn rows(h: &mut H, kind: &str) -> Vec<Value> {
    let v = h.run("checks", json!({"kinds": [kind]})).unwrap();
    v["checks"].as_array().cloned().unwrap_or_default()
}

/// A device point at (0, 0), a line from it to (60, 0) and a slash across it: the cable and line.
fn slashed(h: &mut H) -> (ConnectionPointId, RouteId, CableId) {
    let a = h.points_at(&[(0.0, 0.0)])[0];
    let v = h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap();
    let route = id(&v, "route");
    let r = h.run("cableslash", json!({"from": [30, -3], "to": [30, 3]})).unwrap();
    (a, route, id(&r, "cable"))
}

#[test]
fn a_core_landed_at_one_end_is_reported_until_the_other_end_lands() {
    let mut h = H::new(0x72_dc);
    let (a, route, k) = slashed(&mut h);
    assert_eq!(h.doc().cables()[&k].cores[0].position, CorePosition::Route { route, landed: Some(a) });
    let found = rows(&mut h, "core-one-end");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["text"], json!("Core landed at one end only"));
    assert_eq!(found[0]["object"], json!({"cable": k.hex()}));
    assert!(found[0]["which"].as_str().unwrap_or_default().contains("only"), "{}", found[0]);
    assert!(rows(&mut h, "core-place-stale").is_empty());
    h.check();

    // The other end lands: the command moves the core onto the wire and the row goes.
    h.points_at(&[(120.0, 0.0)]);
    h.run("wire", json!({"points": [[60, 0], [120, 0]]})).unwrap();
    assert!(h.doc().cables()[&k].cores[0].wire().is_some());
    assert!(rows(&mut h, "core-one-end").is_empty());
    h.check();
}

#[test]
fn a_stored_place_the_line_no_longer_gives_is_reported_not_changed() {
    let mut h = H::new(0x72_dd);
    let (_, route, k) = slashed(&mut h);
    // A file made elsewhere: the core says no end has landed, though one has.
    let stale = CorePosition::Route { route, landed: None };
    h.cfg(|p| {
        let old = p.ledger.document().cables()[&k].clone();
        let mut new = old.clone();
        new.cores[0] = Core { position: stale, ..old.cores[0].clone() };
        let ops = vec![Op::ModifyCable { id: k, before: old, after: new }];
        p.ledger.commit(Author::User, "a file made elsewhere", ops).unwrap();
    });
    assert_eq!(h.doc().cables()[&k].cores[0].position, stale, "nothing moved it back");
    let found = rows(&mut h, "core-place-stale");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["severity"], json!("error"));
    assert!(found[0]["which"].as_str().unwrap_or_default().contains("its line is landed at"), "{}", found[0]);
    assert!(rows(&mut h, "core-one-end").is_empty(), "a stale core is reported once");
    h.check();
}

#[test]
fn ticking_not_used_stores_the_cores_purpose_not_a_property() {
    // Not used is the stored core's purpose, apart from where it is.
    let mut h = H::new(0x72_de);
    let (_, _, k) = slashed(&mut h);
    h.points_at(&[(120.0, 0.0)]);
    h.run("wire", json!({"points": [[60, 0], [120, 0]]})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "cores", "value": "2"})).unwrap();
    let open = rows(&mut h, "core-open");
    assert_eq!(open.len(), 1, "core 2 is offered and on no line: {open:?}");

    h.run("setprop", json!({"cable": k.hex(), "key": "unused.2", "value": "yes"})).unwrap();
    let doc = h.doc();
    let cab = &doc.cables()[&k];
    assert!(!cab.properties.keys().any(|key| key.starts_with("unused.")), "nothing stored under the key word");
    let two = cab.cores.iter().find(|m| m.label_str() == Some("2")).expect("core 2 stored");
    assert_eq!((two.purpose, two.position), (Purpose::Spare, CorePosition::Unplaced));
    assert!(cab.cores[0].wire().is_some() && cab.cores[0].purpose == Purpose::InUse, "the placed core is untouched");
    assert!(rows(&mut h, "core-open").is_empty());
    h.check();

    // Ticking it again changes nothing; unticking keeps the offered core, in use and unplaced.
    let again = h.run("setprop", json!({"cable": k.hex(), "key": "unused.2", "value": "yes"})).unwrap();
    assert_eq!(again["changed"], json!(false));
    h.run("setprop", json!({"cable": k.hex(), "key": "unused.2", "value": null})).unwrap();
    let two = h.doc().cables()[&k].cores.iter().find(|m| m.label_str() == Some("2")).cloned().expect("offered core 2 stays");
    assert_eq!((two.purpose, two.position), (Purpose::InUse, CorePosition::Unplaced));
    assert_eq!(rows(&mut h, "core-open").len(), 1);
    // A core the cable does not have is refused.
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "unused.9", "value": "yes"})).is_err());
    h.check();
}

/// A device point, a terminal block's point and a line between them (a wire); from the terminal
/// block on, a line to a continuation arrow with no partner yet, slashed: the core is on that line
/// (landed at the terminal block), never on the wire on the other side of the terminal block. The
/// arrow's partner on the next page, with a line to a device there, slashed for the same cable:
/// the cable continues, and its one core is the wire from the terminal block across the arrows.
#[test]
fn a_slash_by_a_continuation_with_no_partner_takes_the_line_it_crosses() {
    let mut h = H::new(0x72_de);
    let d = h.points_at(&[(0.0, 0.0)])[0];
    let x = h.points_at(&[(40.0, 0.0)])[0];
    h.run("wire", json!({"points": [[0, 0], [40, 0]]})).unwrap();
    h.run("place", json!({"symbol": "continuation", "at": [100, 0], "name": "A"})).unwrap();
    let line = id(&h.run("wire", json!({"points": [[40, 0], [100, 0]]})).unwrap(), "route");
    let k: CableId = id(&h.run("cableslash", json!({"from": [70, -3], "to": [70, 3]})).unwrap(), "cable");
    let cores = h.doc().cables()[&k].cores.clone();
    assert_eq!(cores.len(), 1);
    assert_eq!(cores[0].position, CorePosition::Route { route: line, landed: Some(x) }, "the line the slash crosses");
    let p2: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    h.run("place", json!({"symbol": "continuation", "at": [0, 0], "name": "A"})).unwrap();
    let q = h.points_at(&[(60.0, 0.0)])[0];
    h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap();
    h.run("cableslash", json!({"from": [30, -3], "to": [30, 3], "cable": k.hex()})).unwrap_or_else(|e| panic!("continue on page 2: {e}"));
    let doc = h.doc();
    let cores = &doc.cables()[&k].cores;
    assert_eq!(cores.len(), 1, "{cores:?}");
    let w = cores[0].wire().expect("on a wire now");
    let mut ends = doc.wires()[&w].ends;
    ends.sort();
    let mut want = [x, q];
    want.sort();
    assert_eq!(ends, want, "the wire from the terminal block across the arrows, not the one from {d}");
    h.check();
}

/// A cable's drain is listed as its drain, with its ends, and not as a core over the offer, in the table and in `cablecores`.
#[test]
fn a_drain_is_listed_as_the_drain() {
    let mut h = H::new(0x72_e1);
    let mut wires = Vec::new();
    for y in [0.0, 10.0] {
        h.points_at(&[(0.0, y), (60.0, y)]);
        wires.push(h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap()["wire"].clone());
    }
    let k = h.run("cablenew", json!({"tag": "-W01", "cores": "2"})).unwrap()["cable"].clone();
    h.run("setprop", json!({"cable": k, "key": "drain.SH", "value": "yes"})).unwrap();
    h.run("cableadd", json!({"cable": k, "wires": wires, "cores": ["2", "sh"]})).unwrap();
    let v = h.run("cablecores", json!({"cable": k})).unwrap();
    let state = |r: &Value| (r["label"].clone(), r["state"].clone(), r["to"].is_string());
    let listed: Vec<_> = v["cores"].as_array().unwrap().iter().map(state).collect();
    assert_eq!(listed, [(json!("1"), json!("spare"), false), (json!("2"), json!("used"), true), (json!("SH"), json!("drain"), true)]);
    assert_eq!((&v["over"], &v["used"]), (&json!([]), &json!(1)));
    h.check();
}

/// A wire joins a cable on the core named; one that is not free is refused, and nothing changes.
#[test]
fn a_wire_takes_the_core_named() {
    let mut h = H::new(0x72_e2);
    let mut wires = Vec::new();
    for y in [0.0, 10.0] {
        h.points_at(&[(0.0, y), (60.0, y)]);
        wires.push(h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap()["wire"].clone());
    }
    let k = h.run("cablenew", json!({"tag": "-W01", "cores": "4"})).unwrap()["cable"].clone();
    h.run("setprop", json!({"cable": k, "key": "unused.4", "value": "yes"})).unwrap();
    h.run("cableadd", json!({"cable": k, "wires": [wires[0]], "cores": ["3"]})).unwrap();
    let cable: CableId = serde_json::from_value(k.clone()).unwrap();
    let on = |h: &mut H, w: &Value| {
        let core = h.doc().cables()[&cable].cores.iter().find(|c| c.wire().is_some_and(|x| json!(x) == *w)).cloned();
        core.and_then(|c| c.label_str().map(str::to_string))
    };
    assert_eq!(on(&mut h, &wires[0]).as_deref(), Some("3"));
    for (cores, says) in
        [(json!(["3"]), "has a wire"), (json!(["9"]), "no core 9"), (json!(["4"]), "marked Spare"), (json!(["1", "2"]), "2 cores for 1 wire")]
    {
        let e = h.run("cableadd", json!({"cable": k, "wires": [wires[1]], "cores": cores})).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
    assert_eq!(on(&mut h, &wires[1]), None);
    h.check();
}

/// A wire comes off its cable as it is drawn; its core is spare again and leaves the slash, in one step.
#[test]
fn a_wire_taken_off_its_cable_leaves_its_core_spare() {
    let mut h = H::new(0x72_e3);
    let mut wires: Vec<WireId> = Vec::new();
    for y in [0.0, 10.0] {
        h.points_at(&[(0.0, y), (60.0, y)]);
        wires.push(id(&h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap(), "wire"));
    }
    let k: CableId = id(&h.run("cablenew", json!({"tag": "-W01", "cores": "2"})).unwrap(), "cable");
    h.run("cableslash", json!({"from": [30, -3], "to": [30, 13], "cable": k.hex()})).unwrap();
    let before = h.doc().wires().clone();
    let r = h.run("cabletakeoff", json!({"wires": [wires[0].hex()]})).unwrap();
    assert_eq!(r["cables"], json!([k.hex()]));
    let doc = h.doc();
    assert_eq!(*doc.wires(), before, "the wires stay as they were");
    let cores = &doc.cables()[&k].cores;
    assert_eq!(cores.iter().map(|c| (c.label_str().unwrap_or_default(), c.wire())).collect::<Vec<_>>(), [("1", None), ("2", Some(wires[1]))]);
    let slash = doc.representations_of(ecad_model::Subject::Cable(k)).next().unwrap().1;
    assert_eq!(slash.form.slash().map(|c| c.len()), Some(1), "the slash shows the core that is left");
    h.check();
    let e = h.run("cabletakeoff", json!({"wires": [wires[0].hex()]})).unwrap_err();
    assert!(e.contains("in no cable"), "{e}");
    h.run("u", json!({})).unwrap();
    assert_eq!(h.doc().cables_of(wires[0]), [k]);
}

/// A core marked Spare is left open on purpose: wires joining the cable pass over it, and it is spare once.
#[test]
fn the_next_core_taken_is_never_one_marked_spare() {
    let mut h = H::new(0x72_e4);
    let mut wires: Vec<WireId> = Vec::new();
    for y in [0.0, 10.0] {
        h.points_at(&[(0.0, y), (60.0, y)]);
        wires.push(id(&h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap(), "wire"));
    }
    let k: CableId = id(&h.run("cablenew", json!({"tag": "-W01", "cores": "3"})).unwrap(), "cable");
    h.run("setprop", json!({"cable": k.hex(), "key": "unused.1", "value": "yes"})).unwrap();
    h.run("cableadd", json!({"cable": k.hex(), "wires": [wires[0].hex(), wires[1].hex()]})).unwrap();
    let on = |h: &mut H| h.doc().cables()[&k].cores.iter().map(|c| (c.label_str().unwrap_or_default().to_string(), c.wire())).collect::<Vec<_>>();
    let want = vec![("1".to_string(), None), ("2".to_string(), Some(wires[0])), ("3".to_string(), Some(wires[1]))];
    assert_eq!(on(&mut h), want);
    // The same by a slash across the wires, and a cable with too few cores besides the spare one refuses.
    h.run("u", json!({})).unwrap();
    h.run("cableslash", json!({"from": [30, -3], "to": [30, 13], "cable": k.hex()})).unwrap();
    assert_eq!(on(&mut h), want);
    h.run("u", json!({})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "unused.2", "value": "yes"})).unwrap();
    let e = h.run("cableadd", json!({"cable": k.hex(), "wires": [wires[0].hex(), wires[1].hex()]})).unwrap_err();
    assert!(e.contains("1 free core (3)"), "{e}");
}

/// The end of a core's line moved to another point, in one step or two, while a drain lands on that line nearer the
/// end that moves: the core stays the wire along its line, and never becomes the drain's.
#[test]
fn a_core_stays_on_its_line_when_its_end_moves_and_a_drain_lands_on_it() {
    for (drain_at, one_step) in [(45.0, true), (45.0, false), (15.0, true), (15.0, false)] {
        let mut h = H::new(0x72_e5);
        // The core from `a` to `b`; the drain from `sh`, beside `a`, up to it; and `c`, where the end goes.
        let p = h.points_at(&[(0.0, 0.0), (60.0, 0.0), (0.0, 20.0), (60.0, 40.0)]);
        let [a, b, sh, c] = p[..] else { panic!("four points") };
        let w: WireId = id(&h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap(), "wire");
        let route = *h.doc().routes().keys().next().unwrap();
        h.run("wire", json!({"points": [[0, 20], [drain_at, 20], [drain_at, 0]]})).unwrap();
        let k: CableId = id(&h.run("cablenew", json!({"tag": "-W01", "cores": "2"})).unwrap(), "cable");
        h.run("cableadd", json!({"cable": k.hex(), "wires": [w.hex()]})).unwrap();
        let core = |h: &mut H| h.doc().cables()[&k].cores.iter().find(|m| m.label_str() == Some("1")).cloned().unwrap();
        let end = if h.doc().routes()[&route].ends[0].point() == Some(b) { "A" } else { "B" };
        if !one_step {
            h.run("disconnect", json!({"route": route.hex(), "end": end})).unwrap();
            assert_eq!(core(&mut h).route(), Some(route), "T at {drain_at}: on its line while the end is free");
        }
        h.run("connect", json!({"route": route.hex(), "end": end, "connection_point": c.hex()})).unwrap();
        let on = core(&mut h).wire().unwrap_or_else(|| panic!("T at {drain_at}: the core is on a wire"));
        let mut ends = h.doc().wires()[&on].ends;
        ends.sort();
        let mut want = [a, c];
        want.sort();
        assert_eq!(ends, want, "T at {drain_at}, one step {one_step}");
        assert_eq!(h.doc().wires().values().filter(|x| x.ends.contains(&sh)).count(), 1, "the drain has its wire");
        h.check();
    }
}

fn groups(h: &mut H, k: CableId) -> Vec<Option<u16>> {
    h.doc().cables()[&k].cores.iter().map(|c| c.group).collect()
}

/// `coreedit` gives the cores the next free number in one step, a pair is two cores, and a core taken out of the pair its
/// cable type gives it stays out when something else of the cable is typed.
#[test]
fn cores_are_paired_grouped_and_taken_out_in_one_step() {
    let mut h = H::new(0x72_e0);
    let k: CableId = id(&h.run("cablenew", json!({"tag": "-W09", "cores": "2x2x0.5"})).unwrap(), "cable");
    let labels: Vec<String> = h.doc().cables()[&k].cores.iter().map(|c| c.label_str().unwrap().to_string()).collect();
    let set = |h: &mut H, of: &[usize], group: &str| {
        let cores: Vec<&str> = of.iter().map(|i| labels[*i].as_str()).collect();
        h.run("coreedit", json!({"cable": "-W09", "cores": cores, "group": group}))
    };
    assert_eq!(groups(&mut h, k), [Some(1), Some(1), Some(2), Some(2)]);
    let head = h.head();
    assert_eq!(set(&mut h, &[0, 2], "pair").unwrap()["group"], json!(3), "1 and 2 are taken");
    assert_eq!(h.head(), head + 1, "one step");
    assert_eq!(groups(&mut h, k), [Some(3), Some(1), Some(3), Some(2)]);
    set(&mut h, &[0, 1, 2], "group").unwrap();
    assert_eq!(groups(&mut h, k), [Some(1), Some(1), Some(1), Some(2)], "the lowest number that is free");

    set(&mut h, &[0, 1], "none").unwrap();
    assert_eq!(groups(&mut h, k), [None, None, Some(1), Some(2)]);
    h.run("cableedit", json!({"cable": "-W09", "set": {"length": 12}})).unwrap();
    assert_eq!(groups(&mut h, k), [None, None, Some(1), Some(2)], "they stay out");
    h.run("cableedit", json!({"cable": "-W09", "set": {"cores": "4x0.5"}})).unwrap();
    assert_eq!(groups(&mut h, k), [None; 4], "other cores say something else");

    let head = h.head();
    for (cores, group) in [(json!(["1"]), "pair"), (json!(["1", "2", "3"]), "pair"), (json!(["1", "1"]), "group"), (json!(["9", "1"]), "pair")] {
        assert!(h.run("coreedit", json!({"cable": "-W09", "cores": cores, "group": group})).is_err(), "{cores} {group}");
    }
    assert_eq!(h.head(), head, "nothing written");
}
