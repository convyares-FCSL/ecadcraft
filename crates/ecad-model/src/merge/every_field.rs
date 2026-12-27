//! No merge loses a field. For every record that is merged field by field, and for each of its fields: one side changes
//! that field, the other every other field, and the merge must hold them all.
//!
//! Each record is written here with a value in every field. A field added to one stops its test until it has a value
//! here too: the test compares the fields the record has with those written.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use super::conflicts::merge_objects;
use super::state::{Ctx, Inputs, Obj, RuleError, Scope};
use crate::connectivity::wiring::PotentialDef;
use crate::naming::id::*;
use crate::naming::tag::HighWater;
use crate::objects::devices::{StripItem, TerminalBlock, TerminalStrip};
use crate::objects::loose_part::LoosePart;
use crate::objects::panel::{Datasheet, Enclosure};
use crate::objects::parts::{Accessory, PartLine};
use crate::objects::plc::{PlcNode, PlcSlot};
use crate::objects::power::{EnclosureHeat, PowerValues};
use crate::objects::route::Route;
use crate::objects::styles::Standard;
use crate::{Cable, Core, Device, DeviceType, Document, Folder, ListEntry, Page, Project, ProjectSettings, Wire};

/// The object of every record here.
const ID: u128 = 1;

/// One kind of record: what it is with no field set and with every field set, and where a document holds it.
struct Record<T> {
    unset: Value,
    set: Value,
    /// Its identity, which no branch changes.
    same: &'static [&'static str],
    /// Fields whose change with another's is a question, not a value lost.
    asks: &'static [&'static str],
    object: Obj,
    put: fn(&mut Document, T),
    get: fn(&Document) -> &T,
}

/// The names of the fields of `v`, from how it is printed for debugging.
fn fields_of(v: &impl Debug) -> BTreeSet<String> {
    let text = format!("{v:#?}");
    let own = |l: &str| l.strip_prefix("    ").filter(|l| !l.starts_with(' ')).and_then(|l| l.split_once(": ")).map(|(name, _)| name.to_string());
    text.lines().filter_map(own).collect()
}

/// The merge of three documents over `object`, and what it asks.
fn merged(object: Obj, [a, t, s]: [&Document; 3]) -> (Document, Vec<String>) {
    let (scope, high, none) = (Scope::default(), HighWater::default(), BTreeMap::new());
    let inp = Inputs {
        ancestor: a,
        target: t,
        source: s,
        scope: &scope,
        target_name: "main",
        source_name: "B",
        keep_project_key: &|_| true,
        high: &high,
        edit_rule: &|_, _, v| Ok(v.to_string()),
        join: &|_, _, _| Err(RuleError::from("not here")),
    };
    let mut ctx = Ctx::new(&inp, &none);
    let mut m = t.clone();
    merge_objects(&mut ctx, &mut m, &[object]);
    assert!(ctx.problems.is_empty(), "{:?}", ctx.problems);
    (m, ctx.conflicts.into_iter().map(|c| c.id).collect())
}

impl<T: Serialize + DeserializeOwned + Debug + PartialEq> Record<T> {
    fn check(self) {
        let read = |v: &Map<String, Value>| -> T { serde_json::from_value(Value::Object(v.clone())).unwrap_or_else(|e| panic!("{e}")) };
        let (unset, set) = (self.unset.as_object().unwrap(), self.set.as_object().unwrap());
        let full = read(set);
        assert_eq!(fields_of(&full).len(), set.len(), "a value for every field: it has {:?}", fields_of(&full));
        assert_eq!(serde_json::to_value(&full).unwrap(), self.set, "written as it is stored, with no field at its default");
        let document = |v: &Map<String, Value>| {
            let mut d = Document::default();
            (self.put)(&mut d, read(v));
            d
        };
        let ancestor = document(unset);
        for field in set.keys().filter(|k| !self.same.contains(&k.as_str())) {
            assert_ne!(unset.get(field), set.get(field), "{field} has a value of its own");
            let with = |of: &Map<String, Value>, from: &Map<String, Value>| {
                let mut v = of.clone();
                match from.get(field) {
                    Some(x) => v.insert(field.clone(), x.clone()),
                    None => v.remove(field),
                };
                document(&v)
            };
            let (one, others) = (with(unset, set), with(set, unset));
            for [t, s] in [[&one, &others], [&others, &one]] {
                let (m, asked) = merged(self.object, [&ancestor, t, s]);
                if self.asks.contains(&field.as_str()) {
                    assert!(!asked.is_empty(), "{field} is asked");
                } else {
                    assert_eq!(asked, Vec::<String>::new(), "{field}");
                    assert_eq!((self.get)(&m), &full, "{field}");
                }
            }
        }
    }
}

