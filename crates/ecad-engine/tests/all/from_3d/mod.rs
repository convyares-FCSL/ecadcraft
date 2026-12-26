//! Update from 3D through its commands: a panel exported, laid out in a design, sent to the exchange folder and taken.

mod checks;
mod files;
mod update;

use std::collections::BTreeMap;
use std::path::PathBuf;

use ecad_electrical::panel::drawing_file;
use ecad_electrical::panel::exchange_names::subfolder_name;
use ecad_electrical::panel::part_view::PartView;
use ecad_engine::underlay::exchange_folder::Folder;
use ecad_model::{DeviceId, EnclosureId};
use serde_json::{Value, json};

use crate::common::{H, id, place};
use crate::history::branches_and_versions::{TempDir, saved};

/// A saved project with `+CP1`: `-K1` and `-K2` of 45 × 90 × 75 on a rail; and this machine's exchange folder.
struct Panel {
    h: H,
    dir: TempDir,
    path: String,
    enclosure: EnclosureId,
    k: [DeviceId; 2],
}

impl Panel {
    fn new(tag: &str, seed: u64) -> Panel {
        let dir = TempDir::new(tag);
        let (mut h, path) = saved(&dir, seed);
        let k = [0.0, 60.0].map(|x| {
            let d: DeviceId = id(&place(&mut h, "coil", (100.0 + x, 160.0)), "device");
            for (key, value) in [("location", "+CP1"), ("size", "45x90x75"), ("mounting", "rail")] {
                h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
            }
            d
        });
        let page = h.run("newpage", json!({"location": "+CP1"})).unwrap()["page"].clone();
        h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500})).unwrap();
        for (d, x) in k.iter().zip([100, 200]) {
            h.run("placefootprint", json!({"device": d, "page": page, "at": [x, 600]})).unwrap();
        }
        let enclosure = *h.doc().enclosures().keys().next().unwrap();
        let mut p = Panel { h, dir, path, enclosure, k };
        p.link();
        p
    }

    /// Gives the project this machine's folder, as the program that opens it does.
    fn link(&mut self) {
        let folder = Folder::at(self.root());
        self.h.cfg(|p| p.storage.exchange_folder = Some(folder));
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(self.dir.path("3D link"))
    }

    fn file(&mut self, name: &str) -> PathBuf {
        let project = self.h.p(|p| p.id);
        let sub = self.root().join(subfolder_name(project, "Demo"));
        std::fs::create_dir_all(&sub).unwrap();
        sub.join(name)
    }

    /// The panel as a design made from ECAD's export has it.
    fn design(&mut self) -> Value {
        design(&self.h.run("panelexport", json!({"location": "+CP1"})).unwrap()["exchange"])
    }

    fn send(&mut self, design: &Value) {
        let file = self.file("+CP1.panel-drawing.json");
        std::fs::write(file, written(design)).unwrap();
    }

    fn info(&mut self) -> Result<Value, String> {
        self.h.run("panelfrom3dinfo", json!({"location": "+CP1"}))
    }

    fn update(&mut self) -> Result<Value, String> {
        self.h.run("panelfrom3d", json!({"location": "+CP1"}))
    }

    /// The first drawing, with nothing changed in it, taken; the design that sent it, built again from ECAD's export.
    fn linked(tag: &str, seed: u64) -> (Panel, Value) {
        let mut p = Panel::new(tag, seed);
        let first = p.design();
        p.send(&first);
        let v = p.update().unwrap();
        assert_eq!((&v["changed"], &v["questions"]), (&json!(true), &json!([])), "{v}");
        let design = p.design();
        (p, design)
    }

    fn x(&mut self, d: DeviceId) -> f64 {
        ecad_electrical::panel::footprint_of(&self.h.doc(), d).unwrap().place.at.x.0
    }

    fn steps(&mut self) -> usize {
        self.h.p(|p| p.ledger.full_log().unwrap().len())
    }

    /// The open rows of check `kind`.
    fn rows(&mut self, kind: &str) -> Vec<Value> {
        let v = self.h.run("checks", json!({})).unwrap();
        v["checks"].as_array().unwrap().iter().filter(|r| r["kind"] == json!(kind)).cloned().collect()
    }

    fn which(&mut self, kind: &str) -> Vec<String> {
        self.rows(kind).iter().map(|r| r["which"].as_str().unwrap().to_string()).collect()
    }
}

