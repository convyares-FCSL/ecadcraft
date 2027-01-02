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

// ---------------------------------------------------------------- what one placed symbol draws

use ecad_model::{ConnectionPointId, Document, Pt, RepresentationId, Subject};

/// The one placed symbol of the device with tag `tag`, or the nth of them.
fn copy_of(doc: &Document, tag: &str, n: usize) -> RepresentationId {
    let (id, _) = doc.devices().iter().find(|(_, d)| d.tag.text().is_some_and(|t| t.as_str() == tag)).unwrap_or_else(|| panic!("{tag}"));
    doc.representations_of(Subject::Device(*id)).nth(n).unwrap().0
}

/// Where each point of `rep` stands on its page, by its key.
fn places(doc: &Document, rep: RepresentationId) -> Vec<(ConnectionPointId, String, Pt)> {
    let r = &doc.representations()[&rep];
    let (_, at) = ecad_electrical::devices::tags::rep_definition(doc, r).unwrap();
    let of = |(t, p): (ConnectionPointId, Pt)| (t, doc.connection_points()[&t].key.as_ref().unwrap().to_string(), at.apply(p));
    doc.points_of_symbol(r).into_iter().map(of).collect()
}

fn place(h: &mut H, symbol: &str, tag: &str, at: (f64, f64)) -> RepresentationId {
    h.run("place", json!({"symbol": symbol, "at": [at.0, at.1], "tag": tag})).unwrap();
    copy_of(&h.doc(), tag, 0)
}

fn draws(h: &mut H, copy: RepresentationId, what: Value) -> Result<Value, String> {
    let mut p = json!({"copy": copy.hex()});
    p.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
    h.run("symboldraws", p)
}

fn sound(h: &mut H) {
    let doc = h.doc();
    doc.check_index().unwrap();
    doc.check().unwrap();
}

#[test]
fn one_placed_symbol_draws_more_and_the_others_stay() {
    let mut h = H::new(4910);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let a = place(&mut h, "float1", "-F91", (300.0, 100.0));
    let b = place(&mut h, "float1", "-F92", (500.0, 100.0));
    let head = h.head();
    draws(&mut h, a, json!({"count": 5})).unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    let doc = h.doc();
    assert_eq!((places(&doc, a).len(), places(&doc, b).len()), (6, 4));
    sound(&mut h);
    h.run("undo", json!({})).unwrap();
    assert_eq!(places(&h.doc(), a).len(), 4);
    sound(&mut h);
    h.run("redo", json!({})).unwrap();
    assert_eq!(places(&h.doc(), a).len(), 6);
    assert!(draws(&mut h, a, json!({"count": 13})).unwrap_err().contains("may have 1-12"));
    draws(&mut h, a, json!({"count": 3})).unwrap();
    assert!(h.doc().representations()[&a].draws.is_empty(), "as its symbol starts is not stored");
    sound(&mut h);
}

#[test]
fn a_lower_number_never_drops_a_wire() {
    let mut h = H::new(4911);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let a = place(&mut h, "float1", "-F91", (300.0, 100.0));
    let third = places(&h.doc(), a).into_iter().find(|(_, key, _)| key == "2-3").unwrap().2;
    h.run("wire", json!({"points": [[third.x, third.y], [third.x, third.y - 30.0]]})).unwrap();
    let before = h.doc().clone();
    let why = draws(&mut h, a, json!({"count": 2})).unwrap_err();
    assert!(why.contains("2-3") && why.contains("removed"), "{why}");
    assert_eq!(h.doc().clone(), before, "nothing was changed");
    draws(&mut h, a, json!({"count": 6})).unwrap();
    assert_eq!((h.doc().wires().len(), h.doc().routes().len()), (before.wires().len(), before.routes().len()));
    // A wire from one bank to another is named.
    let b = place(&mut h, "float1", "-F92", (300.0, 40.0));
    let (from, to) = (places(&h.doc(), a)[1].2, places(&h.doc(), b)[0].2);
    h.run("wire", json!({"points": [[from.x, from.y], [from.x, 75], [to.x, 75], [to.x, to.y]]})).unwrap();
    let fed = h.doc().wires().len();
    assert!(fed > before.wires().len(), "a wire");
    let second = places(&h.doc(), a).into_iter().find(|(_, key, _)| key == "2-2").unwrap();
    h.run("wire", json!({"points": [[second.2.x, second.2.y], [second.2.x, 70], [to.x + 90.0, 70]]})).unwrap();
    assert!(draws(&mut h, a, json!({"count": 1})).unwrap_err().contains("is attached to it"));
    sound(&mut h);
}

