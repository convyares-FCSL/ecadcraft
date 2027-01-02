//! Agent access to every generic command, as tables. Each row gives a command that
//! may edit (`Access::Edits`) parameters that change a small project. Sent to a server with writes
//! off, they are refused in the gate's words and record nothing; sent with writes on, they record
//! exactly one transaction, by the agent. The read commands record nothing with writes off.
//!
//! Every generic command that may edit has a row: a new command fails
//! [`every_generic_edit_command_has_a_row`] until it gets one. Session commands (the engine's
//! own, with their gate entries) keep their own contract tests.

use ecad_electrical::commands::run::Access;
use ecad_engine::agent::policy;
use serde_json::{Value, json};

use crate::common::{Client, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0117;

/// Made-up rating table values (not from any standard).
const RATING_CSV: &str = "# made-up values for ECAD tests\ncapacity,E,pvc,3,1.5,21.0\ngrouping,E,4,0.71\nresistance,5,1.5,11.0\n";

/// Made-up PLC tags.
const PLC_TAGS: &str = "name,address,type,comment\nPump_Run,I0.0,Bool,Pump running\n";

/// The project every row starts from, and the IDs of what is in it.
struct Fx {
    page: String,
    folder: String,
    /// A coil: its device, symbol and connection points.
    coil: String,
    coil_rep: String,
    coil_points: Vec<String>,
    /// A contact of a device of its own.
    contact: String,
    /// A wire between two points, potential 24V.
    conductor: String,
    /// A line with free ends (no wire yet).
    route: String,
    /// A terminal strip of four blocks and their connection points.
    strip: String,
    strip_points: Vec<String>,
    /// Cable -W01 across three lines.
    cable: String,
    /// A PLC node and a DI slot in it.
    node: String,
    slot: String,
    /// A 24V continuation.
    continuation: String,
}

fn s(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_else(|| panic!("no {key} in {v}")).to_string()
}

fn points(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().unwrap_or_else(|| panic!("no connection points in {v}")).iter().map(|p| s(p, "connection_point")).collect()
}

/// One white pixel, as a PNG file in base64.
const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// An image added as an agent does.
fn image(c: &mut Client) -> Value {
    c.exec("addimage", json!({"data": DOT, "name": "Dot"}))["image"].clone()
}

fn fixture() -> (Client, Fx) {
    let mut c = writer(SEED);
    let page = c.doc().page_order()[0].hex();
    let folder = s(&c.exec("newfolder", json!({"name": "Schematic"})), "folder");
    let coil = c.exec("place", json!({"symbol": "coil", "at": [30, 65]}));
    let contact = s(&c.exec("place", json!({"symbol": "no", "at": [65, 100]})), "device");
    let conductor = s(&c.wire_pp(json!({"points": [[200, 20], [260, 20]], "potential": "24V"})), "wire");
    let route = s(&c.exec("wire", json!({"points": [[100, 40], [160, 40]]})), "route");
    for x in [100, 120, 140, 160] {
        c.wire_pp(json!({"points": [[x, 200], [x, 100]]}));
    }
    let strip = c.exec("terminalblocks", json!({"from": [90, 150], "to": [170, 150]}));
    for x in [320, 330, 340] {
        c.exec("wire", json!({"points": [[x, 100], [x, 70]]}));
    }
    let cable = s(&c.exec("cableslash", json!({"from": [315, 82], "to": [345, 88], "tag": "-W01"})), "cable");
    let node = s(&c.exec("place", json!({"symbol": "plccpu", "at": [250, 250]})), "node");
    let slot = s(&c.exec("place", json!({"symbol": "plcdi", "at": [290, 250], "node": node, "slot_number": 2})), "device");
    let continuation = s(&c.exec("place", json!({"symbol": "continuation", "at": [380, 150], "name": "24V"})), "aid");
    let fx = Fx {
        page,
        folder,
        coil: s(&coil, "device"),
        coil_rep: s(&coil, "representation"),
        coil_points: points(&coil),
        contact,
        conductor,
        route,
        strip: s(&strip, "strip"),
        strip_points: points(&strip),
        cable,
        node,
        slot,
        continuation,
    };
    (c, fx)
}

/// A symbol of the project's own (the builder's JSON form), with `extra` fields.
fn float_switch(extra: Value) -> Value {
    let mut p = json!({
        "name": "Float switch", "key": "float1",
        "graphics": [{"kind": "polyline", "vertices": [[-2.5, -7.5], [2.5, -7.5], [2.5, 7.5], [-2.5, 7.5]], "closed": true}],
        "points": [{"key": "1", "label": "BN", "at": [0, 5]}, {"key": "2", "label": "BU", "at": [0, -5]}],
        "slots": [{"text": "tag", "at": [-4, 0], "h": "right", "v": "middle"}],
        "defaults": {"prefix": "B", "description": "Float switch"},
    });
    if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    p
}

/// The float switch made and placed twice: its definition and the first copy's symbol.
fn float_switch_placed(c: &mut Client) -> (String, String) {
    let def = s(&c.exec("symbolnew", float_switch(json!({}))), "definition");
    let rep = s(&c.exec("place", json!({"symbol": "float1", "at": [100, 250]})), "representation");
    c.exec("place", json!({"symbol": "float1", "at": [130, 250]}));
    (def, rep)
}

/// The text style made for a row; returns its own ID.
fn own_text_style(c: &mut Client) -> String {
    let v = c.exec("setstyle", json!({"catalogue": "text", "new": true, "name": "Tag large", "copy_of": "tag", "fields": {"height": 5}}));
    ["id", "style"].iter().filter_map(|k| v[*k].as_str()).find(|x| x.starts_with('#')).unwrap_or_else(|| panic!("no own style ID in {v}")).to_string()
}

/// Gives `+CP1` an enclosure (and the location first).
fn enclosure(c: &mut Client) {
    c.exec("projectprops", json!({"location": "+CP1"}));
    c.exec("enclosure", json!({"location": "+CP1"}));
}

/// Gives `+CP1` an enclosure and its panel layout page: the page's ID.
fn panel_page(c: &mut Client) -> String {
    c.exec("projectprops", json!({"location": "+CP1"}));
    s(&c.exec("newpage", json!({"location": "+CP1"})), "page")
}

/// Places the fixture's coil on `+CP1`'s panel.
fn place_coil(c: &mut Client, f: &Fx) {
    let page = panel_page(c);
    c.exec("placefootprint", json!({"device": f.coil, "page": page, "at": [100, 400]}));
}

/// `+CP1`'s enclosure as an update from 3D leaves it: it follows a drawing.
fn from_3d(c: &mut Client) {
    use ecad_model::objects::panel::in_3d::{DrawingFingerprint, EnclosureIn3d, LinkTo3d, SheetIn3d};
    use ecad_model::objects::underlay::AssetHash;
    enclosure(c);
    let (id, before) = c.doc().enclosures().iter().next().map(|(id, e)| (*id, e.clone())).unwrap();
    let mut after = before.clone();
    after.in_3d = Some(Box::new(EnclosureIn3d {
        link: LinkTo3d::Follows,
        taken: DrawingFingerprint(AssetHash([1; 32])),
        size: before.size,
        plate: SheetIn3d { size: before.plate, view: AssetHash([2; 32]) },
        door: None,
        room: None,
        left_out: Vec::new(),
    }));
    let ops = vec![ecad_model::Op::ModifyEnclosure { id, before, after }];
    c.s.with_session(|s, p| p.configure(s, |p| p.ledger.commit(ecad_model::Author::User, "from 3D", ops).unwrap()).unwrap()).unwrap();
}

type Params = fn(&mut Client, &Fx) -> Value;

// One row per generic command that may edit: parameters that change the fixture. A row may first
// make what its command needs (with writes on, before the transaction counted). The rows are in
// four tables, one test each, so that each test stays quick.

/// Wires, nets and cables.
const WIRES_AND_CABLES: &[(&str, Params)] = &[
    ("matchproperties", |c, f| {
        c.exec("setprop", json!({"wire": f.conductor, "key": "size", "value": "2.5"}));
        let other = s(&c.wire_pp(json!({"points": [[200, 30], [260, 30]]})), "wire");
        json!({"wire": f.conductor, "wires": [other]})
    }),
    ("busbar", |_, f| json!({"wires": [f.conductor]})),
    ("scoot", |c, f| {
        c.exec("connectpoints", json!({"from": f.coil_points[1], "to": f.strip_points[0]}));
        json!({"representations": [f.coil_rep], "by": 5})
    }),
    ("tidywires", |c, _| {
        let round = json!([[300, 200], [300, 190], [320, 190], [320, 170], [300, 170], [300, 160]]);
        json!({"routes": [s(&c.exec("wire", json!({"points": round})), "route")]})
    }),
    ("addreference", |c, f| {
        c.exec("addreference", json!({"cable": f.cable, "direction": "to", "at": [330, 65]}));
        c.exec("newpage", json!({"title": "Field"}));
        json!({"cable": f.cable, "direction": "from", "link": "auto", "at": [130, 150], "toward": [130, 130]})
    }),
    ("addreference", |_, _| json!({"name": "24V", "direction": "to", "at": [330, 65]})),
    ("addreference", |_, _| json!({"direction": "to", "at": [330, 65], "description": "TO PSU", "other": {"at": [350, 65]}})),
    ("cableedit", |_, f| json!({"cable": f.cable, "set": {"length": "3.5", "description": "Pump feed"}})),
    ("cablemark", |_, f| json!({"cable": f.cable, "symbol": "twist", "at": [325, 95]})),
    ("cablenew", |_, _| json!({"tag": "-W09", "cores": "3G"})),
    // A cable drawn on a page is deleted there; one made in the cable manager is removed.
    ("cableremove", |c, _| json!({"cable": s(&c.exec("cablenew", json!({"tag": "-W09"})), "cable")})),
    ("cabletakeoff", |c, f| {
        c.exec("cableadd", json!({"wires": [f.conductor]}));
        json!({"wires": [f.conductor]})
    }),
    ("coreedit", |c, _| {
        c.exec("cablenew", json!({"tag": "-W09", "cores": "BN, WH, GN"}));
        json!({"cable": "-W09", "cores": ["BN", "WH"], "group": "pair"})
    }),
    ("customtype", |_, f| json!({"cable": f.cable, "fields": {"size": "1.5"}})),
    ("wiretype", |_, f| json!({"wire": f.conductor, "value": "Panel wire"})),
    ("connect", |_, f| json!({"route": f.route, "connection_point": f.coil_points[0], "end": "B"})),
    ("connectpoints", |_, f| json!({"from": f.coil_points[1], "to": f.strip_points[0]})),
    ("contcaption", |_, f| json!({"continuations": [f.continuation], "caption": "TO PSU"})),
    ("disconnect", |c, f| {
        c.exec("connect", json!({"route": f.route, "connection_point": f.coil_points[0], "end": "B"}));
        json!({"route": f.route, "end": "B"})
    }),
    ("potential", |_, f| json!({"wire": f.conductor, "value": "L1"})),
    ("powergroup", |_, _| json!({"name": "Valves", "on_at_once": 4})),
    ("rating", |_, f| json!({"wire": f.conductor, "manual": "12 A"})),
    ("renamepotential", |_, _| json!({"from": "24V", "to": "24VDC"})),
    ("ratingtable", |_, _| json!({"name": "Synthetic", "source": "made up for tests", "csv": RATING_CSV})),
    ("fixwirenumbers", |c, f| {
        c.exec("renumberwires", json!({}));
        json!({"wires": [f.conductor], "fixed": true})
    }),
    ("aligntags", |c, _| {
        c.exec("renumberwires", json!({}));
        let made = [140, 180].map(|x| c.exec("place", json!({"symbol": "coil", "at": [x, 200 + x / 10]})));
        let [first, other] = made.map(|v| json!({"representation": s(&v, "representation")}));
        json!({"first": first, "others": [other], "way": "height"})
    }),
    ("wirelabelform", |c, f| {
        c.exec("renumberwires", json!({}));
        json!({"wires": [f.conductor], "form": "inline"})
    }),
    ("renumberwires", |c, _| {
        c.exec("wiresettings", json!({"scheme": "page", "digits": 3}));
        json!({"scope": "all"})
    }),
    ("wireorder", |c, f| {
        let last = c.doc().wires()[&ecad_model::WireId::parse(&f.conductor).unwrap()].ends[1];
        json!({"connection_point": last.hex(), "after": null})
    }),
    ("wirenumber", |_, f| json!({"wire": f.conductor, "value": "24V-50"})),
    ("wiresettings", |_, _| json!({"label_rule": "each", "label_min_length": 10})),
];

/// Cable ties, made a loose item of the BOM: their row.
fn ties(c: &mut Client) -> Value {
    c.exec("bomitem", json!({"description": "Cable ties", "manufacturer_part_no": "TIE-100"}));
    let rows = c.exec("bom", json!({}))["rows"].as_array().unwrap().clone();
    rows.iter().find(|r| r["manufacturer_part_no"] == "TIE-100").unwrap()["row"].clone()
}

/// Devices, their parts and symbols, and numbering.
const DEVICES: &[(&str, Params)] = &[
    ("ecadduplicate", |_, f| json!({"device": f.coil})),
    ("partfield", |c, f| {
        c.exec("partline", json!({"device": f.coil, "add": {"manufacturer_part_no": "AB-1NO"}}));
        json!({"manufacturer_part_no": "AB-1NO", "field": "supplier_part_no", "value": "A-0110"})
    }),
    ("bomitem", |_, _| json!({"description": "DIN rail 35x7.5", "qty": "1.5", "unit": "m"})),
    ("bomorder", |c, _| json!({"row": ties(c), "order": "1 bag"})),
    ("bomgroup", |_, _| json!({"name": "Enclosure"})),
    ("bomplace", |c, _| {
        c.exec("bomgroup", json!({"name": "Enclosure"}));
        json!({"row": ties(c), "group": "Enclosure"})
    }),
    ("bought", |c, _| json!({"row": ties(c), "by": "pack", "pack_size": 100})),
    ("bomsetup", |_, _| json!({"cables": "all"})),
    ("devicedelete", |_, f| json!({"device": f.contact})),
    ("drawtable", |_, _| json!({"at": [20, 250], "columns": [30, 40], "rows": [8], "cells": [["A", "B"]]})),
    ("ecaddelete", |_, f| json!({"device": f.contact})),
    ("finalise", |c, _| {
        c.exec("numbering", json!({"provisional": true}));
        c.exec("place", json!({"symbol": "coil", "at": [60, 250]}));
        json!({})
    }),
    ("linkdevices", |c, f| {
        let other = s(&c.exec("place", json!({"symbol": "coil", "at": [60, 250]})), "device");
        json!({"kind": "mechanical_interlock", "devices": [f.coil, other]})
    }),
    ("linksymbols", |c, f| {
        let again = c.exec("place", json!({"symbol": "no", "at": [200, 250], "device": f.coil}));
        json!({"symbols": [f.coil_rep, again["representation"]]})
    }),
    ("locksymbols", |_, f| json!({"symbols": [f.coil_rep], "locked": true})),
    ("mainsymbol", |c, f| {
        let again = c.exec("place", json!({"symbol": "coil", "at": [200, 250], "device": f.coil}));
        json!({"representation": again["representation"]})
    }),
    ("mirrormove", |c, f| {
        c.exec("place", json!({"symbol": "no", "at": [200, 250], "device": f.coil}));
        json!({"device": f.coil, "at": [75, 45]})
    }),
    ("numbering", |_, _| json!({"provisional": true})),
    ("partline", |_, f| json!({"device": f.coil, "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic"}})),
    ("partset", |_, f| json!({"device": f.coil, "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"})),
    ("networkconnection", |_, f| json!({"device": f.coil, "network": "profinet", "address": "192.168.0.20"})),
    ("networkcable", |c, f| {
        c.exec("networkconnection", json!({"device": f.coil, "network": "profinet", "ports": ["X1 P1", "X1 P2"]}));
        json!({"from": {"device": f.coil, "port": "X1 P1"}, "to": {"device": f.coil, "port": "X1 P2"}})
    }),
    ("pointrole", |_, f| json!({"device": f.coil, "point": "A1", "role": "supply"})),
    ("pointheading", |_, f| json!({"device": f.coil, "points": ["A1", "A2"], "heading": "Supply"})),
    ("wiresize", |_, _| json!({"wire_type": "panel", "size": "2.5", "amps": 24, "colours": [{"colour": "BK", "manufacturer_part_no": "W-25"}]})),
    ("testpulse", |_, f| json!({"device": f.coil, "point": "A1", "use": "gives", "name": "T1"})),
    ("pointnotused", |_, f| json!({"device": f.coil, "point": "A1"})),
    // Fed from below: the other way round from how the breaker is made.
    ("poles", |c, _| {
        let breaker = s(&c.exec("place", json!({"symbol": "mcb1", "at": [30, 200]})), "device");
        json!({"device": breaker, "fed_at": ["2"], "feeds": ["1"]})
    }),
    ("pointwires", |_, f| json!({"device": f.coil, "point": "A1", "wires": 4})),
    ("subpart", |c, f| {
        let plug = s(&c.exec("connector", json!({"halves": "plug", "pins": 2, "layout": "row", "at": [60, 200]})), "device");
        json!({"device": plug, "of": f.coil, "name": "X01"})
    }),
    ("renumber", |_, _| json!({"kind": "terminal_blocks", "start": 3})),
    ("setfunction", |_, f| json!({"device": f.coil, "value": "=F1"})),
    ("setlocation", |_, f| json!({"device": f.coil, "value": "+CP1"})),
    ("setprop", |_, f| json!({"device": f.coil, "key": "description", "value": "Pump contactor"})),
    ("setprop", |_, f| json!({"device": f.coil, "key": "size", "value": "45x90x75"})),
    ("setprop", |_, f| json!({"wires": [f.conductor], "key": "user.1", "value": "Shop"})),
    ("symboldelete", |c, _| {
        let v = c.exec("symbolnew", float_switch(json!({})));
        json!({"lineage": v["lineage"]})
    }),
    ("symboledit", |c, _| {
        let (def, rep) = float_switch_placed(c);
        let moved = json!([{"key": "1", "label": "BN", "at": [0, 10]}, {"key": "2", "label": "BU", "at": [0, -5]}]);
        float_switch(json!({"definition": def, "points": moved, "update": "selected", "copies": [rep]}))
    }),
    ("symbolnew", |_, _| float_switch(json!({}))),
    ("starterupdate", |c, _| {
        older_coil(c);
        json!({})
    }),
    ("symboldraws", |c, _| {
        let line = json!({"graphic": {"kind": "line", "a": [0, 5], "b": [0, -5]}, "more": "repeats"});
        let points = json!([{"key": "1", "at": [0, 5], "more": "repeats"}, {"key": "2", "at": [0, -5], "more": "repeats"}]);
        let smart = json!({"repeat": {"spacing": 10, "allowed": {"fewest": 1, "most": 4}, "count": 2}});
        c.exec("symbolnew", float_switch(json!({"key": "bank", "graphics": [line], "points": points, "smart": smart})));
        let placed = c.exec("place", json!({"symbol": "bank", "at": [260, 250]}));
        json!({"copy": placed["representation"], "count": 3})
    }),
    ("symbolupdate", |c, _| {
        let (def, rep) = float_switch_placed(c);
        let moved = json!([{"key": "1", "label": "BN", "at": [0, 10]}, {"key": "2", "label": "BU", "at": [0, -5]}]);
        let v2 = c.exec("symboledit", float_switch(json!({"definition": def, "points": moved, "update": "selected", "copies": [rep]})));
        json!({"lineage": v2["lineage"]})
    }),
    ("tagsettings", |_, _| json!({"padding": 3})),
    ("textplace", |_, f| json!({"representation": f.coil_rep, "kind": "tag", "anchor": "ne"})),
    ("unlinkdevices", |c, f| {
        let other = s(&c.exec("place", json!({"symbol": "coil", "at": [60, 250]})), "device");
        let link = c.exec("linkdevices", json!({"kind": "mechanical_interlock", "devices": [f.coil, other]}));
        json!({"link": s(&link, "link")})
    }),
    ("unlinksymbols", |c, f| {
        let again = c.exec("place", json!({"symbol": "no", "at": [200, 250], "device": f.coil}));
        c.exec("linksymbols", json!({"symbols": [f.coil_rep, again["representation"]]}));
        json!({"representation": again["representation"]})
    }),
    ("importlist", |_, _| json!({"text": "Tag,Description\nM71,Feed pump\n"})),
    ("importlist", |_, _| json!({"kind": "cables", "text": "Cable,Cores,Size\nW71,4G,1.5\n"})),
];

