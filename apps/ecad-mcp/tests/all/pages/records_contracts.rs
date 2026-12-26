//! The page commands through MCP record `ModifyPage` with the
//! agent as author, keep a generated page's kind, and are refused with writes off.

use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, GenKind, Op, PageId, PageKind};
use serde_json::json;

use crate::mcp_contracts::{AGENT, Client, reader};

fn page_of(v: &serde_json::Value) -> PageId {
    PageId::parse(v["page"].as_str().unwrap()).unwrap()
}

#[test]
fn page_commands_through_mcp_record_modify_page_by_the_agent() {
    let mut c = Client::new(EcadMcp::in_memory("lane072e", 72, Options { write: true, agent: None }).unwrap());
    let page = page_of(&c.exec("newpage", json!({"title": "Supply"})));
    let before = c.log().len();

    // Each of these is one transaction holding one ModifyPage of the page, by the agent.
    let cases: &[(&str, serde_json::Value)] = &[
        ("renamepage", json!({"page": page.hex(), "title": "Main supply"})),
        ("pageprops", json!({"page": page.hex(), "number": "105a"})),
        ("pageprops", json!({"page": page.hex(), "sheet": "A2"})),
        ("setdefault", json!({"key": "page.type", "level": "page", "page": page.hex(), "value": "network"})),
    ];
    for (i, (cmd, params)) in cases.iter().enumerate() {
        c.exec(cmd, params.clone());
        let log = c.log();
        assert_eq!(log.len(), before + i + 1, "{cmd}: one transaction");
        let last = log.last().unwrap();
        assert_eq!(last.author, Author::Agent(AGENT.into()), "{cmd}");
        assert!(matches!(last.ops.as_slice(), [Op::ModifyPage { id, .. }] if *id == page), "{cmd}: {:?}", last.ops);
    }
    let d = c.doc();
    let p = &d.pages()[&page];
    assert_eq!(p.title, "Main supply");
    assert_eq!(p.number.as_ref().map(ecad_model::PageNo::as_str), Some("105a"));
    assert_eq!(p.sheet.map(|s| s.text()).as_deref(), Some("A2"));
    assert_eq!(p.page_type.as_ref().map(ecad_model::StyleRef::text).as_deref(), Some("network"));
    assert!(p.display.is_empty(), "no page field is left in the display bag: {:?}", p.display);

    // A generated page's kind is a field, set when it is made.
    let cover = page_of(&c.exec("newpage", json!({"generated": "cover"})));
    assert_eq!(c.doc().pages()[&cover].kind, PageKind::Generated(GenKind::Cover));
    // A terminal plan of every strip has no strip; a plan of one strip is its own kind.
    let all = page_of(&c.exec("newpage", json!({"generated": "terminal_blocks"})));
    assert_eq!(c.doc().pages()[&all].kind, PageKind::Generated(GenKind::TerminalBlocks));
    c.exec("openpage", json!({"page": page.hex()}));
    for x in [100, 120] {
        c.exec("wire", json!({"points": [[x, 200], [x, 100]]}));
    }
    let f = c.exec("terminalblocks", json!({"from": [90, 150], "to": [130, 150]}));
    let strip = f["strip"].as_str().unwrap().to_string();
    let one = page_of(&c.exec("newpage", json!({"generated": "terminal_blocks", "strip": strip})));
    let want = ecad_model::DeviceId::parse(&strip).unwrap();
    assert_eq!(c.doc().pages()[&one].kind, PageKind::TerminalStrip { strip: want });

    let mut r = reader();
    for (cmd, params) in cases {
        r.refused("execute", json!({"command": cmd, "params": params}));
    }
}

