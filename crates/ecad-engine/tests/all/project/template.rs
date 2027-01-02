//! Use as template: what a new project started from another one has of it, and what it does not. (See `docs/user/projects.md`, "Use as
//! template".)

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use super::template_fields::{EMPTIED, KEPT};
use crate::common::{H, close_all, reopen, tmp_dir};
use ecad_canvas::Session;
use ecad_electrical::template::{emptied, is_own_field};
use ecad_engine::cables::views::Settings;
use ecad_engine::template::start_from;
use ecad_model::Document;

// ---------------------------------------------------------------- every stored field has its place in the table

/// A type of the model as its source declares it.
struct Declared {
    file: String,
    /// It is seen to be written: by a derive, or by hand in its file.
    stored: bool,
    /// Its fields, and the variants of an enum that hold something, each with the type it is written with.
    fields: Vec<(String, String)>,
}

/// The types declared in the source file `text`, and the names it gives to other types.
fn declared(file: &str, text: &str, types: &mut BTreeMap<String, Vec<Declared>>, aliases: &mut BTreeMap<String, Vec<String>>) {
    let plain = |l: &str| ["pub(crate) ", "pub(super) ", "pub "].iter().find_map(|p| l.strip_prefix(p)).unwrap_or(l).to_string();
    let name_of = |l: &str| l.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
    let mut lines = text.lines().peekable();
    let mut attributes = String::new();
    while let Some(line) = lines.next() {
        let depth = line.len() - line.trim_start().len();
        let t = plain(line.trim_start());
        if t.starts_with("#[") || t.starts_with("//") {
            attributes += line;
            continue;
        }
        if let Some((name, of)) = t.strip_prefix("type ").and_then(|t| t.split_once(" = ")) {
            aliases.entry(name_of(name)).or_default().push(of.to_string());
        }
        let (is_enum, rest) = match (t.strip_prefix("struct "), t.strip_prefix("enum ")) {
            (Some(r), _) => (false, r.to_string()),
            (_, Some(r)) => (true, r.to_string()),
            _ => {
                attributes.clear();
                continue;
            }
        };
        let name = name_of(&rest);
        // A type that borrows is made for reading and never stored.
        let borrows = rest.get(name.len()..).is_some_and(|r| r.starts_with("<'"));
        let by_hand = ["impl Serialize for ", "impl serde::Serialize for "].iter().any(|i| text.contains(&format!("{i}{name} ")));
        let stored = by_hand || std::mem::take(&mut attributes).contains("Serialize");
        let mut fields = Vec::new();
        if !line.trim_end().ends_with('{') {
            // A tuple struct on one line.
            if let Some((_, inside)) = rest.split_once('(') {
                fields.push(("0".to_string(), inside.to_string()));
            }
        } else {
            let (mut variant, mut skipped) = (String::new(), false);
            for l in lines.by_ref() {
                let at = l.len() - l.trim_start().len();
                let l = plain(l.trim());
                if at == depth && l.starts_with('}') {
                    break;
                }
                if l.starts_with('#') || l.starts_with("//") || l.is_empty() {
                    skipped |= l.starts_with("#[serde(skip)]");
                    continue;
                }
                let first = name_of(&l);
                let after = l.get(first.len()..).unwrap_or_default().trim_start();
                if is_enum && at == depth + 4 {
                    variant = first.clone();
                    if let Some(of) = after.strip_prefix('(') {
                        fields.push((first, of.to_string()));
                    } else if let Some(inside) = after.strip_prefix('{').and_then(|a| a.split_once('}')).map(|(a, _)| a) {
                        fields.extend(
                            inside.split(", ").filter_map(|f| f.trim().split_once(": ")).map(|(n, of)| (format!("{variant}.{n}"), of.into())),
                        );
                    }
                } else if let Some(of) = after.strip_prefix(": ").filter(|_| at == depth + if is_enum { 8 } else { 4 })
                    && !std::mem::take(&mut skipped)
                {
                    fields.push((if is_enum { format!("{variant}.{first}") } else { first }, of.to_string()));
                }
            }
        }
        if !borrows {
            types.entry(name).or_default().push(Declared { file: file.into(), stored, fields });
        }
    }
}

