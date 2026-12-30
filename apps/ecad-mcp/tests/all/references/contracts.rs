//! MCP contract: `setprop` with `contacts` and `mirror`,
//! `mirrormove` and a `place` join through `execute` record the agent's transaction and are
//! refused with writes off; `references`, `contacts` and `refgoto` work with writes off and record
//! nothing.

use ecad_engine::agent::policy;
use ecad_model::{Author, Op};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client, reader};

const WRITER_SEED: u64 = 25;

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

fn last_by_agent(c: &mut Client) -> Vec<Op> {
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    last.ops
}

#[test]
fn cross_reference_commands_through_execute() {
    let mut c = writer(WRITER_SEED);
    let coil = c.exec("place", json!({"symbol": "coil", "at": [75, 180]}));
    let k1 = hex(&coil, "device");
    c.exec("place", json!({"symbol": "power3", "at": [125, 180], "device": k1}));
    // The offer: one `setprop`, by the agent.
    c.exec("setprop", json!({"device": k1, "key": "contacts", "value": "3P+1NO+1NC"}));
    assert!(matches!(&last_by_agent(&mut c)[..], [Op::ModifyDevice { after, .. }] if offered(after).as_deref() == Some("3P+1NO+1NC")));
    // A join takes the offered labels.
    let no = c.exec("place", json!({"symbol": "no", "at": [100, 100], "device": k1}));
    assert_eq!(no["offer_slot"], json!(true));
    assert!(
        last_by_agent(&mut c)
            .iter()
            .any(|o| matches!(o, Op::AddConnectionPoint { connection_point, .. } if connection_point.label.as_deref() == Some("13")))
    );
    // The table's placement, by `setprop` and by Move Mirror Table.
    c.exec("setprop", json!({"device": k1, "key": "mirror", "value": "below"}));
    assert!(
        matches!(&last_by_agent(&mut c)[..], [Op::ModifyDevice { after, .. }] if table(after) == Some(ecad_model::objects::devices::ContactTable::Below))
    );
    let m = c.exec("mirrormove", json!({"device": k1, "at": [90, 150]}));
    assert_eq!(m["mirror"], json!("at 15,-30"), "{m}");
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.label, "Move contact table: -K01");
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    // Which contacts the table lists: set, and refused with the choices named.
    c.exec("setprop", json!({"device": k1, "key": "contact_rows", "value": "used"}));
    let no_choice = c.refused("execute", json!({"command": "setprop", "params": {"device": k1, "key": "contact_rows", "value": "some"}}));
    assert!(no_choice.to_string().contains("used or all"), "{no_choice}");
    // The reads record nothing.
    let n = c.log().len();
    let x = c.exec("references", json!({"device": k1}));
    assert_eq!(x["references"].as_array().unwrap().len(), 8, "{x}");
    let t = c.exec("contacts", json!({"device": k1}));
    assert_eq!(t["offer"], json!("3P+1NO+1NC"));
    assert_eq!(t["rows"].as_array().unwrap().len(), 5);
    assert_eq!((&t["contact_rows"], &t["contact_rows_from"]), (&json!("used"), &json!("device")));
    let g = c.exec("refgoto", json!({"source": hex(&no, "representation")}));
    assert_eq!(g["target"], json!(hex(&coil, "representation")));
    assert_eq!(c.log().len(), n, "reads record nothing");
}