/// The commands of the trees record one op of the entry they change, by the agent; a page's or the project's new
/// location adds its entry beside the `ModifyPage` or `ModifyProject`. Refused with writes off.
#[test]
fn tree_commands_through_mcp_record_their_entry_s_op_by_the_agent() {
    let mut c = Client::new(EcadMcp::in_memory("lane072e2", 72, Options { write: true, agent: None }).unwrap());
    let page = page_of(&c.exec("newpage", json!({"title": "Supply"})));
    let agent = Author::Agent(AGENT.into());

    c.exec("designationadd", json!({"aspect": "location", "code": "+CP1", "description": "Main panel"}));
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, agent);
    assert!(matches!(last.ops.as_slice(), [Op::AddDesignation(_)]), "{:?}", last.ops);
    let entry = c.doc().project().locations[0].clone();
    assert_eq!(entry.code, "+CP1");
    assert_eq!(entry.description(ecad_model::Language::English).map(ToString::to_string).as_deref(), Some("Main panel"));

    c.exec("designationedit", json!({"aspect": "location", "code": "+CP1", "to": "+CP2"}));
    assert!(matches!(c.log().last().unwrap().ops.as_slice(), [Op::ModifyDesignation { .. }]));
    assert_eq!(c.doc().project().locations[0].code, "+CP2");

    // A page's location: a new code adds its entry and the page names it by id.
    c.exec("pageprops", json!({"page": page.hex(), "location": "+CP7"}));
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, agent);
    assert!(matches!(last.ops.as_slice(), [Op::AddDesignation(_), Op::ModifyPage { .. }]), "{:?}", last.ops);
    let d = c.doc();
    let cp7 = d.project().locations.iter().find(|e| e.code == "+CP7").map(|e| e.id);
    assert_eq!(d.pages()[&page].location, cp7);
    assert!(d.pages()[&page].display.is_empty());

    // The project's own function: a field of the project.
    c.exec("projectprops", json!({"function": "=F1"}));
    let last = c.log().last().cloned().unwrap();
    assert!(matches!(last.ops.as_slice(), [Op::AddDesignation(_), Op::ModifyProject { .. }]), "{:?}", last.ops);
    let d = c.doc();
    assert_eq!(d.project().function.and_then(|f| d.project().function(f)).map(|e| e.code.to_string()).as_deref(), Some("=F1"));
    assert!(!d.display().contains_key("function"));

    // The title and the site are the project's info.
    c.exec("projectprops", json!({"title": "Plant", "props": {"site": "North"}}));
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, agent);
    assert!(last.ops.iter().all(|o| matches!(o, Op::ModifyProject { .. })), "{:?}", last.ops);
    let d = c.doc();
    assert_eq!(d.project().info.get(ecad_model::InfoField::Title), Some("Plant"));
    assert_eq!(d.project().info.get(ecad_model::InfoField::Site), Some("North"));
    assert!(!d.display().contains_key("title") && !d.display().contains_key("site"));

    let mut r = reader();
    for (cmd, params) in [
        ("projectprops", json!({"title": "Other"})),
        ("designationadd", json!({"aspect": "function", "code": "=F9"})),
        ("pageprops", json!({"page": page.hex(), "location": "+CP8"})),
        ("projectprops", json!({"location": "+CP9"})),
    ] {
        r.refused("execute", json!({"command": cmd, "params": params}));
    }
}

/// `describe_command` shows each page, folder and revision command's params and reply schemas.
#[test]
fn describe_command_shows_the_page_commands() {
    crate::common::assert_described(&[
        "newpage",
        "openpage",
        "deletepage",
        "renamepage",
        "movepage",
        "newfolder",
        "renamefolder",
        "movefolder",
        "deletefolder",
        "folderprops",
        "renumberpages",
        "pageprops",
        "projectprops",
        "revision",
        "issuerevision",
        "openrevision",
        "closerevision",
        "comparerevisions",
        "closecompare",
        "cloudchanges",
        "undoissue",
    ]);
}

