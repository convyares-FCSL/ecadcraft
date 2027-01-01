//! Text styles through MCP: on a
//! project saved at a path with spaces and non-ASCII letters, every text write (`textstyle`,
//! `showtext` at four levels, `textplace` (an anchor, a point, a hide and a reset), `text` with `justify`) records one
//! transaction by `Author::Agent(<client>)`; `textstyle {}`, `pagetexts` and `defaults` read and
//! record nothing; `projectprops`, `pageprops` and `setprop` refuse `text.` keys with
//! an explanatory message; reopened with writes off, every write is refused and the reads give what they
//! gave before.

use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::common::assert_one_by_agent;
use crate::mcp_contracts::{Client, TempDir};

const RESERVED: &str = "is set with Text styles (textstyle, showtext, textplace).";

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

/// The representation holding the item a `place` returned.
fn rep_of(c: &mut Client, placed: &Value) -> String {
    let item = hex(placed, "item");
    let d = c.doc();
    d.representations().iter().find(|(_, r)| r.items.iter().any(|i| i.hex() == item)).map(|(id, _)| id.hex()).unwrap()
}

fn reads(c: &mut Client, page: &str) -> Value {
    json!({
        "textstyle": c.exec("textstyle", json!({})),
        "texts": c.exec("pagetexts", json!({"page": page})),
        "defaults": c.exec("defaults", json!({})),
        "defaults_text": c.exec("defaults", json!({"group": "Text", "page": page})),
        "devices": c.exec("devices", json!({})),
    })
}

#[test]
fn text_writes_by_the_agent_then_refused_with_writes_off() {
    let dir = TempDir::new("t031 Schaltpl\u{e4}ne mit Leerzeichen");
    let path = dir.file("Texte -K01 (A).ecadproj");
    let (page, k1, rep, before) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        let coil = c.exec("place", json!({"symbol": "coil", "at": [100, 200]}));
        let k1 = hex(&coil, "device");
        let rep = rep_of(&mut c, &coil);
        let d = c.doc();
        let page = d.page_order()[0].hex();

        let writes: Vec<(&str, Value)> = vec![
            ("textstyle", json!({"kind": "tag", "height": 3})),
            ("textstyle", json!({"font": "X"})),
            ("textstyle", json!({"kind": "wire_label", "height": 2})),
            ("showtext", json!({"kind": "tag", "show": "off"})),
            ("showtext", json!({"kind": "tag", "show": "on", "page": page})),
            ("showtext", json!({"kind": "tag", "show": "off", "device": k1})),
            ("showtext", json!({"kind": "tag", "show": "on", "representation": rep})),
            ("textplace", json!({"representation": rep, "kind": "tag", "anchor": "sw"})),
            ("textplace", json!({"representation": rep, "kind": "tag", "at": [80, 215], "justify": "rb"})),
            ("textplace", json!({"representation": rep, "kind": "tag", "shown": false})),
            ("textplace", json!({"representation": rep, "kind": "tag", "reset": true, "shown": true})),
            ("text", json!({"at": [100, 100], "text": "MITTE", "height": 2.5, "justify": "MC"})),
        ];
        for (cmd, params) in writes {
            let n = c.log().len();
            let v = c.exec(cmd, params.clone());
            let ops = assert_one_by_agent(&mut c, n, &format!("{cmd} {params} → {v}")).ops;
            assert!(!ops.is_empty(), "{cmd} {params}");
        }
        // Reads record nothing, with writes on.
        let n = c.log().len();
        let before = reads(&mut c, &page);
        assert_eq!(c.log().len(), n, "reads record nothing");
        assert!(before["texts"]["texts"].as_array().is_some_and(|t| !t.is_empty()), "{}", before["texts"]);
        assert!(before["defaults"]["defaults"].as_array().is_some_and(|t| t.iter().any(|r| r["key"] == "text.tag.style")), "{}", before["defaults"]);
        // The `text.` prefix is reserved for the text commands.
        for (cmd, params) in [
            ("projectprops", json!({"props": {"text.font": "Y"}})),
            ("pageprops", json!({"page": page, "props": {"text.tag.show": "off"}})),
            ("setprop", json!({"device": k1, "key": "text.tag.show", "value": "off"})),
            ("setprop", json!({"device": k1, "key": format!("text.{rep}.tag.show"), "value": "no"})),
        ] {
            let n = c.log().len();
            let m = c.refused("execute", json!({"command": cmd, "params": params}));
            assert!(m.contains(RESERVED), "{cmd} {params}: {m}");
            assert_eq!(c.log().len(), n, "{cmd}: refused writes nothing");
        }
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        (page, k1, rep, before)
    };
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut c = Client::new(s);
    assert!(!c.s.writes());
    let log = c.log();
    for (cmd, params) in [
        ("textstyle", json!({"kind": "tag", "height": 3.5})),
        ("textstyle", json!({"font": "Z"})),
        ("textstyle", json!({"kind": "wire_label", "height": 2.5})),
        ("showtext", json!({"kind": "tag", "show": "on"})),
        ("showtext", json!({"kind": "tag", "show": "off", "page": page})),
        ("showtext", json!({"kind": "tag", "show": "on", "device": k1})),
        ("showtext", json!({"kind": "tag", "show": "off", "representation": rep})),
        ("textplace", json!({"representation": rep, "kind": "tag", "anchor": "n"})),
        ("textplace", json!({"representation": rep, "kind": "tag", "reset": true})),
        ("text", json!({"at": [50, 50], "text": "LINKS", "height": 2.5, "justify": "ML"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd} {params}");
    }
    let after = reads(&mut c, &page);
    for k in ["textstyle", "texts", "defaults", "defaults_text", "devices"] {
        assert_eq!(after[k], before[k], "{k} after reopen with writes off");
    }
    assert_eq!(c.log(), log, "nothing recorded with writes off");
}

/// `defaults` and `textstyle {}` on a fresh in-memory project with writes off.
#[test]
fn reads_work_with_writes_off_and_record_nothing() {
    let mut c = crate::mcp_contracts::reader();
    let log = c.log();
    let ts = c.exec("textstyle", json!({}));
    assert!(ts["kinds"].as_array().is_some_and(|k| k.iter().any(|r| r["kind"] == "tag")), "{ts}");
    let d = c.exec("defaults", json!({}));
    assert!(d["defaults"].as_array().is_some_and(|a| !a.is_empty()), "{d}");
    let page = c.doc().page_order()[0].hex();
    let t = c.exec("pagetexts", json!({"page": page}));
    assert_eq!(t["texts"], json!([]), "an empty page: {t}");
    let m = c.refused("execute", json!({"command": "defaults", "params": {"key": "nope"}}));
    assert!(m.contains("No default \"nope\"."), "{m}");
    assert_eq!(c.log(), log);
}
