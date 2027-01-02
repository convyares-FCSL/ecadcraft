//! MCP contracts for the pack quick fixes: the pending-revision
//! marker, revision columns and custom fields, the tag style and its rewrite,
//! renumbering under `typed`. Each write is the agent's transaction; writes off refuse.

use ecad_engine::agent::policy;
use ecad_model::{Author, ObjectRef, Op, PageId};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client, reader};

const WRITER_SEED: u64 = 0x33_07;

fn last_by_agent(c: &mut Client) -> ecad_model::Transaction {
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    last
}

/// Every text the first page's frame shows, with the project's pending flag; and the Rev box.
fn frame_texts(c: &mut Client) -> (Vec<String>, String) {
    c.s.with_session(|s, h| {
        h.read(s, |p, _| {
            let pending = ecad_electrical::releases::revisions::is_pending(&p.ledger);
            assert_eq!(p.frame.as_of.pending, pending, "the kept flag is the walk's");
            let doc = p.ledger.document();
            let page: PageId = doc.page_order()[0];
            let texts = ecad_engine::pages::generated::parts_as_of(
                doc,
                page,
                ecad_engine::project::engine_views().report_models(doc).as_ref(),
                p.frame.as_of,
            )
            .into_iter()
            .filter_map(|part| match part.kind {
                ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
                _ => None,
            })
            .collect();
            (texts, ecad_electrical::releases::revisions::rev_box(doc, pending))
        })
        .unwrap()
    })
    .unwrap()
}

fn rev(c: &mut Client) -> String {
    let (texts, shown) = frame_texts(c);
    assert!(texts.contains(&shown), "the Rev box shows {shown}: {texts:?}");
    shown
}

fn wire(c: &mut Client, y: f64) {
    c.exec("wire", json!({"points": [[20, y], [80, y]]}));
}

#[test]
fn the_pending_marker_follows_the_undo_stack() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    wire(&mut c, 100.0);
    assert_eq!(rev(&mut c), "-", "no issued revision: no marker");
    c.exec("revision", json!({"description": "First issue", "drawn": "CVA"}));
    c.exec("issuerevision", json!({}));
    assert_eq!(rev(&mut c), "A");
    wire(&mut c, 110.0);
    assert_eq!(rev(&mut c), "A*", "an edit after the issue");
    c.exec("u", json!({}));
    assert_eq!(rev(&mut c), "A", "undone: the issue is on top again");
    c.exec("revision", json!({"description": "next"}));
    assert_eq!(rev(&mut c), "A", "filling in the next row is not a drawing change");
    wire(&mut c, 120.0);
    assert_eq!(rev(&mut c), "A*");
    c.exec("projectprops", json!({"revision_pending": "draft"}));
    let last = last_by_agent(&mut c);
    assert!(
        matches!(&last.ops[..], [Op::SetProperty { object: ObjectRef::Project, key, after: Some(v), .. }] if key == "revisions.pending" && v == "draft")
    );
    assert_eq!(rev(&mut c), "B (draft)");
    c.exec("projectprops", json!({"revision_pending": "off"}));
    assert_eq!(rev(&mut c), "A");
    c.exec("projectprops", json!({"revision_pending": "star"}));
    assert_eq!(rev(&mut c), "A*");
    // Print Book says so.
    let p = c.exec("printbook", json!({}));
    assert!(p["notes"].as_array().unwrap().iter().any(|n| n == "The drawing has changed since Rev A; the title block shows A*."), "{p}");
    // The dialog shows the same note before printing.
    let notes =
        c.s.with_session(|s, h| h.configure(s, |p| ecad_engine::export::printbook::notes(p, &ecad_engine::export::printbook::Scope::All)).unwrap())
            .unwrap();
    assert_eq!(notes, ["The drawing has changed since Rev A; the title block shows A*."]);
    // The cover says so too.
    let cover = c.exec("newpage", json!({"generated": "cover"}));
    let page = PageId::parse(cover["page"].as_str().unwrap()).unwrap();
    let texts =
        c.s.with_session(|s, h| {
            h.read(s, |p, _| {
                ecad_engine::pages::generated::parts_as_of(
                    p.ledger.document(),
                    page,
                    ecad_engine::project::engine_views().report_models(p.ledger.document()).as_ref(),
                    p.frame.as_of,
                )
                .into_iter()
                .filter_map(|part| match part.kind {
                    ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
                    _ => None,
                })
                .collect::<Vec<_>>()
            })
            .unwrap()
        })
        .unwrap();
    // The cover's revisions block lists issued rows; the pending marker is the title block's Rev
    // box.
    assert!(texts.iter().any(|t| t == "A*"), "{texts:?}");
    // Issuing ends it.
    c.exec("revision", json!({"drawn": "CVA"}));
    c.exec("issuerevision", json!({}));
    assert_eq!(rev(&mut c), "B");
}