/// The JSON of the drawing file a design made from the export `x` sends, its views and fingerprint still to come.
fn design(x: &Value) -> Value {
    let part = |p: &Value| json!({"manufacturer": p["manufacturer"], "manufacturer_part_no": p["manufacturer_part_no"]});
    let devices: Vec<Value> = (x["devices"].as_array().unwrap().iter())
        .map(|e| {
            let on = &e["placement"];
            let agreed = json!({"face": on["face"], "at": on["at"], "turn": on["turn"]});
            json!({
                "id": e["id"], "enclosure": e["enclosure"], "location": e["location"], "tag": e["tag"], "exported_size": e["size"],
                "part": part(&e["part"]), "placement": on, "front": 80.0, "size": e["size"], "size_from": "measured", "drawn": "detailed",
                "view": "", "agreed": agreed
            })
        })
        .collect();
    let runs: Vec<Value> = (x["runs"].as_array().unwrap().iter())
        .map(|r| {
            let mut out = r.clone();
            out["part"] = part(&r["part"]);
            out["length_from"] = json!("measured");
            out["agreed"] = json!({"face": r["face"], "from": r["from"], "axis": r["axis"]});
            out["width"] = json!(35.0);
            out["depth"] = json!(7.5);
            out
        })
        .collect();
    let e = &x["enclosure"];
    let sheet = |size: &Value| if size.is_null() { Value::Null } else { json!({"size": size, "view": ""}) };
    json!({
        "format": "ecad.panel-drawing", "version": 4, "fingerprint": "", "made_by": null, "project": x["project"]["id"],
        "built_from": x["fingerprint"], "drawing_taken": x["drawing_taken"], "cut_outs": [], "left_out": [], "views": {},
        "devices": devices, "runs": runs,
        "enclosure": {"id": e["id"], "location": e["location"], "size": e["size"], "size_from": "measured", "plate": sheet(&e["plate"]),
            "door": sheet(&e["door"])}
    })
}

/// The bytes a design sends, with a plain view of each part of its size.
fn written(design: &Value) -> Vec<u8> {
    let mut v = design.clone();
    let mut views = BTreeMap::new();
    let mut draw = |owner: &mut Value| {
        let Some(s) = owner["size"].as_array() else { return };
        let [w, h] = [&s[0], &s[1]].map(|n| (n.as_f64().unwrap() * 100.0).round() as i64);
        let view = json!({"lines": [], "outline": [{"holes": [], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}], "size": [w, h]});
        let name = PartView::read(&view.to_string()).unwrap().name().hex();
        owner["view"] = json!(name);
        views.insert(name, view);
    };
    draw(&mut v["enclosure"]["plate"]);
    draw(&mut v["enclosure"]["door"]);
    v["devices"].as_array_mut().unwrap().iter_mut().for_each(&mut draw);
    v["views"] = json!(views);
    v["fingerprint"] = json!("0".repeat(64));
    v["fingerprint"] = json!(drawing_file::fingerprint(v.to_string().as_bytes()).unwrap().0);
    v.to_string().into_bytes()
}

/// The entry of device `d` in a design.
fn of(design: &mut Value, d: DeviceId) -> &mut Value {
    let id = json!(ecad_electrical::panel::exchange::device_text(d));
    design["devices"].as_array_mut().unwrap().iter_mut().find(|v| v["id"] == id).unwrap()
}

fn move_to(design: &mut Value, d: DeviceId, x: f64) {
    of(design, d)["placement"]["at"][0] = json!(x);
}