#[test]
fn contacts_are_drawn_by_their_numbers_and_keep_their_points() {
    let mut h = H::new(4912);
    h.run("symbolnew", selector(&[&[0], &[2], &[1]], json!({}))).unwrap();
    let a = place(&mut h, "float1", "-S91", (300.0, 100.0));
    draws(&mut h, a, json!({"contacts": [1, 3]})).unwrap();
    let doc = h.doc();
    let keys: Vec<String> = places(&doc, a).into_iter().map(|(_, k, _)| k).collect();
    assert_eq!(keys.iter().collect::<std::collections::BTreeSet<_>>(), ["c1-1", "c1-2", "c3-1", "c3-2"].map(String::from).iter().collect());
    sound(&mut h);
    assert!(draws(&mut h, a, json!({"contacts": []})).unwrap_err().contains("none of its contacts"));
    assert!(draws(&mut h, a, json!({"contacts": [4]})).unwrap_err().contains("its symbol has 3"));
    draws(&mut h, a, json!({"contacts": [1, 2, 3]})).unwrap();
    assert!(h.doc().representations()[&a].draws.is_empty());
    sound(&mut h);
}

/// Where a contact is closed is its device's: every copy of it follows, and no other device does.
#[test]
fn a_contact_is_closed_elsewhere_on_one_device() {
    let mut h = H::new(4913);
    h.run("symbolnew", selector(&[&[0], &[2]], json!({}))).unwrap();
    let a = place(&mut h, "float1", "-S91", (300.0, 100.0));
    let b = place(&mut h, "float1", "-S92", (500.0, 100.0));
    let names = |h: &mut H, rep| {
        let doc = h.doc();
        let (d, _) = ecad_electrical::devices::tags::rep_definition(&doc, &doc.representations()[&rep]).unwrap();
        let text =
            |g: &ecad_model::Graphic| if let ecad_model::Primitive::Text { value, at, .. } = &g.shape { Some((value.clone(), at.y)) } else { None };
        d.graphics.iter().filter_map(text).filter(|(_, y)| *y < 0.0).map(|(v, _)| v).collect::<Vec<_>>()
    };
    assert_eq!(names(&mut h, a), ["1", "2"]);
    draws(&mut h, a, json!({"closed_in": {"1": [0, 2]}})).unwrap();
    assert_eq!((names(&mut h, a), names(&mut h, b)), (vec!["1 2".to_string(), "2".into()], vec!["1".to_string(), "2".into()]));
    sound(&mut h);
    assert!(draws(&mut h, a, json!({"closed_in": {"1": [3]}})).unwrap_err().contains("3 positions"));
    assert!(draws(&mut h, a, json!({"closed_in": {"5": [0]}})).unwrap_err().contains("no contact 5"));
    draws(&mut h, a, json!({"closed_in": {"1": [0]}})).unwrap();
    let doc = h.doc();
    let Subject::Device(d) = doc.representations()[&a].subject else { panic!() };
    assert!(doc.devices()[&d].behaviour.is_none(), "as its symbol says is not stored");
}

/// What is drawn of a placed symbol is there again after closing, and its copy on the page has it too.
#[test]
fn what_is_drawn_is_there_after_closing_and_in_a_copy_of_the_page() {
    let d = TempDir::new("smart-draws");
    let (mut h, path) = saved(&d, 4914);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let a = place(&mut h, "float1", "-F91", (300.0, 100.0));
    draws(&mut h, a, json!({"count": 7})).unwrap();
    let pages = h.doc().pages().len();
    h.run("duplicatepage", json!({})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.pages().len(), pages + 1);
    let sevens = doc.representations().values().filter(|r| r.draws.count == Some(7)).count();
    assert_eq!(sevens, 2, "the copy of the page draws seven too");
    sound(&mut h);
    let was = h.doc();
    h.close_all();
    verify(&path);
    let mut h = reopen(&path, 4918);
    assert_eq!(h.doc(), was);
    assert_eq!(places(&h.doc(), a), places(&was, a));
    sound(&mut h);
}

/// A symbol edited while copies draw other numbers: each keeps its own as far as the new version has it.
#[test]
fn a_new_version_leaves_each_copy_its_number() {
    let mut h = H::new(4915);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let a = place(&mut h, "float1", "-F91", (300.0, 100.0));
    draws(&mut h, a, json!({"count": 6})).unwrap();
    let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
    let mut wider = bank(3, json!({"definition": id, "update": "all"}));
    wider["smart"]["repeat"]["spacing"] = json!(20);
    h.run("symboledit", wider).unwrap();
    let doc = h.doc();
    assert_eq!((places(&doc, a).len(), doc.representations()[&a].draws.count), (7, Some(6)));
    sound(&mut h);
}

// ---------------------------------------------------------------- what an edit works out again