#[test]
fn revision_columns_and_custom_fields() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    wire(&mut c, 100.0);
    c.exec("projectprops", json!({"revision_columns": "rev, date, ecr:ECR, description, drawn"}));
    let last = last_by_agent(&mut c);
    assert_eq!(last.label, "Project properties");
    assert_eq!(last.ops.len(), 1);
    c.exec("revision", json!({"description": "First", "drawn": "CVA", "fields": {"ecr": "ECR-1"}}));
    let last = last_by_agent(&mut c);
    assert!(
        last.ops
            .iter()
            .any(|o| matches!(o, Op::ModifyProject { after, .. } if ecad_electrical::releases::revisions::field_of(after, 1, "ecr").as_deref() == Some("ECR-1"))),
        "{:?}",
        last.ops
    );
    c.exec("issuerevision", json!({}));
    let (texts, _) = frame_texts(&mut c);
    assert!(texts.contains(&"ECR".to_string()) && texts.contains(&"ECR-1".to_string()), "{texts:?}");
    let approved = |t: &[String]| t.iter().filter(|t| *t == "Approved").count();
    assert_eq!(approved(&texts), 1, "a column left out is not shown; the box of who approved it is: {texts:?}");
    // An issued row never changes.
    let head = c.log().len();
    let m = c.refused("execute", json!({"command": "revision", "params": {"n": 1, "fields": {"ecr": "X"}}}));
    assert!(m.contains("Rev A is issued and cannot change."), "{m}");
    // Revision column refusals, each leaving the head where it was.
    for (cols, words) in [
        ("rev, ecr!, description", "\"ecr!\" is not a field name. Use 1 to 20 letters, digits or _."),
        ("rev, date", "Rev and Description must be columns."),
        ("rev, description, a, b, c, d, e, f, g, h, i", "At most 10 columns."),
        ("rev, issued, description", "\"issued\" is set by issuing."),
    ] {
        let m = c.refused("execute", json!({"command": "projectprops", "params": {"revision_columns": cols}}));
        assert!(m.contains(words), "{cols}: {m}");
    }
    assert_eq!(c.log().len(), head);
    // Wide columns are narrowed, never refused.
    let v = c.exec("projectprops", json!({"revision_columns": "rev@100, description, date@100"}));
    assert_eq!(v["narrowed"], json!(ecad_electrical::releases::revisions::NARROWED), "{v}");
    // Cleared: the built-in columns again, with no ECR; its value is kept in the file.
    c.exec("projectprops", json!({"revision_columns": null}));
    let (texts, _) = frame_texts(&mut c);
    assert!(approved(&texts) == 2 && !texts.contains(&"ECR-1".to_string()), "{texts:?}");
    assert_eq!(ecad_electrical::releases::revisions::field_of(c.doc().project(), 1, "ecr").as_deref(), Some("ECR-1"));
    // The revision list page shows the columns, then Version.
    c.exec("projectprops", json!({"revision_columns": "rev, ecr:ECR, description"}));
    let list = c.exec("newpage", json!({"generated": "revisions"}));
    let page = PageId::parse(list["page"].as_str().unwrap()).unwrap();
    let doc = c.doc();
    let texts: Vec<String> = ecad_engine::pages::generated::parts_of(&doc, page, ecad_engine::project::engine_views().report_models(&doc).as_ref())
        .into_iter()
        .filter_map(|part| match part.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
            _ => None,
        })
        .collect();
    for t in ["ECR", "Version", "ECR-1"] {
        assert!(texts.contains(&t.to_string()), "{t}: {texts:?}");
    }
}

fn tags(c: &mut Client) -> Vec<String> {
    c.doc().devices().values().filter_map(|x| x.tag_shown()).collect()
}

