//! Styles and standards through MCP: `standard` (`new`, `name`,
//! `remove`), `style`, `deletestyle`, `promote` and `setdefault` at `standard` each record one
//! transaction by `Author::Agent(<client>)`, and one undo restores
//! the document; `styles` and `standard {}` read with writes off. `standard {from}` names another
//! project file, which agents may not read (the server's file rule): refused in words.
//! `describe_command` shows every style command, and each one's reply reads as its type.

use ecad_model::Author;
use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client};

const WRITER_SEED: u64 = 50;

/// Run `command` as the agent: one transaction labelled `label`, and one undo restores the
/// document as it was.
fn one_undoable(c: &mut Client, command: &str, params: serde_json::Value, label: &str) -> serde_json::Value {
    let before = c.doc();
    let n = c.log().len();
    let v = c.exec(command, params.clone());
    let log = c.log();
    assert_eq!(log.len(), n + 1, "{command}: one transaction");
    let t = log.last().unwrap();
    assert_eq!(t.author, Author::Agent(AGENT.into()), "{command}");
    assert!(t.label == label || ecad_electrical::commands::step_words::words_of(&t.label) == label, "{command}: {}", t.label);
    let after = c.doc();
    c.exec("undo", json!({}));
    assert_eq!(c.doc(), before, "{command}: one undo restores the document");
    c.exec("redo", json!({}));
    assert_eq!(c.doc(), after, "{command}: redo");
    v
}

#[test]
fn the_style_commands_record_one_transaction_by_the_agent() {
    let mut c = writer(WRITER_SEED);
    let k = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}))["device"].as_str().unwrap().to_string();
    one_undoable(&mut c, "standard", json!({"new": "House"}), "Make standard House");
    one_undoable(&mut c, "standard", json!({"name": "House 2026"}), "Rename standard House 2026");
    one_undoable(
        &mut c,
        "setdefault",
        json!({"key": "symbol.coil.prefix", "level": "standard", "value": "Q"}),
        "Default Tag prefix: Contactor / relay coil",
    );
    one_undoable(&mut c, "setstyle", json!({"catalogue": "text", "id": "tag", "fields": {"colour": "RD"}}), "Text style Tag: colour none → RD");
    let v = one_undoable(
        &mut c,
        "setstyle",
        json!({"catalogue": "text", "new": true, "name": "Tag large", "fields": {"height": 5}}),
        "New text style Tag large",
    );
    let large = v["id"].as_str().unwrap().to_string();
    c.exec("setdefault", json!({"key": "text.tag.style", "level": "object", "device": k, "value": large}));
    one_undoable(&mut c, "promote", json!({"catalogue": "text", "id": large}), "Promote Tag large");
    one_undoable(&mut c, "deletestyle", json!({"catalogue": "text", "id": large, "replace_with": "tag"}), "Delete text style Tag large");
    one_undoable(&mut c, "standard", json!({"remove": true, "replace_with": {"text": "tag"}}), "Back to IEC from House 2026");
    // The reads record nothing.
    let n = c.log().len();
    assert_eq!(c.exec("standard", json!({}))["name"], json!("IEC (built in)"));
    // The PLC kinds `channel_text` and `address` and the `terminal_text` are among them.
    assert!(
        c.exec("styles", json!({"catalogue": "text", "users": true}))["styles"]
            .as_array()
            .is_some_and(|a| a.len() == ecad_model::look::TextKind::ALL.len())
    );
    assert_eq!(c.log().len(), n);
    // Another project file is not the agent's to read.
    let m = c.refused("execute", json!({"command": "standard", "params": {"from": "other.ecadproj"}}));
    assert!(m.contains("`from` names a file"), "{m}");
    assert_eq!(c.log().len(), n);
}

#[test]
fn the_reads_answer_with_writes_off() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    assert_eq!(r.exec("standard", json!({}))["name"], json!("IEC (built in)"));
    assert_eq!(r.exec("styles", json!({"catalogue": "frame"}))["styles"][0]["id"], json!("sheet"));
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}

/// `wiretype` and `wire {wire_type}` by the agent.
#[test]
fn wire_type_and_wire_with_a_wire_type_by_the_agent() {
    let mut c = writer(WRITER_SEED);
    let w = c.wire_pp(json!({"points": [[10, 150], [60, 150]], "potential": "24V"}))["wire"].as_str().unwrap().to_string();
    c.exec("setstyle", json!({"catalogue": "wire", "new": true, "name": "Signal"}));
    one_undoable(&mut c, "wiretype", json!({"wire": w, "value": "signal"}), "Wire type Signal");
    c.points_at(&[(10.0, 170.0), (60.0, 170.0)]);
    let n = c.log().len();
    let v = c.exec("wire", json!({"points": [[10, 170], [60, 170]], "wire_type": "Panel wire"}));
    assert_eq!(c.log().len(), n + 1, "one transaction");
    assert_eq!(c.log().last().unwrap().author, Author::Agent(AGENT.into()));
    let id = v["wire"].as_str().unwrap();
    let d = c.doc();
    let cond = d.wires().iter().find(|(k, _)| k.hex() == id).unwrap().1;
    assert_eq!(cond.wire_type.as_ref().map(ecad_model::StyleRef::text).as_deref(), Some("panel"));
}