fn id(n: u128) -> Value {
    json!(format!("{n:032x}"))
}

fn device_of(d: &Document) -> &Device {
    &d.devices[&DeviceId(ID)]
}

fn put_device(d: &mut Document, v: Device) {
    d.devices.insert(DeviceId(ID), v);
}

fn put_type(d: &mut Document, t: DeviceType) {
    put_device(d, Device { device_type: t, ..Device::default() });
}

fn unset<T: Default + Serialize>() -> Value {
    serde_json::to_value(T::default()).unwrap()
}

fn part_line() -> Value {
    json!({
        "manufacturer": "Generic", "manufacturer_part_no": "CT-9", "supplier": "Shop", "supplier_part_no": "S-1", "description": "A part",
        "datasheet": "https://example.com/d", "link": "https://example.com/l", "qty": "2", "unit": "m", "pack_size": [5],
        "on_bom": "consumables", "stock_length": "6", "contacts": [{"poles": {"count": 1}, "kind": "no"}]
    })
}

fn sheet() -> Value {
    json!({"width": 594, "height": 420, "columns": 16, "rows": 12, "column_labels": "Numbers", "row_labels": "Letters"})
}

fn user() -> Value {
    json!({"1": "typed"})
}

#[test]
fn a_device() {
    Record {
        unset: unset::<Device>(),
        set: json!({
            "tag": {"state": "fixed", "tag": "-K01"}, "description": "Pump", "main": part_line(), "accessories": [{"line": part_line()}],
            "location": {"state": "manual", "id": id(2)}, "part_locations": {"contact": id(3)}, "function": {"state": "manual", "id": id(4)},
            "part_of": {"device": id(5), "name": "X01"}, "symbol_links": [{"symbols": [id(6), id(7)]}],
            "network_connections": [{"name": "Line 1"}], "has_polarity": true, "images": [id(8)], "rating_note": "see datasheet",
            "properties": {"remark": "typed"}, "definition": id(9), "device_type": {"load": {}}, "user": user(), "datasheet": {"pitch": 5.0}
        }),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: put_device,
        get: device_of,
    }
    .check();
}

#[test]
fn a_datasheet_and_its_power_values() {
    Record {
        unset: unset::<Datasheet>(),
        set: json!({
            "size": {"width": 45.0, "height": 90.0, "depth": 75.0}, "shape": "round", "mounting": "rail", "cut_out": {"round": {"diameter": 22.0}}, "behind": 48.0, "pitch": 5.0,
            "power": {"heat_loss": 5.0}
        }),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: Datasheet| put_device(d, Device { datasheet: Box::new(v), ..Device::default() }),
        get: |d| &device_of(d).datasheet,
    }
    .check();
    Record {
        unset: unset::<PowerValues>(),
        set: json!({
            "heat_loss": 5.0, "current_drawn": 1.0, "inrush": 2.0, "boost": 3.0, "derating": {"from": 40.0, "slope": 2.0},
            "climate": {"fan": {"airflow": 20.0}}, "diversity_group": "Lights"
        }),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: PowerValues| {
            put_device(d, Device { datasheet: Box::new(Datasheet { power: v, ..Datasheet::default() }), ..Device::default() });
        },
        get: |d| &device_of(d).datasheet.power,
    }
    .check();
}