#[test]
fn the_tag_style_rewrites_in_one_undoable_step() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    for x in [40, 80, 120] {
        c.exec("place", json!({"symbol": "coil", "at": [x, 150]}));
    }
    assert_eq!(tags(&mut c), ["-K01", "-K02", "-K03"]);
    let before = c.doc();
    let v = c.exec("projectprops", json!({"tag_dash": false}));
    assert_eq!(v["message"], json!("Tag style: no leading -. 3 tags rewritten."), "{v}");
    assert_eq!((v["tag_dash"].clone(), v["tag_case"].clone(), v["tag_padding"].clone()), (json!(false), json!("upper"), json!(2)));
    let last = last_by_agent(&mut c);
    assert_eq!(last.label, "Project properties");
    assert_eq!(last.ops.iter().filter(|o| matches!(o, Op::ModifyDevice { before, after, .. } if before.tag != after.tag)).count(), 3);
    assert_eq!(tags(&mut c), ["K01", "K02", "K03"]);
    // Identity is unchanged: the index still finds the device by either form.
    let doc = c.doc();
    assert_eq!(doc.components_tagged("-K01"), doc.components_tagged("K01"));
    assert_eq!(doc.components_tagged("k1").len(), 1);
    // One undo puts the setting and every tag back.
    c.exec("u", json!({}));
    let after_undo = c.doc();
    assert_eq!(after_undo.display().get("tags.dash"), before.display().get("tags.dash"));
    assert_eq!(tags(&mut c), ["-K01", "-K02", "-K03"]);
    // As typed: nothing rewritten; a tag typed now keeps its case.
    let v = c.exec("projectprops", json!({"tag_case": "typed"}));
    assert_eq!(v["message"], json!("Tags typed from now on keep their case; existing tags are unchanged."));
    let k1 = *c.doc().devices().keys().next().unwrap();
    c.exec("setprop", json!({"device": k1.hex(), "key": "tag", "value": "M02a"}));
    assert!(tags(&mut c).contains(&"-M02a".to_string()), "{:?}", tags(&mut c));
    // Back to upper case: every tag upper-cased in the same transaction.
    let v = c.exec("projectprops", json!({"tag_case": "upper"}));
    assert_eq!(v["message"], json!("Tag style: upper case. 1 tag rewritten."), "{v}");
    assert!(tags(&mut c).contains(&"-M02A".to_string()));
}

#[test]
fn renumber_keeps_typed_letters() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    c.exec("projectprops", json!({"tag_case": "typed"}));
    let a = c.exec("place", json!({"symbol": "coil", "at": [40, 150]}));
    let b = c.exec("place", json!({"symbol": "coil", "at": [80, 150]}));
    c.exec("setprop", json!({"device": a["device"], "key": "tag", "value": "k5"}));
    c.exec("setprop", json!({"device": b["device"], "key": "tag", "value": "k7"}));
    // Typing fixed them; release them so renumber may change them.
    for x in [&a, &b] {
        c.set_tag_state(&x["device"], "automatic");
    }
    assert_eq!(tags(&mut c), ["-k05", "-k07"]);
    c.exec("renumber", json!({"kind": "devices"}));
    let mut t = tags(&mut c);
    t.sort();
    assert_eq!(t, ["-k01", "-k02"]);
}

#[test]
fn with_writes_off_the_revision_writes_are_refused() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("projectprops", json!({"tag_dash": false})),
        ("projectprops", json!({"tag_case": "typed"})),
        ("projectprops", json!({"revision_columns": "rev, ecr, description"})),
        ("projectprops", json!({"revision_pending": "off"})),
        ("revision", json!({"fields": {"ecr": "ECR-1"}})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd} {params}");
    }
    let v: Value = c.exec("projectprops", json!({}));
    assert_eq!(v["tag_dash"], json!(true));
    assert_eq!(v["revision_pending"], json!("star"));
    assert_eq!(c.log(), before);
}

#[test]
fn the_pending_marker_survives_save_and_reopen() {
    let dir = crate::mcp_contracts::TempDir::new("pending");
    let path = dir.file("pending.ecadproj");
    {
        let mut c = Client::new(ecad_mcp::EcadMcp::create(&path, ecad_mcp::Options { write: true, ..ecad_mcp::Options::default() }).unwrap());
        crate::mcp_contracts::letters(&mut c);
        wire(&mut c, 100.0);
        c.exec("revision", json!({"description": "First issue", "drawn": "CVA"}));
        c.exec("issuerevision", json!({}));
        wire(&mut c, 110.0);
        assert_eq!(rev(&mut c), "A*");
        c.ok("save", json!({}));
    }
    let (s, _) = ecad_mcp::EcadMcp::open(&path, ecad_mcp::Options::default()).unwrap();
    let mut c = Client::new(s);
    let (_, shown) = frame_texts(&mut c);
    assert_eq!(shown, "A*", "reopened: the same state");
}

#[test]
fn a_placed_provisional_tag_follows_the_dash() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    c.exec("projectprops", json!({"tag_dash": false, "provisional": true}));
    c.exec("place", json!({"symbol": "coil", "at": [40, 150]}));
    assert_eq!(tags(&mut c), ["K?1"], "no leading - on an automatic provisional tag");
    c.exec("projectprops", json!({"tag_dash": true}));
    assert_eq!(tags(&mut c), ["-K?1"], "rewritten with the dash");
    c.exec("place", json!({"symbol": "coil", "at": [80, 150]}));
    let mut t = tags(&mut c);
    t.sort();
    assert_eq!(t, ["-K?1", "-K?2"]);
}