#[test]
fn describe_command_shows_the_style_commands() {
    crate::common::assert_described(&[
        "styles",
        "standard",
        "setstyle",
        "deletestyle",
        "promote",
        "defaults",
        "setdefault",
        "textstyle",
        "pagetexts",
        "textplace",
        "showtext",
        "hiddentext",
    ]);
}

#[test]
fn the_style_commands_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_drawing_style::text::commands::TextstyleReply;
    use ecad_electrical::styles::commands::defaults::DefaultsReply;
    use ecad_electrical::styles::commands::styles::{DeletestyleReply, PromoteReply, StandardInfo, StandardReply, StyleRow, StylesReply};
    use ecad_electrical::styles::commands::text::{DefaultEntry, PagetextsReply};
    use ecad_electrical::styles::commands::text_places::TextplaceReply;
    use ecad_engine::styles::commands::{HiddentextReply, ShowLevelWord, ShowtextReply};

    let mut c = writer(WRITER_SEED + 1);
    let placed = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let (k, rep) = (placed["device"].as_str().unwrap().to_string(), placed["representation"].as_str().unwrap().to_string());

    let iec: StandardReply = as_reply(c.exec("standard", json!({})));
    assert!(matches!(iec, StandardReply::Read(StandardInfo::Iec { .. })), "{iec:?}");
    let made: StandardReply = as_reply(c.exec("standard", json!({"new": "House"})));
    assert!(matches!(&made, StandardReply::Changed { changed: true, standard: StandardInfo::Own { .. }, .. }), "{made:?}");
    let own: StandardReply = as_reply(c.exec("standard", json!({})));
    assert!(matches!(own, StandardReply::Read(StandardInfo::Own { .. })), "{own:?}");

    let styles: StylesReply = as_reply(c.exec("styles", json!({"catalogue": "text", "users": true})));
    assert!(styles.styles.iter().all(|s| s.users.is_some()));
    let large: StyleRow = as_reply(c.exec("setstyle", json!({"catalogue": "text", "new": true, "name": "Tag large", "fields": {"height": 5}})));
    assert_eq!(large.changed, Some(true));
    let promoted: PromoteReply = as_reply(c.exec("promote", json!({"catalogue": "text", "id": large.id})));
    assert!(matches!(promoted, PromoteReply::Style { .. }), "{promoted:?}");
    let _: DeletestyleReply = as_reply(c.exec("deletestyle", json!({"catalogue": "text", "id": large.id, "replace_with": "tag"})));

    let defaults: DefaultsReply = as_reply(c.exec("defaults", json!({"group": "Text"})));
    assert!(!defaults.defaults.is_empty());
    let one: DefaultsReply = as_reply(c.exec("defaults", json!({"key": "symbol.coil.prefix"})));
    assert_eq!(one.defaults.len(), 1, "{one:?}");
    let set: DefaultEntry = as_reply(c.exec("setdefault", json!({"key": "symbol.coil.prefix", "value": "KA"})));
    assert_eq!(set.changed, Some(true));
    let promoted: PromoteReply = as_reply(c.exec("promote", json!({"key": "symbol.coil.prefix"})));
    assert!(matches!(promoted, PromoteReply::Default { .. }), "{promoted:?}");
    let family: DefaultEntry = as_reply(c.exec("setdefault", json!({"key": "symbol.coil.prefix", "level": "standard", "value": "Q"})));
    assert_eq!((family.key.as_str(), family.changed), ("symbol.coil.prefix", Some(true)));

    let table: TextstyleReply = as_reply(c.exec("textstyle", json!({})));
    assert!(!table.changed && !table.kinds.is_empty());
    let _: TextstyleReply = as_reply(c.exec("textstyle", json!({"kind": "tag", "weight": "bold"})));
    let texts: PagetextsReply = as_reply(c.exec("pagetexts", json!({})));
    assert!(!texts.texts.is_empty());
    let moved: TextplaceReply = as_reply(c.exec("textplace", json!({"representation": rep, "at": [120, 90]})));
    assert!(moved.changed && moved.stored && moved.at.is_some(), "{moved:?}");
    let back: TextplaceReply = as_reply(c.exec("textplace", json!({"representation": rep, "reset": true})));
    assert!(back.changed && !back.stored, "{back:?}");

    let shown: ShowtextReply = as_reply(c.exec("showtext", json!({"kind": "tag", "show": "no", "device": k})));
    assert_eq!((shown.level, shown.changed), (ShowLevelWord::Device, true));
    let project: ShowtextReply = as_reply(c.exec("showtext", json!({"kind": "tag", "show": null})));
    assert_eq!((project.level, project.target), (ShowLevelWord::Project, None));
    let _: HiddentextReply = as_reply(c.exec("hiddentext", json!({"on": true})));
}