/// Every stored field of a project, as `Type.field`, found from [`Document`] on through the types of its fields. Not looked into:
/// what `emptied` names.
fn stored_fields(emptied: &BTreeSet<&str>) -> BTreeMap<String, BTreeSet<String>> {
    let (mut types, mut aliases) = (BTreeMap::new(), BTreeMap::new());
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ecad-model/src");
    let mut folders = vec![source];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                declared(&name, &std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n"), &mut types, &mut aliases);
            }
        }
    }
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut looked_at = BTreeSet::new();
    let mut next = vec!["Document".to_string()];
    while let Some(name) = next.pop() {
        if !looked_at.insert(name.clone()) {
            continue;
        }
        let alias = aliases.get(&name);
        next.extend(alias.into_iter().flatten().flat_map(|of| names_in(of)));
        // Not a type of the model: a number, a list, a text.
        let Some(all) = types.get(&name) else { continue };
        // A name of several types means the one that is seen to be stored; without one, any of them, but for the alias.
        let mut stored: Vec<&Declared> = all.iter().filter(|d| d.stored).collect();
        if stored.is_empty() && alias.is_none() {
            stored.extend(all);
        }
        for d in &stored {
            let called = if stored.len() == 1 { name.clone() } else { format!("{}::{name}", d.file) };
            for (field, of) in &d.fields {
                found.entry(called.clone()).or_default().insert(field.clone());
                if !emptied.contains(format!("{called}.{field}").as_str()) {
                    next.extend(names_in(of));
                }
            }
        }
    }
    found
}

/// The names of types in `of`, a type as it is written.
fn names_in(of: &str) -> Vec<String> {
    let words = of.split(|c: char| !c.is_alphanumeric() && c != '_');
    words.filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase())).map(str::to_string).collect()
}

#[test]
fn every_stored_field_is_kept_or_emptied_by_the_table() {
    let emptied: BTreeSet<&str> = EMPTIED.iter().map(|(field, _)| *field).collect();
    let found = stored_fields(&emptied);
    assert!(found.len() > 200 && found["Page"].contains("user"), "the source was read: {} types", found.len());
    let found: BTreeSet<String> = found.iter().flat_map(|(t, fields)| fields.iter().map(move |f| format!("{t}.{f}"))).collect();
    let kept: Vec<String> = KEPT.iter().flat_map(|(t, fields)| fields.split_whitespace().map(move |f| format!("{t}.{f}"))).collect();
    let decided: BTreeSet<String> = kept.iter().cloned().chain(emptied.iter().map(|f| f.to_string())).collect();
    assert_eq!(decided.len(), kept.len() + EMPTIED.len(), "a field is in the table once");
    let undecided: Vec<_> = found.difference(&decided).collect();
    assert!(undecided.is_empty(), "say in template_fields.rs whether a project made from a template keeps these: {undecided:#?}");
    let gone: Vec<_> = decided.difference(&found).collect();
    assert!(gone.is_empty(), "in template_fields.rs, and stored no more: {gone:#?}");
}

/// Every setting's key names its area before a dot; a field a person makes has none.
#[test]
fn no_setting_is_taken_for_a_field_of_a_persons_own() {
    let keys: Vec<&str> = ecad_drawing_style::REGISTRY.entries().map(|e| e.key).collect();
    assert!(keys.len() > 50);
    assert_eq!(keys.into_iter().filter(|k| is_own_field(k)).collect::<Vec<_>>(), Vec::<&str>::new());
}

// ---------------------------------------------------------------- what the table says is what is done

fn from_json<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

/// The demo, as the sample shows it.
fn demo() -> Document {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/demo.ecadproj");
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, _) = ecad_engine::samples::open(&path.display().to_string(), 71).unwrap().attach(&mut s).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let doc = h.doc();
    close_all(&mut h.s);
    doc
}

