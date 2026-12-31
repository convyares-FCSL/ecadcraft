//! User fields of all ten types of object: set and read by command, listed, printed, compared and copied, and one step each to
//! undo. (See `docs/user/properties.md`, "User fields".)

use serde_json::{Value, json};

use crate::common::{H, id, tmp_dir};
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::{DeviceId, DeviceType, Word as _};

/// The types, as a field's word begins.
const OBJECTS: [&str; 10] = ["device", "connector", "plc", "terminal_block", "wire", "cable", "enclosure", "item", "page", "location"];

/// A project with one of each, and what names each to a command.
struct Ten {
    h: H,
    coil: DeviceId,
    connector: DeviceId,
    slot: DeviceId,
    strip: DeviceId,
    wire: String,
    cable: Value,
    item: Value,
}

fn ten(seed: u64) -> Ten {
    let (mut h, _, coil, wire) = crate::common::small_project(seed);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let connector = id(&h.run("connector", json!({"halves": "both", "pins": 2, "layout": "row", "at": [300, 100]})).unwrap(), "device");
    h.run("plcadd", json!({"plc_type": "CPU"})).unwrap();
    let slot = id(&h.run("plcadd", json!({"plc_type": "DI", "slot_number": 1})).unwrap(), "device");
    for x in [210, 220] {
        h.run("wire", json!({"points": [[x, 0], [x, 40]]})).unwrap();
    }
    let strip = id(&h.run("terminalblocks", json!({"level": "1", "from": [200, 20], "to": [230, 20]})).unwrap(), "strip");
    let cable = h.run("cablenew", json!({"tag": "-W1"})).unwrap()["cable"].clone();
    if h.doc().enclosures().is_empty() {
        h.run("enclosure", json!({"location": "+CP1"})).unwrap();
    }
    let item = h.run("bomitem", json!({"description": "Sealant"})).unwrap()["item"].clone();
    Ten { h, coil, connector, slot, strip, wire: wire.hex(), cable, item }
}

impl Ten {
    /// Set user field `n` of the one of type `object`; what the command answered.
    fn set(&mut self, object: &str, n: &str, value: Value) -> Result<Value, String> {
        let user = json!({n: value});
        let key = format!("user.{n}");
        let device = match object {
            "device" => Some(self.coil),
            "connector" => Some(self.connector),
            "plc" => Some(self.slot),
            _ => None,
        };
        let (command, params) = match (object, device) {
            (_, Some(d)) => ("setprop", json!({"device": d.hex(), "key": key, "value": value})),
            ("terminal_block", _) => ("stripposition", json!({"strip": self.strip.hex(), "edit": "fields", "at": ["1", "2"], "user": user})),
            ("wire", _) => ("setprop", json!({"wires": [self.wire], "key": key, "value": value})),
            ("cable", _) => ("setprop", json!({"cable": self.cable, "key": key, "value": value})),
            ("enclosure", _) => ("enclosure", json!({"location": "+CP1", "user": user})),
            ("item", _) => ("bomitem", json!({"item": self.item, "set": {"user": user}})),
            ("page", _) => ("pageprops", json!({"user": user})),
            _ => ("designationedit", json!({"aspect": "location", "tag": "+CP1", "user": user})),
        };
        self.h.run(command, params)
    }

    /// The user fields of the one of type `object`, as a command reads them.
    fn read(&mut self, object: &str) -> Value {
        let h = &mut self.h;
        let rows = |v: Value| v["rows"].as_array().unwrap().clone();
        let of = match object {
            "device" => h.run("deviceprops", json!({"device": self.coil.hex()})).unwrap(),
            "connector" => h.run("deviceprops", json!({"device": self.connector.hex()})).unwrap(),
            "plc" => h.run("deviceprops", json!({"device": self.slot.hex()})).unwrap(),
            "terminal_block" => {
                let plan = h.run("stripplan", json!({"strip": self.strip.hex(), "accessories": false})).unwrap();
                plan["strips"][0]["rows"][1].clone()
            }
            "wire" => rows(h.run("wirelist", json!({})).unwrap()).into_iter().find(|r| r["wire"] == self.wire).unwrap(),
            "cable" => rows(h.run("cablelist", json!({})).unwrap()).remove(0),
            "enclosure" => h.run("enclosure", json!({"location": "+CP1"})).unwrap(),
            "item" => h.run("bomitem", json!({"item": self.item, "set": {"user": {}}})).unwrap(),
            "page" => h.run("pageprops", json!({})).unwrap(),
            _ => {
                let all = h.run("designations", json!({})).unwrap();
                all["locations"]["entries"].as_array().unwrap().iter().find(|r| r["tag"] == "+CP1").unwrap().clone()
            }
        };
        of["user_fields"].clone()
    }