/// How many pictures each of three edits works out, in a project with `copies` devices that each have a symbol of their own number and two switches.
fn worked_out(copies: usize, seed: u64) -> [u64; 3] {
    let mut h = H::new(seed);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let mut switch = selector(&[&[0], &[2]], json!({}));
    (switch["key"], switch["name"]) = (json!("float2"), json!("Hand off auto"));
    h.run("symbolnew", switch).unwrap();
    // What is counted is the three edits below; these only make the project.
    let mut put = |cmd: &str, params: Value| h.run_in_a_row(cmd, params).unwrap();
    for n in 0..copies {
        let (y, switch) = (100.0 + 60.0 * n as f64, format!("-S{}", 100 + n));
        let bank = put("place", json!({"symbol": "float1", "at": [300.0, y], "tag": format!("-F{}", 100 + n)}));
        put("symboldraws", json!({"copy": bank["representation"], "count": 4 + n % 5}));
        let first = put("place", json!({"symbol": "float2", "at": [600.0, y], "tag": switch}));
        put("place", json!({"symbol": "float2", "at": [800.0, y], "tag": switch}));
        put("symboldraws", json!({"copy": first["representation"], "closed_in": {"1": [0, 2]}}));
    }
    h.check();
    let doc = h.doc();
    let (bank, switch) = (copy_of(&doc, "-F100", 0), copy_of(&doc, "-S100", 0));
    assert!(doc.representations_of(doc.representations()[&switch].subject).count() > 1, "a switch is drawn twice");
    drop(doc);
    let count = |h: &mut H, edit: &mut dyn FnMut(&mut H)| {
        let before = h.doc().pictures_worked_out();
        edit(h);
        h.doc().pictures_worked_out() - before
    };
    [
        count(&mut h, &mut |h| drop(h.run("wire", json!({"points": [[200, 20], [260, 20]]})).unwrap())),
        count(&mut h, &mut |h| drop(draws(h, bank, json!({"count": 11})).unwrap())),
        count(&mut h, &mut |h| drop(draws(h, switch, json!({"closed_in": {"2": [1]}})).unwrap())),
    ]
}

#[test]
fn an_edit_works_out_its_own_pictures_however_large_the_project() {
    let (small, large) = (worked_out(4, 4916), worked_out(40, 4917));
    println!("pictures worked out (a wire, a number, a contact's positions): {small:?} and {large:?}");
    assert_eq!(small, large);
    assert_eq!(small[..2], [0, 1]);
    assert!(small[2] <= 2, "only the copies of that device: {small:?}");
}

/// One branch gives a bank another number, the other closes a switch's contact elsewhere: a merge has both.
#[test]
fn a_merge_joins_what_placed_symbols_draw() {
    let d = TempDir::new("smart-draws-merge");
    let (mut h, path) = saved(&d, 4919);
    h.run("symbolnew", bank(3, json!({}))).unwrap();
    let mut switch = selector(&[&[0], &[2]], json!({}));
    (switch["key"], switch["name"]) = (json!("float2"), json!("Hand off auto"));
    h.run("symbolnew", switch).unwrap();
    let f = place(&mut h, "float1", "-F91", (300.0, 100.0));
    let s = place(&mut h, "float2", "-S91", (500.0, 100.0));
    raw(&mut h, "branch", json!({"name": "B", "switch": false})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "B"})).unwrap();
    draws(&mut h, s, json!({"contacts": [2], "closed_in": {"2": [0, 2]}})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    draws(&mut h, f, json!({"count": 6})).unwrap();
    raw(&mut h, "merge", json!({"from": "B"})).unwrap();
    let doc = h.doc();
    assert_eq!((places(&doc, f).len(), places(&doc, s).len()), (7, 2));
    let Subject::Device(switch) = doc.representations()[&s].subject else { panic!() };
    assert_eq!(doc.devices()[&switch].behaviour.as_ref().unwrap().main.closed_in, [(2, vec![0, 2])].into());
    sound(&mut h);
    h.close_all();
    verify(&path);
}

/// Two copies of one device that show the same points: one draws fewer, and the other keeps its own.
#[test]
fn a_copy_that_draws_less_takes_no_point_from_another() {
    let mut h = H::new(4920);
    h.run("symbolnew", selector(&[&[0], &[2]], json!({}))).unwrap();
    let a = place(&mut h, "float1", "-S91", (300.0, 100.0));
    h.run("place", json!({"symbol": "float1", "at": [500, 100], "tag": "-S91"})).unwrap();
    let doc = h.doc();
    let b = doc.representations_of(doc.representations()[&a].subject).map(|(id, _)| id).find(|id| *id != a).unwrap();
    let before = places(&doc, b);
    draws(&mut h, a, json!({"contacts": [1]})).unwrap();
    assert_eq!((places(&h.doc(), a).len(), places(&h.doc(), b)), (2, before.clone()));
    sound(&mut h);
    draws(&mut h, a, json!({"contacts": [1, 2]})).unwrap();
    assert_eq!((places(&h.doc(), a).len(), places(&h.doc(), b)), (4, before));
    sound(&mut h);
}
