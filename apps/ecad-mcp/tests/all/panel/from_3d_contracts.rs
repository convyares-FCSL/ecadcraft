//! Update from 3D through `execute`: an agent looks, is asked, answers by question and updates in one transaction of its own; it
//! never names a file, and with writes off it can look and nothing more.

use ecad_electrical::panel::exchange_names::subfolder_name;
use ecad_electrical::panel::{drawing_file, part_view::PartView};
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use super::underlay_contracts::{build, by_agent};
use crate::mcp_contracts::{Client, TempDir};

/// The drawing file a design made from the export `x` sends when its one device is `width` wide.
fn drawing(x: &Value, width: f64) -> Vec<u8> {
    let mut views = serde_json::Map::new();
    let mut view = |size: &Value| {
        let [w, h] = [&size[0], &size[1]].map(|n| (n.as_f64().unwrap() * 100.0).round() as i64);
        let v = json!({"lines": [], "outline": [{"holes": [], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}], "size": [w, h]});
        let name = PartView::read(&v.to_string()).unwrap().name().hex();
        views.insert(name.clone(), v);
        json!(name)
    };
    let part = |p: &Value| json!({"manufacturer": p["manufacturer"], "manufacturer_part_no": p["manufacturer_part_no"]});
    let (e, d, r) = (&x["enclosure"], &x["devices"][0], &x["runs"][0]);
    let size = json!([width, d["size"][1], d["size"][2]]);
    let mut sheet = |size: &Value| if size.is_null() { Value::Null } else { json!({"size": size, "view": view(size)}) };
    let (plate, door) = (sheet(&e["plate"]), sheet(&e["door"]));
    // The drawing file does not say which fitted plate a thing is on.
    let without_plate = |v: &Value| {
        let mut out = v.clone();
        out.as_object_mut().unwrap().remove("plate");
        out
    };
    let mut run = without_plate(r);
    for (key, value) in [
        ("part", part(&r["part"])),
        ("length_from", json!("measured")),
        ("agreed", json!({"face": r["face"], "from": r["from"], "axis": r["axis"]})),
        ("width", json!(35.0)),
        ("depth", json!(7.5)),
    ] {
        run[key] = value;
    }
    let on = &d["placement"];
    let device = json!({
        "id": d["id"], "enclosure": d["enclosure"], "location": d["location"], "tag": d["tag"], "exported_size": d["size"],
        "part": part(&d["part"]), "placement": without_plate(on), "front": 80.0, "from_left": view(&json!([size[2], size[1]])), "size": size, "size_from": "measured", "drawn": "detailed",
        "view": view(&size), "agreed": {"face": on["face"], "at": on["at"], "turn": on["turn"]}
    });
    let mut v = json!({
        "format": "ecad.panel-drawing", "version": 5, "fingerprint": "0".repeat(64), "made_by": null, "project": x["project"]["id"],
        "built_from": x["fingerprint"], "drawing_taken": x["drawing_taken"], "cut_outs": [], "fitted_plates": [], "left_out": [], "devices": [device], "runs": [run],
        "enclosure": {"id": e["id"], "location": e["location"], "size": e["size"], "size_from": "measured", "plate": plate, "door": door,
            "room": e["room"]}
    });
    v["views"] = Value::Object(views);
    v["fingerprint"] = json!(drawing_file::fingerprint(v.to_string().as_bytes()).unwrap().0);
    v.to_string().into_bytes()
}

fn update(params: Value) -> Value {
    json!({"command": "panelfrom3d", "params": params})
}