/// While a revision is open read-only an agent's write is refused in the engine's words and records nothing;
/// after `closerevision` the same write is one transaction by the agent.
#[test]
fn an_agent_cannot_write_while_a_revision_is_open_read_only() {
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    wire(&mut c, 100.0);
    c.exec("revision", json!({"description": "First issue", "drawn": "CVA"}));
    c.exec("issuerevision", json!({}));
    c.exec("openrevision", json!({"rev": "A"}));
    let n = c.log().len();
    let m = c.refused("execute", json!({"command": "projectprops", "params": {"title": "Changed"}}));
    assert!(m.contains("Revision A is open read-only, so nothing was changed"), "{m}");
    assert_eq!(c.log().len(), n, "nothing recorded");
    c.exec("closerevision", json!({}));
    c.exec("projectprops", json!({"title": "Changed"}));
    let log = c.log();
    assert_eq!(log.len(), n + 1);
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()));
}

/// `issuerevision`, `openrevision`, `closerevision` and `undoissue` answer as their types, and the
/// types write back exactly what the agent got.
#[test]
fn the_revision_commands_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_engine::pages::commands::sheets::{CloserevisionReply, IssuerevisionReply, OpenrevisionReply, UndoissueReply};
    let mut c = writer(WRITER_SEED);
    crate::mcp_contracts::letters(&mut c);
    wire(&mut c, 100.0);
    c.exec("revision", json!({"description": "First issue", "drawn": "CVA"}));
    let issued: IssuerevisionReply = as_reply(c.exec("issuerevision", json!({})));
    assert_eq!(issued.rev, "A");
    let opened: OpenrevisionReply = as_reply(c.exec("openrevision", json!({"rev": "A"})));
    assert!(!opened.pages.is_empty());
    let closed: CloserevisionReply = as_reply(c.exec("closerevision", json!({})));
    assert_eq!(closed.closed.as_deref(), Some("A"));
    let undone: UndoissueReply = as_reply(c.exec("undoissue", json!({})));
    assert_eq!((undone.rev.as_str(), undone.undone), ("A", true));
}

/// The revision scheme through MCP: `projectprops {rev_scheme}` sets a scheme of stages, `revision {next_stage}`
/// starts the next one at this issue; each is one transaction of the agent, and with writes off both are refused
/// in the gate's words and record nothing.
#[test]
fn the_revision_scheme_and_its_next_stage_are_the_agents_transactions() {
    let mut c = writer(0x33_0B);
    let staged = json!({"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}, {"kind": "letters", "skip": "IO"}]});
    let before = c.log().len();
    c.exec("projectprops", json!({"rev_scheme": staged.clone()}));
    assert_eq!(c.log().len(), before + 1, "one transaction");
    let t = last_by_agent(&mut c);
    assert!(t.ops.iter().any(|o| matches!(o, Op::ModifyProject { after, .. } if after.rev_scheme.stages.len() == 2)), "{:?}", t.ops);
    assert_eq!(c.exec("projectprops", json!({}))["pending_rev"], json!("P01"));
    c.exec("revision", json!({"description": "prototype", "drawn": "CV"}));
    c.exec("issuerevision", json!({}));
    let before = c.log().len();
    let r = c.exec("revision", json!({"next_stage": true, "description": "production"}));
    assert_eq!(r["pending_rev"], json!("A"));
    assert_eq!(c.log().len(), before + 1, "one transaction");
    last_by_agent(&mut c);

    let mut r = reader();
    let before = r.log();
    for (cmd, params) in [("projectprops", json!({"rev_scheme": staged})), ("revision", json!({"next_stage": true}))] {
        let m = r.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.log(), before, "nothing recorded");
}

/// A re-issue through MCP (`issuerevision {reissue: true}`): one transaction of the agent, labelled as the
/// re-issue, the same rev; with writes off it is refused in the gate's words and records nothing.
#[test]
fn a_reissue_is_the_agents_one_transaction_and_refused_with_writes_off() {
    let mut c = writer(0x33_0C);
    c.exec("wire", json!({"points": [[0, 0], [60, 0]]}));
    c.exec("revision", json!({"description": "first", "drawn": "CV"}));
    c.exec("issuerevision", json!({}));
    c.exec("wire", json!({"points": [[0, 20], [60, 20]]}));
    let before = c.log().len();
    let r = c.exec("issuerevision", json!({"reissue": true}));
    assert_eq!(r["rev"], json!("1"));
    assert_eq!(c.log().len(), before + 1, "one transaction");
    let t = last_by_agent(&mut c);
    assert!(t.ops.iter().any(|o| matches!(o, Op::UnnameVersion { .. })) && t.ops.iter().any(|o| matches!(o, Op::NameVersion { .. })));

    let mut r = reader();
    let before = r.log();
    let m = r.refused("execute", json!({"command": "issuerevision", "params": {"reissue": true}}));
    assert_eq!(m, policy::WRITES_OFF);
    assert_eq!(r.log(), before, "nothing recorded");
}
