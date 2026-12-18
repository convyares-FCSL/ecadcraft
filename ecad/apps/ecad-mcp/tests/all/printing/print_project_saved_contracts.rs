//! Print project commands through MCP: every new or changed
//! write records one transaction by `Author::Agent(<client>)` and sets the expected keys;
//! the refusals write nothing; the `contacts` reply carries `table`; reopened with
//! writes off, every write is refused and reads give what they gave.

use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Op;
use serde_json::{Value, json};

use crate::common::assert_one_by_agent;
use crate::mcp_contracts::{Client, TempDir};

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

fn sets(ops: &[Op], key: &str) -> bool {
    // A revision row's field (`rev.<n>.<field>`) is set through `ModifyProject`.
    if let Some((n, field)) = key.strip_prefix("rev.").and_then(|r| r.split_once('.')) {
        let n: u32 = n.parse().unwrap_or(0);
        if field == "issued" {
            // Issuing marks the row issued (a flag, not a name).
            let at = usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).unwrap_or(usize::MAX);
            return ops.iter().any(|o| {
                matches!(o, Op::ModifyProject { before, after }
                    if after.revisions.get(at).is_some_and(|r| r.issued) && !before.revisions.get(at).is_some_and(|r| r.issued))
            });
        }
        return ops.iter().any(|o| {
            matches!(o, Op::ModifyProject { before, after }
                if ecad_electrical::releases::revisions::field_of(after, n, field).is_some()
                    && ecad_electrical::releases::revisions::field_of(before, n, field) != ecad_electrical::releases::revisions::field_of(after, n, field))
        });
    }
    ops.iter().any(|o| matches!(o, Op::SetProperty { key: k, .. } if k == key))
}

/// A refused `execute`: its words; nothing recorded.
fn refused(c: &mut Client, cmd: &str, params: Value) -> String {
    let n = c.log().len();
    let m = c.refused("execute", json!({"command": cmd, "params": params}));
    assert_eq!(c.log().len(), n, "{cmd}: nothing recorded");
    m
}

/// A coil low on page 1 (its automatic table would cross the title block) with four NO contacts
/// on page 2; a BOM page numbered 400 that runs to three sheets.
fn build(c: &mut Client) -> (String, String) {
    let k1 = hex(&c.exec("place", json!({"symbol": "coil", "at": [100, 70]})), "device");
    c.exec("newpage", json!({"title": "Contacts"}));
    for i in 0..4 {
        c.exec("place", json!({"symbol": "no", "at": [60 + 40 * i, 150], "device": k1}));
    }
    c.exec("newpage", json!({"title": "Many"}));
    for i in 0..100 {
        let d = c.exec("place", json!({"symbol": "coil", "at": [20 + (i % 12) * 30, 70 + (i / 12) * 22]}));
        // Bought, so each coil has its BOM row.
        c.exec("partset", json!({"device": d["device"], "made_by": {"part_number": format!("CT-{i}")}}));
    }
    let bom = hex(&c.exec("newpage", json!({"generated": "bom-location", "number": "400"})), "page");
    (k1, bom)
}