/// A single-line page, open.
fn single_line_page(c: &mut Client) {
    let page = s(&c.exec("newpage", json!({"title": "Single-line", "type": "singleline"})), "page");
    c.exec("openpage", json!({"page": page}));
}

/// PLC slots, terminal strips and single lines.
const PLC_AND_STRIPS: &[(&str, Params)] = &[
    ("accessory", |_, f| json!({"strip": f.strip, "at": "start", "items": ["end_stop"]})),
    ("jumperbar", |_, f| json!({"connection_points": [f.strip_points[0], f.strip_points[2]]})),
    ("stripends", |_, f| json!({"strips": [f.strip], "end_plate": true, "end_stop_end": true})),
    ("strippart", |_, f| json!({"strip": f.strip, "item": "end_stop", "manufacturer_part_no": "ES-1"})),
    ("strip", |_, f| json!({"strip": f.strip, "offer": "12+2PE"})),
    ("plcadd", |_, f| json!({"symbol": "plcdq", "node": f.node, "slot_number": 4})),
    ("plcadd", |_, _| json!({"symbol": "plccpu"})),
    ("plcaddress", |_, f| json!({"node": f.node, "style": "iec"})),
    ("plctype", |_, f| json!({"slot": f.slot, "plc_type": "DQ"})),
    ("plcchannel", |_, f| json!({"slot": f.slot, "channel": 1, "text": "Door closed"})),
    ("plcimport", |_, _| json!({"text": PLC_TAGS})),
    ("importlist", |_, _| json!({"kind": "io", "text": "Slot,Channel,Type,Tag\n7,0,DI,B71\n"})),
    ("plcmakevariables", |c, f| {
        c.exec("plcchannel", json!({"slot": f.slot, "channel": 1, "text": "Door closed"}));
        json!({"slot": f.slot})
    }),
    ("plcslot", |_, f| json!({"slot": f.slot, "slot_number": 5})),
    ("plcflip", |_, f| json!({"slot": f.slot})),
    ("plcoverview", |_, f| json!({"node": f.node, "at": [30, 250]})),
    ("singlelinebusbar", |c, _| {
        single_line_page(c);
        json!({"from": [40, 220], "to": [300, 220], "name": "Main busbar", "supply": "24 V DC"})
    }),
    ("singlelinefeed", |c, _| {
        single_line_page(c);
        c.exec("singlelinebusbar", json!({"from": [40, 220], "to": [300, 220]}));
        c.exec("singlelinebusbar", json!({"from": [40, 120], "to": [300, 120]}));
        json!({"from": [100, 220], "to": [100, 120], "new_cable": {"tag": "-W77"}, "conductors": "3+PE"})
    }),
    ("plcterminals", |_, f| json!({"slot": f.slot, "rows": "X1.1"})),
    ("stripnew", |_, _| json!({"offer": "4"})),
    ("stripposition", |_, f| json!({"strip": f.strip, "edit": "insert", "at": "1"})),
    ("terminaltype", |_, _| json!({"type": "x2", "rated_current": 24})),
    ("stripposition", |_, f| json!({"strip": f.strip, "edit": "fields", "at": "1", "user": {"1": "Shop"}})),
    ("terminalblocklabel", |_, f| json!({"connection_point": f.strip_points[0], "text": "1L"})),
    ("terminalblocks", |_, _| json!({"from": [90, 120], "to": [170, 120]})),
    ("toposition", |c, f| {
        let device = s(&c.exec("place", json!({"symbol": "fuse_terminal_block", "at": [250, 180]})), "device");
        json!({"device": device, "strip": f.strip})
    }),
    ("placebyrule", |c, f| {
        c.exec("setdefault", json!({"key": "terminal_block.rule.end_stops", "level": "project", "value": "yes"}));
        json!({"strips": [f.strip]})
    }),
    ("strippaste", |_, f| json!({"strip": f.strip, "text": "Terminal\tManufacturer Part No\n1\tT-4\n"})),
    ("todevice", |c, f| {
        let device = s(&c.exec("place", json!({"symbol": "fuse_terminal_block", "at": [250, 180]})), "device");
        let position = s(&c.exec("toposition", json!({"device": device, "strip": f.strip})), "position");
        json!({"strip": f.strip, "position": position})
    }),
];