    fn rule(&mut self, params: Value) -> Value {
        self.h.run("fieldrule", params).unwrap()
    }
}

/// Each of `objects` has names of its own; a value is set by the name and read back, one step to undo, and one that does not fit
/// the field's kind is kept and told.
fn set_and_read(seed: u64, objects: &[&str]) {
    let mut t = ten(seed);
    for object in objects.iter().copied() {
        let name = format!("{object} torque");
        t.rule(json!({"field": format!("{object}.user_2"), "name": name, "kind": "number"}));
        let before = t.h.doc();
        t.set(object, &name, json!("tight")).unwrap_or_else(|e| panic!("{object}: {e}"));
        assert_eq!(t.read(object), json!([{"number": 2, "name": name, "value": "tight", "problem": "Not a number"}]), "{object}");
        t.h.run("undo", json!({})).unwrap();
        assert!(t.h.doc() == before, "{object}: one step to undo");
        t.set(object, "2", json!("2,5")).unwrap();
        assert_eq!(t.read(object), json!([{"number": 2, "name": name, "value": "2,5"}]), "{object}");
        let e = t.set(object, "no such name", json!("x")).unwrap_err();
        assert!(e.contains(&name), "{object}: the names there are: {e}");
        t.set(object, "2", json!(null)).unwrap();
        assert!(ecad_electrical::user_fields::held(&t.h.doc()).is_empty(), "{object}: cleared");
    }
}

#[test]
fn devices_connectors_slots_terminals_and_wires_are_set_and_read_by_command() {
    set_and_read(0x51_01, &OBJECTS[..5]);
}

#[test]
fn cables_enclosures_items_pages_and_locations_are_set_and_read_by_command() {
    set_and_read(0x51_05, &OBJECTS[5..]);
}

/// A list's values are offered, any other is kept; the kind and the printing are said at each level, and a page prints where a
/// title block has it.
#[test]
fn a_kind_and_the_printing_are_a_rule_of_the_field() {
    let mut t = ten(0x51_02);
    let list = json!({"field": "wire.user_1", "name": "Fitted", "kind": "list", "choices": ["Shop", "Site"]});
    let r = t.rule(list.clone());
    assert_eq!(r["user_field"], json!({"kind": "list", "choices": ["Shop", "Site"], "kind_from": "project", "prints": false, "misfits": 0}), "{r}");
    t.set("wire", "Fitted", json!("Yard")).unwrap();
    assert_eq!(t.read("wire")[0]["problem"], "Not in the list: Shop, Site");
    assert_eq!(t.rule(json!({"field": "wire.user_1", "name": "Made"}))["user_field"]["misfits"], 1);
    assert_eq!(t.rule(json!({"field": "wire.user_1", "kind": "inherit"}))["user_field"]["kind"], "text");
    for bad in [
        json!({"field": "wire.user_1", "kind": "list"}),
        json!({"field": "wire.user_1", "kind": "list", "choices": ["a", "a"]}),
        json!({"field": "wire.user_1", "kind": "number", "choices": ["a"]}),
        json!({"field": "wire.user_1", "kind": "date"}),
        json!({"field": "wire.user_1", "required": "yes"}),
        json!({"field": "wire.number", "kind": "number"}),
        json!({"field": "page.user_1", "prints": "yes"}),
    ] {
        assert!(t.h.run("fieldrule", bad.clone()).is_err(), "{bad}");
    }
    // A device's printing is the default it always was, and no rule repeats it.
    t.rule(json!({"field": "device.user_1", "name": "Row", "prints": "yes"}));
    let doc = t.h.doc();
    assert_eq!(doc.display().get("text.user_1.show").map(String::as_str), Some("yes"));
    assert_eq!(doc.settings().fields[&FieldId::User(Object::Device, ecad_model::UserFieldNo::One)].prints, None);
}