#[test]
fn a_part_and_an_accessory() {
    Record {
        unset: unset::<PartLine>(),
        set: part_line(),
        same: &[],
        // A quantity counts the unit, so the two are one question.
        asks: &["qty", "unit"],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: PartLine| put_device(d, Device { main: Some(Box::new(v)), ..Device::default() }),
        get: |d| device_of(d).main.as_deref().unwrap(),
    }
    .check();
    Record {
        unset: json!({"line": {"manufacturer_part_no": "CT-9"}}),
        set: json!({"line": part_line(), "type": "spare", "kit": "Doors", "applies_to": ["1"], "half": "s"}),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: Accessory| put_device(d, Device { accessories: vec![v], ..Device::default() }),
        get: |d| &device_of(d).accessories[0],
    }
    .check();
}

#[test]
fn a_cable_and_a_core() {
    fn cable_of(d: &Document) -> &Cable {
        &d.cables[&CableId(ID)]
    }
    let core = json!({
        "id": id(2), "label": "1", "colours": "BN", "purpose": "spare", "position": {"wire": id(3)}, "through": [id(4)], "size": "1.5", "group": 1
    });
    Record {
        unset: unset::<Cable>(),
        set: json!({
            "tag": {"state": "fixed", "tag": "-W01"}, "description": "Motor", "properties": {"remark": "typed"}, "cores": [core],
            "offer": {"counted": {"n": 3}}, "cable_type": "custom_a", "shield": "overall", "rating": {"grouped": 2}, "current_drawn": 4.0,
            "protected_by": {"device": id(5)}, "from_end": id(6), "part": part_line(), "supplied": "premade", "length": "12.5", "user": user(),
            "ends": {"from": {"shield_inside": true}}, "form": "text"
        }),
        same: &[],
        asks: &[],
        object: Obj::Cable(CableId(ID)),
        put: |d, v: Cable| {
            d.cables.insert(CableId(ID), v);
        },
        get: cable_of,
    }
    .check();
    Record {
        unset: serde_json::to_value(Core { id: CoreId(2), ..Core::unplaced(None) }).unwrap(),
        set: core,
        same: &["id"],
        asks: &[],
        object: Obj::Cable(CableId(ID)),
        put: |d, v: Core| {
            d.cables.insert(CableId(ID), Cable { cores: vec![v], ..Cable::default() });
        },
        get: |d| &cable_of(d).cores[0],
    }
    .check();
}

#[test]
fn a_wire_and_a_line() {
    Record {
        unset: serde_json::to_value(Wire::new(NetId(2), ConductorId(3), ConnectionPointId(4), ConnectionPointId(5))).unwrap(),
        set: json!({
            "net": id(12), "conductor": id(3), "net_order": 2, "ends": [id(14), id(15)], "order_from": "B", "wire_type": "custom_a", "size": "1.5",
            "colours": "BN", "number": {"text": "12"}, "potential": id(6), "rating": {"basis": "manual"}, "current_drawn": 4.0,
            "protected_by": {"device": id(7)}, "busbar": id(8), "length": "2.5", "display": {"remark": "typed"}
        }),
        same: &["conductor"],
        asks: &[],
        object: Obj::Wire(WireId(ID)),
        put: |d, v: Wire| {
            d.wires.insert(WireId(ID), v);
        },
        get: |d| &d.wires[&WireId(ID)],
    }
    .check();
    Record {
        unset: json!({"page": id(2), "points": [{"x": 0.0, "y": 0.0}, {"x": 9.0, "y": 0.0}], "ends": ["Free", "Free"]}),
        set: json!({
            "page": id(3), "points": [{"x": 0.0, "y": 5.0}, {"x": 9.0, "y": 5.0}], "ends": [{"Point": id(4)}, "Free"], "potential": id(5),
            "label_at": [2.0], "label_form": "inline", "length_at": 3.0
        }),
        same: &[],
        asks: &[],
        object: Obj::Route(RouteId(ID)),
        put: |d, v: Route| {
            d.routes.insert(RouteId(ID), v);
        },
        get: |d| &d.routes[&RouteId(ID)],
    }
    .check();
}