/// Folders, pages, designations, the project and its styles.
/// A note on a page.
fn note(c: &mut Client) -> Value {
    c.exec("text", json!({"text": "Drain pump", "at": [60, 100]}));
    c.exec("findtext", json!({"find": "Drain pump"}))["texts"][0]["text"].clone()
}

const PAGES_AND_STYLES: &[(&str, Params)] = &[
    ("conflicts", |c, f| {
        c.exec("setfunction", json!({"device": f.contact, "value": "=F2"}));
        c.exec("locationbox", json!({"function": "=F3", "corners": [[50, 85], [80, 115]]}));
        json!({"answer": "move"})
    }),
    ("deletefolder", |_, f| json!({"folder": f.folder})),
    ("deletestyle", |c, _| json!({"catalogue": "text", "id": own_text_style(c), "replace_with": "tag"})),
    ("designationadd", |_, _| json!({"aspect": "location", "tag": "+CP2", "description": "Field"})),
    ("designationedit", |c, _| {
        c.exec("designationadd", json!({"aspect": "location", "tag": "+CP1"}));
        json!({"aspect": "location", "tag": "+CP1", "to": "+CP10"})
    }),
    ("designationedit", |c, _| {
        c.exec("designationadd", json!({"aspect": "location", "tag": "+CP1"}));
        json!({"aspect": "location", "tag": "+CP1", "user": {"1": "Room 3"}})
    }),
    ("designationmerge", |c, _| {
        c.exec("designationadd", json!({"aspect": "location", "tag": "+CP1"}));
        c.exec("designationadd", json!({"aspect": "location", "tag": "+CP2"}));
        json!({"aspect": "location", "from": "+CP1", "into": "+CP2"})
    }),
    ("designationmove", |c, _| {
        c.exec("designationadd", json!({"aspect": "location", "tag": "+R1"}));
        c.exec("designationadd", json!({"aspect": "location", "tag": "+CP1"}));
        json!({"aspect": "location", "from": "+CP1", "parent": "+R1"})
    }),
    ("designationremove", |c, _| {
        c.exec("designationadd", json!({"aspect": "function", "tag": "=SPARE"}));
        json!({"aspect": "function", "tag": "=SPARE"})
    }),
    ("folderprops", |_, f| json!({"folder": f.folder, "start": "10"})),
    ("deviceoutline", |c, _| {
        c.exec("place", json!({"symbol": "coil", "at": [75, 95], "tag": "-K77"}));
        json!({"tag": "-K77", "corners": [[10, 10], [80, 60]]})
    }),
    ("locationbox", |_, _| {
        let label = json!({"anchor": "ne", "outside": true, "rotation": 90});
        json!({"location": "+CP1", "description": "Control panel", "label": label, "corners": [[10, 10], [80, 60]]})
    }),
    ("movefolder", |c, f| {
        let parent = s(&c.exec("newfolder", json!({"name": "Power"})), "folder");
        json!({"folder": f.folder, "parent": parent})
    }),
    ("enclosure", |c, _| {
        c.exec("projectprops", json!({"location": "+CP1"}));
        json!({"location": "+CP1", "size": "600x800x250"})
    }),
    ("rail", |c, _| {
        enclosure(c);
        json!({"location": "+CP1", "from": [20, 600], "length": 500})
    }),
    ("trunking", |c, _| {
        enclosure(c);
        json!({"location": "+CP1", "from": [20, 500], "length": 400, "size": "60x80"})
    }),
    ("cutout", |c, _| {
        enclosure(c);
        json!({"location": "+CP1", "face": "door-outside", "at": [100, 700], "size": "22.5", "note": "Lamp"})
    }),
    ("fittedplate", |c, _| {
        enclosure(c);
        json!({"location": "+CP1", "face": "bottom-outside", "at": [150, 100], "size": "200x100", "use": "gland"})
    }),
    ("dimension", |c, _| {
        enclosure(c);
        let a = json!({"face": {"face": "plate", "point": "bottom-left"}});
        let b = json!({"face": {"face": "plate", "point": "bottom-right"}});
        json!({"location": "+CP1", "a": a, "b": b, "offset": 15})
    }),
    ("renameimage", |c, _| json!({"image": image(c), "name": "Works logo"})),
    ("removeimage", |c, _| json!({"image": image(c)})),
    ("placeimage", |c, _| json!({"image": image(c), "at": [100, 100], "width": 20})),
    ("modifyplacedimage", |c, _| {
        let of = image(c);
        json!({"placed": c.exec("placeimage", json!({"image": of}))["placed"], "turn": "90"})
    }),
    ("deleteplacedimage", |c, _| {
        let of = image(c);
        json!({"placed": c.exec("placeimage", json!({"image": of}))["placed"]})
    }),
    ("projectlogo", |c, _| json!({"image": image(c)})),
    ("modifyshapes", |c, _| json!({"shapes": [note(c)], "order": "front"})),
    ("modifytext", |c, _| json!({"text": note(c), "says": "Feed pump"})),
    ("replacetext", |c, _| {
        note(c);
        json!({"find": "drain", "replace": "feed"})
    }),
    ("givekind", |_, f| json!({"device": f.coil, "kind": {"is": "timer", "timing": "on_delay", "time_ms": 5000}})),
    ("deviceimages", |c, f| json!({"device": f.coil, "images": [image(c)]})),
    ("panelnote", |c, _| {
        enclosure(c);
        let rail = c.exec("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
        json!({"item": rail["item"], "note": "Motor starters"})
    }),
    ("panellabel", |c, f| {
        place_coil(c, f);
        let page = panel_page(c);
        json!({"page": page, "devices": [f.coil], "shows": "tag", "look": "balloon", "place": {"by_hand": {"x": 20, "y": 15}}})
    }),
    ("panelautoplace", |c, _| {
        let page = panel_page(c);
        json!({"page": page, "labels": "both"})
    }),
    ("paneldetach", |c, _| {
        from_3d(c);
        json!({"location": "+CP1"})
    }),
    ("panelfollow", |c, _| {
        from_3d(c);
        c.exec("paneldetach", json!({"location": "+CP1"}));
        json!({"location": "+CP1"})
    }),
    ("panelbusbar", |c, f| {
        let page = panel_page(c);
        c.exec("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
        c.exec("setprop", json!({"device": f.coil, "key": "mounting", "value": "rail"}));
        c.exec("placefootprint", json!({"device": f.coil, "page": page, "at": [200, 600]}));
        json!({"from": f.coil, "to": f.coil})
    }),
    ("deletepanelitem", |c, _| {
        enclosure(c);
        let rail = c.exec("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
        json!({"item": rail["item"]})
    }),
    ("placefootprint", |c, f| {
        let page = panel_page(c);
        json!({"device": f.coil, "page": page, "at": [100, 400]})
    }),
    ("panelmove", |c, f| {
        place_coil(c, f);
        json!({"device": f.coil, "by": [10, 0]})
    }),
    ("panelcopy", |c, f| {
        place_coil(c, f);
        json!({"device": f.coil, "by": [60, 0]})
    }),
    ("panelarray", |c, _| {
        enclosure(c);
        let hole = c.exec("cutout", json!({"location": "+CP1", "at": [100, 100], "size": "22.5"}));
        json!({"item": hole["item"], "rows": 2, "columns": 3, "spacing": [60, 80]})
    }),
    ("panelrotate", |c, f| {
        place_coil(c, f);
        json!({"device": f.coil})
    }),
    ("removefootprint", |c, f| {
        place_coil(c, f);
        json!({"device": f.coil})
    }),
    ("pageprops", |c, _| {
        let page = panel_page(c);
        json!({"page": page, "scale": "1:5"})
    }),
    ("closeup", |c, f| {
        let page = panel_page(c);
        let rail = c.exec("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
        c.exec("setprop", json!({"device": f.coil, "key": "mounting", "value": "rail"}));
        c.exec("placefootprint", json!({"device": f.coil, "page": page, "at": [200, 600]}));
        json!({"item": rail["item"]})
    }),
    ("movepage", |_, f| json!({"page": f.page, "folder": f.folder})),
    ("report", |c, _| {
        c.exec("projectprops", json!({"location": "+CP1"}));
        json!({
            "name": "Thin wires of +CP1", "where": {"location": "+CP1"}, "group": {"field": "from_device"},
            "filter": [{"field": "cross_section", "test": {"is": "0.75"}}], "sort": [{"field": "from"}],
            "columns": [{"field": "wire_number"}, {"field": "from"}, {"field": "to", "heading": "Far end"}]
        })
    }),
    ("reportremove", |c, _| {
        c.exec("report", json!({"name": "Thin wires"}));
        json!({"report": "Thin wires"})
    }),
    ("outputset", |_, _| json!({"name": "Workshop"})),
    ("outputsetremove", |c, _| {
        c.exec("outputset", json!({"name": "Workshop"}));
        json!({"set": "Workshop"})
    }),
    ("newfolder", |_, _| json!({"name": "Power"})),
    ("pageprops", |_, f| json!({"page": f.page, "sheet": "A2"})),
    ("projectprops", |_, _| json!({"location": "+CP1"})),
    ("promote", |c, _| {
        c.exec("standard", json!({"new": "Works standard"}));
        c.exec("setdefault", json!({"key": "symbol.coil.prefix", "level": "project", "value": "Q"}));
        json!({"key": "symbol.coil.prefix"})
    }),
    ("checkrule", |_, _| json!({"check": "open-end", "on": "no"})),
    ("ignorecheck", |c, _| json!({"finding": c.exec("checks", json!({"limit": 1}))["checks"][0]["finding"], "reason": "As built"})),
    ("fieldrule", |_, _| json!({"field": "part.supplier_part_no", "name": "Article No"})),
    ("fieldrule", |_, _| json!({"field": "wire.user_1", "name": "Fitted", "kind": "list", "choices": ["Shop", "Site"], "prints": "yes"})),
    ("requirenofields", |_, _| json!({})),
    ("applyfielddefaults", |c, _| {
        c.exec("fieldrule", json!({"field": "part.supplier_part_no", "required": "yes"}));
        json!({})
    }),
    ("renamefolder", |_, f| json!({"folder": f.folder, "name": "Power"})),
    ("renamepage", |_, f| json!({"page": f.page, "title": "Supply"})),
    ("renumberpages", |c, f| {
        c.exec("pageprops", json!({"page": f.page, "number": "100"}));
        json!({})
    }),
    ("restoredefaults", |c, _| {
        c.exec("checkrule", json!({"check": "open-end", "on": "no"}));
        json!({"settings": ["checks"]})
    }),
    ("revision", |_, _| json!({"description": "Second issue", "drawn": "CVA"})),
    ("setdefault", |_, _| json!({"key": "symbol.coil.prefix", "level": "project", "value": "Q"})),
    ("setstyle", |_, _| json!({"catalogue": "text", "id": "tag", "fields": {"height": 3}})),
    ("standard", |_, _| json!({"new": "Works standard"})),
    ("textstyle", |_, _| json!({"kind": "tag", "height": 3})),
    ("titleblock", |c, _| {
        let own = c.exec("titleblock", json!({"new": {"from": "sheet", "sheet": "A3"}}));
        json!({"id": own["id"], "name": "Works frame"})
    }),
];

/// Moves every coil onto an older copy of the built-in coil symbol (one graphic fewer, its own content hash), committed
/// by the person: what a project made before the library's coil changed holds.
fn older_coil(c: &mut Client) {
    use ecad_model::{Author, DefinitionId, ItemKind, Op};
    c.s.with_session(|s, p| {
        p.configure(s, |p| {
            let doc = p.ledger.document();
            let current = ecad_electrical::symbols::catalogue::by_key("coil").and_then(|k| k.iso_definition().ok()).unwrap();
            let now = doc.definitions().iter().find(|(_, d)| d.origin == current.origin).map(|(id, _)| *id).unwrap();
            let mut older = current.clone();
            older.graphics.pop();
            let hash = ecad_file::definition_hash(&older).unwrap();
            if let Some(o) = older.origin.as_mut() {
                o.content_hash = hash;
            }
            let old: DefinitionId = p.ids.fresh();
            let mut ops = vec![Op::EmbedDefinition { id: old, definition: older }];
            for i in doc.items_using(now) {
                let before = doc.items().get(&i).unwrap().clone();
                let mut after = before.clone();
                if let ItemKind::Symbol(sym) = &mut after.kind {
                    sym.definition = old;
                }
                ops.push(Op::ModifyItem { id: i, before, after });
            }
            for d in doc.components_using(now) {
                ops.push(Op::SetDeviceDefinition { id: d, before: Some(now), after: Some(old) });
            }
            p.ledger.commit(Author::User, "older coil", ops).unwrap();
        })
        .unwrap()
    })
    .unwrap();
}

/// Every row.
fn rows() -> impl Iterator<Item = &'static (&'static str, Params)> {
    [WIRES_AND_CABLES, DEVICES, PLC_AND_STRIPS, PAGES_AND_STYLES].into_iter().flatten()
}

/// The generic commands with access `access`.
fn generic(access: Access) -> Vec<&'static str> {
    ecad_engine::commands::typed_commands().into_iter().filter(|t| t.access == Some(access)).map(|t| t.id).collect()
}

#[test]
fn every_generic_edit_command_has_a_row() {
    let rows: Vec<&str> = rows().map(|(id, _)| *id).collect();
    let missing: Vec<&str> = generic(Access::Edits).into_iter().filter(|id| !rows.contains(id)).collect();
    assert!(missing.is_empty(), "generic commands without a row: {missing:?}");
    let stale: Vec<&str> = rows.iter().copied().filter(|id| !generic(Access::Edits).contains(id)).collect();
    assert!(stale.is_empty(), "rows for commands that are not generic edits: {stale:?}");
}

/// Each row's parameters are refused in the gate's words with writes off and record nothing; with
/// writes on, on a fresh fixture, they record exactly one transaction, by the agent.
fn check(rows: &[(&str, Params)]) {
    let mut r = reader();
    let read_log = r.log();
    let mut failed = Vec::new();
    for (id, params) in rows {
        let (mut c, f) = fixture();
        let Ok(p) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| params(&mut c, &f))) else {
            failed.push(format!("{id}: the row's own setup failed"));
            continue;
        };
        // The gate decides from the command and its parameters alone, so the reader's own project
        // (without the fixture's objects) shows the refusal.
        let m = r.call("execute", json!({"command": id, "params": p}));
        let text = m["content"][0]["text"].as_str().unwrap_or_default();
        if m["isError"] != json!(true) || text != policy::WRITES_OFF {
            failed.push(format!("{id} {p}: with writes off: {m}"));
        }
        let before = c.log().len();
        let v = c.call("execute", json!({"command": id, "params": p}));
        if v["isError"] == json!(true) {
            failed.push(format!("{id} {p}: refused with writes on: {v}"));
            continue;
        }
        let log = c.log();
        let ours: Vec<_> = log.get(before..).unwrap_or_default().iter().map(|t| (t.label.clone(), t.author.clone())).collect();
        if ours.len() != 1 || ours[0].1 != ecad_model::Author::Agent(crate::common::AGENT.into()) {
            failed.push(format!("{id} {p}: one transaction by the agent, got {ours:?}"));
        }
    }
    assert_eq!(r.log(), read_log, "nothing was recorded with writes off");
    assert!(failed.is_empty(), "{} of {} rows failed:\n{}", failed.len(), rows.len(), failed.join("\n"));
}