/// The contacts table, BOM sheet numbers, a taken continuation number, `table` not offered, the
/// revision scheme and every new print and project write through MCP, then writes off.
#[test]
fn print_and_project_writes_by_the_agent_then_refused_with_writes_off() {
    let dir = TempDir::new("t033 Schaltpl\u{e4}ne mit Leerzeichen");
    let path = dir.file("Druck (P).ecad");
    let (k1, bom, before) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
        let (k1, bom) = build(&mut c);
        // The contacts reply's table.
        let v = c.exec("contacts", json!({"device": k1}));
        assert_eq!(v["table"]["shown"], json!("right"), "{v}");
        assert!(v["table"]["bottom"].as_f64().unwrap() >= 52.0 - 1e-9, "{v}");
        assert!(v["table"]["top"].as_array().is_some_and(|a| a.len() == 2), "{v}");
        // Sheet numbers of the BOM.
        let v = c.exec("pageprops", json!({"page": bom}));
        let nums: Vec<&str> = v["sheet_numbers"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        assert!(nums.len() >= 3, "{v}");
        assert_eq!(nums[..3], ["400", "401", "402"]);
        // A continuation number is taken.
        let m = refused(&mut c, "newpage", json!({"title": "X", "number": "401"}));
        assert_eq!(m, "Number 401 is sheet 2 of page 400 (BOM by location).");
        let other = hex(&c.exec("newpage", json!({"title": "Other"})), "page");
        let m = refused(&mut c, "pageprops", json!({"page": other, "number": "402"}));
        assert_eq!(m, "Number 402 is sheet 3 of page 400 (BOM by location).");
        // `table` is not offered to agents (a person typing it is refused in its own words).
        let m = refused(&mut c, "table", json!({"at": [50, 50], "rows": 2, "cols": 2}));
        assert_eq!(m, ecad_engine::agent::policy::not_offered("table"));
        // The revision scheme is the project's; the agent changes it in one transaction.
        let n = c.log().len();
        let v = c.exec("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters", "dash_first": true}]}}));
        let ops = assert_one_by_agent(&mut c, n, &format!("rev_scheme → {v}")).ops;
        assert!(
            ops.iter()
                .any(|o| matches!(o, Op::ModifyProject { after, .. } if after.rev_scheme == ecad_model::RevScheme { stages: vec![ecad_model::RevStage::letters(true)] })),
            "{ops:?}"
        );
        // Every new write: one transaction by the agent, with its keys.
        c.exec("revision", json!({"description": "First issue", "drawn": "T"}));
        let writes: Vec<(&str, Value, &[&str])> = vec![
            ("projectprops", json!({"revision_columns": "rev, date, ecr:ECR, description, drawn"}), &["revisions.columns"]),
            ("revision", json!({"fields": {"ecr": "ECR-1"}}), &["rev.1.ecr"]),
            ("issuerevision", json!({"date": "2026-11-10"}), &["rev.1.issued"]),
            ("projectprops", json!({"revision_pending": "draft"}), &["revisions.pending"]),
            ("projectprops", json!({"tag_dash": false}), &["tags.dash"]),
            ("projectprops", json!({"tag_case": "typed"}), &["tags.case"]),
        ];
        for (cmd, params, keys) in writes {
            let n = c.log().len();
            let v = c.exec(cmd, params.clone());
            let ops = assert_one_by_agent(&mut c, n, &format!("{cmd} {params} → {v}")).ops;
            for k in keys {
                assert!(sets(&ops, k), "{cmd} {params}: sets {k}: {ops:?}");
            }
        }
        let d = c.doc();
        assert!(d.devices().values().filter_map(|x| x.tag()).all(|t| !t.starts_with('-')), "tags without the dash");
        // `u` takes back the case setting in one step.
        let n = c.log().len();
        c.exec("u", Value::Null);
        assert_eq!(c.log().len(), n + 1);
        assert!(!c.doc().display().contains_key("tags.case"));
        // Reads record nothing.
        let n = c.log().len();
        let before = json!({
            "contacts": c.exec("contacts", json!({"device": k1})),
            "bom_page": c.exec("pageprops", json!({"page": bom})),
            "project": c.exec("projectprops", json!({})),
        });
        assert_eq!(c.log().len(), n);
        assert_eq!(before["project"]["tag_dash"], json!(false), "{}", before["project"]);
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        (k1, bom, before)
    };
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut c = Client::new(s);
    assert!(!c.s.writes());
    let log = c.log();
    for (cmd, params) in [
        ("projectprops", json!({"tag_dash": true})),
        ("projectprops", json!({"tag_case": "typed"})),
        ("projectprops", json!({"revision_columns": "rev, description"})),
        ("projectprops", json!({"revision_pending": "off"})),
        ("projectprops", json!({"rev_scheme": {"stages": [{"kind": "numbers", "width": 2}]}})),
        ("revision", json!({"fields": {"ecr": "ECR-2"}})),
        ("newpage", json!({"title": "X", "number": "401"})),
        ("pageprops", json!({"page": bom, "number": "500"})),
        ("mirrormove", json!({"device": k1, "at": [100, 30]})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd} {params}");
    }
    let after = json!({
        "contacts": c.exec("contacts", json!({"device": k1})),
        "bom_page": c.exec("pageprops", json!({"page": bom})),
        "project": c.exec("projectprops", json!({})),
    });
    assert_eq!(after, before, "reads after reopen with writes off");
    assert_eq!(c.log(), log, "nothing recorded with writes off");
}