#[test]
fn a_page_and_a_folder() {
    Record {
        unset: serde_json::to_value(Page::titled("Page").unwrap()).unwrap(),
        set: json!({
            "title": "Motors", "number": "100", "folder": id(2), "kind": {"generated": "cover"}, "page_type": "custom_a", "sheet": sheet(), "title_block": "custom_b",
            "location": id(3), "function": id(4), "panel_labels": {"tag": null, "bom_ref": "balloon"},
            "panel_looks": {(id(5).as_str().unwrap_or_default()): {"fill": "none", "order": 1}}, "user": user(), "display": {"remark": "typed"}
        }),
        same: &[],
        asks: &[],
        object: Obj::Page(PageId(ID)),
        put: |d, v: Page| {
            d.pages.insert(PageId(ID), v);
        },
        get: |d| &d.pages[&PageId(ID)],
    }
    .check();
    Record {
        unset: json!({"name": "Folder", "parent": null}),
        set: json!({"name": "Motors", "parent": id(2), "start": "100"}),
        same: &[],
        asks: &[],
        object: Obj::Folder(FolderId(ID)),
        put: |d, v: Folder| {
            d.folders.insert(FolderId(ID), v);
        },
        get: |d| &d.folders[&FolderId(ID)],
    }
    .check();
}

#[test]
fn an_enclosure_and_a_loose_part() {
    let layout = json!({"location": id(2), "size": {"width": 1.0, "height": 2.0, "depth": 3.0}, "plate": {"width": 1.0, "height": 2.0}});
    // Its size and parts are one value: they are asked together.
    Record {
        unset: layout,
        set: json!({
            "location": id(3), "size": {"width": 2.0, "height": 2.0, "depth": 3.0}, "plate": {"width": 2.0, "height": 2.0},
            "door": {"width": 1.0, "height": 1.0}, "room": 2.5, "ip_rating": "IP65", "part": part_line(), "heat": {"installation": {"stand": "wall", "left": "free", "right": "free"},
            "ambient": 40.0}, "user": user(),
            "in_3d": {"taken": "0a".repeat(32), "size": {"width": 2.0, "height": 2.0, "depth": 3.0},
                "plate": {"size": {"width": 2.0, "height": 2.0}, "view": "0b".repeat(32)}}
        }),
        same: &[],
        asks: &["location", "size", "plate", "door", "room", "ip_rating", "part"],
        object: Obj::Enclosure(EnclosureId(ID)),
        put: |d, v: Enclosure| {
            d.enclosures.insert(EnclosureId(ID), v);
        },
        get: |d| &d.enclosures[&EnclosureId(ID)],
    }
    .check();
    Record {
        unset: unset::<EnclosureHeat>(),
        set: json!({
            "installation": {"stand": "free_standing", "left": "against", "right": "against"}, "ambient": 40.0, "inside_limit": 55.0,
            "transfer": {"typed": 5.0}, "heater": {"min_ambient": -10.0, "min_inside": 5.0},
            "other_loads": [{"what": "Modem", "heat_loss": 40.0}]
        }),
        same: &[],
        asks: &[],
        object: Obj::Enclosure(EnclosureId(ID)),
        put: |d, v: EnclosureHeat| {
            let bare = json!({"location": id(2), "size": {"width": 1.0, "height": 2.0, "depth": 3.0}, "plate": {"width": 1.0, "height": 2.0}});
            let bare: Enclosure = serde_json::from_value(bare).unwrap();
            d.enclosures.insert(EnclosureId(ID), Enclosure { heat: Some(v), ..bare });
        },
        get: |d| d.enclosures[&EnclosureId(ID)].heat.as_ref().unwrap(),
    }
    .check();
    Record {
        unset: json!({"part": {}}),
        set: json!({"tag": "-A1", "part": part_line(), "location": id(2), "function": id(3), "user": user()}),
        same: &[],
        asks: &["tag", "part", "location", "function"],
        object: Obj::LoosePart(LoosePartId(ID)),
        put: |d, v: LoosePart| {
            d.loose_parts.insert(LoosePartId(ID), v);
        },
        get: |d| &d.loose_parts[&LoosePartId(ID)],
    }
    .check();
}

