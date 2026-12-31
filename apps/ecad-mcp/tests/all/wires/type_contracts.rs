//! `setstyle` on a wire type through MCP records the
//! typed record (insulation, manufacturer), and `wiresize` its sizes with their colours, as the agent.

use ecad_mcp::{EcadMcp, Options};
use ecad_model::objects::styles::wire::Insulation;
use ecad_model::{Author, Op, StyleCatalogue};
use serde_json::json;

use crate::mcp_contracts::{AGENT, Client};

#[test]
fn setstyle_records_a_typed_wire_type() {
    let mut c = Client::new(EcadMcp::in_memory("lane072g", 72, Options { write: true, ..Options::default() }).unwrap());
    let before = c.log().len();
    let params = json!({"catalogue": "wire", "id": "panel", "fields": {"manufacturer": "Wire Works", "insulation": "XLPE"}});
    c.exec("setstyle", params.clone());
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    let [Op::SetStyle { catalogue: StyleCatalogue::Wire, after: Some(r), .. }] = last.ops.as_slice() else { panic!("{:?}", last.ops) };
    let w = r.body.wire().expect("a wire type body");
    assert_eq!(w.manufacturer.as_ref().map(ToString::to_string).as_deref(), Some("Wire Works"));
    assert_eq!(w.insulation, Some(Insulation::Xlpe));
    c.exec("wiresize", json!({"wire_type": "Panel wire", "size": "6 mm²", "colours": [{"colour": "green/yellow"}]}));
    let log = c.log();
    let last = log.last().unwrap();
    assert_eq!((log.len(), &last.author), (before + 2, &Author::Agent(AGENT.into())));
    let [Op::SetStyle { after: Some(r), .. }] = last.ops.as_slice() else { panic!("{:?}", last.ops) };
    let line = r.body.wire().and_then(|w| w.sizes.lines().first()).expect("a size");
    assert_eq!((line.size.to_string().as_str(), line.colours[0].colours.to_string().as_str()), ("6", "GN/YE"));
}

#[test]
fn a_value_the_field_does_not_take_is_refused() {
    let mut c = Client::new(EcadMcp::in_memory("lane072g-bad", 72, Options { write: true, ..Options::default() }).unwrap());
    let before = c.log().len();
    for fields in [json!({"insulation": "paper"}), json!({"size": "6"}), json!({"colours": "GN/YE"}), json!({"line_colour": "tartan"})] {
        c.refused("execute", json!({"command": "setstyle", "params": {"catalogue": "wire", "id": "panel", "fields": fields}}));
    }
    assert_eq!(c.log().len(), before, "nothing recorded");
}

/// A cable type takes a core colour scheme; recorded typed, as the agent.
#[test]
fn setstyle_records_a_cable_type_with_a_core_scheme() {
    use ecad_model::objects::styles::cable::CoreScheme;
    let mut c = Client::new(EcadMcp::in_memory("lane072g-cable", 72, Options { write: true, ..Options::default() }).unwrap());
    let params =
        json!({"catalogue": "cable", "new": true, "name": "Power 5G", "fields": {"cores": "5G", "size": "2.5", "core_scheme": "harmonised"}});
    c.exec("setstyle", params.clone());
    let log = c.log();
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    let [Op::SetStyle { catalogue: StyleCatalogue::Cable, after: Some(r), .. }] = last.ops.as_slice() else { panic!("{:?}", last.ops) };
    let t = r.body.cable().expect("a cable type body");
    assert_eq!(t.core_scheme, Some(CoreScheme::Harmonised));
    assert_eq!(t.cores.as_ref().map(ToString::to_string).as_deref(), Some("5G"));
    c.refused(
        "execute",
        json!({"command": "setstyle", "params": {"catalogue": "cable", "new": true, "name": "Bad", "fields": {"core_scheme": "rainbow"}}}),
    );
}
