//! MCP contract: `textstyle`, `textplace` and
//! `defaults` through `execute`: each write records one transaction by `Author::Agent(<client>)`;
//! the reads answer with writes off and record nothing; the
//! property commands refuse `text.` keys.

use ecad_model::{Author, Op};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client, reader};

const SEED: u64 = 0x0E_CAD0_0031;

/// Run a write and check it recorded exactly one transaction by the agent; returns the reply.
fn one_by_agent(c: &mut Client, command: &str, params: Value) -> Value {
    let before = c.log().len();
    let r = c.exec(command, params.clone());
    let log = c.log();
    assert_eq!(log.len(), before + 1, "{command} {params}: {r}");
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()));
    r
}

#[test]
fn textstyle_writes_one_transaction_by_the_agent_and_reads_with_writes_off() {
    let mut c = writer(SEED);
    let r = one_by_agent(&mut c, "textstyle", json!({"kind": "tag", "height": 3}));
    assert_eq!(r["changed"], json!(true));
    let tag = r["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "tag").unwrap().clone();
    assert_eq!((tag["height"].as_f64(), tag["weight"].as_str(), tag["default"].as_bool()), (Some(3.0), Some("bold"), Some(false)), "{tag}");
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.label, "Text styles");
    assert!(
        // The tag text style's record, at project level.
        matches!(last.ops.as_slice(), [Op::SetStyle { catalogue, id, after: Some(r), .. }] if *catalogue == ecad_model::StyleCatalogue::Text && id.text() == "tag" && r.body.entry("height").as_deref() == Some("3")),
        "{:?}",
        last.ops
    );
    // The font, and the wire label height in the wiring setting.
    one_by_agent(&mut c, "textstyle", json!({"font": "X"}));
    assert_eq!(c.doc().display().get("text.font").map(String::as_str), Some("X"));
    one_by_agent(&mut c, "textstyle", json!({"kind": "wire_label", "height": 2}));
    assert!(matches!(c.log().last().unwrap().ops.as_slice(), [Op::SetProjectSettings { .. }]));
    assert_eq!(c.doc().settings().wiring.label_height, Some(2.0));
    assert!(!c.doc().display().contains_key("text.wire_label.height"));
    // Several fields: one transaction.
    one_by_agent(&mut c, "textstyle", json!({"kind": "tag", "height": null, "weight": "regular"}));
    // Several kinds (the Text section's OK): one transaction.
    one_by_agent(&mut c, "textstyle", json!({"kinds": [{"kind": "point_label", "height": 2}, {"kind": "location", "weight": "bold"}]}));
    let d = c.doc();
    // Each kind's text style record.
    let field = |kind: &str, f: &str| {
        d.styles()
            .get(&ecad_model::StyleCatalogue::Text)
            .and_then(|m| m.get(&ecad_model::StyleRef::Builtin(kind.into())))
            .and_then(|r| r.body.entry(f))
    };
    assert_eq!((field("point_label", "height").as_deref(), field("location", "weight").as_deref()), (Some("2"), Some("bold")));
    let m = c.refused("execute", json!({"command": "textstyle", "params": {"kinds": [{"height": 2}]}}));
    assert!(m.contains("height, weight and show need a kind."), "{m}");
    // The same value again writes nothing.
    let n = c.log().len();
    assert_eq!(c.exec("textstyle", json!({"kind": "tag", "weight": "regular"}))["changed"], json!(false));
    assert_eq!(c.log().len(), n);
    // The read form records nothing.
    let read = c.exec("textstyle", json!({}));
    assert_eq!(read["font"], json!("X"));
    assert!(read["drawn_with"].is_string(), "{read}");
    assert_eq!(c.log().len(), n);

    let mut r = reader();
    let n = r.log().len();
    let read = r.exec("textstyle", json!({}));
    let tag = read["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "tag").unwrap().clone();
    assert_eq!((tag["height"].as_f64(), tag["default"].as_bool()), (Some(2.5), Some(true)), "{read}");
    assert_eq!(r.log().len(), n);
}

#[test]
fn textstyle_refusals_write_nothing() {
    let mut c = writer(SEED);
    let n = c.log().len();
    for (p, words) in [
        (json!({"kind": "tag", "height": 0.1}), "A text height is 0.5 to 10 mm."),
        (json!({"kind": "tag", "height": 11}), "A text height is 0.5 to 10 mm."),
        (json!({"kind": "tag", "height": "big"}), "`height` must be a number, or null"),
        (json!({"kind": "nope", "height": 3}), "`kind` must be one of \"tag\", \"point_label\""),
        (json!({"kind": "tag", "weight": "heavy"}), "`weight` must be one of \"regular\", \"bold\", or null"),
        (json!({"kind": "tag", "show": "maybe"}), "`show` must be one of \"yes\", \"no\", \"first\", or null"),
        (json!({"kind": "description", "show": "first"}), "Shown is yes, no or first (first: tag only)."),
        (json!({"font": ""}), "A font name is 1 to 64 characters with no control characters."),
        (json!({"font": "a".repeat(65)}), "A font name is 1 to 64 characters with no control characters."),
        (json!({"font": "a\u{7}b"}), "A font name is 1 to 64 characters with no control characters."),
        (json!({"height": 3}), "height, weight and show need a kind."),
    ] {
        let m = c.refused("execute", json!({"command": "textstyle", "params": p}));
        assert!(m.contains(words), "{p}: {m}");
    }
    assert_eq!(c.log().len(), n);
}

#[test]
fn the_property_commands_refuse_text_keys() {
    let mut c = writer(SEED);
    let page = c.doc().page_order()[0].hex();
    let comp = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}))["device"].as_str().unwrap().to_string();
    let n = c.log().len();
    for (cmd, p) in [
        ("projectprops", json!({"props": {"text.font": "Arial"}})),
        ("pageprops", json!({"page": page, "props": {"text.tag.show": "off"}})),
        ("setprop", json!({"device": comp, "key": "text.tag.show", "value": "off"})),
        ("setprop", json!({"device": comp, "key": "TEXT.tag.show", "value": "off"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": p}));
        assert!(m.contains("is set with Text styles (textstyle, showtext, textplace)."), "{cmd}: {m}");
    }
    assert_eq!(c.log().len(), n);
}

#[test]
fn defaults_lists_the_registry_with_writes_off() {
    let mut r = reader();
    let n = r.log().len();
    let all = r.exec("defaults", json!({}));
    let rows = all["defaults"].as_array().unwrap();
    assert!(rows.iter().any(|d| d["key"] == "text.tag.style"), "{all}");
    let page = r.doc().page_order()[0].hex();
    let text = r.exec("defaults", json!({"group": "Text", "page": page}));
    for d in text["defaults"].as_array().unwrap() {
        assert_eq!(d["from"], json!("builtin"), "{d}");
        assert_eq!(d["value"], d["builtin"], "{d}");
    }
    // The tag's entry is its text style choice (S P O, a style of the text catalogue).
    let one = r.exec("defaults", json!({"key": "text.tag.style"}));
    assert_eq!(
        one["defaults"],
        json!([{
            "key": "text.tag.style", "label": "Tag style", "group": "Styles", "kind": "style",
            "builtin": "tag", "levels": ["standard", "project", "object"], "value": "tag", "from": "builtin",
        }])
    );
    let m = r.refused("execute", json!({"command": "defaults", "params": {"key": "text.nope"}}));
    assert!(m.contains("No default \"text.nope\"."), "{m}");
    assert_eq!(r.log().len(), n);

    // After a project change, the value and where it comes from follow.
    let mut c = writer(SEED);
    c.exec("setdefault", json!({"key": "text.run.gap", "value": 3}));
    let one = c.exec("defaults", json!({"key": "text.run.gap"}));
    assert_eq!((one["defaults"][0]["value"].as_f64(), one["defaults"][0]["from"].as_str()), (Some(3.0), Some("project")));
}

#[test]
fn showtext_at_each_level_is_one_transaction_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(SEED);
    let page = c.doc().page_order()[0].hex();
    let v = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let comp = v["device"].as_str().unwrap().to_string();
    let rep = c
        .doc()
        .representations()
        .iter()
        .find(|(_, r)| matches!(r.subject, ecad_model::Subject::Device(x) if x.hex() == comp))
        .map(|(id, _)| id.hex())
        .unwrap();
    for (p, level) in [
        (json!({"kind": "tag", "show": "off"}), "project"),
        (json!({"kind": "tag", "show": "on", "page": page}), "page"),
        (json!({"kind": "tag", "show": "off", "device": comp}), "device"),
        (json!({"kind": "tag", "show": "on", "representation": rep}), "symbol"),
    ] {
        let r = one_by_agent(&mut c, "showtext", p.clone());
        assert_eq!((r["level"].as_str(), r["changed"].as_bool()), (Some(level), Some(true)), "{p}: {r}");
        let mut w = reader();
        let m = w.refused("execute", json!({"command": "showtext", "params": {"kind": "tag", "show": "off"}}));
        assert!(!m.is_empty());
    }
    // Each text beside a symbol, at the symbol and at its page, and the tag in full.
    for kind in ["manufacturer", "device_location", "function", "reference"] {
        for at in [json!({"representation": rep}), json!({"page": page})] {
            let mut p = json!({"kind": kind, "show": "no"});
            p.as_object_mut().unwrap().extend(at.as_object().unwrap().clone());
            assert_eq!(one_by_agent(&mut c, "showtext", p.clone())["changed"], json!(true), "{p}");
        }
    }
    one_by_agent(&mut c, "showtext", json!({"kind": "function", "show": "differs", "page": page}));
    for at in [json!({"level": "object", "representation": rep}), json!({"level": "page", "page": page})] {
        let mut p = json!({"key": "text.tag.form", "value": "full"});
        p.as_object_mut().unwrap().extend(at.as_object().unwrap().clone());
        one_by_agent(&mut c, "setdefault", p.clone());
        reader().refused("execute", json!({"command": "setdefault", "params": p}));
    }
    // Reads with writes off: the page's texts and the display toggle record nothing.
    let mut r = reader();
    let n = r.log().len();
    let t = r.exec("pagetexts", json!({}));
    assert!(t["texts"].is_array(), "{t}");
    let h = r.exec("hiddentext", json!({"on": true}));
    assert_eq!(h["on"], json!(true));
    assert_eq!(r.log().len(), n);
    // The writer's page lists its tag as shown on the one symbol.
    let t = c.exec("pagetexts", json!({}));
    let tag = t["texts"].as_array().unwrap().iter().find(|x| x["kind"] == "tag").unwrap().clone();
    assert_eq!((tag["shown"].as_bool(), tag["weight"].as_str(), tag["height"].as_f64()), (Some(true), Some("bold"), Some(2.5)), "{tag}");
}

#[test]
fn text_with_justify_is_one_transaction_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(SEED);
    one_by_agent(&mut c, "text", json!({"at": [100, 100], "text": "X", "height": 2.5, "justify": "MC"}));
    let found = c.doc().items().values().any(|i| {
        matches!(
            &i.kind,
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Text {
                halign: ecad_model::TextHAlign::Center,
                valign: ecad_model::TextVAlign::Middle,
                ..
            })
        )
    });
    assert!(found);
    let mut r = reader();
    r.refused("execute", json!({"command": "text", "params": {"at": [100, 100], "text": "X", "height": 2.5, "justify": "MC"}}));
}