/// The rows of Checks about values that do not fit, the kept ones equal to a fresh reading: what each says and its finding.
fn misfits(h: &mut H) -> Vec<(String, Value)> {
    let doc = h.doc();
    let (kept, fresh) = h.cfg(|p| (p.checks().sorted(&doc), ecad_engine::project::engine_views().checks(&doc, p.tolerance).sorted(&doc)));
    assert!(kept == fresh, "the kept rows equal a rebuild");
    let rows = h.run("checks", json!({})).unwrap()["checks"].as_array().unwrap().clone();
    let ours = rows.into_iter().filter(|r| r["kind"] == "field-misfit");
    ours.map(|r| (r["which"].as_str().unwrap().to_string(), r["finding"].clone())).collect()
}

/// A value that is not of its field's kind is a row of Checks, whatever has it (`docs/user/checks/parts.md`, "Value does not fit
/// its field"). The row goes when the value or the kind is changed, when the field has no name, and while it is ignored or the
/// check is off.
#[test]
fn a_value_that_does_not_fit_is_a_row_of_checks_whatever_has_it() {
    let mut t = ten(0x51_07);
    for object in OBJECTS {
        t.set(object, "1", json!("tight")).unwrap();
        t.rule(json!({"field": format!("{object}.user_1"), "name": format!("{object} torque")}));
    }
    assert!(misfits(&mut t.h).is_empty(), "text is anything");
    for object in OBJECTS {
        t.rule(json!({"field": format!("{object}.user_1"), "kind": "number"}));
        let said: Vec<String> = misfits(&mut t.h).into_iter().map(|r| r.0).filter(|s| s.contains(&format!("{object} torque"))).collect();
        // Two terminals are given the value.
        assert_eq!(said.len(), if object == "terminal_block" { 2 } else { 1 }, "{object}: {said:?}");
        assert!(said.iter().all(|s| s.ends_with(&format!(": {object} torque \"tight\" is not a number"))), "{said:?}");
        t.set(object, "1", json!("2,5")).unwrap();
        assert!(misfits(&mut t.h).is_empty(), "{object}: a number");
        t.set(object, "1", json!(null)).unwrap();
        assert!(misfits(&mut t.h).is_empty(), "{object}: blank");
    }

    t.set("wire", "2", json!("Yard")).unwrap();
    let list = |choices: Value| json!({"field": "wire.user_2", "name": "Fitted", "kind": "list", "choices": choices});
    t.rule(list(json!(["Shop", "Site"])));
    let rows = misfits(&mut t.h);
    assert!(rows.len() == 1 && rows[0].0.ends_with(": Fitted \"Yard\" is not in its list"), "{rows:?}");
    t.h.run("ignorecheck", json!({"finding": rows[0].1, "reason": "As agreed"})).unwrap();
    assert!(misfits(&mut t.h).is_empty(), "ignored");
    t.rule(json!({"field": "wire.user_2", "name": "Made"}));
    assert!(misfits(&mut t.h).is_empty(), "another name is the same finding");
    t.h.run("ignorecheck", json!({"finding": rows[0].1, "back": true})).unwrap();
    t.h.run("checkrule", json!({"check": "field-misfit", "on": "no"})).unwrap();
    assert!(misfits(&mut t.h).is_empty(), "turned off");
    t.h.run("checkrule", json!({"check": "field-misfit", "on": "inherit"})).unwrap();
    assert_eq!(misfits(&mut t.h).len(), 1);
    t.rule(json!({"field": "wire.user_2", "name": ""}));
    assert!(misfits(&mut t.h).is_empty(), "no name, out of sight");
    t.rule(list(json!(["Shop", "Yard"])));
    assert!(misfits(&mut t.h).is_empty(), "added to the list");
}

/// The texts beside the first symbol of `d`.
fn beside(h: &mut H, d: DeviceId) -> Vec<String> {
    let doc = h.doc();
    let (rep, r) = doc.representations_of(ecad_model::Subject::Device(d)).next().unwrap();
    ecad_engine::devices::draw::texts_on_page(&doc, r.page).into_iter().filter(|t| t.rep == rep).map(|t| t.value.to_string()).collect()
}

