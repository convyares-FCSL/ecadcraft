//! Update from 3D, played through: ECAD's export goes to a 3D design, things move on either side, and the design's drawing comes
//! back as the plan, its questions and the one step.

mod cases;
mod outlines;
mod places;
mod sides;
mod steps;
mod values;

use std::collections::BTreeMap;

use ecad_electrical::panel::drawing_file::{self, DrawingFile};
use ecad_electrical::panel::from_3d::{Answer, Answers, Plan, Question, QuestionId, Step, Thing, What, plan, step};
use ecad_electrical::panel::part_view::PartView;
use ecad_electrical::panel::{exchange, footprint_of};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{FacePt, PanelItemKind, PanelPlacement};
use ecad_model::{
    Author, DeviceId, Document, Enclosure, EnclosureId, Form, IdAllocator, Ledger, Op, PanelItem, PanelItemId, ProjectId, Representation,
};
use serde_json::{Value, json};

const PROJECT: ProjectId = ProjectId(0x01);
const ENC: EnclosureId = EnclosureId(0x20);
const RAIL: PanelItemId = PanelItemId(0x40);
const DUCT: PanelItemId = PanelItemId(0x41);
/// On the rail at 62.5, 45 × 90 × 75, `Maker 3RT2016-1BB41`.
const K01: DeviceId = DeviceId(0x51);
/// In the door at 300, 500, with no size: a stand-in in 3D.
const S01: DeviceId = DeviceId(0x52);
/// As -K01, on the rail at 107.5.
const K02: DeviceId = DeviceId(0x55);
/// As -K01, on the rail at 152.5.
const K03: DeviceId = DeviceId(0x56);

/// The golden enclosure of the exchange file with two more contactors on its rail.
fn project() -> Document {
    let mut doc = super::exchange::project();
    doc.edit_parts(|p| {
        let rep = p.representations.values().find(|r| r.subject == ecad_model::Subject::Device(K01)).unwrap().clone();
        for (n, (id, tag)) in [(K02, "-K02"), (K03, "-K03")].into_iter().enumerate() {
            let device = p.devices[&K01].clone().with_tag(Some(tag), ecad_model::naming::tag::TagState::Fixed);
            p.devices.insert(id, device);
            let place = PanelPlacement { at: FacePt::new(107.5 + 45.0 * n as f64, 600.0), rail: Some(RAIL), ..Default::default() };
            let rep = Representation { form: Form::Footprint(place), subject: ecad_model::Subject::Device(id), ..rep.clone() };
            p.representations.insert(ecad_model::RepresentationId(0x65 + n as u128), rep);
        }
    });
    doc
}

/// A project in work: every step is committed, with its invariants checked.
struct Ecad(Ledger);

impl Ecad {
    fn new(doc: Document) -> Self {
        Ecad(Ledger::from_checkpoint(doc, 0, Vec::new(), 7).unwrap())
    }

    fn doc(&self) -> &Document {
        self.0.document()
    }

    fn commit(&mut self, ops: Vec<Op>) {
        self.0.commit(Author::User, "edit", ops).unwrap();
    }

    /// Moves a device by hand: its rail is kept.
    fn hand_move(&mut self, d: DeviceId, x: f64) {
        let f = footprint_of(self.doc(), d).unwrap();
        let before = self.doc().representations()[&f.rep].clone();
        let place = PanelPlacement { at: FacePt::new(x, f.place.at.y.0), ..f.place };
        self.commit(vec![Op::ModifyRepresentation { id: f.rep, after: Representation { form: Form::Footprint(place), ..before.clone() }, before }]);
    }

    fn take_off(&mut self, d: DeviceId) {
        let id = footprint_of(self.doc(), d).unwrap().rep;
        let rep = self.doc().representations()[&id].clone();
        self.commit(vec![Op::UnlinkRepresentation { id, rep }]);
    }

    fn device(&mut self, id: DeviceId, edit: impl FnOnce(&mut ecad_model::Device)) {
        let before = self.doc().devices()[&id].clone();
        let mut after = before.clone();
        edit(&mut after);
        self.commit(vec![Op::ModifyDevice { id, before, after }]);
    }