#[test]
fn wire_and_cable_commands_are_refused_with_writes_off_and_one_transaction_by_the_agent() {
    check(WIRES_AND_CABLES);
}

#[test]
fn device_commands_are_refused_with_writes_off_and_one_transaction_by_the_agent() {
    check(DEVICES);
}

#[test]
fn plc_and_strip_commands_are_refused_with_writes_off_and_one_transaction_by_the_agent() {
    check(PLC_AND_STRIPS);
}

#[test]
fn page_and_style_commands_are_refused_with_writes_off_and_one_transaction_by_the_agent() {
    check(PAGES_AND_STYLES);
}

#[test]
fn the_generic_read_commands_record_nothing_with_writes_off() {
    let (mut c, f) = fixture();
    let before = c.log();
    let mut r = reader();
    let read_log = r.log();
    for id in generic(Access::Reads) {
        assert!(policy::is_read_command(id), "{id} declares Reads, so the gate lets it through");
        for p in [json!({}), json!({"device": f.coil, "page": f.page, "cable": f.cable, "slot": f.slot})] {
            r.call("execute", json!({"command": id, "params": p}));
            c.call("execute", json!({"command": id, "params": p}));
        }
    }
    assert_eq!(r.log(), read_log, "the reader recorded nothing");
    assert_eq!(c.log(), before, "read commands record nothing with writes on either");
}