/// `textplace` through `execute`: an anchor, a point, a hide and a reset each record one `ModifyRepresentation` of
/// the symbol by the agent, holding the place in the symbol's `texts`; with writes off it is refused and records
/// nothing.
#[test]
fn textplace_records_one_representation_change_by_the_agent_and_is_refused_with_writes_off() {
    use ecad_model::{Compass8, Justify, Place, PointKey, TextPlace};
    let mut c = writer(SEED);
    let v = c.exec("place", json!({"symbol": "no", "at": [100, 150]}));
    let rep: ecad_model::RepresentationId = serde_json::from_value(v["representation"].clone()).unwrap();
    let last_texts = |c: &mut Client| match c.log().last().unwrap().ops.as_slice() {
        [Op::ModifyRepresentation { id, after, .. }] if *id == rep => after.texts.clone(),
        other => panic!("one ModifyRepresentation of the symbol, not {other:?}"),
    };

    let r = one_by_agent(&mut c, "textplace", json!({"representation": rep, "kind": "tag", "anchor": "ne"}));
    assert_eq!((r["changed"].as_bool(), r["anchor"].as_str(), r["stored"].as_bool()), (Some(true), Some("ne"), Some(true)), "{r}");
    assert_eq!(c.log().last().unwrap().label, "Place tag -K01");
    assert_eq!(last_texts(&mut c).tag, Some(TextPlace { place: Some(Place::Anchor(Compass8::Ne)), shown: true, ..TextPlace::default() }));

    // A page point is kept in the symbol's own frame, with its justification.
    one_by_agent(&mut c, "textplace", json!({"representation": rep, "at": [130, 170], "justify": "lb"}));
    let at = Place::At { at: ecad_model::Pt::new(30.0, 20.0), justify: Justify::LeftBottom };
    assert_eq!(last_texts(&mut c).tag.and_then(|t| t.place), Some(at));

    // A label by its connection point, hidden; it stays listed by pagetexts.
    let point: ecad_model::ConnectionPointId = serde_json::from_value(v["connection_points"][0]["connection_point"].clone()).unwrap();
    let key = c.doc().connection_points()[&point].key.clone().unwrap();
    one_by_agent(&mut c, "textplace", json!({"representation": rep, "kind": "point_label", "connection_point": point, "shown": false}));
    assert_eq!(last_texts(&mut c).label(&key).copied(), Some(TextPlace { place: None, shown: false, ..TextPlace::default() }));
    assert!(matches!(key, PointKey::Def(_)), "{key:?}");
    let listed = c.exec("pagetexts", json!({}));
    let row = listed["texts"].as_array().unwrap().iter().find(|t| t["connection_point"] == json!(point)).cloned().unwrap();
    assert_eq!(row["shown"], json!(false), "{row}");

    // Reset puts the tag back at its default place; the label stays hidden.
    let r = one_by_agent(&mut c, "textplace", json!({"representation": rep, "reset": true}));
    assert_eq!((r["stored"].as_bool(), r["anchor"].as_str()), (Some(false), None), "{r}");
    assert_eq!(last_texts(&mut c).tag, None);
    // The same again changes nothing and records nothing.
    let n = c.log().len();
    let r = c.exec("textplace", json!({"representation": rep, "reset": true}));
    assert_eq!((r["changed"].as_bool(), c.log().len()), (Some(false), n));
    // Refusals record nothing.
    for (p, says) in [
        (json!({"representation": rep, "anchor": "n", "at": [1, 2]}), "Give an anchor or a point (at), not both."),
        (json!({"representation": rep, "justify": "lt"}), "justify goes with at."),
        (json!({"representation": rep}), "Give an anchor, a point (at), a rotation, shown or reset."),
        (json!({"representation": rep, "kind": "point_label", "anchor": "e"}), "point_label needs the connection point."),
        (json!({"representation": rep, "anchor": "up"}), "`anchor` must be one of \"n\", \"ne\""),
    ] {
        let m = c.refused("execute", json!({"command": "textplace", "params": p}));
        assert!(m.contains(says), "{p}: {m}");
    }
    assert_eq!(c.log().len(), n);

    let mut r = reader();
    let log = r.log();
    let m = r.refused("execute", json!({"command": "textplace", "params": {"representation": rep, "anchor": "n"}}));
    assert_eq!(m, ecad_engine::agent::policy::WRITES_OFF);
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}
