//! Terminals ▸ Connectors: every pin of the project's connectors, with what lands on its socket at the left and on its plug at
//! the right. It is the connector plan on screen ([`ecad_electrical::reports::connector_plan`]): the drawing says what is on a
//! pin, so nothing is typed here.
//!
//! **Update map.** That of [`crate::reports::plain_list`].

use ecad_electrical::reports::kept::{ReportModels, RowsOf};
use ecad_model::Document;
use ecad_model::objects::report::ConnectorColumn;
use ecad_text_macros::tr;

use crate::reports::plain_list::{PlainList, RowAt};

impl Default for PlainList<ConnectorColumn> {
    fn default() -> Self {
        PlainList::new("ecad.lists.connectors", "connectors", tr!("printed.no_connectors"))
    }
}

/// What each row is: a pin of a connector.
fn at(of: &RowsOf) -> Vec<RowAt> {
    let RowsOf::ConnectorPins(_, pins) = of else { return Vec::new() };
    let part = |r: &ecad_electrical::reports::connector_plan::ConnectorPin| r.pin.strip_prefix(&r.connector).unwrap_or(&r.pin).to_string();
    pins.iter().map(|r| RowAt { device: r.device, part: part(r), go: r.go }).collect()
}

fn width(c: ConnectorColumn) -> f32 {
    use ConnectorColumn as C;
    match c {
        C::SocketFrom | C::PlugTo => 180.0,
        C::SocketLocation | C::PlugLocation => 140.0,
        C::Pin | C::Connector | C::Potential | C::Page => 110.0,
        _ => 100.0,
    }
}

/// Bring the list up to date.
pub(crate) fn sync(list: &mut PlainList<ConnectorColumn>, serial: u64, doc: &Document, o: &ReportModels) {
    list.sync(serial, doc, o, at, width);
}