#[test]
fn a_plc_slot_and_a_node() {
    Record {
        unset: unset::<PlcSlot>(),
        set: json!({
            "node": id(2), "slot_number": 3, "plc_type": "digital_out", "groups": [{"signal": {"digital_in": "dc24v"}, "count": 4}], "attributes": {"safety_rated": true},
            "address": {"size": 2}, "supply": {"volts": 24.0, "current": "dc"}, "power": 5.0, "backplane_capacity": 100.0, "backplane_current_drawn": 20.0, "first_channel": "1",
            "pins": "channel", "channel_bytes": 2, "address_style": "iec", "terminals": {"terminals": [{"name": "1", "role": "supply_in"}]}
        }),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: PlcSlot| put_type(d, DeviceType::PlcSlot(v)),
        get: |d| if let DeviceType::PlcSlot(v) = &device_of(d).device_type { v } else { panic!("a slot") },
    }
    .check();
    Record {
        unset: unset::<PlcNode>(),
        set: json!({"cpu": id(2), "address_style": "iec", "slots": 8, "first_slot": "1", "start": {"input": 4}}),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: PlcNode| put_type(d, DeviceType::PlcNode(v)),
        get: |d| if let DeviceType::PlcNode(v) = &device_of(d).device_type { v } else { panic!("a node") },
    }
    .check();
}

#[test]
fn a_strip_and_its_terminals() {
    fn strip_of(d: &Document) -> &TerminalStrip {
        if let DeviceType::TerminalStrip(v) = &device_of(d).device_type { v } else { panic!("a strip") }
    }
    let fuse = json!({"library": id(7), "definition": id(8)});
    let block = json!({
        "label": "2", "terminal_type": fuse, "function": {"fuse": {}}, "marker": true, "new_sheet": true, "part": part_line(), "numbering": "new_number",
        "levels": {"1": "a"}
    });
    Record {
        unset: unset::<TerminalStrip>(),
        set: json!({
            "items": [{"id": id(2), "kind": {"terminal_block": block}}], "numbering": "new_number", "jumper_bars": {"1": {"ends": [{"item": id(2)}]}},
            "bar_length": 10, "marker_card": 20, "parts": {"end_plate": part_line()}, "terminal_parts": [{"terminal_type": fuse, "part": part_line()}],
            "offer": [{"terminal_type": fuse, "count": 2}]
        }),
        same: &[],
        asks: &[],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: TerminalStrip| put_type(d, DeviceType::TerminalStrip(v)),
        get: strip_of,
    }
    .check();
    Record {
        unset: json!({"label": "1", "terminal_type": {"library": id(7), "definition": id(9)}}),
        set: block,
        same: &[],
        // What a block does follows its type.
        asks: &["terminal_type", "function"],
        object: Obj::Device(DeviceId(ID)),
        put: |d, v: TerminalBlock| {
            put_type(d, DeviceType::TerminalStrip(TerminalStrip { items: vec![StripItem::block(StripItemId(2), v)], ..TerminalStrip::default() }));
        },
        get: |d| strip_of(d).items[0].as_block().unwrap(),
    }
    .check();
}

