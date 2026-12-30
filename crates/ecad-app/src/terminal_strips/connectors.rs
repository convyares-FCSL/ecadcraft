//! Terminals ▸ Connectors: every pin of the project's connectors, with what lands on its socket at the left and on its plug at
//! the right. It is the connector plan on screen ([`ecad_electrical::reports::connector_plan`]): the drawing says what is on a
//! pin, so nothing is typed here.
//!
//! **Update map.** That of [`crate::reports::plain_list`].

use ecad_electrical::reports::connector_plan::ConnectorPin;
use ecad_electrical::reports::kept::RowsOf;
use ecad_model::objects::report::ConnectorColumn;
use ecad_text_macros::tr;

use crate::reports::plain_list::{PlainRows, RowAt, Words};

impl PlainRows for ConnectorColumn {
    const TABLE: (&'static str, &'static str) = ("ecad.lists.connectors", "connectors");
    const NAMES: &'static [Self] = &[ConnectorColumn::Connector, ConnectorColumn::Pin];

    fn words() -> Words {
        Words {
            empty: tr!("printed.no_connectors"),
            filter: tr!("connectors.list.filter"),
            pick_first: tr!("connectors.list.pick_a_pin_first"),
            not_drawn: tr!("connectors.list.pin_not_drawn"),
            read_only: tr!("connectors.list.a_connector_is_drawn"),
            count: |n| tr!("connectors.list.n_pin", n = n),
        }
    }

    /// A pin of a connector.
    fn at(of: &RowsOf) -> Vec<RowAt> {
        let RowsOf::ConnectorPins(_, pins) = of else { return Vec::new() };
        let part = |r: &ConnectorPin| r.pin.strip_prefix(&r.connector).unwrap_or(&r.pin).to_string();
        pins.iter().map(|r| RowAt { device: r.device, part: part(r), go: r.go }).collect()
    }

    fn wide(self) -> f32 {
        use ConnectorColumn as C;
        match self {
            C::SocketFrom | C::PlugTo => 180.0,
            C::SocketLocation | C::PlugLocation | C::PinDescription => 140.0,
            C::Pin | C::Connector | C::Potential | C::Page => 110.0,
            _ => 100.0,
        }
    }
}