fn headings(h: &mut H, report: &str) -> Vec<String> {
    let path = tmp_dir("user fields").join("list.csv");
    h.run("wirelist", json!({"report": report, "path": path})).unwrap();
    let text = String::from_utf8(std::fs::read(path).unwrap()).unwrap();
    text.lines().next().unwrap().trim_start_matches('\u{feff}').split([',', ';']).map(|c| c.trim_matches('"').to_string()).collect()
}

/// A field that prints: a connector's beside its symbol, a wire's in the ready-made list and in the file written of it, a
/// location's on its box. Each only where it has a name.
#[test]
fn a_field_that_prints_is_on_the_drawing_and_in_the_ready_made_lists() {
    let mut t = ten(0x51_03);
    // Each step also compares what is on the pages with them drawn afresh: the wire list is on one.
    t.h.run("newpage", json!({"report": "Wire list"})).unwrap();
    t.set("connector", "1", json!("Hood grey")).unwrap();
    t.rule(json!({"field": "connector.user_1", "name": "Hood"}));
    let connector = t.connector;
    assert!(!beside(&mut t.h, connector).contains(&"Hood grey".to_string()));
    t.rule(json!({"field": "connector.user_1", "prints": "yes"}));
    assert!(beside(&mut t.h, connector).contains(&"Hood grey".to_string()), "{:?}", beside(&mut t.h, connector));
    // A device's field of the same number is another one.
    t.set("device", "1", json!("Row 7")).unwrap();
    let coil = t.coil;
    assert!(!beside(&mut t.h, coil).contains(&"Row 7".to_string()));

    t.set("wire", "1", json!("Shop")).unwrap();
    t.rule(json!({"field": "wire.user_1", "name": "Fitted"}));
    let listed = |h: &mut H| h.run("wirelist", json!({"report": "Wire list"})).unwrap()["rows"][0].get("wire.user_1").is_some();
    assert!(!listed(&mut t.h));
    t.rule(json!({"field": "wire.user_1", "prints": "yes"}));
    assert!(listed(&mut t.h));
    assert_eq!(headings(&mut t.h, "Wire list").last().map(String::as_str), Some("Fitted"));
    t.rule(json!({"field": "wire.user_1", "name": ""}));
    assert!(!listed(&mut t.h), "no name, no column");

    // A slot's stands beside its symbol, as a connector's.
    let slot = t.slot;
    t.h.run("newpage", json!({"title": "Inputs"})).unwrap();
    t.h.run("plcplace", json!({"slot": slot.hex(), "at": [40, 200]})).unwrap();
    t.set("plc", "1", json!("Firmware 4.2")).unwrap();
    t.rule(json!({"field": "plc.user_1", "name": "Firmware"}));
    // How often it stands in the name block of the slot's box.
    let said = |t: &mut Ten| {
        use ecad_electrical::references::devices::table::Shape;
        let doc = t.h.doc();
        let (_, r) = doc.representations_of(ecad_model::Subject::Device(slot)).next().unwrap();
        let parts = ecad_engine::plc::draw::slot::parts_on_page(&doc, r.page);
        parts.into_iter().filter(|p| matches!(&p.shape, Shape::Text { value, .. } if value == "Firmware 4.2")).count()
    };
    assert_eq!(said(&mut t), 0, "not until it prints");
    t.rule(json!({"field": "plc.user_1", "prints": "yes"}));
    assert_eq!(said(&mut t), 1, "once, in its box");
    t.rule(json!({"field": "plc.user_1", "name": ""}));
    assert_eq!(said(&mut t), 0, "no name, not printed");

    let first = t.h.first_page();
    t.h.run("locationbox", json!({"location": "+CP1", "page": first.hex(), "corners": [[400, 20], [480, 90]]})).unwrap();
    t.set("location", "1", json!("Room 3")).unwrap();
    t.rule(json!({"field": "location.user_1", "name": "Room"}));
    let label = |h: &mut H| {
        let doc = h.doc();
        doc.representations()
            .iter()
            .find_map(|(id, r)| ecad_electrical::locations::box_of_rep(&doc, *id, r))
            .map(|b| ecad_electrical::locations::drawn_label(&b).text)
    };
    assert!(!label(&mut t.h).unwrap().contains("Room 3"));
    t.rule(json!({"field": "location.user_1", "prints": "yes"}));
    assert!(label(&mut t.h).unwrap().ends_with(" - Room 3"), "{:?}", label(&mut t.h));
}

