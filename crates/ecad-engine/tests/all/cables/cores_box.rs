//! docs/user/cables.md, "Cores of more than one size": the box **Cores** says what a cable is, and takes the same form typed.

use ecad_electrical::cables::{self, Source};
use ecad_model::{CableId, WireId};
use serde_json::{Value, json};

use crate::common::{H, id};

/// A cable with `cores` and no wires.
fn cable(h: &mut H, cores: &str) -> CableId {
    id(&h.run("cablenew", json!({"cores": cores})).unwrap(), "cable")
}

/// `cores` typed in the box of cable `k`.
fn typed(h: &mut H, k: CableId, cores: &str) -> Result<Value, String> {
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": cores}})).map_err(|e| e.to_string())
}

/// What the box says.
fn shown(h: &mut H, k: CableId) -> Option<String> {
    cables::cores_shown(&h.doc(), k).map(|(v, _)| v)
}

/// Each core with its size and its pair, `1 2.5`, `1a 0.5 (1)`.
fn cores(h: &mut H, k: CableId) -> Vec<String> {
    let doc = h.doc();
    let cab = &doc.cables()[&k];
    let one = |c: &ecad_model::Core| {
        let size = ecad_electrical::styles::cable::core_size(&doc, cab, c).map(|s| s.to_string()).unwrap_or_default();
        let group = c.group.map(|g| format!(" ({g})")).unwrap_or_default();
        format!("{} {size}{group}", c.label_str().unwrap_or("-"))
    };
    cab.cores.iter().map(one).collect()
}

#[test]
fn the_box_says_the_sizes_and_takes_them_typed() {
    let mut h = H::new(0x33_0115);
    let k = cable(&mut h, "6G2.5");
    h.run("coreedit", json!({"cable": k.hex(), "cores": ["2", "3"], "size": "1.5"})).unwrap();
    assert_eq!(cables::cores_shown(&h.doc(), k), Some(("4G2.5+2x1.5".into(), Source::Here)));
    let reply = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
    assert_eq!(reply["offer"], "4G2.5+2x1.5");

    // What stands there typed again changes nothing; a core more leaves the others as they are.
    let head = h.head();
    typed(&mut h, k, "4G2.5+2x1.5").unwrap();
    typed(&mut h, k, " 4g2,5 + 2x1,5 ").unwrap();
    assert_eq!(h.head(), head);
    typed(&mut h, k, "5G2.5+2x1.5").unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    let mut now = cores(&mut h, k);
    now.sort();
    assert_eq!(now, ["1 2.5", "2 1.5", "3 1.5", "4 2.5", "5 2.5", "6 2.5", "GNYE 2.5"]);
    assert_eq!(shown(&mut h, k).as_deref(), Some("5G2.5+2x1.5"));
    typed(&mut h, k, "5G4+2x1.5").unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("5G4+2x1.5"));
    assert!(cores(&mut h, k).contains(&"3 1.5".to_string()), "a core of a size that stays keeps it");
    h.check();
}

/// One size typed is the whole cable's: every core gets it, on the core and on its wire. **Add core** adds one and leaves the rest.
#[test]
fn one_size_typed_is_the_size_of_every_core() {
    let mut h = H::new(0x33_0119);
    for (x, tag) in [(0.0, "-X01"), (120.0, "-X02")] {
        h.run("place", json!({"symbol": "terminal_block", "at": [x, 0], "tag": tag})).unwrap();
    }
    let w: WireId = id(&h.run("wire", json!({"points": [[0, 0], [120, 0]]})).unwrap(), "wire");
    let k = cable(&mut h, "4G2.5+2x1.5");
    h.run("cableadd", json!({"cable": k.hex(), "wires": [w.hex()], "cores": ["4"]})).unwrap();
    h.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "1"})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "cores", "value": "6G4"})).unwrap_err();
    let next = ecad_electrical::cables::commands::cables::next_offer(&h.doc(), k);
    typed(&mut h, k, &next).unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("5G2.5+1x1+1x1.5"), "a core more changes none of the others");
    typed(&mut h, k, "7G2.5+2x1.5").unwrap();

    let head = h.head();
    typed(&mut h, k, "9G4").unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    assert_eq!(cables::cores_shown(&h.doc(), k), Some(("9G4".into(), Source::Here)));
    assert!(cores(&mut h, k).iter().all(|c| c.ends_with(" 4")), "{:?}", cores(&mut h, k));
    typed(&mut h, k, "9G4").unwrap();
    assert_eq!(h.head(), head + 1, "typed again it changes nothing");

    // A cable type is no size typed: a core keeps its own under it.
    h.run("coreedit", json!({"cable": k.hex(), "cores": ["4"], "size": "1.5"})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null, "cable_type": "Motor 9G6"}})).unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("8G6+1x1.5"));
    h.check();
}