/// The page, folder and revision commands' replies through `execute` read as their types, and write
/// back exactly what the agent got.
#[test]
fn the_page_commands_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_electrical::pages::commands::folders::{DeletefolderReply, FolderReply, MovefolderReply};
    use ecad_electrical::pages::commands::page_edits::PageMovedReply;
    use ecad_electrical::pages::commands::page_types::{FolderpropsReply, RenumberpagesReply};
    use ecad_electrical::pages::commands::props::RevisionReply;
    use ecad_electrical::pages::commands::sheets::{PageReply, ProjectReply};
    use ecad_engine::pages::commands::pages::{NewpageReply, OpenpageReply};
    use ecad_engine::pages::commands::sheets::CloserevisionReply;

    let mut c = crate::common::writer(73);
    let made: NewpageReply = as_reply(c.exec("newpage", json!({"title": "Supply"})));
    let page = made.page.hex();
    let _: OpenpageReply = as_reply(c.exec("openpage", json!({"page": page})));
    let renamed: PageMovedReply = as_reply(c.exec("renamepage", json!({"page": page, "title": "Main"})));
    assert!(renamed.changed && renamed.title.as_deref() == Some("Main"));
    let _: PageMovedReply = as_reply(c.exec("movepage", json!({"page": page, "index": 1})));
    let folder: FolderReply = as_reply(c.exec("newfolder", json!({"name": "Power"})));
    let f = folder.folder.hex();
    let _: FolderReply = as_reply(c.exec("renamefolder", json!({"folder": f, "name": "Mains"})));
    let into: PageMovedReply = as_reply(c.exec("movepage", json!({"page": page, "folder": f})));
    assert_eq!(into.folder, Some(Some(folder.folder)));
    let top: PageMovedReply = as_reply(c.exec("movepage", json!({"page": page, "folder": null})));
    assert_eq!(top.folder, Some(None));
    let start: FolderpropsReply = as_reply(c.exec("folderprops", json!({"folder": f, "start": "100"})));
    assert_eq!(start.start.as_deref(), Some("100"));
    let _: RenumberpagesReply = as_reply(c.exec("renumberpages", json!({})));
    let props: PageReply = as_reply(c.exec("pageprops", json!({"page": page})));
    assert_eq!(props.title.as_deref(), Some("Main"));
    let _: PageReply = as_reply(c.exec("pageprops", json!({"page": page, "number": "7"})));
    let project: ProjectReply = as_reply(c.exec("projectprops", json!({"title": "Plant"})));
    assert_eq!((project.title.as_deref(), project.changed), (Some("Plant"), Some(true)));
    let _: ProjectReply = as_reply(c.exec("projectprops", json!({})));
    let _: RevisionReply = as_reply(c.exec("revision", json!({"description": "First"})));
    let _: CloserevisionReply = as_reply(c.exec("closerevision", json!({})));
    let _: MovefolderReply = as_reply(c.exec("movefolder", json!({"folder": f, "parent": null})));
    let _: DeletefolderReply = as_reply(c.exec("deletefolder", json!({"folder": f})));
}

/// `ecadinspect` is described with its reply's schema, answers in the inspector's snapshot format
/// (read back as its type with writes off), records nothing, and refuses a step past the head.
#[test]
fn ecadinspect_answers_the_inspector_snapshot_as_its_type() {
    use crate::common::as_reply;
    use ecad_engine::pages::commands::pages::InspectSnapshot;

    let d = reader().ok("describe_command", json!({"id": "ecadinspect"}));
    assert!(d["params"]["properties"]["seq"].is_object() && !d["reply"].is_null(), "{d}");
    let mut c = crate::common::writer(74);
    c.exec("newpage", json!({"title": "Supply"}));
    let before = c.log();
    let live: InspectSnapshot = as_reply(c.exec("ecadinspect", json!({})));
    assert_eq!((live.0["format"].as_str(), live.0["kind"].as_str()), (Some("ecad-inspect/2"), Some("live")), "{}", live.0);
    let first: InspectSnapshot = as_reply(c.exec("ecadinspect", json!({"seq": 0})));
    assert_eq!((first.0["kind"].as_str(), first.0["seq"].as_u64()), (Some("historical"), Some(0)), "{}", first.0);
    assert_eq!(c.log(), before, "a snapshot records nothing");
    let e = reader().refused("execute", json!({"command": "ecadinspect", "params": {"seq": 999}}));
    assert!(!e.is_empty());
}