    fn item(&mut self, id: PanelItemId, edit: impl FnOnce(&mut PanelItem)) {
        let before = self.doc().panel_items()[&id].clone();
        let mut after = before.clone();
        edit(&mut after);
        self.commit(vec![Op::ModifyPanelItem { id, before, after }]);
    }

    fn plan(&self, f: &DrawingFile) -> Plan {
        plan(self.doc(), PROJECT, ENC, f).unwrap()
    }

    fn step(&self, f: &DrawingFile, answers: &Answers) -> Step {
        step(self.doc(), &mut IdAllocator::seeded(9), PROJECT, ENC, f, answers, None).unwrap()
    }

    /// Takes the drawing, its questions answered by `answers` or their presets; the step it was.
    fn update(&mut self, f: &DrawingFile, answers: &[(Thing, What, Answer)]) -> Step {
        let s = self.step(f, &answers.iter().map(|(of, what, a)| (QuestionId { of: *of, what: *what }, *a)).collect());
        if !s.ops.is_empty() {
            self.0.commit(Author::User, &s.label, s.ops.clone()).unwrap();
        }
        s
    }

    fn at(&self, d: DeviceId) -> Option<[f64; 2]> {
        self.place(d).map(|p| [p.at.x.0, p.at.y.0])
    }

    fn place(&self, d: DeviceId) -> Option<PanelPlacement> {
        footprint_of(self.doc(), d).map(|f| f.place)
    }

    fn enclosure(&self) -> &Enclosure {
        &self.doc().enclosures()[&ENC]
    }
}

/// A 3D design of the panel, as the JSON of the file it writes.
struct Design(Value);

/// The view of a plain part `size` big, and its name.
fn view(size: [f64; 2]) -> (String, Value) {
    let [w, h] = size.map(|v| (v * 100.0).round() as i64);
    let v = json!({"lines": [], "outline": [{"holes": [], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}], "size": [w, h]});
    (PartView::read(&v.to_string()).unwrap().name().hex(), v)
}

impl Design {
    /// A new design made from ECAD's export: everything stands where the export has it.
    fn import(doc: &Document) -> Design {
        let mut d = Design(json!({
            "format": "ecad.panel-drawing", "version": 5, "fingerprint": "0".repeat(64), "made_by": null, "cut_outs": [], "devices": [],
            "runs": [], "fitted_plates": [], "left_out": [], "views": {}
        }));
        let x = serde_json::to_value(exchange::export(doc, PROJECT, ENC).unwrap()).unwrap();
        d.0["project"] = x["project"]["id"].clone();
        let sheet = |size: &Value| json!({"size": size, "view": ""});
        let e = &x["enclosure"];
        let door = if e["door"].is_null() { Value::Null } else { sheet(&e["door"]) };
        d.0["enclosure"] = json!({"id": e["id"], "location": e["location"], "size": e["size"], "size_from": "measured", "plate": sheet(&e["plate"]), "door": door, "room": e["room"]});
        for r in x["runs"].as_array().unwrap() {
            d.0["runs"].as_array_mut().unwrap().push(run_of(r));
        }
        for p in x["fitted_plates"].as_array().unwrap() {
            let mut out = p.clone();
            out["part"] = part_of(p);
            out["agreed"] = json!({"face": p["face"], "at": p["at"]});
            d.0["fitted_plates"].as_array_mut().unwrap().push(out);
        }
        d.import_again(doc);
        for r in list(&mut d.0["runs"]) {
            r["agreed"] = json!({"face": r["face"], "from": r["from"], "axis": r["axis"]});
        }
        d
    }