/// **Remove** on a core of a cable with no cable type: every other core has the size, the pair and the colours it had.
#[test]
fn a_core_taken_away_changes_nothing_on_the_others() {
    use ecad_electrical::cables::commands::cables::offer_without;
    let mut h = H::new(0x33_0120);
    for (text, gone) in [("4G1.5", "2"), ("4G2.5+2x1.5", "4"), ("4x2x0.25", "1b"), ("2x2x0.5+3x1.5", "2"), ("4x14 AWG", "4")] {
        let k = cable(&mut h, text);
        let before = h.doc().cables()[&k].cores.clone();
        let sizes = cores(&mut h, k);
        let left = offer_without(&h.doc(), k, gone).unwrap();
        typed(&mut h, k, &cables::cores::offer_record(&left)).unwrap();
        let at = before.iter().position(|c| c.label_str() == Some(gone)).unwrap();
        let want: Vec<String> = sizes.into_iter().enumerate().filter(|(i, _)| *i != at).map(|(_, c)| c).collect();
        assert_eq!(cores(&mut h, k), want, "{text} without {gone}");
        let colours = |c: &[ecad_model::Core]| c.iter().filter(|c| c.label_str() != Some(gone)).map(|c| c.colours.clone()).collect::<Vec<_>>();
        assert_eq!(colours(&h.doc().cables()[&k].cores), colours(&before));
        h.check();
    }
}

#[test]
fn a_new_cable_takes_every_form() {
    let mut h = H::new(0x33_0116);
    let k = cable(&mut h, "4G2.5+2x1.5");
    assert_eq!(cores(&mut h, k), ["1 2.5", "2 2.5", "3 2.5", "4 1.5", "5 1.5", "GNYE 2.5"]);
    let k = cable(&mut h, "2x2x0.5+3x1.5");
    assert_eq!(cores(&mut h, k), ["1a 0.5 (1)", "1b 0.5 (1)", "2a 0.5 (2)", "2b 0.5 (2)", "1 1.5", "2 1.5", "3 1.5"]);
    assert_eq!(cables::kind_words(&h.doc(), k).as_deref(), Some("2x2x0.5+3x1.5"), "its heading says the pairs too");
    for text in [
        "2x2x0.5+3x1.5",
        "2x1.5+4G2.5",
        "2x2x0.5+2x2x1",
        "3x2.5+2x2x0.5+1x3x1",
        "4x14 AWG+2x16 AWG",
        "2x2x0.5+3G1.5",
        "6G2.5",
        "7G",
        "5X",
        "3x2.5",
        "4x2x0.25",
        "BN, BK, GY",
        "4x14 AWG",
    ] {
        let k = cable(&mut h, text);
        assert_eq!(shown(&mut h, k).as_deref(), Some(text));
        let head = h.head();
        typed(&mut h, k, text).unwrap();
        assert_eq!(h.head(), head, "{text} typed again");
    }
    let k = cable(&mut h, "BN, BK, GY");
    h.run("coreedit", json!({"cable": k.hex(), "cores": ["BN", "BK"], "size": "1.5"})).unwrap();
    h.run("coreedit", json!({"cable": k.hex(), "cores": ["GY"], "size": "1"})).unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("BN, BK, GY"), "cores with names of their own keep them");
    h.check();
}