/// The demo with something in every field that starts empty.
fn of_a_job() -> Document {
    let mut doc = demo();
    let hash = "11".repeat(32);
    doc.edit_parts(|p| {
        p.versions.insert(from_json(json!({"version": "Before the change"})), 1);
        p.project.info = from_json(json!({
            "title": "T", "drawing_number": "D", "project_number": "P", "customer": "C", "site": "S", "company": "Ours", "notice": "Our property",
            "status": "As built", "notes": "All wires 1 mm2",
        }));
        p.project.revisions = from_json(json!([{"rev": {"stage": 0, "n": 1}, "drawn": "CV", "issued": true}]));
        p.project.numbering_high = from_json(json!({"K": {"mark": 90, "was": 4, "generation": 1}}));
        p.display.insert("job_code".into(), "J-1".into());
        let device = *p.devices.keys().next().unwrap();
        p.ignored = from_json::<Vec<_>>(json!([])).into_iter().collect();
        p.ignored.insert(
            ecad_model::objects::checks::Finding {
                check: ecad_model::objects::checks::CheckKind::ALL[0],
                about: vec![ecad_model::objects::checks::About::Device(device)],
                facts: vec![],
            },
            ecad_model::objects::checks::Ignore { reason: None },
        );
        let user = || from_json(json!({"1": "mine"}));
        p.pages.values_mut().for_each(|x| x.user = user());
        p.devices.values_mut().for_each(|x| x.user = user());
        p.cables.values_mut().for_each(|x| x.user = user());
        p.wires.values_mut().for_each(|x| x.user = user());
        p.project.locations.iter_mut().for_each(|x| x.user = user());
        for d in p.devices.values_mut() {
            if let ecad_model::DeviceType::TerminalStrip(s) = &mut d.device_type {
                s.blocks_mut().for_each(|b| b.user = user());
            }
        }
        p.loose_parts.insert(ecad_model::LoosePartId(8), from_json(json!({"part": {"description": "Sealant"}})));
        p.loose_parts.values_mut().for_each(|x| x.user = user());
        for x in p.enclosures.values_mut() {
            x.user = user();
            let sheet = json!({"size": {"width": 1.0, "height": 1.0}, "view": hash});
            x.in_3d = Some(from_json(json!({"taken": hash, "size": {"width": 1.0, "height": 1.0, "depth": 1.0}, "plate": sheet})));
        }
        for x in p.panel_items.values_mut() {
            x.in_3d = Some(from_json(json!({"cut_out": {"face": "plate", "at": {"x": 1.0, "y": 1.0}, "shape": {"round": {"diameter": 5.0}}}})));
        }
        for r in p.representations.values_mut() {
            if let ecad_model::Form::Footprint(place) = &mut r.form {
                place.in_3d = Some(from_json(json!({"face": "plate", "at": {"x": 1.0, "y": 1.0}})));
            }
        }
        let underlay = json!({"page": p.page_order[0], "source": "/jobs/old/room.dxf", "dxf": hash, "at": {"x": 0.0, "y": 0.0}, "scale": 1.0});
        p.underlays.insert(ecad_model::UnderlayId(9), from_json(underlay));
    });
    doc
}

/// Take what is at `path` out of `v` (`*`: in each one there). How many there were that held something.
fn take_out(v: &mut Value, path: &str) -> usize {
    let (first, rest) = path.split_once('.').map_or((path, None), |(f, r)| (f, Some(r)));
    match (first, rest) {
        ("*", Some(rest)) if v.is_array() => v.as_array_mut().into_iter().flatten().map(|v| take_out(v, rest)).sum(),
        ("*", Some(rest)) => v.as_object_mut().into_iter().flat_map(|m| m.values_mut()).map(|v| take_out(v, rest)).sum(),
        (key, Some(rest)) => v.get_mut(key).map_or(0, |v| take_out(v, rest)),
        (key, None) => {
            let out = v.as_object_mut().and_then(|m| m.remove(key));
            let empty = |v: &Value| v.as_object().is_some_and(|m| m.is_empty()) || v.as_array().is_some_and(|a| a.is_empty());
            usize::from(out.is_some_and(|v| !empty(&v)))
        }
    }
}