#[test]
fn an_agent_updates_a_panel_by_question_in_one_transaction_and_never_names_a_file() {
    let dir = TempDir::new("from 3d");
    let path = dir.file("panel.ecadproj");
    let at = json!({"location": "+CP1"});
    {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        build(&mut c);
        let r = c.refused("execute", update(at.clone()));
        assert!(r.contains("A person sets it"), "{r}");
        c.s.set_exchange_folder(dir.path()).unwrap();

        let x = c.exec("panelexport", at.clone())["exchange"].clone();
        let project = c.s.with_session(|s, p| p.read(s, |p, _| p.id).unwrap()).unwrap();
        let folder = dir.path().join(subfolder_name(project, "panel"));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("+CP1.panel-drawing.json");
        std::fs::write(&file, drawing(&x, 54.0)).unwrap();

        let before = c.log().len();
        let info = c.exec("panelfrom3dinfo", at.clone());
        let asked = c.exec("panelfrom3d", at.clone());
        assert_eq!((c.log().len(), &asked["changed"]), (before, &json!(false)), "asked, and nothing recorded: {asked}");
        assert_eq!((&asked["questions"], &asked["drawing"]), (&info["questions"], &info["drawing"]));
        assert_eq!(asked["questions"].as_array().unwrap().len(), 1, "{asked}");

        for key in ["path", "file", "folder"] {
            for command in ["panelfrom3dinfo", "panelfrom3d"] {
                let r = c.refused("execute", json!({"command": command, "params": {"location": "+CP1", key: file.to_str().unwrap()}}));
                assert!(r.contains("names a file"), "{command} {key}: {r}");
            }
        }

        let answers = json!([{"question": asked["questions"][0]["question"], "answer": "in3d"}]);
        let r = c.refused("execute", update(json!({"location": "+CP1", "drawing": "0".repeat(64), "answers": answers})));
        assert!(r.contains("sent again"), "{r}");
        let done = c.exec("panelfrom3d", json!({"location": "+CP1", "drawing": asked["drawing"], "answers": answers}));
        by_agent(&mut c, before, "panelfrom3d");
        assert_eq!(done["changed"], json!(true), "{done}");
        for command in ["paneldetach", "panelfollow"] {
            let before = c.log().len();
            c.exec(command, at.clone());
            by_agent(&mut c, before, command);
        }
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
    }
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut r = Client::new(s);
    r.s.set_exchange_folder(dir.path()).unwrap();
    assert_eq!(r.exec("panelfrom3dinfo", at.clone())["taken_already"], json!(true), "looking needs no writes");
    for command in ["panelfrom3d", "paneldetach", "panelfollow"] {
        r.refused("execute", json!({"command": command, "params": at}));
    }
}

/// A command that finds its file itself is held to the folders the person set, like one that names a file.
#[test]
fn a_drawing_from_3d_outside_the_folders_of_an_agent_is_not_read() {
    use ecad_engine::agent::{access, folders::Folders};
    use ecad_engine::cables::views::Settings;
    let (dir, elsewhere) = (TempDir::new("3d mine"), TempDir::new("3d elsewhere"));
    let settings = Settings::at(dir.path().join("settings"));
    let mut c = Client::new(EcadMcp::create(&dir.file("panel.ecadproj"), Options { write: true, ..Options::default() }).unwrap());
    build(&mut c);
    let project = c.s.with_session(|s, p| p.read(s, |p, _| p.id).unwrap()).unwrap();
    let folder = elsewhere.path().join(subfolder_name(project, "panel"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("+CP1.panel-drawing.json"), "not a drawing").unwrap();
    c.s.set_exchange_folder(elsewhere.path()).unwrap();
    let look = json!({"command": "panelfrom3dinfo", "params": {"location": "+CP1"}});
    let found = c.refused("execute", look.clone());
    c.s.use_settings(settings.clone()).unwrap();
    access::store_folders(&settings, &Folders::Only(vec![dir.path().to_path_buf()])).unwrap();
    let held = c.refused("execute", look.clone());
    assert_ne!(held, found, "the file is no longer read");
    access::store_folders(&settings, &Folders::Only(vec![dir.path().to_path_buf(), elsewhere.path().to_path_buf()])).unwrap();
    assert_eq!(c.refused("execute", look), found);
}
