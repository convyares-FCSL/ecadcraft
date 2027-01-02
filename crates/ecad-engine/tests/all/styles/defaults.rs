//! `setdefault`, the one writer for the Standard page and the
//! inspector. Table-driven over the whole registry: each level each entry allows writes the value
//! the registry reads back at that level, in one undoable transaction; reset falls back one
//! level; a level the entry does not allow is refused with the levels it does. Also the read-only
//! helpers `chain` and `users`.

use crate::common::{H, id};

use ecad_electrical::defaults::{self};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_model::registry::{Entry, Kind, Level, Scope, Source};
use ecad_model::{DeviceId, PageId, RepresentationId};
use serde_json::{Value, json};

const SEED: u64 = 42;

/// A valid value for `entry` that is not its built-in, as typed (`None` for a one-word choice).
/// The device group whose rating-line template `key` is.
fn template_group(key: &str) -> Option<ecad_model::objects::devices::DeviceGroup> {
    use ecad_model::Word;
    let w = ["rating.template.", "rating.single_line."].iter().find_map(|p| key.strip_prefix(p))?;
    <ecad_model::objects::devices::DeviceGroup as Word>::ALL.iter().copied().find(|g| g.word() == w)
}

fn other_value(e: &Entry) -> Option<String> {
    let builtin = ecad_model::registry::Resolved { value: e.builtin(), from: Source::Builtin }.text();
    // A rating-line template: its group's fields in reverse order (a group with one field has only
    // its built-in template).
    if let Some(g) = template_group(e.key) {
        let words: Vec<&str> = g.rating_fields().iter().rev().map(|f| f.word).collect();
        let v = words.join(", ");
        return (e.parse(&v).is_some() && v != builtin).then_some(v);
    }
    let candidates: Vec<String> = match e.kind {
        Kind::Length { min, max } | Kind::Number { min, max } => vec![format!("{max}"), format!("{min}")],
        Kind::Choice(words) => words.iter().map(|w| w.to_string()).collect(),
        Kind::Flag => ecad_model::naming::words::FLAG_WORDS.iter().map(|w| w.to_string()).collect(),
        Kind::Text { .. } | Kind::Parsed { .. } => {
            [
                "ZZ",
                "X",
                "Y",
                "1,N,3",
                "1,2,3",
                // What the incoming supply is protected at, as it is stored.
                "32 A",
                "1,2",
                "A,B",
                "none",
                "rev, date, description",
                "rev@12, description",
                // The order of the cover's blocks.
                "revisions 1, structure_tags 1; notes 1, wire_colours 1; symbol_legend",
                "Plex",
                "-",
                // A bundling factor.
                "0.8",
                // The BOM page's columns.
                "tag, description, qty",
                // The cable lists' columns.
                "tag, description, length",
                "description, cables",
                // The BOM's rating columns.
                "current, power",
                // A panel size, a size list and an outer diameter table.
                "800x1000x300",
                "45x45",
                "40x60, 60x80",
                // The minimum size of a potential's wires, as it is stored.
                "24V = 0.75",
                "1.5=2.9",
                // An incoming supply.
                "24 V DC",
                // A connector type.
                "m12a",
                // A user field column.
                "device.user_1",
                // A wire number.
                "{page}-{n}",
                // The cover's blocks in another order.
                "symbol_legend; notes 1, wire_colours 1; revisions 2, structure_tags 1",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect()
        }
        // A style choice takes another built-in style of its catalogue.
        Kind::Style(cat) => cat.builtins.iter().map(|b| b.id.to_string()).collect(),
    };
    candidates.into_iter().find(|c| e.parse(c).is_some() && !c.eq_ignore_ascii_case(&builtin))
}

/// A project with a coil: its page, component and symbol.
fn fixture() -> (H, PageId, DeviceId, RepresentationId) {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let r = h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let c: DeviceId = id(&r, "device");
    let item: ecad_model::ItemId = id(&r, "item");
    let rep = h.p(|p| p.ledger.document().representation_of_item(item).map(|(r, _)| r)).unwrap();
    (h, page, c, rep)
}

/// The levels a call can name, with the target, the scope to read at and the source the value
/// then comes from.
fn targets(page: PageId, c: DeviceId, rep: RepresentationId, doc: &ecad_model::Document) -> Vec<(Level, Target, Scope, Source)> {
    vec![
        (Level::Project, Target::Project, Scope::project(), Source::Project),
        (Level::Page, Target::Page(page), Scope::page(page), Source::Page),
        (Level::Object, Target::Device(c), Scope { page: Some(page), component: Some(c), ..Scope::project() }, Source::Object),
        (Level::Object, Target::Symbol(rep), Scope::symbol(doc, rep), Source::Symbol),
    ]
}

/// The params naming `t`.
fn target_json(t: Target) -> Value {
    match t {
        Target::Project => json!({}),
        Target::Page(p) => json!({"page": p.hex()}),
        Target::Device(c) => json!({"device": c.hex()}),
        Target::Wire(c) => json!({"wire": c.hex()}),
        Target::Symbol(r) => json!({"representation": r.hex()}),
    }
}

fn call(key: &str, level: Level, target: &Value, value: Option<&str>) -> Value {
    let mut p = target.clone();
    p["key"] = json!(key);
    p["level"] = json!(default_cmds::level_word(level));
    match value {
        Some(v) => p["value"] = json!(v),
        None => p["reset"] = json!(true),
    }
    p
}

/// The whole registry, on the document (no session, so it stays fast): each level each entry
/// allows writes what the registry reads back there; reset falls back; a level it does not allow
/// is refused with the levels it does.
#[test]
fn every_allowed_level_of_every_entry_writes_reads_back_and_resets() {
    let (mut h, page, c, rep) = fixture();
    let doc = h.doc();
    let mut written = 0;
    for e in ecad_drawing_style::REGISTRY.entries() {
        let Some(value) = other_value(e) else {
            // A one-word choice, or a style choice whose catalogue has one built-in style:
            // only its built-in exists.
            // A catalogue with no built-in styles (rating tables) has none to choose.
            let single = |c: &ecad_model::registry::styles::Catalogue| c.builtins.len() <= 1;
            let one_field = template_group(e.key).is_some_and(|g| g.rating_fields().len() == 1);
            assert!(
                matches!(e.kind, Kind::Choice(w) if w.len() == 1) || matches!(e.kind, Kind::Style(c) if single(c)) || one_field,
                "{}: no test value",
                e.key
            );
            continue;
        };
        let stored = ecad_electrical::styles::commands::defaults::json_stored_text(e, &json!(value)).unwrap_or_else(|m| panic!("{}: {m}", e.key));
        for (level, target, scope, source) in targets(page, c, rep, &doc) {
            let base = ecad_model::registry::resolve(&doc, e, scope);
            let ops = default_cmds::ops(&doc, e, level, target, Some(stored.clone()));
            if !e.allows(level) {
                let m = ops.expect_err(&format!("{} at {level:?}", e.key)).to_string();
                assert!(m.contains("cannot be set at") && m.contains(default_cmds::level_word(level)), "{}: {m}", e.key);
                continue;
            }
            let ops = ops.unwrap_or_else(|m| panic!("{} at {level:?}: {m}", e.key));
            assert_eq!(ops.len(), 1, "{} at {level:?}: one op", e.key);
            let mut d = doc.clone();
            for op in &ops {
                op.apply(&mut d).unwrap();
            }
            let got = ecad_model::registry::resolve(&d, e, scope);
            assert_eq!(got.from, source, "{} at {level:?}", e.key);
            assert_eq!(got.text(), e.parse(&value).map(|x| ecad_model::registry::Resolved { value: x, from: source }.text()).unwrap(), "{}", e.key);
            assert!(default_cmds::ops(&d, e, level, target, Some(stored.clone())).unwrap().is_empty(), "{}: again, nothing", e.key);
            let reset = default_cmds::ops(&d, e, level, target, None).unwrap();
            for op in &reset {
                op.apply(&mut d).unwrap();
            }
            assert_eq!(ecad_model::registry::resolve(&d, e, scope), base, "{} at {level:?}: reset falls back", e.key);
            written += 1;
        }
    }
    assert!(written > 40, "only {written} levels written");
}

/// Through the command: one transaction per call, reset is one more, undo takes it back; for a
/// project property, a project setting, a page and a symbol.
#[test]
fn setdefault_is_one_undoable_transaction() {
    let (mut h, page, c, rep) = fixture();
    let doc = h.doc();
    let t = targets(page, c, rep, &doc);
    for (key, value, (level, target, scope, source)) in
        [("text.run.gap", "20", t[0]), ("wiring.label_rule", "each", t[0]), ("text.tag.show", "no", t[1]), ("text.tag.show", "first", t[3])]
    {
        let e = ecad_drawing_style::REGISTRY.find(key).unwrap();
        let d0 = h.doc();
        let base = ecad_model::registry::resolve(&d0, e, scope);
        let head = h.head();
        let v = h.run("setdefault", call(key, level, &target_json(target), Some(value))).unwrap();
        assert_eq!((v["changed"].clone(), v["from"].clone(), h.head()), (json!(true), json!(source.as_str()), head + 1), "{key}");
        let again = h.run("setdefault", call(key, level, &target_json(target), Some(value))).unwrap();
        assert_eq!((again["changed"].clone(), h.head()), (json!(false), head + 1), "{key}: nothing recorded");
        h.run("setdefault", call(key, level, &target_json(target), None)).unwrap();
        assert_eq!(h.head(), head + 2, "{key}: reset is one transaction");
        assert_eq!(ecad_model::registry::resolve(&h.doc(), e, scope), base, "{key}");
        h.cmdline("u");
        assert_eq!(ecad_model::registry::resolve(&h.doc(), e, scope).from, source, "{key}: undo");
        let last = h.p(|p| p.ledger.log().iter().rev().nth(1).map(|t| t.label.clone()));
        assert_eq!(last.as_deref().map(ecad_electrical::commands::step_words::words_of), Some(format!("Default {}", e.label).as_str()));
    }
    h.check();
}

#[test]
fn refusals_say_why_and_name_the_allowed_levels() {
    let (mut h, _, _, _) = fixture();
    let head = h.head();
    // Run gaps: project only; the standard level needs a standard.
    let m = h.run("setdefault", json!({"key": "text.run.gap", "level": "page", "value": 3})).unwrap_err();
    assert!(m.contains("cannot be set at page level") && m.contains("It can be set at: project"), "{m}");
    let m = h.run("setdefault", json!({"key": "text.run.gap", "level": "standard", "value": 3})).unwrap_err();
    assert_eq!(m, default_cmds::STANDARD_READ_ONLY);
    for (params, words) in [
        (json!({"key": "text.run.gap", "value": 101}), "length from 0 to 100"),
        (json!({"key": "text.run.gap", "value": "NaN"}), "length"),
        (json!({"key": "text.run.gap"}), "reset: true"),
        (json!({"key": "text.run.gap", "value": 3, "reset": true}), "not both"),
        (json!({"key": "text.nope", "value": 3}), "No default"),
        (json!({"key": "text.run.gap", "level": "sideways", "value": 3}), "`level` must be one of"),
        (json!({"key": "text.tag.show", "level": "object", "value": "off"}), "needs a `device`"),
        (json!({"key": "symbol.coil.prefix", "value": "K1"}), "A prefix is 1 to"),
        (json!({"key": "symbol.coil.prefix", "value": &"x".repeat(10_000)}), "letters"),
        (json!({"key": "text.font", "value": "a\u{7}b"}), "control characters"),
        (json!({"key": "text.tag.show", "level": "object", "device": "zz", "value": "off"}), "No device"),
    ] {
        let m = h.run("setdefault", params.clone()).unwrap_err();
        assert!(m.contains(words), "{params}: {m}");
    }
    assert_eq!(h.head(), head, "refusals record nothing");
}

#[test]
fn a_prefix_goes_to_the_tag_settings_and_counts_its_devices() {
    let (mut h, _, _, _) = fixture();
    h.run("place", json!({"symbol": "no", "at": [150, 100]})).unwrap();
    h.run("place", json!({"symbol": "fuse", "at": [200, 100]})).unwrap();
    let e = ecad_drawing_style::REGISTRY.find("symbol.coil.prefix").unwrap();
    // Two K devices (the coil and the NO contact), not the fuse.
    assert_eq!(defaults::users(&h.doc(), e), 2);
    h.run("setdefault", json!({"key": e.key, "value": "-q"})).unwrap();
    let d = h.doc();
    assert_eq!(
        d.settings().prefix_of(ecad_electrical::symbols::catalogue::by_key("coil").unwrap().symbol()).map(|p| p.as_str()),
        Some("Q"),
        "as Tag Settings writes it"
    );
    assert!(!d.display().contains_key(e.key), "never a project property too");
    assert_eq!(ecad_model::registry::resolve(&d, e, Scope::project()).from, Source::Project);
    // The chain: built-in K, the standard (no value of its own), the project's Q.
    let chain = ecad_model::registry::chain(&d, e, Scope::project());
    let words: Vec<(Source, Option<String>)> =
        chain.iter().map(|(s, v)| (*s, v.map(|v| ecad_model::registry::Resolved { value: v, from: *s }.text()))).collect();
    assert_eq!(words, vec![(Source::Builtin, Some("K".into())), (Source::Standard, None), (Source::Project, Some("Q".into()))]);
    h.run("setdefault", json!({"key": e.key, "reset": true})).unwrap();
    assert!(!h.doc().settings().prefix_of(ecad_electrical::symbols::catalogue::by_key("coil").unwrap().symbol()).is_some());
}

#[test]
fn the_chain_shows_a_level_that_holds_a_value_or_is_allowed() {
    let (mut h, page, c, rep) = fixture();
    let show = ecad_drawing_style::REGISTRY.find("text.tag.show").unwrap();
    let height = ecad_drawing_style::REGISTRY.find("text.run.gap").unwrap();
    let doc = h.doc();
    let at = Scope::symbol(&doc, rep);
    let levels = |e: &Entry, d: &ecad_model::Document| ecad_model::registry::chain(d, e, at).iter().map(|(s, _)| *s).collect::<Vec<_>>();
    assert_eq!(levels(show, &doc), vec![Source::Builtin, Source::Standard, Source::Project, Source::Page, Source::Object, Source::Symbol]);
    // A height has no page level.
    assert!(!levels(height, &doc).contains(&Source::Page));
    let _ = c;
    h.run("setdefault", json!({"key": show.key, "level": "page", "page": page.hex(), "value": "no"})).unwrap();
    let d = h.doc();
    let chain = ecad_model::registry::chain(&d, show, at);
    assert_eq!(chain.iter().find(|(s, _)| *s == Source::Page).and_then(|(_, v)| *v), Some(ecad_model::registry::Value::Choice("no")));
    assert_eq!(ecad_model::registry::resolve(&d, show, at).from, Source::Page);
}