#[test]
fn a_template_holds_all_of_the_project_but_what_the_table_empties() {
    let job = of_a_job();
    let (mut was, mut now) = (serde_json::to_value(&job).unwrap(), serde_json::to_value(emptied(&job)).unwrap());
    for (field, path) in EMPTIED {
        let held = take_out(&mut was, path);
        // Neither has a place on the demo: each has a test of its own below.
        if !["Aid.Cloud", "Document.bom_orders"].contains(field) {
            assert!(held > 0, "{field}: the project of this test has one at {path}");
        }
        assert_eq!(take_out(&mut now, path), 0, "{field} starts empty");
    }
    assert_eq!((was["display"]["job_code"].take(), now["display"]["job_code"].take()), (json!("J-1"), json!("")), "its name stays");
    for (key, value) in was.as_object().unwrap() {
        assert!(now[key] == *value, "{key} is kept");
    }
    assert_eq!(was.as_object().unwrap().len(), now.as_object().unwrap().len());
}

// ---------------------------------------------------------------- through the file

/// What every text of the old job has in it.
const OLD: &str = "ZQOLD";

/// A small job in `dir`, with one of each thing that has texts of its own and a text of the job wherever a person types one that
/// does not come along.
fn job_file(dir: &Path) -> String {
    let (mut h, ..) = crate::common::small_project(72);
    for x in [210, 220] {
        h.run("wire", json!({"points": [[x, 0], [x, 40]]})).unwrap();
    }
    h.run("terminalblocks", json!({"level": "1", "from": [200, 20], "to": [230, 20]})).unwrap();
    h.run("cablenew", json!({"tag": "-W1"})).unwrap();
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1"})).unwrap();
    let old = |what: &str| format!("{OLD} {what}");
    h.run(
        "projectprops",
        json!({
            "title": old("title"), "drawing_number": old("drawing"), "project_number": old("number"), "customer": old("customer"),
            "site": old("site"), "status": old("status"), "company": "Our company", "notice": "Our property", "props": {"job_code": old("code"), "cover.notes": "Our note"},
        }),
    )
    .unwrap();
    for object in ["device", "cable", "item", "page", "enclosure", "wire", "terminal_block", "location"] {
        h.run("fieldrule", json!({"field": format!("{object}.user_1"), "name": format!("{object} note")})).unwrap();
    }
    let doc = h.doc();
    let (device, cable) = (doc.devices().keys().next().unwrap().hex(), doc.cables().keys().next().unwrap().hex());
    h.run("fieldrule", json!({"field": "wire.user_1", "kind": "list", "choices": ["Shop", "Site"], "prints": "yes"})).unwrap();
    h.run("setprop", json!({"wires": [doc.wires().keys().next().unwrap().hex()], "key": "user.1", "value": old("wire")})).unwrap();
    let strip = doc.devices().iter().find_map(|(id, d)| match &d.device_type {
        ecad_model::DeviceType::TerminalStrip(s) => Some((id.hex(), s.blocks().next()?.1.label.to_string())),
        _ => None,
    });
    let (strip, position) = strip.unwrap();
    h.run("stripposition", json!({"strip": strip, "edit": "fields", "at": [position], "user": {"1": old("terminal")}})).unwrap();
    let place = doc.project().locations[0].id.hex();
    h.run("designationedit", json!({"aspect": "location", "key": place, "user": {"1": old("location")}})).unwrap();
    h.run("pageprops", json!({"user": {"1": old("page")}})).unwrap();
    h.run("setprop", json!({"device": device, "key": "user.device note", "value": old("device")})).unwrap();
    h.run("setprop", json!({"cable": cable, "key": "user.cable note", "value": old("cable")})).unwrap();
    h.run("bomitem", json!({"description": "Sealant", "user": {"1": old("item")}})).unwrap();
    h.run("enclosure", json!({"location": "+CP1", "user": {"1": old("enclosure")}})).unwrap();
    let rows = crate::reports::consumables::bom(&mut h, ecad_electrical::reports::Group::Part);
    h.run("bomorder", json!({"row": [rows[0].id], "order": old("order")})).unwrap();
    let ignorable = h.run("checks", json!({"limit": 500})).unwrap()["checks"].as_array().unwrap().iter().find_map(|r| r.get("finding").cloned());
    h.run("ignorecheck", json!({"finding": ignorable.unwrap(), "reason": old("reason")})).unwrap();
    h.run("revcloud", json!({"p1": [40, 40], "p2": [80, 70], "arcLength": 5})).unwrap();
    h.run("checkpoint", json!({"name": old("checkpoint")})).unwrap();
    h.run("issuerevision", json!({"date": "2026-11-01", "description": old("revision"), "drawn": old("drawn")})).unwrap();
    h.run("wire", json!({"points": [[0, 200], [30, 200]], "join": false})).unwrap();
    // Written once, when it is done: a file saved after every step waits for the disk each time.
    let path = dir.join(format!("{OLD}-job.ecadproj")).display().to_string();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    close_all(&mut h.s);
    path
}

