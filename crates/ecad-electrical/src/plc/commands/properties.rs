//! The command line a row of Properties writes for a slot or a channel.

use std::collections::BTreeMap;

use ecad_model::DeviceId;

use crate::plc::{commands, node};

/// The command line a Slot row writes (`plcslot`), or `None` for any other key.
pub fn edit_line(c: DeviceId, key: &str, value: Option<&str>) -> Option<String> {
    use crate::commands::input::TextOrNumber;
    use crate::commands::request::line;
    use commands::channel::{Plcchannel, PlcchannelParams};
    use commands::nodes::{Plcslot, PlcslotParams};
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let mut p = PlcslotParams { slot: c.hex(), node: None, slot_number: None, swap: None };
    match key {
        node::NODE_KEY => p.node = Some(v.filter(|t| !t.eq_ignore_ascii_case("none")).map(str::to_string)),
        node::SLOT_KEY => p.slot_number = v.map(|t| TextOrNumber::Text(t.to_string())),
        k => {
            // Properties ▸ Channel: a pin row (`plc.pin#<i>#<role>`) writes `plcchannel {pins}`.
            let (i, role) = k.strip_prefix("plc.pin#")?.split_once('#')?;
            let i: u32 = i.parse().ok()?;
            let pins = BTreeMap::from([(role.to_string(), v.unwrap_or_default().to_string())]);
            let p = PlcchannelParams {
                slot: c.hex(),
                index: Some(TextOrNumber::Number(i.into())),
                pins: Some(Some(pins)),
                ..PlcchannelParams::default()
            };
            return line::<Plcchannel>(&p).ok();
        }
    }
    line::<Plcslot>(&p).ok()
}