/// What changed says each value; a location is found by its values; a copy of a device keeps them and a merge of two locations
/// takes what the one that stays leaves blank.
#[test]
fn values_are_compared_searched_copied_and_merged() {
    let mut t = ten(0x51_04);
    let before = t.h.doc();
    for object in OBJECTS {
        t.set(object, "1", json!(format!("said of {object}"))).unwrap();
    }
    let after = t.h.doc();
    let changes = ecad_electrical::releases::compare::rows(&before, &after);
    for object in OBJECTS {
        let said = format!("said of {object}");
        assert!(changes.iter().any(|r| r.now.contains(&said)), "{said}: {changes:#?}");
    }
    t.rule(json!({"field": "location.user_1", "name": "Room"}));
    t.h.run("designationadd", json!({"aspect": "location", "tag": "+CP2"})).unwrap();
    let found = t.h.run("designations", json!({"search": "SAID OF loc"})).unwrap();
    assert_eq!(found["locations"]["entries"].as_array().unwrap().iter().map(|r| r["tag"].clone()).collect::<Vec<_>>(), [json!("+CP1")]);

    let (coil, page) = (t.coil, t.h.first_page());
    let items: Vec<_> = t.h.doc().representations_of(ecad_model::Subject::Device(coil)).flat_map(|(_, r)| r.items.clone()).collect();
    let of_coil: Vec<String> = items.into_iter().map(|i| t.h.handle_of(page, i).hex()).collect();
    t.h.run("copyclip", json!({"handles": of_coil})).unwrap();
    t.h.run("pasteclip", json!({"at": [100, 200]})).unwrap();
    let copies = t.h.doc().devices().values().filter(|d| d.user.values().any(|v| v.as_str() == "said of device")).count();
    assert_eq!(copies, 2, "a copy keeps the values");

    t.h.run("designationmerge", json!({"aspect": "location", "from": "+CP1", "into": "+CP2"})).unwrap();
    let doc = t.h.doc();
    let kept = doc.project().locations.iter().find(|l| l.tag.to_string().contains("CP2")).unwrap();
    assert_eq!(kept.user.values().map(ToString::to_string).collect::<Vec<_>>(), ["said of location"]);
    assert!(kept.user.keys().all(|n| n.word() == "1"));
    let strip = doc.devices()[&t.strip].clone();
    let DeviceType::TerminalStrip(s) = strip.device_type else { panic!("a strip") };
    assert_eq!(s.blocks().filter(|(_, b)| !b.user.is_empty()).count(), 2, "both positions named");
}

/// A list of several types of object has one column for a name, which says each object's own field of it, and a name that only
/// a connector or a slot has is a column too (`docs/design/object-model.md`, "User fields").
#[test]
fn a_list_of_several_types_has_one_column_for_a_name() {
    use ecad_model::objects::report::{DEVICE_LIST, DeviceColumn, PARTS_LIST};
    let mut t = ten(0x51_08);
    for (object, n) in [("device", "1"), ("connector", "2"), ("plc", "3")] {
        t.set(object, n, json!(format!("of the {object}"))).unwrap();
        let device = [("device", t.coil), ("connector", t.connector), ("plc", t.slot)].into_iter().find(|x| x.0 == object).unwrap().1;
        t.h.run("partset", json!({"device": device.hex(), "manufacturer": "Acme", "manufacturer_part_no": object})).unwrap();
    }
    let columns = |t: &mut Ten, id| {
        let doc = t.h.doc();
        let table = t.h.cfg(|p| p.reports().on_screen(&doc, id)).unwrap().table;
        let named = (0..table.headers.len()).filter(|i| ["Room", "ROOM", "Hood"].contains(&table.heading(*i))).collect::<Vec<_>>();
        let said = |i: &usize| table.rows.iter().map(|r| r[*i].text.clone()).filter(|x| !x.is_empty()).collect::<std::collections::BTreeSet<_>>();
        named.iter().map(|i| (table.heading(*i).to_string(), said(i).into_iter().collect::<Vec<_>>().join("; "))).collect::<Vec<_>>()
    };
    let is = |heading: &str, said: &str| vec![(heading.to_string(), said.to_string())];
    // Only one type has the name: its field is the column.
    t.rule(json!({"field": "connector.user_2", "name": "Hood"}));
    for id in [DEVICE_LIST, PARTS_LIST] {
        assert_eq!(columns(&mut t, id), is("Hood", "of the connector"));
    }
    // All three have it, in any case of its letters.
    t.rule(json!({"field": "connector.user_2", "name": "Room"}));
    t.rule(json!({"field": "device.user_1", "name": "ROOM"}));
    t.rule(json!({"field": "plc.user_3", "name": "Room"}));
    for id in [DEVICE_LIST, PARTS_LIST] {
        assert_eq!(columns(&mut t, id), is("ROOM", "of the connector; of the device; of the plc"));
    }
    // A column that is chosen stays the one that is offered.
    let names = ecad_electrical::required_fields::renamed(&t.h.doc());
    let of_connector = DeviceColumn::User(Object::Connector, ecad_model::UserFieldNo::Two);
    let user = |chosen: &[DeviceColumn]| -> Vec<DeviceColumn> {
        ecad_electrical::user_fields::offered(&names, chosen).into_iter().filter(|c: &DeviceColumn| c.user_field().is_some()).collect()
    };
    assert_eq!(user(&[]), [DeviceColumn::User(Object::Device, ecad_model::UserFieldNo::One)]);
    assert_eq!(user(&[of_connector]), [of_connector]);
}