#[test]
fn a_core_in_use_stays_and_what_cannot_be_read_is_refused() {
    let mut h = H::new(0x33_0117);
    for (y, x1, x2) in [(0.0, "-X01", "-X02"), (20.0, "-X03", "-X04")] {
        h.run("place", json!({"symbol": "terminal_block", "at": [0, y], "tag": x1})).unwrap();
        h.run("place", json!({"symbol": "terminal_block", "at": [120, y], "tag": x2})).unwrap();
    }
    let mut wire = |y: i32| -> WireId { id(&h.run("wire", json!({"points": [[0, y], [120, y]]})).unwrap(), "wire") };
    let wires = [wire(0), wire(20)];
    let k = cable(&mut h, "6G2.5");
    h.run("cableadd", json!({"cable": k.hex(), "wires": wires.map(|w| w.hex()), "cores": ["1", "5"]})).unwrap();
    let on = |h: &mut H| h.doc().cables()[&k].cores.iter().filter_map(|c| Some((c.label_str()?.to_string(), c.wire()?))).collect::<Vec<_>>();
    let before = on(&mut h);

    // The size on a core's wire gives way to the one typed, as in the Cores table.
    h.run("setprop", json!({"wire": wires[1].hex(), "key": "size", "value": "1"})).unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("5G2.5+1x1"));
    h.run("setprop", json!({"cable": k.hex(), "key": "cores", "value": "4G2.5+2x1.5"})).unwrap_err();
    typed(&mut h, k, "4G2.5+2x1.5").unwrap();
    assert_eq!((shown(&mut h, k).as_deref(), on(&mut h)), (Some("4G2.5+2x1.5"), before));
    assert_eq!(h.doc().wires()[&wires[1]].size, None);
    h.run("setprop", json!({"cable": k.hex(), "key": "cores", "value": "4G4+2x1.5"})).unwrap();
    assert_eq!(shown(&mut h, k).as_deref(), Some("4G4+2x1.5"));

    let head = h.head();
    for (text, says) in [
        ("2G2.5+1x1.5", "has wires on cores"),
        ("4G2.5+rubbish", "4G2.5+2x1.5"),
        ("4G2.5+2x", "4G2.5+2x1.5"),
        ("4G2.5+", "4G2.5+2x1.5"),
        ("4G2.5+2", "4G2.5+2x1.5"),
        ("3G2.5+3G1.5", "one green/yellow"),
        ("60x1.5+60x1", "at most 100"),
    ] {
        let why = typed(&mut h, k, text).unwrap_err();
        assert!(why.contains(says), "{text}: {why}");
    }
    assert_eq!(h.head(), head);
    h.check();
}

/// docs/user/cables.md, "Cores of more than one size": a cable type has them too, and its cables take them.
#[test]
fn a_cable_type_has_cores_of_two_sizes() {
    let mut h = H::new(0x33_0118);
    let new = |h: &mut H, name: &str, fields: Value| h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": name, "fields": fields}));
    let why = new(&mut h, "Motor", json!({"cores": "4G2.5+2G1.5"})).unwrap_err().to_string();
    assert!(why.contains("one green/yellow core"), "{why}");
    let ty = new(&mut h, "Motor", json!({"cores": "4G2.5+2x1.5"})).unwrap();
    let k = cable(&mut h, "1");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null, "cable_type": ty["id"]}})).unwrap();
    assert_eq!(cables::cores_shown(&h.doc(), k), Some(("4G2.5+2x1.5".into(), Source::Type)));
    // Each core has the size of its part, and none stores it.
    let sizes = |h: &mut H| -> Vec<String> {
        let doc = h.doc();
        let cab = &doc.cables()[&k];
        assert!(cab.cores.iter().all(|c| c.size.is_none()) && cab.offer.is_none());
        let size = |c| ecad_electrical::styles::cable::core_size(&doc, cab, c).unwrap();
        cab.cores.iter().map(|c| format!("{} {}", c.label_str().unwrap(), size(c))).collect()
    };
    assert_eq!(sizes(&mut h), ["1 2.5", "2 2.5", "3 2.5", "4 1.5", "5 1.5", "GNYE 2.5"]);
    h.run("setstyle", json!({"catalogue": "cable", "id": ty["id"], "fields": {"cores": "4G4+2x1.5"}})).unwrap();
    assert_eq!(sizes(&mut h), ["1 4", "2 4", "3 4", "4 1.5", "5 1.5", "GNYE 4"]);
    // One core by hand: the cable's own.
    h.run("coreedit", json!({"cable": k.hex(), "cores": ["5"], "size": "0.75"})).unwrap();
    assert_eq!(cables::cores_shown(&h.doc(), k), Some(("4G4+1x1.5+1x0.75".into(), Source::Here)));

    // A name that says two sizes gives the type all its cores, each with its size.
    let k = cable(&mut h, "1");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null, "cable_type": "Servo 4G2.5+2x1.5"}})).unwrap();
    assert_eq!(cables::cores_shown(&h.doc(), k), Some(("4G2.5+2x1.5".into(), Source::Type)));
    h.check();
}
