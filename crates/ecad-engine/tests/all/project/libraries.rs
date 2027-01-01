//! The libraries a project has, and its own copy of the layers of its standard: a new project takes ISO and its base, an edit
//! never writes a copy again, and the copies go with the project through its file, its history, a branch, a template and a paste.

use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::Session;
use ecad_drawing_style::REGISTRY;
use ecad_engine::cables::views::Settings;
use ecad_engine::template::start_from;
use ecad_file::chunks::{ModelMeta, build_full, library_key};
use ecad_model::objects::styles::StyleRef;
use ecad_model::{Document, LayerCopy, LayerList, Library, LibraryGroup, LibraryId, Op};
use serde_json::json;

use crate::common::{H, close_all, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

/// ISO and its base as `doc` has them, the nearest first.
fn layers(doc: &Document) -> Vec<(LibraryId, &LayerCopy)> {
    doc.standard_layers().map(|(id, l)| (id, l.copy.as_ref().expect("each layer has its copy"))).collect()
}

#[test]
fn a_new_project_starts_with_iso_and_its_base() {
    let mut h = H::new(0x50_01);
    let doc = h.doc();
    assert_eq!(h.p(|p| p.ledger.head()), 1, "in its first step");
    let named: Vec<String> = doc.standard_layers().map(|(_, l)| l.named()).collect();
    assert_eq!((doc.standard(), named), (Some(iso()), vec!["ISO 1".to_string(), "Base 1".to_string()]));
    assert_eq!(doc.libraries().len(), 2);
    assert!(doc.company().is_none(), "the company has none of its own yet");
}

/// The ID that symbols of ISO name it by.
fn iso() -> LibraryId {
    ecad_iso::library().unwrap().header().id
}

/// Whatever the program has a built-in value for, the copies say, and say the same.
#[test]
fn the_copies_say_every_built_in_value() {
    let mut h = H::new(0x50_02);
    let doc = h.doc();
    let layers = layers(&doc);
    let (mut values, mut fields, mut styles) = (0, 0, 0);
    for entry in REGISTRY.sets().flat_map(|s| s.valued()) {
        let said = layers.iter().find_map(|(_, c)| c.values.get(entry.key)).unwrap_or_else(|| panic!("no layer says {}", entry.key));
        assert_eq!(*said, entry.builtin().text(), "{}", entry.key);
        values += 1;
    }
    for cat in REGISTRY.catalogues() {
        for f in cat.fields {
            let said = layers.iter().find_map(|(_, c)| c.field_values.get(&cat.catalogue)?.get(f.key));
            assert_eq!(said, Some(&f.builtin().text()), "{} {}", cat.catalogue, f.key);
            fields += 1;
        }
        for b in cat.builtins {
            let id = StyleRef::Builtin(b.id.to_string());
            for f in cat.fields {
                // A catalogue may work one out of another value, which the copy has as that other value.
                let made = cat.adjust.is_some() && (b.id, f.key) == ("wire_label", "height");
                let of = |c: &LayerCopy| c.styles.get(&cat.catalogue)?.get(&id)?.body.entry(f.key);
                let said = layers.iter().find_map(|(_, c)| of(c));
                assert!(made || said == b.value(f.key).map(|v| v.text()), "{} {} {}: {said:?}", cat.catalogue, b.id, f.key);
            }
            styles += 1;
        }
    }
    assert!(values > 300 && fields > 50 && styles > 20, "{values} values, {fields} fields, {styles} styles");
    let rows = |list: LayerList| layers.iter().filter_map(|(_, c)| c.lists.get(&list)).map(|rows| rows.len()).sum::<usize>();
    assert_eq!(rows(LayerList::CoreSchemes), ecad_iso::core_schemes().len());
    assert_eq!(rows(LayerList::ChannelPoints), ecad_iso::channel_points().len());
    assert!(rows(LayerList::ConductorColours) > 8 && rows(LayerList::Potentials) > 8);
    let potentials = layers.iter().find_map(|(_, c)| c.lists.get(&LayerList::Potentials)).unwrap();
    assert_eq!(potentials[&"L1".parse().unwrap()]["line_weight"], "0.35", "in the program's unit, with none beside it");
}

/// The bytes of the chunks a snapshot of `after` writes when one of `before` is there, and the keys of them.
fn written(before: &Document, after: &Document) -> (usize, BTreeSet<String>) {
    let meta = ModelMeta::default();
    let (was, _) = build_full(before, &meta).unwrap();
    let (now, chunks) = build_full(after, &meta).unwrap();
    let sizes: BTreeMap<_, usize> = chunks.iter().map(|c| (c.hash, c.body.len())).collect();
    let new = now.chunks.iter().filter(|(k, h)| was.chunks.get(*k) != Some(*h));
    new.fold((0, BTreeSet::new()), |(n, mut keys), (k, h)| {
        keys.insert(k.clone());
        (n + sizes[h], keys)
    })
}

/// The bytes the last step of `h` records.
fn recorded(h: &mut H) -> usize {
    h.p(|p| serde_json::to_vec(&ecad_file::record::tx_value(p.ledger.log().last().unwrap()).unwrap()).unwrap().len())
}

/// A copy is written once. An edit of the drawing, of a setting of the project or of the company's standard records only
/// itself, and a snapshot after it has no copy of ISO or the base in it.
#[test]
fn no_edit_writes_a_layers_copy_again() {
    let mut h = H::new(0x50_03);
    let first = h.doc();
    let (all, _) = written(&Document::default(), &first);
    let copies: Vec<String> = first.libraries().keys().map(|id| library_key(*id)).collect();
    let step = recorded(&mut h);
    assert!(all > 15_000 && step > 15_000, "the copies are in the first step and its snapshot: {step} and {all} bytes");
    let edits = [
        ("place", json!({"symbol": "coil", "at": [40, 60]}), 12_000),
        ("setdefault", json!({"key": "symbol.coil.prefix", "value": "KA"}), 700),
        ("standard", json!({"new": "House"}), 700),
        ("setdefault", json!({"key": "symbol.coil.prefix", "value": "KM", "level": "standard"}), 700),
        ("setstyle", json!({"catalogue": "text", "id": "tag", "fields": {"height": 3.0}, "layer": "standard"}), 700),
        ("standard", json!({"name": "House 2027"}), 700),
    ];
    for (command, params, most) in edits {
        let before = h.doc();
        h.run(command, params.clone()).unwrap_or_else(|e| panic!("{command} {params}: {e}"));
        let (bytes, keys) = written(&before, &h.doc());
        let step = recorded(&mut h);
        assert!(step < most, "{command} {params} records {step} bytes");
        assert!(bytes < 12_000 && copies.iter().all(|k| !keys.contains(k)), "{command} {params} writes {bytes} bytes: {keys:?}");
    }
    assert_eq!(h.doc().company().unwrap().values["symbol.coil.prefix"], "KM");
}

/// Update, a group turned off and a library only picked from are stored by one op each, which records what changed and which
/// undo takes back. (Chapter 9 of docs/design/library-file.md.)
#[test]
fn a_library_changes_by_one_op_that_undo_takes_back() {
    let d = TempDir::new("library-op");
    let (mut h, path) = saved(&d, 0x50_04);
    let iso = iso();
    let set = |before: Option<&Library>, after: Option<Library>, id| Op::SetLibrary {
        id,
        before: before.cloned().map(Box::new),
        after: after.map(Box::new),
    };
    let mut states = vec![h.doc()];
    let was = h.doc().libraries()[&iso].clone();
    let mut off = was.clone();
    off.off.insert(LibraryGroup::Panel);
    let mut updated = off.clone();
    updated.version = Some("2".parse().unwrap());
    updated.copy.as_mut().unwrap().values.insert("symbol.coil.prefix".into(), "Q".into());
    let parts = Library { stands_on: None, off: Default::default(), copy: None, short: Some("parts".parse().unwrap()), ..was.clone() };
    let steps = [set(Some(&was), Some(off.clone()), iso), set(Some(&off), Some(updated), iso), set(None, Some(parts), LibraryId(77))];
    for op in steps {
        h.project.apply_ops(&mut h.s, "Library", vec![op]).unwrap();
        assert!(recorded(&mut h) < 1_000, "what changed, and no copy");
        states.push(h.doc());
    }
    assert_eq!(h.doc().libraries()[&iso].named(), "ISO 2");
    for want in states.iter().rev().skip(1) {
        h.run("undo", json!({})).unwrap();
        assert!(h.doc() == *want);
    }
    for want in &states[1..] {
        h.run("redo", json!({})).unwrap();
        assert!(h.doc() == *want);
    }
    let last = h.doc();
    h.write().unwrap();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
    let mut h = reopen(&path, 5);
    assert!(h.doc() == last, "and its file has it");
    close_all(&mut h.s);
}

/// The copies come back with the drawing in the one step of a restore, and a branch brings its standard with a merge.
#[test]
fn a_restore_and_a_merge_bring_the_libraries() {
    let d = TempDir::new("library-merge");
    let (mut h, path) = saved(&d, 0x50_05);
    let first = h.doc();
    h.run("checkpoint", json!({"name": "First"})).unwrap();
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    h.run("standard", json!({"new": "House"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.coil.prefix", "value": "KM", "level": "standard"})).unwrap();
    let house = h.doc();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    assert!(h.doc().company().is_none());
    let r = raw(&mut h, "merge", json!({"from": "S"})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    assert!(h.doc().libraries() == house.libraries() && h.doc().standard() == house.standard());

    h.run("restore", json!({"checkpoint": "First"})).unwrap();
    assert!(h.doc().libraries() == first.libraries() && h.doc().standard() == first.standard());
    h.run("undo", json!({})).unwrap();
    assert!(h.doc().libraries() == house.libraries());

    // Changed on both sides: one question, with nothing picked.
    raw(&mut h, "branch", json!({"name": "T"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.coil.prefix", "value": "KT", "level": "standard"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.coil.prefix", "value": "KA", "level": "standard"})).unwrap();
    let r = raw(&mut h, "merge", json!({"from": "T", "preview": true})).unwrap();
    let asked = r["conflicts"].as_array().unwrap();
    assert_eq!(asked.len(), 1, "{r}");
    assert!(asked[0]["text"].as_str().unwrap().contains("Standard \"House\""), "{r}");
    let id = asked[0]["id"].as_str().unwrap();
    raw(&mut h, "merge", json!({"from": "T", "choices": {id: "branch"}})).unwrap();
    assert_eq!(h.doc().company().unwrap().values["symbol.coil.prefix"], "KT");
    h.check();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
}

/// A project made from another one has that one's libraries, as they are there, and a paste leaves those of the project.
#[test]
fn a_template_brings_its_libraries_and_a_paste_none() {
    let d = TempDir::new("library-template");
    let (mut h, path) = saved(&d, 0x50_06);
    h.run("standard", json!({"new": "House"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.coil.prefix", "value": "KM", "level": "standard"})).unwrap();
    h.write().unwrap();
    let of_template = h.doc();
    close_all(&mut h.s);
    drop(h);
    let mut s = Session::empty();
    let project = start_from(&mut s, &path, "New job", 7, &Settings::none()).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    assert!(h.doc().libraries() == of_template.libraries() && h.doc().standard() == of_template.standard());
    assert_eq!(h.p(|p| p.ledger.head()), 1, "in the one step");

    let page = h.first_page();
    let k: ecad_model::DeviceId = crate::common::id(&h.run("place", json!({"symbol": "coil", "at": [340, 60]})).unwrap(), "device");
    let handles = h.rep_handles(page, k);
    h.run("copyclip", json!({"handles": handles})).unwrap();
    h.run("pasteclip", json!({"at": [100, 100]})).unwrap();
    assert!(h.doc().libraries() == of_template.libraries());
    close_all(&mut h.s);
}
