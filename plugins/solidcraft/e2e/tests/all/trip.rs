//! **There and back**, for real: one panel goes from ECAD to SolidCraft and back as often as an engineer sends it, and both programs
//! are closed and opened again between. Checked by relations:
//! - what comes back is where it stands in 3D, and the parts list changes only where an answer said so;
//! - a part moved on one side only moves the other, or stays, without a question; one moved on both is asked about;
//! - a step holds what changed and nothing else, and the project file grows by that;
//! - what ECAD adds and retags comes into the same design as data, and nothing in 3D is moved, made or renamed;
//! - undone, the same drawing is taken again; detached, the panel stays as it is.
//!
//! They skip, saying why, when a program is not there, and write only in the one folder.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ecad_solidcraft_e2e::{Mcp, SolidCraft, build_package, e2e_dir};
use serde_json::{Value, json};

use crate::common::{RAILS, TRUNKING, assign_runs, draw, draw_cabinet, exec, import_and_assign, place_device, plate_name, programs};
use crate::export::{component, corners, ok, steps};

/// The folder both programs work in, with ECAD's project in it and SolidCraft's design.
pub(crate) struct Trip {
    pub(crate) dir: PathBuf,
    solidcraft: PathBuf,
    ecad: PathBuf,
    zip: PathBuf,
}

impl Trip {
    /// An empty folder `name`, or `None` when a program is not there.
    pub(crate) fn new(name: &str) -> Option<Trip> {
        let (solidcraft, ecad) = programs()?;
        let dir = e2e_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip = ok(build_package(&dir.join("package")));
        Some(Trip { dir, solidcraft, ecad, zip })
    }

    fn project(&self) -> PathBuf {
        self.dir.join("panel.ecadproj")
    }

    fn design(&self) -> PathBuf {
        self.dir.join("panel.sc")
    }

    /// ECAD with the project open, made when it is not there.
    pub(crate) fn ecad(&self) -> Mcp {
        let (project, root) = (self.project(), self.dir.to_str().unwrap());
        let mut args = vec!["--automation-read-root", root, "--automation-write-root", root, "--write"];
        if !project.exists() {
            args.push("--create");
        }
        args.push(project.to_str().unwrap());
        ok(Mcp::start("ecad-mcp", &self.ecad, &args, &self.dir.join("ecad-mcp.log")))
    }

    /// SolidCraft with the saved design open, or with a new one.
    pub(crate) fn solidcraft(&self) -> SolidCraft {
        let design = self.design();
        ok(if design.exists() {
            SolidCraft::open(&self.solidcraft, &self.dir, &self.zip, &["file"], &design)
        } else {
            SolidCraft::start(&self.solidcraft, &self.dir, &self.zip, &["file"])
        })
    }

    fn save(&self, sc: &mut SolidCraft) {
        ok(sc.command("file.save", json!({"path": self.design()})));
    }

    /// **Export for 3D**: the export in the project's folder, named from the approved folder. Gives also what was exported.
    pub(crate) fn export(&self, ecad: &mut Mcp) -> (String, Value) {
        let of = exec(ecad, "panelexport", json!({"location": "+CP1"}));
        let project = of["exchange"]["project"]["id"].as_str().unwrap();
        let sub = format!("Trip {}", &project[4..16]);
        std::fs::create_dir_all(self.dir.join(&sub)).unwrap();
        let file = format!("{sub}/+CP1.panel.json");
        std::fs::write(self.dir.join(&file), format!("{}\n", of["exchange"])).unwrap();
        (file, of["exchange"].clone())
    }

    /// How long the project file is once what was done is saved.
    fn bytes(&self, ecad: &mut Mcp) -> u64 {
        ok(ecad.tool("save", json!({})));
        std::fs::metadata(self.project()).unwrap().len()
    }
}

/// **Update from 3D**, every question answered by `answer` from what it says; the questions, and the reply.
pub(crate) fn update(ecad: &mut Mcp, answer: impl Fn(&Value) -> &'static str) -> (Vec<Value>, Value) {
    let asked = exec(ecad, "panelfrom3d", json!({"location": "+CP1"}));
    let questions = asked["questions"].as_array().unwrap().clone();
    if questions.is_empty() {
        return (questions, asked);
    }
    assert_eq!(asked["changed"], json!(false), "{asked}");
    let answers: Vec<Value> = questions.iter().map(|q| json!({"question": q["question"], "answer": answer(q)})).collect();
    let done = exec(ecad, "panelfrom3d", json!({"location": "+CP1", "drawing": asked["drawing"], "answers": answers}));
    (questions, done)
}