#[test]
fn an_output_set() {
    use crate::objects::output_set::{OutputSet, OutputSettings};
    let key = || -> crate::OutputSetId { serde_json::from_value(id(ID)).unwrap() };
    let set = json!({
        "name": "Customer", "format": "dxf", "dxf_version": "2013", "explode": true, "black": true, "line_weights": true, "regular_text": true, "watermark": true, "print_date": true,
        "without": ["wire_labels", "link_lines"], "release": true
    });
    let unset = json!({
        "name": "New set", "format": "pdf", "dxf_version": "2018", "explode": false, "black": false, "line_weights": false, "regular_text": false,
        "watermark": false, "print_date": false, "release": false
    });
    Record {
        unset: unset.clone(),
        set,
        same: &[],
        asks: &[],
        object: Obj::Project,
        put: |d, settings: OutputSettings| {
            d.output_sets.insert(serde_json::from_value(id(ID)).unwrap(), OutputSet { settings, left_out: BTreeMap::new() });
        },
        get: |d| &d.output_sets.values().next().unwrap().settings,
    }
    .check();
    let whole = |left_out: Value| json!({"settings": unset.clone(), "left_out": left_out});
    let document = |v: Value| {
        let mut d = Document::default();
        d.output_sets.insert(key(), serde_json::from_value(v).unwrap());
        d
    };
    let hex = |n: u128| id(n).as_str().unwrap().to_string();
    let (page, sheets) = (json!("page"), json!({"sheets": [1, 2]}));
    let [a, t, s, both] = [json!({}), json!({hex(2): page}), json!({hex(3): sheets}), json!({hex(2): page, hex(3): sheets})].map(whole).map(document);
    for [t, s] in [[&t, &s], [&s, &t]] {
        let (m, asked) = merged(Obj::Project, [&a, t, s]);
        assert_eq!((m.output_sets, asked.len()), (both.output_sets.clone(), 0), "a page left out on each side");
    }
}

#[test]
fn a_report() {
    use crate::objects::report::{Report, WIRE_LIST, ready_made};
    let key = || -> crate::ReportId { serde_json::from_value(id(ID)).unwrap() };
    Record {
        unset: json!({"name": "New report", "lists": {"wires": {"columns": []}}}),
        set: json!({
            "name": "Panel wires", "place": {"location": id(2)}, "roll_up": "2", "form": "ruled", "release": true,
            "lists": {"wires": {
                "columns": [{"field": "wire_number"}, {"field": "from", "heading": "Start"}],
                "filter": [{"field": "cross_section", "test": {"is": "0.75"}}],
                "sort": [{"field": "from", "descending": true}],
                "group": {"field": "from_device", "new_sheet": true}
            }}
        }),
        same: &[],
        asks: &[],
        object: Obj::Project,
        put: |d, report: Report| {
            d.reports.insert(serde_json::from_value(id(ID)).unwrap(), report);
        },
        get: |d| d.reports.values().next().unwrap(),
    }
    .check();
    // One made on each side: both are kept. A ready-made one changed on each side merges from what is shipped, and one put
    // back as shipped needs no record.
    let with = |rows: Vec<(crate::ReportId, Report)>| Document { reports: rows.into_iter().collect(), ..Document::default() };
    let shipped = ready_made(WIRE_LIST).unwrap();
    let named = Report { name: "Wires".parse().unwrap(), ..shipped.clone() };
    let rolled = Report { roll_up: crate::objects::report::RollUp::Two, ..shipped.clone() };
    let both = Report { name: named.name.clone(), ..rolled.clone() };
    let (a, t, s) = (with(vec![]), with(vec![(WIRE_LIST, named.clone())]), with(vec![(WIRE_LIST, rolled), (key(), named.clone())]));
    for [t, s] in [[&t, &s], [&s, &t]] {
        let (m, asked) = merged(Obj::Project, [&a, t, s]);
        assert_eq!((m.reports, asked.len()), (with(vec![(WIRE_LIST, both.clone()), (key(), named.clone())]).reports, 0));
    }
    let (m, asked) = merged(Obj::Project, [&t, &t, &a]);
    assert_eq!((m.reports.len(), asked.len()), (0, 0), "the record taken out on one side");
}