    /// The same design after importing ECAD's export again: nothing laid out in it moves, and a device it did not hold is put where the
    /// export has it.
    fn import_again(&mut self, doc: &Document) {
        let x = serde_json::to_value(exchange::export(doc, PROJECT, ENC).unwrap()).unwrap();
        self.0["built_from"] = x["fingerprint"].clone();
        self.0["drawing_taken"] = x["drawing_taken"].clone();
        for r in list(&mut self.0["runs"]) {
            let there = x["runs"].as_array().unwrap().iter().find(|e| e["id"] == r["id"]);
            let place = |v: &Value| json!({"face": v["face"], "from": v["from"], "axis": v["axis"]});
            r["agreed"] = there.map(place).filter(|p| *p == place(r)).unwrap_or(Value::Null);
        }
        for p in list(&mut self.0["fitted_plates"]) {
            let there = x["fitted_plates"].as_array().unwrap().iter().find(|e| e["id"] == p["id"]);
            let place = |v: &Value| json!({"face": v["face"], "at": v["at"]});
            p["agreed"] = there.map(place).filter(|e| *e == place(p)).unwrap_or(Value::Null);
        }
        for e in x["devices"].as_array().unwrap() {
            let exported = &e["placement"];
            let place = json!({"face": exported["face"], "at": exported["at"], "turn": exported["turn"]});
            if let Some(d) = list(&mut self.0["devices"]).find(|d| d["id"] == e["id"]) {
                d["exported_size"] = e["size"].clone();
                let stands = json!({"face": d["placement"]["face"], "at": d["placement"]["at"], "turn": d["placement"]["turn"]});
                d["agreed"] = if !exported.is_null() && stands == place { place } else { Value::Null };
                continue;
            }
            let mut d = json!({
                "id": e["id"], "enclosure": e["enclosure"], "location": e["location"], "tag": e["tag"], "exported_size": e["size"],
                "part": {"manufacturer": e["part"]["manufacturer"], "manufacturer_part_no": e["part"]["manufacturer_part_no"]},
                "placement": null, "front": null, "from_left": null, "size": null, "size_from": null, "drawn": null, "view": null, "agreed": null
            });
            if !exported.is_null() {
                d["placement"] = without_plate(exported);
                if !e["size"].is_null() {
                    shape(&mut d, e["size"].clone());
                }
                if let (Some(depth), Some(behind)) = (e["size"][2].as_f64(), e["behind"].as_f64()) {
                    d["front"] = json!(depth - behind);
                }
                d["agreed"] = place;
            }
            self.0["devices"].as_array_mut().unwrap().push(d);
        }
    }

    fn device(&mut self, d: DeviceId) -> &mut Value {
        let id = exchange::device_text(d);
        list(&mut self.0["devices"]).find(|v| v["id"] == json!(id)).unwrap()
    }

    fn run(&mut self, i: PanelItemId) -> &mut Value {
        let id = exchange::item_text(i);
        list(&mut self.0["runs"]).find(|v| v["id"] == json!(id)).unwrap()
    }

    fn move_to(&mut self, d: DeviceId, x: f64, y: f64) {
        self.device(d)["placement"]["at"] = json!([x, y]);
    }

    /// Gives a device a model of this size.
    fn resize(&mut self, d: DeviceId, size: [f64; 3]) {
        shape(self.device(d), json!(size));
    }

    /// Gives a device a model of this size, of which `front` is before its face.
    fn resize_through(&mut self, d: DeviceId, size: [f64; 3], front: f64) {
        self.resize(d, size);
        self.device(d)["front"] = json!(front);
    }

    fn plate(&mut self, i: PanelItemId) -> &mut Value {
        let id = exchange::item_text(i);
        list(&mut self.0["fitted_plates"]).find(|v| v["id"] == json!(id)).unwrap()
    }

    /// Takes a device out of the design.
    fn remove(&mut self, d: DeviceId) {
        for key in ["placement", "front", "from_left", "size", "size_from", "drawn", "view", "agreed"] {
            self.device(d)[key] = Value::Null;
        }
    }

    /// Whether 3D can make the outline of a device from the left.
    fn outlined(&mut self, d: DeviceId, can: bool) {
        self.device(d)["from_left"] = if can { Value::Null } else { json!(false) };
    }

    fn remove_run(&mut self, i: PanelItemId) {
        let id = json!(exchange::item_text(i));
        self.0["runs"].as_array_mut().unwrap().retain(|r| r["id"] != id);
        for d in list(&mut self.0["devices"]).filter(|d| d["placement"]["rail"] == id) {
            d["placement"]["rail"] = Value::Null;
        }
    }