/// Move the part `name` in 3D.
pub(crate) fn shift(sc: &mut SolidCraft, name: &str, by: [f64; 3]) {
    let occurrence = component(sc, name)["occurrences"][0]["id"].clone();
    ok(sc.command("occurrence.move", json!({"occurrence": occurrence, "translate": by})));
}

/// Where the export has each device, by its id.
fn places(exchange: &Value) -> BTreeMap<String, Value> {
    let of = |d: &Value| (d["id"].as_str().unwrap().trim_start_matches("cmp-").to_string(), d["placement"]["at"].clone());
    exchange["devices"].as_array().unwrap().iter().map(of).collect()
}

/// The parts list: each line's tags, part number and count.
fn parts(ecad: &mut Mcp) -> Vec<[String; 3]> {
    let bom = exec(ecad, "bom", json!({}));
    bom["rows"].as_array().unwrap().iter().map(|r| ["tags", "manufacturer_part_no", "order"].map(|k| r[k].as_str().unwrap().to_string())).collect()
}

/// The number of records the step of a reply changed.
fn ops(reply: &Value) -> i64 {
    assert_eq!(reply["ecadTransactions"].as_array().unwrap().len(), 1, "one step: {reply}");
    reply["ecadTransactions"][0]["ops"].as_i64().unwrap()
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect()
}

/// Make the component `new` the part of `tag`, as an agent does: go to the device, select the component, assign.
fn assign(sc: &mut SolidCraft, tag: &str, new: &Value) {
    ok(sc.plugin("goto", json!({"device": tag})));
    let listed = ok(sc.command("component.list", json!({})));
    let at = listed["components"].as_array().unwrap().iter().find(|c| c["id"] == *new).unwrap_or_else(|| panic!("no {new}"));
    ok(sc.command("select.set", json!({"items": [{"type": "occurrence", "path": [at["occurrences"][0]["id"]]}]})));
    ok(sc.plugin("assign", json!({})));
}

/// Put another model in the place of the part of `tag`, 10 mm higher and with a round recess, give it the part number `number` and assign
/// it.
fn swap(sc: &mut SolidCraft, tag: &str, number: &str) {
    let [lo, hi] = corners(sc, tag);
    let old = component(sc, tag)["id"].clone();
    let new = draw(sc, &json!(0), number, [[lo[0], lo[1], lo[2] - 5.0], [hi[0], hi[1], hi[2] + 5.0]]);
    ok(sc.command("component.activate", json!({"component": new})));
    let middle = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
    let recess = json!({"operation": "cut", "targets": [number], "diameter": (hi[0] - lo[0]) / 2.0, "height": 5, "base": middle, "axis": "Y"});
    ok(sc.command("solid.cylinder", recess));
    ok(sc.command("component.metadata.set", json!({"component": new, "part_number": number})));
    ok(sc.command("component.activate", json!({"component": 0})));
    assign(sc, tag, &new);
    ok(sc.command("component.delete", json!({"component": old})));
}

/// Every body in 3D by its component's device, or its own name, with the box round it.
fn boxes(sc: &mut SolidCraft) -> BTreeMap<String, Value> {
    let measured = ok(sc.command("inspect.measure", json!({})));
    measured["bodies"].as_array().unwrap().iter().map(|b| (b["name"].as_str().unwrap().to_string(), b["bbox"].clone())).collect()
}