#[test]
fn with_writes_off_the_writes_are_refused_and_the_reads_work() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("setprop", json!({"device": "00000000000000000000000000000001", "key": "contacts", "value": "3P"})),
        ("setprop", json!({"device": "00000000000000000000000000000001", "key": "mirror", "value": "off"})),
        ("mirrormove", json!({"device": "00000000000000000000000000000001", "placement": "off"})),
        ("place", json!({"symbol": "no", "at": [0, 0], "device": "00000000000000000000000000000001"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    let x = c.exec("references", json!({}));
    assert_eq!(x["references"], json!([]));
    let m = c.refused("execute", json!({"command": "contacts", "params": {"device": "00000000000000000000000000000001"}}));
    assert!(m.contains("No such device."), "{m}");
    let m = c.refused("execute", json!({"command": "refgoto", "params": {"source": "00000000000000000000000000000001"}}));
    assert!(m.contains("No such reference."), "{m}");
    assert_eq!(c.log(), before, "nothing recorded");
}

/// What device `d` offers, as written.
fn offered(d: &ecad_model::Device) -> Option<String> {
    match &d.device_type {
        ecad_model::DeviceType::Switching(s) => Some(s.contacts.to_string()),
        _ => None,
    }
}

/// Where switching device `d`'s contact table goes, when it says so itself.
fn table(d: &ecad_model::Device) -> Option<ecad_model::objects::devices::ContactTable> {
    match &d.device_type {
        ecad_model::DeviceType::Switching(s) => s.contact_table,
        _ => None,
    }
}

/// Each cross-reference command describes its params and its reply, and its answer reads as its reply type.
#[test]
fn the_reference_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::references::commands::add::AddReferenceReply;
    use ecad_electrical::references::commands::cables::CablereferencesReply;
    use ecad_electrical::references::commands::devices::MirrormoveReply;
    use ecad_electrical::references::devices::read::{ContactsReply, PlacementFrom, RefKind, ReferencesReply};
    use ecad_engine::references::commands::cables::CablegotoReply;
    use ecad_engine::references::commands::devices::RefgotoReply;
    fn read<T: ecad_electrical::commands::run::Reply>(v: Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let mut c = writer(WRITER_SEED);
    for id in ["references", "contacts", "mirrormove", "refgoto", "addreference", "cablereferences", "cablegoto"] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    let coil = c.exec("place", json!({"symbol": "coil", "at": [75, 180]}));
    let k1 = hex(&coil, "device");
    c.exec("setprop", json!({"device": k1, "key": "contacts", "value": "1NO+1NC"}));
    let no = c.exec("place", json!({"symbol": "no", "at": [100, 100], "device": k1}));
    let moved: MirrormoveReply = read(c.exec("mirrormove", json!({"device": k1, "placement": "right"})));
    assert!(moved.changed && moved.mirror.as_deref() == Some("right") && moved.message.is_some(), "{moved:?}");
    let refs: ReferencesReply = read(c.exec("references", json!({"device": k1})));
    assert!(refs.references.iter().any(|r| r.kind == RefKind::Contact) && refs.next.is_none(), "{refs:?}");
    let table: ContactsReply = read(c.exec("contacts", json!({"device": k1})));
    assert!(table.placement_from == PlacementFrom::Device && table.rows.len() == 2 && table.head.is_some(), "{table:?}");
    let gone: RefgotoReply = read(c.exec("refgoto", json!({"source": hex(&no, "representation")})));
    assert_eq!(gone.target.hex(), hex(&coil, "representation"));
    for y in [0, 5] {
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
    let slash = c.exec("cableslash", json!({"from": [28, -3], "to": [32, 12], "tag": "C1"}));
    let cable = hex(&slash, "cable");
    let here: AddReferenceReply = read(c.exec("addreference", json!({"cable": cable, "direction": "to", "at": [65, 3]})));
    assert!(here.orphan && here.partner.is_none(), "{here:?}");
    let page = c.exec("newpage", json!({"title": "Field"}));
    c.exec("openpage", json!({"page": hex(&page, "page")}));
    let there: AddReferenceReply =
        read(c.exec("addreference", json!({"cable": cable, "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})));
    assert!(there.partner == Some(here.reference) && !there.routes.is_empty() && !there.messages.is_empty(), "{there:?}");
    let listed: CablereferencesReply = read(c.exec("cablereferences", json!({"cable": cable})));
    assert!(listed.references.len() == 2 && listed.references.iter().all(|r| !r.orphan), "{listed:?}");
    let back: CablegotoReply = read(c.exec("cablegoto", json!({"reference": there.reference.hex()})));
    assert_eq!(back.reference, here.reference);
    // A wire's is the same command: an arrow that belongs with the others of its name.
    let one: AddReferenceReply = read(c.exec("addreference", json!({"name": "24V", "direction": "to", "at": [100, 200]})));
    assert!(one.arrow.is_some() && one.orphan, "{one:?}");
    let two: AddReferenceReply = read(c.exec("addreference", json!({"name": "24V", "direction": "from", "at": [140, 200]})));
    assert_eq!((two.partner, two.orphan), (Some(one.reference), false), "{two:?}");
    // One end alone, described; then the other, linked with it.
    let one: AddReferenceReply = read(c.exec("addreference", json!({"direction": "to", "at": [100, 220], "description": "TO PSU"})));
    assert!(one.orphan, "{one:?}");
    let two: AddReferenceReply = read(c.exec("addreference", json!({"direction": "from", "at": [140, 220], "link": one.reference})));
    assert_eq!((two.partner, two.orphan), (Some(one.reference), false), "{two:?}");
    // Both ends in one step.
    let both: AddReferenceReply =
        read(c.exec("addreference", json!({"direction": "to", "at": [100, 240], "other": {"at": [140, 240], "description": "FROM PLC"}})));
    assert!(both.partner.is_some() && !both.orphan, "{both:?}");
    // Parted, then linked again.
    c.exec("setprop", json!({"aids": [both.arrow], "key": "link", "value": null}));
    c.exec("setprop", json!({"aids": [both.arrow], "key": "link", "value": both.partner}));
}