    /// A rail drawn in the design.
    fn add_rail(&mut self, id: u128, from: [f64; 2], length: f64) {
        let e = self.0["enclosure"]["id"].clone();
        self.0["runs"].as_array_mut().unwrap().push(json!({
            "id": exchange::item_text(PanelItemId(id)), "enclosure": e, "kind": "rail", "profile": "ts35x7.5", "face": "plate", "from": from,
            "axis": "horizontal", "length": length, "length_from": "measured", "width": 35.0, "depth": 7.5,
            "part": {"manufacturer": null, "manufacturer_part_no": null}, "agreed": null
        }));
    }

    fn leave_out(&mut self, name: &str, why: &str, d: Option<DeviceId>) {
        self.0["left_out"].as_array_mut().unwrap().push(json!({"name": name, "why": why, "device": d.map(exchange::device_text)}));
    }

    /// The drawing it sends now, with a plain view of each part of its size.
    fn send(&self) -> DrawingFile {
        let mut v = self.0.clone();
        let mut views = BTreeMap::new();
        let mut draw = |owner: &mut Value, extra: &Value| {
            if let Some(s) = owner["size"].as_array().cloned() {
                let (_, mut picture) = view([s[0].as_f64().unwrap(), s[1].as_f64().unwrap()]);
                if let Some(lines) = extra.as_array() {
                    picture["lines"] = json!(lines);
                }
                let name = PartView::read(&picture.to_string()).unwrap().name().hex();
                owner["view"] = json!(name);
                views.insert(name, picture);
                // The door and the plate have no outline from the side, nor has what is on a wall.
                let on = owner["placement"]["face"].as_str().unwrap_or_default();
                if owner["from_left"] == json!(false) {
                    owner["from_left"] = Value::Null;
                } else if on == "plate" || on.starts_with("door-") {
                    let high = if matches!(owner["placement"]["turn"].as_i64(), Some(90 | 270)) { &s[0] } else { &s[1] };
                    let (name, outline) = view([s[2].as_f64().unwrap(), high.as_f64().unwrap()]);
                    owner["from_left"] = json!(name);
                    views.insert(name, outline);
                }
            }
        };
        draw(&mut v["enclosure"]["plate"], &Value::Null);
        if !v["enclosure"]["door"].is_null() {
            draw(&mut v["enclosure"]["door"], &Value::Null);
        }
        for d in list(&mut v["devices"]) {
            let extra = d.as_object_mut().unwrap().remove("lines").unwrap_or(Value::Null);
            draw(d, &extra);
        }
        v["views"] = json!(views);
        v["fingerprint"] = json!(drawing_file::fingerprint(v.to_string().as_bytes()).unwrap().0);
        drawing_file::read(v.to_string().as_bytes()).unwrap_or_else(|e| panic!("{e}"))
    }
}

fn list(v: &mut Value) -> impl Iterator<Item = &mut Value> {
    v.as_array_mut().unwrap().iter_mut()
}

/// Gives a device of the file a model of size `size`.
fn shape(d: &mut Value, size: Value) {
    d["size"] = size;
    d["front"] = json!(80.0);
    d["size_from"] = json!("measured");
    d["drawn"] = json!("detailed");
    d["view"] = json!("");
}

/// The part of an entry of the export, as the drawing file writes one.
fn part_of(v: &Value) -> Value {
    json!({"manufacturer": v["part"]["manufacturer"], "manufacturer_part_no": v["part"]["manufacturer_part_no"]})
}

/// `v` of the export without the fitted plate it is on, which the drawing file does not say.
fn without_plate(v: &Value) -> Value {
    let mut out = v.clone();
    out.as_object_mut().unwrap().remove("plate");
    out
}

/// A run of the export as the drawing file writes one.
fn run_of(r: &Value) -> Value {
    let mut out = without_plate(r);
    out["part"] = part_of(r);
    out["length_from"] = json!("measured");
    out["agreed"] = Value::Null;
    if r["kind"] == "rail" {
        out["width"] = json!(35.0);
        out["depth"] = json!(7.5);
    }
    out
}

fn asked(p: &Plan) -> Vec<&Question> {
    p.questions.iter().collect()
}

fn said(q: &[&Question]) -> Vec<String> {
    q.iter().map(|q| q.said.english()).collect()
}

/// A panel laid out in ECAD, its design, and the first drawing taken with nothing changed.
fn linked() -> (Ecad, Design) {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    ecad.update(&design.send(), &[]);
    design.import_again(ecad.doc());
    (ecad, design)
}