/// Everything the project in `h` holds, its history and the files kept in it, as text.
fn all_text(h: &mut H) -> String {
    let doc = h.doc();
    let mut out = serde_json::to_string(&doc).unwrap();
    out += &h.p(|p| serde_json::to_string(p.ledger.log()).unwrap());
    let kept = h.p(|p| doc.pictures().iter().filter_map(|a| p.ledger.asset(a)).collect::<Vec<_>>());
    out.extend(kept.iter().map(|a| String::from_utf8_lossy(&a.bytes).into_owned()));
    out
}

#[test]
fn nothing_typed_for_the_old_job_is_in_a_project_made_from_it() {
    let dir = tmp_dir("template text");
    let path = job_file(&dir);
    let before = std::fs::read(&path).unwrap();
    let mut s = Session::empty();
    let project = start_from(&mut s, &path, "New job", 73, &Settings::none()).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let made = all_text(&mut h);
    assert!(!made.contains(OLD), "{}", &made[made.find(OLD).unwrap_or(0).saturating_sub(300)..][..600]);
    let file = dir.join("new.ecadproj");
    h.run("saveas", json!({"path": file})).unwrap();
    close_all(&mut h.s);
    drop(h);
    assert!(std::fs::read(&path).unwrap() == before, "the old project is only read");

    let bytes = std::fs::read(&file).unwrap();
    assert!(!bytes.windows(OLD.len()).any(|w| w == OLD.as_bytes()), "nor anywhere in its file");
    let (mut old, mut new) = (reopen(&path, 74), reopen(&file.display().to_string(), 75));
    let (was, now) = (old.doc(), new.doc());
    assert!(all_text(&mut old).matches(OLD).count() > 15, "the old one has them all");
    assert!(was.project().revisions.len() == 1 && was.aids().len() == now.aids().len() + 1, "the cloud went with its revision");
    assert_ne!(old.p(|p| p.id), new.p(|p| p.id));
    assert_eq!(new.p(|p| p.ledger.head()), 1, "its history starts here");
    let mut wires = was.wires().clone();
    wires.values_mut().for_each(|w| w.user.clear());
    assert_eq!((now.devices().len(), now.wires(), now.definitions()), (was.devices().len(), &wires, was.definitions()));
    assert_eq!(now.project().info.company.as_ref().map(|c| c.as_str()), Some("Our company"));
    assert_eq!(now.project().info.notes.as_ref().map(|c| c.as_str()), Some("Our note"));
    assert_eq!(now.settings().fields, was.settings().fields, "the names of the fields");
    close_all(&mut old.s);
    close_all(&mut new.s);
}

/// Work that is not in the file yet, of a project open in another window, is in a project made from it.
#[test]
fn work_not_yet_in_the_file_comes_along_and_the_open_project_is_not_touched() {
    let dir = tmp_dir("template open");
    let path = job_file(&dir);
    let mut open = reopen(&path, 76);
    let before = std::fs::read(&path).unwrap();
    open.run("newpage", json!({"title": "Drawn just now"})).unwrap();
    open.project.keep_changes(&mut open.s).unwrap();
    let mut s = Session::empty();
    let project = start_from(&mut s, &path, "New job", 77, &Settings::none()).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    assert_eq!(h.doc().page_order().len(), open.doc().page_order().len());
    assert!(std::fs::read(&path).unwrap() == before);
    open.run("newpage", json!({"title": "And after"})).unwrap();
    close_all(&mut h.s);
    close_all(&mut open.s);
}