/// Two contactors and a breaker on a rail, a device with no size on the plate and one on the door, a trunking run and a cut-out in the
/// door. The devices, and the page of the panel.
fn small_panel(ecad: &mut Mcp) -> ([String; 5], Value) {
    let [k1, k2] = [100.0, 130.0].map(|x| place_device(ecad, [x, 100.0], Some("45x90x75"), "rail"));
    let k3 = place_device(ecad, [160.0, 100.0], Some("18x90x70"), "rail");
    let k4 = place_device(ecad, [190.0, 100.0], None, "plate");
    let k5 = place_device(ecad, [220.0, 100.0], Some("40x40x50"), "door");
    for k in [&k1, &k2] {
        for (key, value) in [("manufacturer", "Maker"), ("manufacturer_part_no", "CON-45-A")] {
            exec(ecad, "setprop", json!({"device": k, "key": key, "value": value}));
        }
    }
    let page = exec(ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    exec(ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    exec(ecad, "trunking", json!({"location": "+CP1", "from": [40, 700], "length": 450, "size": "40x60"}));
    for (k, at) in [(&k1, [80, 600]), (&k2, [180, 600]), (&k3, [240, 600]), (&k4, [300, 300])] {
        exec(ecad, "placefootprint", json!({"device": k, "page": page, "at": at}));
    }
    exec(ecad, "placefootprint", json!({"device": k5, "page": page, "face": "door-outside", "at": [120, 500]}));
    exec(ecad, "cutout", json!({"location": "+CP1", "face": "door-outside", "at": [300, 300], "size": "92x45"}));
    ([k1, k2, k3, k4, k5], page)
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_panel_goes_there_and_back() {
    let Some(trip) = Trip::new("trip") else { return };
    let mut ecad = trip.ecad();
    let ([k1, k2, k3, k4, _], page) = small_panel(&mut ecad);
    let (file, first) = trip.export(&mut ecad);

    // The cabinet is there before the import. -K01 gets another model, -K03 is a part drawn by hand, and an earth bar is no device.
    let mut sc = trip.solidcraft();
    draw_cabinet(&mut sc, &first);
    let (drawn, undo) = (boxes(&mut sc), steps(&mut sc));
    ok(sc.plugin("import", json!({"file": file})));
    assert_eq!((boxes(&mut sc), steps(&mut sc)), (drawn.clone(), undo + 1), "nothing in 3D is changed, and one step undoes it");
    let named = ok(sc.plugin("auto-assign", json!({})));
    assert_eq!((named["assigned"].as_array().unwrap().len(), &named["no_component"], &named["several"]), (8, &json!([]), &json!([])));
    assert_eq!((boxes(&mut sc), steps(&mut sc)), (drawn, undo + 2));
    for (row, name) in [("rails", RAILS), ("trunking", TRUNKING)] {
        assign_runs(&mut sc, row, &[name]);
    }
    swap(&mut sc, "-K01", "CON-45-B");
    let [lo, _] = corners(&mut sc, "-K03");
    let gone = component(&mut sc, "-K03")["id"].clone();
    ok(sc.command("component.delete", json!({"component": gone})));
    let breaker = draw(&mut sc, &json!(0), "Breaker", [lo, [lo[0] + 18.0, lo[1] + 70.0, lo[2] + 90.0]]);
    assign(&mut sc, "-K03", &breaker);
    draw(&mut sc, &json!(0), "Earth bar", [[40.0, -20.0, 60.0], [240.0, 0.0, 75.0]]);
    ok(sc.plugin("export", json!({})));

    let line = |tags: &str, number: &str, count: &str| [tags, number, count].map(str::to_string);
    assert_eq!(parts(&mut ecad), [line("-K01, -K02", "CON-45-A", "2")]);
    let (asked, done) = update(&mut ecad, |q| if q["said"].as_str().unwrap().starts_with("-K01: 45") { "ecad" } else { "in3d" });
    let said: Vec<&str> = asked.iter().map(|q| q["said"].as_str().unwrap()).collect();
    // Nobody typed the room in front of the plate, so what 3D measured is asked about once. The rail and the trunking are 3D's own, so they take
    // the place of ECAD's once.
    assert_eq!(
        said,
        [
            "plate to door: not typed → 246 mm",
            "rail 1: 3D has one of its own at the same place, 450 mm; it takes this one's place",
            "trunking 1: 3D has one of its own at the same place, 450 mm; it takes this one's place",
            "-K01: 45 × 90 → 45 × 100",
            "-K01: part CON-45-A → CON-45-B",
            "-K04: no size → 50 × 50 × 50"
        ]
    );
    assert_eq!(names(&done["left_out"]), ["-K05", "Earth bar"]);
    assert_eq!(parts(&mut ecad), [line("-K01", "CON-45-B", "1"), line("-K02", "CON-45-A", "1")]);
    let after = trip.export(&mut ecad).1;
    assert_eq!(places(&after), places(&first), "all stand where they did");
    assert_eq!(after["devices"][0]["size"], first["devices"][0]["size"], "the size was answered with ECAD's");
    trip.save(&mut sc);
    ok(ecad.tool("save", json!({})));
    drop((sc, ecad));

    // Both opened again: the same drawing, and nothing to do.
    let (mut sc, mut ecad) = (trip.solidcraft(), trip.ecad());
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!((&sent["views_drawn_now"], &sent["fingerprint"]), (&json!(0), &done["drawing"]));
    let info = exec(&mut ecad, "panelfrom3dinfo", json!({"location": "+CP1"}));
    assert_eq!((&info["changes"], &info["questions"], &info["stays"]), (&json!([]), &json!([]), &json!([])), "{info}");

    // Moved in 3D only: ECAD follows, in one step of the device and the enclosure.
    shift(&mut sc, "-K02", [30.0, 0.0, 0.0]);
    ok(sc.plugin("export", json!({})));
    let (asked, done) = update(&mut ecad, |_| "ecad");
    assert_eq!((asked.len(), ops(&done)), (0, 2));
    let mut wanted = places(&after);
    wanted.insert(k2.clone(), json!([210.0, 600.0]));
    assert_eq!(places(&trip.export(&mut ecad).1), wanted);

    // Moved in ECAD only: it stays, while another that moved in 3D follows.
    exec(&mut ecad, "panelmove", json!({"device": k3, "by": [20, 0]}));
    shift(&mut sc, "-K04", [0.0, 0.0, 50.0]);
    ok(sc.plugin("export", json!({})));
    let (asked, done) = update(&mut ecad, |_| "in3d");
    assert_eq!((asked.len(), ops(&done)), (0, 2));
    wanted.insert(k3.clone(), json!([260.0, 600.0]));
    wanted.insert(k4.clone(), json!([300.0, 350.0]));
    assert_eq!(places(&trip.export(&mut ecad).1), wanted);

    // Moved in both: asked, and answered with 3D's.
    exec(&mut ecad, "panelmove", json!({"device": k2, "by": [0, 100]}));
    shift(&mut sc, "-K02", [30.0, 0.0, 0.0]);
    ok(sc.plugin("export", json!({})));
    let (asked, done) = update(&mut ecad, |_| "in3d");
    assert_eq!((asked.len(), &asked[0]["question"]["of"]["device"], &asked[0]["preset"]), (1, &json!(k2), &json!("ecad")));
    assert_eq!(ops(&done), 2);
    wanted.insert(k2.clone(), json!([240.0, 600.0]));
    assert_eq!(places(&trip.export(&mut ecad).1), wanted);
    trip.save(&mut sc);
    ok(ecad.tool("save", json!({})));
    drop((sc, ecad));

    // ECAD goes on: two more devices, one of them not placed, -K01 with the tag -K02 had, a size for -K04, a longer rail, one more
    // trunking run and one more cut-out.
    let (mut sc, mut ecad) = (trip.solidcraft(), trip.ecad());
    let k6 = place_device(&mut ecad, [250.0, 100.0], Some("36x90x70"), "rail");
    place_device(&mut ecad, [280.0, 100.0], Some("20x20x20"), "plate");
    exec(&mut ecad, "placefootprint", json!({"device": k6, "page": page, "at": [400, 600]}));
    exec(&mut ecad, "setprop", json!({"device": k4, "key": "size", "value": "60x70x50"}));
    for (k, tag) in [(&k2, "-K12"), (&k1, "-K02")] {
        exec(&mut ecad, "setprop", json!({"device": k, "key": "tag", "value": tag}));
    }
    exec(&mut ecad, "cutout", json!({"location": "+CP1", "face": "door-outside", "at": [200, 200], "size": "22.5"}));
    let exported = trip.export(&mut ecad).1;
    let rail = exported["runs"].as_array().unwrap().iter().find(|r| r["kind"] == "rail").unwrap()["id"].clone();
    exec(&mut ecad, "rail", json!({"item": rail.as_str().unwrap().trim_start_matches("pni-"), "length": 470}));
    exec(&mut ecad, "trunking", json!({"location": "+CP1", "from": [40, 450], "length": 450, "size": "40x60"}));
    let (file, _) = trip.export(&mut ecad);
    let (stood, undo) = (boxes(&mut sc), steps(&mut sc));
    let pulled = ok(sc.plugin("import", json!({"file": file})));
    assert_eq!(steps(&mut sc), undo + 1, "one step to undo");
    assert_eq!((&pulled["new"], &pulled["retagged"]), (&json!(["-K06", "-K07"]), &json!(["-K01 is -K02", "-K02 is -K12"])), "{pulled}");
    assert_eq!(boxes(&mut sc), stood, "nothing in 3D is moved, made or renamed");
    let again = ok(sc.plugin("import", json!({"file": file})));
    assert!(again["message"].as_str().unwrap().contains("up to date"), "{again}");
    assert_eq!(steps(&mut sc), undo + 1);

    // A box for each of the new ones: -K06 at its place in ECAD, -K07 beside the cabinet, as it has none.
    let [k6_box, k7_box] = ["-K06", "-K07"].map(|k| {
        ok(sc.plugin("goto", json!({"device": k})));
        let undo = steps(&mut sc);
        let made = ok(sc.plugin("make-box", json!({})));
        assert_eq!(steps(&mut sc), undo + 1, "one step to undo");
        made
    });
    assert_eq!((&k6_box["at_ecad_place"], &k7_box["at_ecad_place"]), (&json!(true), &json!(false)));
    let [lo, hi] = corners(&mut sc, "-K06");
    assert_eq!([0, 2].map(|k| (lo[k] + hi[k]) / 2.0), [400.0, 600.0]);
    assert_eq!([0, 1, 2].map(|k| hi[k] - lo[k]), [36.0, 70.0, 90.0]);

    // And back: -K07 comes in where it stands, off the plate, which the export says. What ECAD changed stays as it is there, and nothing is asked.
    let sent = ok(sc.plugin("export", json!({})));
    assert!(sent["message"].as_str().unwrap().contains("stands well off that: -K07"), "{sent}");
    let info = exec(&mut ecad, "panelfrom3dinfo", json!({"location": "+CP1"}));
    let changes: Vec<&str> = info["changes"].as_array().unwrap().iter().map(|c| c["said"].as_str().unwrap()).collect();
    assert!(changes.len() == 1 && changes[0].starts_with("-K07: added, the plate") && info["questions"] == json!([]), "{info}");
    let stays: Vec<&str> = info["stays"].as_array().unwrap().iter().map(|s| s["said"].as_str().unwrap()).collect();
    assert_eq!(
        (stays, names(&info["left_out"])),
        (vec!["-K03 stays at rail 1, x 260, y 600 mm; in 3D rail 1, x 240, y 600 mm"], vec!["-K05", "Earth bar"])
    );
    let before = places(&trip.export(&mut ecad).1);
    update(&mut ecad, |_| "in3d");
    let after = places(&trip.export(&mut ecad).1);
    let moved: Vec<&String> = after.keys().filter(|k| after[*k] != before[*k]).collect();
    assert!(moved.len() == 1 && before[moved[0]].is_null(), "only -K07 has another place: {before:?} and {after:?}");
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn updates_are_undone_and_repeated_and_the_project_grows_by_what_changed() {
    let Some(trip) = Trip::new("updates") else { return };
    let mut ecad = trip.ecad();
    let ([_, _, _, k4, _], _) = small_panel(&mut ecad);
    let (file, first) = trip.export(&mut ecad);
    let mut sc = trip.solidcraft();
    draw_cabinet(&mut sc, &first);
    import_and_assign(&mut sc, &file);
    for (tag, number) in [("-K01", "CON-45-B"), ("-K02", "CON-45-C")] {
        swap(&mut sc, tag, number);
    }
    ok(sc.plugin("export", json!({})));
    let (questions, done) = update(&mut ecad, |_| "in3d");

    // Undone, the panel is as before, and the same drawing is taken again.
    let taken = trip.export(&mut ecad).1;
    assert_ne!(taken, first);
    exec(&mut ecad, "undo", json!({}));
    assert_eq!(trip.export(&mut ecad).1, first);
    let (asked, again) = update(&mut ecad, |_| "in3d");
    assert_eq!((asked, ops(&again)), (questions, ops(&done)));
    assert_eq!(trip.export(&mut ecad).1, taken);

    // A dozen updates, each of one device moved, and one in which nothing changed.
    let mut bytes = vec![trip.bytes(&mut ecad)];
    for n in 0..12 {
        shift(&mut sc, "-K04", [0.0, 0.0, if n % 2 == 0 { 25.0 } else { -25.0 }]);
        ok(sc.plugin("export", json!({})));
        let (asked, done) = update(&mut ecad, |_| "ecad");
        assert_eq!((asked.len(), ops(&done)), (0, 2));
        bytes.push(trip.bytes(&mut ecad));
    }
    let sent = std::fs::metadata(trip.dir.join(file.replace(".panel.json", ".panel-drawing.json"))).unwrap().len();
    println!("project file, bytes: {bytes:?}; the drawing sent: {sent}");
    // A save writes beside what is there, so the file is long and short by turns: its low points say what is kept.
    let kept = bytes[bytes.len() - 4..].iter().min().unwrap().saturating_sub(bytes[0]);
    assert!(kept <= 16 * 1024 && kept < sent * 12, "a dozen moves kept {kept} bytes more");
    assert_eq!(update(&mut ecad, |_| "ecad").1["changed"], json!(false));

    // Detached: updates are refused and the panel stays.
    let before = trip.export(&mut ecad).1;
    exec(&mut ecad, "paneldetach", json!({"location": "+CP1"}));
    shift(&mut sc, "-K04", [40.0, 0.0, 0.0]);
    ok(sc.plugin("export", json!({})));
    let refused = ecad.tool("execute", json!({"command": "panelfrom3d", "params": {"location": "+CP1"}})).unwrap_err();
    assert!(refused.contains("detached from 3D"), "{refused}");
    assert_eq!(trip.export(&mut ecad).1, before);
    exec(&mut ecad, "panelfollow", json!({"location": "+CP1"}));
    let (asked, done) = update(&mut ecad, |_| "ecad");
    assert_eq!((asked.len(), ops(&done)), (0, 2));
    let mut wanted = places(&before);
    wanted.insert(k4, json!([340.0, 300.0]));
    assert_eq!(places(&trip.export(&mut ecad).1), wanted);
}

/// What the export says of each thing on its faces, by its id: the devices, the rails and trunking, the fitted plates and the cut-outs. A rail or
/// piece of trunking has 3D's own id once it has been there, so it goes by its kind and its face.
fn on_faces(exchange: &Value) -> BTreeMap<String, Value> {
    let mut all = BTreeMap::new();
    for d in exchange["devices"].as_array().unwrap() {
        let p = &d["placement"];
        let of = json!({"face": p["face"], "at": p["at"], "turn": p["turn"], "on_rail": !p["rail"].is_null(), "plate": p["plate"], "size": d["size"], "behind": d["behind"]});
        all.insert(d["tag"].as_str().unwrap().into(), of);
    }
    for r in exchange["runs"].as_array().unwrap() {
        let name = format!("{} {}", r["kind"].as_str().unwrap(), r["face"].as_str().unwrap());
        all.insert(name, json!({"from": r["from"], "axis": r["axis"], "length": r["length"], "plate": r["plate"]}));
    }
    for p in exchange["fitted_plates"].as_array().unwrap() {
        all.insert(p["use"].as_str().unwrap().into(), json!({"face": p["face"], "at": p["at"], "size": p["size"]}));
    }
    for c in exchange["cut_outs"].as_array().unwrap() {
        all.insert(format!("cut-out {}", c["face"].as_str().unwrap()), json!({"at": c["at"], "shape": c["shape"], "plate": c["plate"]}));
    }
    all
}

/// A device through the left side, one on a rail on the inside of that, one through the gland plate under the cabinet, one on a side mounting plate and
/// one through the back; trunking on the inside of the right side; and a cut-out in the gland plate, in the top and in the left side.
fn panel_with_walls(ecad: &mut Mcp) {
    let sizes = [("40x80x60", "wall"), ("36x90x60", "rail"), ("30x30x50", "wall"), ("40x60x40", "plate"), ("50x40x70", "wall"), ("45x90x75", "rail")];
    let of: Vec<String> =
        (sizes.iter().enumerate()).map(|(i, (size, mounting))| place_device(ecad, [60.0 + 30.0 * i as f64, 100.0], Some(size), mounting)).collect();
    for (k, behind) in [(0, "35"), (2, "20"), (4, "10")] {
        exec(ecad, "setprop", json!({"device": of[k], "key": "behind", "value": behind}));
    }
    let page = exec(ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    exec(ecad, "enclosure", json!({"location": "+CP1", "size": "600x800x300"}));
    exec(ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    exec(ecad, "rail", json!({"location": "+CP1", "face": "left-inside", "from": [60, 500], "length": 180}));
    exec(
        ecad,
        "trunking",
        json!({"location": "+CP1", "face": "right-inside", "from": [150, 300], "length": 400, "size": "40x60", "axis": "vertical"}),
    );
    let mut plate = |usage: &str, face: &str, at: [i32; 2], size: &str| {
        exec(ecad, "fittedplate", json!({"location": "+CP1", "face": face, "at": at, "size": size, "use": usage}))["item"].clone()
    };
    let gland = plate("gland", "bottom-outside", [300, 150], "200x100");
    let side = plate("mounting", "right-inside", [150, 150], "160x200");
    exec(ecad, "cutout", json!({"location": "+CP1", "face": "bottom-outside", "plate": gland, "at": [260, 160], "size": "25x25"}));
    exec(ecad, "cutout", json!({"location": "+CP1", "face": "top-outside", "at": [300, 120], "size": "60x40"}));
    exec(ecad, "cutout", json!({"location": "+CP1", "face": "left-outside", "at": [150, 650], "size": "30x30"}));
    let places = [
        ("left-outside", [150, 300], Value::Null),
        ("left-inside", [120, 500], Value::Null),
        ("bottom-outside", [340, 150], gland),
        ("right-inside", [150, 160], side),
        ("back-outside", [450, 60], Value::Null),
        ("plate", [100, 600], Value::Null),
    ];
    for (k, (face, at, on)) in of.iter().zip(places) {
        let mut params = json!({"device": k, "page": page, "face": face, "at": at});
        if !on.is_null() {
            params["plate"] = on;
        }
        exec(ecad, "placefootprint", params);
    }
}

/// **Walls there and back, twice**: what ECAD has on the walls and on fitted plates is drawn by its export, measured by Auto locate, sent back and
/// taken, and nothing of it is changed by the way; then things are moved on both sides, and each is where it was put last. Both programs are closed
/// and opened between.
#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_cabinet_with_things_on_its_walls_goes_there_and_back_twice() {
    let Some(trip) = Trip::new("walls") else { return };
    let mut ecad = trip.ecad();
    panel_with_walls(&mut ecad);
    let (file, first) = trip.export(&mut ecad);
    let was = on_faces(&first);
    assert_eq!(was.len(), 6 + 3 + 2 + 3, "{was:#?}");

    let mut sc = trip.solidcraft();
    draw_cabinet(&mut sc, &first);
    let named = import_and_assign(&mut sc, &file);
    // Six devices, two fitted plates, the plate, the door and the enclosure.
    assert_eq!((named["assigned"].as_array().unwrap().len(), &named["no_component"]), (11, &json!([])), "{named}");
    assign_runs(&mut sc, "rails", &["rail left-inside"]);
    assign_runs(&mut sc, "trunking", &["trunking right-inside"]);
    let located = ok(sc.plugin("auto-locate", json!({})));
    assert_eq!(located["at_no_face"], json!([]), "{located}");
    for d in located["devices"].as_array().unwrap() {
        assert_eq!(d["located"], was[d["name"].as_str().unwrap()]["face"], "{located}");
    }
    let sent = ok(sc.plugin("export", json!({})));
    let words = sent["message"].as_str().unwrap();
    assert!(sent["left_out"] == json!([]) && !words.contains("well off") && !words.contains("cannot be found"), "{sent}");

    // The first time: the room nobody typed is asked about, rails and trunking of 3D take the place of ECAD's, as on the plate, and all else is as it was.
    let (asked, done) = update(&mut ecad, |_| "in3d");
    let said: Vec<&str> = asked.iter().map(|q| q["said"].as_str().unwrap()).collect();
    assert_eq!((said.len(), said[0]), (4, "plate to door: not typed → 296 mm"), "{said:#?}");
    assert!(said[1..].iter().all(|s| s.contains("3D has one of its own at the same place")), "{said:#?}");
    assert_eq!(done["left_out"], json!([]));
    let (_, after) = trip.export(&mut ecad);
    assert_eq!(on_faces(&after), was);
    assert_eq!(after["enclosure"]["room"], json!(296.0), "measured: the front of the plate is 296 mm behind that of the door");
    trip.save(&mut sc);
    ok(ecad.tool("save", json!({})));
    drop((sc, ecad));

    // The second time, from what both have saved. In 3D the gland plate goes 20 mm to the right with what is in it, and the device on the left side 30 mm
    // towards the front; in ECAD the side mounting plate goes 25 mm up, with the device on it.
    let (mut sc, mut ecad) = (trip.solidcraft(), trip.ecad());
    let tags: Vec<&str> = first["devices"].as_array().unwrap().iter().map(|d| d["tag"].as_str().unwrap()).collect();
    let on = |face: &str| *tags.iter().find(|t| was[**t]["face"] == face).unwrap();
    for name in ["Gland plate 1", on("bottom-outside")] {
        shift(&mut sc, name, [20.0, 0.0, 0.0]);
    }
    shift(&mut sc, on("left-outside"), [0.0, -30.0, 0.0]);
    let side = (0..2).find(|i| plate_name(&first, *i) == "Side mounting plate 1").unwrap();
    let side = first["fitted_plates"][side]["id"].as_str().unwrap().trim_start_matches("pni-").to_string();
    exec(&mut ecad, "panelmove", json!({"item": side, "by": [0, 25]}));
    let (file, _) = trip.export(&mut ecad);
    ok(sc.plugin("import", json!({"file": file})));
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!(sent["left_out"], json!([]), "{sent}");
    let (asked, done) = update(&mut ecad, |_| "in3d");
    assert_eq!(asked, Vec::<Value>::new(), "each was moved on one side only");
    let mut wanted = was.clone();
    let mut put = |name: &str, at: [f64; 2]| wanted.get_mut(name).unwrap()["at"] = json!(at);
    put("gland", [320.0, 150.0]);
    put("cut-out bottom-outside", [280.0, 160.0]);
    put(on("bottom-outside"), [360.0, 150.0]);
    put(on("left-outside"), [180.0, 300.0]);
    put("mounting", [150.0, 175.0]);
    put(on("right-inside"), [150.0, 185.0]);
    assert_eq!(on_faces(&trip.export(&mut ecad).1), wanted, "{done}");
    // And that is all: the same drawing again changes nothing.
    ok(sc.plugin("export", json!({})));
    assert_eq!(update(&mut ecad, |_| "ecad").1["changed"], json!(false));
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (some minutes); run with --ignored"]
fn a_panel_of_150_devices_goes_there_and_back() {
    let Some(trip) = Trip::new("many") else { return };
    let mut ecad = trip.ecad();
    let devices: Vec<String> = (0..150)
        .map(|i| {
            let size = format!("{}x{}x60", 18 + i % 8 * 4, 60 + i % 40 / 8 * 10);
            place_device(&mut ecad, [40.0 + (i % 15) as f64 * 20.0, 40.0 + (i / 15) as f64 * 15.0], Some(&size), "plate")
        })
        .collect();
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    exec(&mut ecad, "enclosure", json!({"location": "+CP1", "size": "1200x2000x400"}));
    for (i, k) in devices.iter().enumerate() {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page, "at": [60 + i % 20 * 50, 100 + i / 20 * 130]}));
    }
    let (file, first) = trip.export(&mut ecad);
    let mut sc = trip.solidcraft();
    draw_cabinet(&mut sc, &first);
    import_and_assign(&mut sc, &file);
    for n in (0..150).step_by(10) {
        swap(&mut sc, &format!("-K{:02}", n + 1), &format!("CON-{n}"));
    }
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!((&sent["devices_placed"], &sent["left_out"]), (&json!(150), &json!([])));
    let (asked, _) = update(&mut ecad, |q| if q["question"]["what"] == "part" { "in3d" } else { "ecad" });
    assert_eq!((asked.len(), parts(&mut ecad).len()), (1 + 30, 15), "the room, and a size and a part of each that was swapped");
    let mut wanted = places(&trip.export(&mut ecad).1);
    assert_eq!(wanted, places(&first));
    trip.save(&mut sc);
    println!("project file, bytes: {}", trip.bytes(&mut ecad));
    drop((sc, ecad));

    let (mut sc, mut ecad) = (trip.solidcraft(), trip.ecad());
    shift(&mut sc, "-K75", [0.0, 0.0, 10.0]);
    exec(&mut ecad, "panelmove", json!({"device": devices[80], "by": [0, 10]}));
    assert_eq!(ok(sc.plugin("export", json!({})))["views_drawn_now"], json!(0));
    let (asked, done) = update(&mut ecad, |_| "in3d");
    assert_eq!((asked.len(), ops(&done)), (0, 2));
    for k in [&devices[74], &devices[80]] {
        let at = wanted.get_mut(k).unwrap();
        at[1] = json!(at[1].as_f64().unwrap() + 10.0);
    }
    assert_eq!(places(&trip.export(&mut ecad).1), wanted);

    // Pulled again after a change to one device.
    exec(&mut ecad, "setprop", json!({"device": devices[10], "key": "tag", "value": "-K200"}));
    let (file, _) = trip.export(&mut ecad);
    let stood = boxes(&mut sc);
    let pulled = ok(sc.plugin("import", json!({"file": file})));
    assert_eq!((&pulled["retagged"], &pulled["new"]), (&json!(["-K11 is -K200"]), &json!([])));
    assert_eq!(boxes(&mut sc), stood);
}
