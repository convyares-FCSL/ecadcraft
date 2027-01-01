//! Symbols that draw themselves, through the commands: made in one step with what they do, edited, refused where they can't be, and given a kind.

use ecad_electrical::symbols;
use ecad_engine::Persistence;
use ecad_model::objects::behaviour::FunctionKind;
use ecad_model::{Definition, PointKey};
use serde_json::{Value, json};

use super::builder::float;
use crate::common::{H, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

/// A selector of three positions with `closed` for each of its contacts.
fn selector(closed: &[&[u32]], extra: Value) -> Value {
    let way = |(i, closed_in): (usize, &&[u32])| {
        let pole = if closed_in.contains(&1) { "nc" } else { "no" };
        json!({"pole": pole, "points": [format!("c{}-1", i + 1), format!("c{}-2", i + 1)], "closed_in": closed_in})
    };
    let ways: Vec<Value> = closed.iter().enumerate().map(way).collect();
    let figures = json!({"position_names": ["1", "0", "2"], "rest": 1});
    let mut p = float(json!({
        "graphics": [], "points": [],
        "smart": {"contacts": {"at": [0, 0], "spacing": 10, "worked_by": "turn"}},
        "behaviour": {"main": {"kind": "selector", "figures": figures, "ways": ways}},
    }));
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

/// A fuse with its terminal, `count` of them under one feed.
fn bank(count: usize, extra: Value) -> Value {
    let fuse = json!({"graphic": {"kind": "line", "a": [0, 5], "b": [0, -5]}, "more": "repeats"});
    let mut p = float(json!({
        "graphics": [fuse],
        "points": [{"key": "1", "label": "L", "at": [0, 10]}, {"key": "2", "at": [0, -5], "more": "repeats"}],
        "smart": {"repeat": {"spacing": 10, "allowed": {"fewest": 1, "most": 12}, "count": count}},
    }));
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

fn stored(h: &mut H) -> Definition {
    let doc = h.doc();
    symbols::project::project_by_key(&doc, "float1").expect("in the project").def.clone()
}

fn labels(d: &Definition) -> Vec<String> {
    d.connection_points.iter().filter_map(|p| p.label.as_ref().map(ToString::to_string)).collect()
}

#[test]
fn a_switch_is_made_with_what_it_does_in_one_step() {
    let mut h = H::new(4901);
    let before = h.head();
    h.run("symbolnew", selector(&[&[0], &[2], &[1]], json!({}))).unwrap();
    assert_eq!(h.head(), before + 1);
    let d = stored(&mut h);
    assert_eq!(labels(&d), ["13", "14", "23", "24", "31", "32"]);
    assert_eq!((d.behaviour.main.kind, d.behaviour.main.figures.count_positions()), (Some(FunctionKind::Selector), Some(3)));
    h.run("undo", json!({})).unwrap();
    assert!(symbols::project::project_by_key(&h.doc(), "float1").is_none(), "one undo takes all of it back");
}

/// What an edit does not say of its contacts stays, and the picture goes with it.
#[test]
fn a_new_version_that_says_nothing_of_its_contacts_keeps_them() {
    let mut h = H::new(4902);
    h.run("symbolnew", selector(&[&[0], &[2]], json!({}))).unwrap();
    let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
    let mut longer = selector(&[], json!({"definition": id, "name": "Hand, off, auto"}));
    longer.as_object_mut().unwrap().remove("behaviour");
    h.run("symboledit", longer).unwrap();
    let d = stored(&mut h);
    assert_eq!((d.name.to_string().as_str(), labels(&d)), ("Hand, off, auto", ["13", "14", "23", "24"].map(String::from).to_vec()));
}

#[test]
fn what_repeats_is_drawn_as_often_as_it_starts_with() {
    let mut h = H::new(4903);
    h.run("symbolnew", bank(4, json!({}))).unwrap();
    let d = stored(&mut h);
    assert_eq!((labels(&d), d.graphics.len()), (["L", "1", "2", "3", "4"].map(String::from).to_vec(), 4));
    let made = h.run("place", json!({"symbol": "float1", "at": [100, 100]})).unwrap();
    assert!(made.get("device").is_some(), "{made}");
    assert_eq!(h.doc().connection_points().len(), 5, "a terminal of each");
}

#[test]
fn what_can_not_go_on_is_refused_in_words() {
    let mut h = H::new(4904);
    let before = h.head();
    let typed = |key: &str| json!([{"key": "1", "at": [0, 10]}, {"key": "2", "at": [0, -5], "more": "repeats"}, {"key": key, "at": [50, 0]}]);
    let repeat = |spacing: f64| json!({"repeat": {"spacing": spacing, "allowed": [9, 15, 25], "count": 9}});
    for (given, says) in [
        (bank(3, json!({"points": typed("2-2")})), "2-2"),
        (bank(3, json!({"smart": repeat(7.0)})), "grid"),
        (bank(3, json!({"smart": {}})), "how it repeats"),
        (bank(13, json!({})), "starts with 13"),
        (bank(3, json!({"smart": {"repeat": "often"}})), "could not be read"),
        (selector(&[&[0]], json!({"behaviour": {"main": {"kind": "no such"}}})), "could not be read"),
        (selector(&[&[7]], json!({})), "position"),
    ] {
        let why = h.run("symbolnew", given).unwrap_err().to_string();
        assert!(why.contains(says), "{says}: {why}");
    }
    assert_eq!(h.head(), before, "nothing was written");
    h.run("symbolnew", bank(9, json!({"smart": repeat(5.0)}))).unwrap();
}

/// A kind given in the simulation says what the contacts do that the symbol draws, and can't lose one.
#[test]
fn a_kind_given_to_it_has_to_say_every_contact() {
    let mut h = H::new(4905);
    h.run("symbolnew", selector(&[&[0], &[2]], json!({}))).unwrap();
    let way = |ends: [&str; 2], closed: u32| json!({"pole": "no", "points": ends, "closed_in": [closed]});
    let kind = |ways: Vec<Value>| json!({"symbol": "float1", "kind": {"is": "selector", "positions": 3, "ways": ways}});
    let why = h.run("givekind", kind(vec![way(["13", "14"], 0)])).unwrap_err().to_string();
    assert!(why.contains("2 contacts"), "{why}");
    h.run("givekind", kind(vec![way(["13", "14"], 2), way(["23", "24"], 0)])).unwrap();
    let d = stored(&mut h);
    assert_eq!(
        d.behaviour.main.ways.first().map(|w| (w.points.clone(), w.closed_in.clone())),
        Some((vec![PointKey::def("c1-1"), PointKey::def("c1-2")], vec![2]))
    );
    assert_eq!(labels(&d), ["13", "14", "23", "24"]);
}

/// Saved and opened again, each symbol has the same hash and the same picture, and what the edit recorded has no picture in it.
#[test]
fn a_project_opens_again_with_the_same_hashes_and_pictures() {
    let dir = std::env::temp_dir().join(format!("ecad-smart-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("smart.ecadproj").to_string_lossy().into_owned();
    let mut h = H::new(4906);
    h.run("symbolnew", selector(&[&[0], &[2], &[1]], json!({}))).unwrap();
    h.run("symbolnew", bank(4, json!({"key": "bank", "name": "Fuse bank"}))).unwrap();
    h.run("place", json!({"symbol": "bank", "at": [100, 100]})).unwrap();
    let all = |h: &mut H| {
        let doc = h.doc();
        let of = |(id, d): (&ecad_model::DefinitionId, &Definition)| {
            (*id, ecad_file::definition_hash(d).unwrap(), d.origin.clone(), d.graphics.clone(), d.connection_points.clone())
        };
        doc.definitions().iter().filter(|(_, d)| d.smart.is_some()).map(of).collect::<Vec<_>>()
    };
    let before = all(&mut h);
    assert_eq!(before.len(), 2);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    h.close_all();
    let mut again = reopen(&path, 4907);
    assert_eq!(all(&mut again), before);
    for (_, hash, origin, ..) in &before {
        assert_eq!(origin.as_ref().map(|o| o.content_hash), Some(*hash));
    }
    again.run("undo", json!({})).unwrap();
    again.run("redo", json!({})).unwrap();
    assert_eq!(all(&mut again), before);
    again.close_all();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Two branches each change one fuse bank. What is merged is what each was drawn of: whichever is kept, its picture is the one that comes of it.
#[test]
fn a_merge_joins_what_symbols_are_made_of_and_never_their_pictures() {
    let d = TempDir::new("smart-merge");
    let (mut h, path) = saved(&d, 4908);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    h.run("place", json!({"symbol": "float1", "at": [300, 100]})).unwrap();
    let edit = |h: &mut H, count: usize| {
        let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
        raw(h, "symboledit", bank(count, json!({"definition": id, "update": "none"}))).unwrap();
    };
    raw(&mut h, "branch", json!({"name": "B", "switch": false})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "B"})).unwrap();
    edit(&mut h, 5);
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    edit(&mut h, 7);
    raw(&mut h, "merge", json!({"from": "B"})).unwrap();
    let doc = h.doc();
    let mut counts: Vec<usize> = Vec::new();
    for s in doc.definitions().values().filter(|s| s.smart.is_some()) {
        let mut again = s.clone();
        again.draw_itself();
        assert_eq!((&again.graphics, &again.connection_points), (&s.graphics, &s.connection_points), "{}", s.name);
        counts.push(s.smart.as_ref().and_then(|m| m.repeat.as_ref()).map_or(0, |r| r.count));
        assert_eq!(s.connection_points.len(), 1 + counts.last().unwrap(), "its feed and a terminal of each");
    }
    counts.sort_unstable();
    assert!(counts.contains(&3) && (counts.contains(&5) || counts.contains(&7)), "{counts:?}");
    h.close_all();
    verify(&path);
}