/// Every list has a column for each field with a name, headed by it, after the columns of its own; the file has the same, and a
/// field with no name has no column.
#[test]
fn every_list_has_a_column_for_each_field_with_a_name() {
    use ecad_model::objects::report::{CABLE_LIST, CONNECTOR_PLAN, DEVICE_LIST, IO_LIST, PARTS_LIST, TERMINAL_LIST, WIRE_LIST};
    let numbers = ["1", "2", "3", "4", "5"];
    let value = |object: &str, n: &str| format!("{n} said of {object}");
    let name = |object: &str, n: &str| format!("{object} own {n}");
    let mut t = ten(0x51_06);
    // Each is bought, so the parts list has a row of it.
    let part = |on: Value, no: &str| {
        let mut p = json!({"manufacturer": "Acme", "manufacturer_part_no": no});
        p.as_object_mut().unwrap().extend(on.as_object().unwrap().clone());
        p
    };
    for (device, no) in [(t.coil, "C-24"), (t.connector, "H-6"), (t.slot, "DI-16")] {
        t.h.run("partset", part(json!({"device": device.hex()}), no)).unwrap();
    }
    t.h.run("cableedit", json!({"cable": t.cable, "set": part(json!({"length": 30}), "K-7")})).unwrap();
    t.h.run("bomsetup", json!({"cables": "all"})).unwrap();
    t.h.run("enclosure", part(json!({"location": "+CP1"}), "E-800")).unwrap();
    for object in OBJECTS {
        for n in numbers {
            t.set(object, n, json!(value(object, n))).unwrap();
        }
    }
    let lists = [
        (WIRE_LIST, vec!["wire"]),
        (CABLE_LIST, vec!["cable"]),
        (CONNECTOR_PLAN, vec!["connector"]),
        (TERMINAL_LIST, vec!["terminal_block"]),
        (IO_LIST, vec!["plc"]),
        (DEVICE_LIST, vec!["device", "connector", "plc"]),
        (PARTS_LIST, vec!["device", "item", "enclosure", "cable", "connector", "plc"]),
    ];
    let file = |h: &mut H, id| {
        let doc = h.doc();
        let table = h.cfg(|p| p.reports().on_screen(&doc, id)).unwrap().table;
        ecad_electrical::reports::csv(&table, false).lines().map(ToString::to_string).collect::<Vec<String>>()
    };
    let before: Vec<String> = lists.iter().map(|(id, _)| file(&mut t.h, *id).remove(0)).collect();
    for object in OBJECTS {
        for n in numbers {
            t.rule(json!({"field": format!("{object}.user_{n}"), "name": name(object, n)}));
        }
    }
    for ((id, objects), before) in lists.into_iter().zip(before) {
        let rows = file(&mut t.h, id);
        let names: Vec<String> = objects.iter().flat_map(|o| numbers.map(|n| name(o, n))).collect();
        assert_eq!(rows[0], format!("{before},{}", names.join(",")));
        for object in objects {
            let values = numbers.map(|n| value(object, n)).join(",");
            assert!(rows[1..].iter().any(|r| r.contains(&values)), "{object} in {rows:#?}");
        }
    }
}