#[test]
fn the_project_its_settings_and_its_standard() {
    // The target's own marks, which no merge brings across.
    let marks = json!({"K": {"mark": 1, "was": 2, "generation": 3}});
    let place = |n: u128, tag: &str| json!({"id": id(n), "tag": tag});
    Record {
        unset: serde_json::to_value(Project { numbering_high: serde_json::from_value(marks.clone()).unwrap(), ..Project::default() }).unwrap(),
        set: json!({
            "info": {"title": "Pumps"}, "locations": [place(2, "+A")], "functions": [place(3, "=F")], "location": id(2), "function": id(3),
            "revisions": [{"description": "First"}], "rev_scheme": {"stages": [{"kind": "letters", "skip": "IO"}]}, "numbering_high": marks
        }),
        same: &["numbering_high"],
        asks: &[],
        object: Obj::Project,
        put: |d, v: Project| d.project = v,
        get: |d| &d.project,
    }
    .check();
    Record {
        unset: place(2, "+A"),
        set: json!({"id": id(2), "parent": id(4), "tag": "+B", "descriptions": {"english": "Pumps"}}),
        same: &["id"],
        asks: &[],
        object: Obj::Project,
        put: |d, v: ListEntry<LocationId>| d.project.locations = vec![v],
        get: |d| &d.project.locations[0],
    }
    .check();
    Record {
        unset: json!({"id": id(2), "name": "24V", "numbered": true}),
        set: json!({
            "id": id(2), "name": "48V", "prefix": "P", "numbered": false, "supply": {"system": "dc", "nominal": 48.0}, "follows_incoming": true, "checked": false,
            "name_at_ends": true, "kind": "line", "fed_by": id(3), "protected_at": 10.0, "minimum_size": 1.5, "description": "typed"
        }),
        same: &["id"],
        asks: &[],
        object: Obj::Project,
        put: |d, v: PotentialDef| d.settings.wiring.potentials = vec![v],
        get: |d| &d.settings.wiring.potentials[0],
    }
    .check();
    // The settings nobody edits side by side are one value: they are asked together.
    Record {
        unset: unset::<ProjectSettings>(),
        set: json!({
            "length_unit": "Inch", "tag_padding": 3, "tag_prefixes": [{"library": id(2), "definition": id(3), "prefix": "KA"}], "cable_prefix": "C",
            "busbar_prefix": "B", "wiring": {"scheme": "page", "digits": 3, "potentials": [], "number_by": "conductor"}, "sheet": sheet(),
            "page_number_step": 5, "reference_style": "PageColumn", "contact_mirror": "off", "power": {"groups": [{"name": "Lights", "on": {"count": 1}}]},
            "strips": {"bar_length": 10}, "fields": {"part.supplier": {"required": true}}, "checks": {"power-no-load-data": false},
            "logo": id(4)
        }),
        same: &[],
        asks: &[
            "length_unit", "tag_padding", "tag_prefixes", "cable_prefix", "busbar_prefix", "wiring", "sheet", "page_number_step", "reference_style",
            "contact_mirror", "strips", "logo",
        ],
        object: Obj::Project,
        put: |d, v: ProjectSettings| d.settings = v,
        get: |d| &d.settings,
    }
    .check();
    let header = |name: &str| json!({"id": id(2), "name": name, "based_on": "iec"});
    Record {
        unset: json!({"header": header("IEC")}),
        set: json!({
            "header": header("Ours"), "values": {"tags.coil.prefix": "K"}, "styles": {"parttype": {"custom_a": {"name": "Brake", "body": {"parttype": {}}}}},
            "fields": {"part.supplier": {"required": true}}, "checks": {"power-no-load-data": false}
        }),
        same: &[],
        asks: &[],
        object: Obj::Project,
        put: |d, v: Standard| d.standard = Some(v),
        get: |d| d.standard.as_ref().unwrap(),
    }
    .check();
}
