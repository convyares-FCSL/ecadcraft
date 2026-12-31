//! `plcchannel`: one channel's data. The rules are
//! [`super::plan_channel`]; the command is generic ([`crate::commands::run`]), one definition ([`Plcchannel`]). The line an edit of
//! a row of the I/O list writes is made here too ([`Row::edit_line`]).

use std::collections::BTreeMap;

use ecad_model::{ConnectionPointId, DeviceId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{ChannelInput, channel_number, plan_channel, plan_several};
use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::iolist::{FREE, Field, Row};
use ecad_model::objects::signal_range::SignalRange;

/// Sets one PLC channel's data, or what several (`channels`) are and carry, in one transaction. `move_to` gives the points of one drawn copy of the channel
/// (`connection_point`, or the last-drawn copy) the channel with that number.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcchannelParams {
    /// The slot: an ID or a tag.
    pub slot: String,
    /// The channel number, as shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<TextOrNumber>,
    /// The 0-based channel index (stands for `channel` when that is absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<TextOrNumber>,
    /// Several channels, by the numbers shown, in place of `channel`: they take `kind`, `signal`, `range`,
    /// `min`, `max`, `unit`, `safety`, `safe` and `not_used` together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<Vec<TextOrNumber>>,
    /// What the channel is: `DI`, `DQ`, `AI`, `AO`, `IOL`, `Position` or `Measurement`; null: what the slot's type says. It
    /// then carries that kind's first signal, unless `signal` says another.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub kind: Option<Option<String>>,
    /// The signal it carries, of its kind, by its word or its exact name (`pt100`, `4..20 mA`), or `custom:` and a name of
    /// your own; null: as the slot's others.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub signal: Option<Option<String>>,
    /// What the value of an analogue, position or measurement channel stands for, in one text: `0..10 bar`. The unit is
    /// one by its symbol (`bar`, `°C` or `degC`, `m³/h` or `m3/h`), or `custom:` and a name of your own. Either can be
    /// given without the other; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub range: Option<Option<String>>,
    /// The value at the low end of the range alone; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub min: Option<Option<TextOrNumber>>,
    /// The value at its high end alone; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub max: Option<Option<TextOrNumber>>,
    /// The unit of the range alone; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub unit: Option<Option<String>>,
    /// Whether it is a safety channel: `safety` or `standard`; `slot` or null: as its slot is.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub safety: Option<Option<String>>,
    /// Whether it is stated not to be used, which quiets its checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_used: Option<bool>,
    /// The channel's description; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub text: Option<Option<String>>,
    /// A typed address; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub address: Option<Option<String>>,
    /// The PLC variable; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plc_variable: Option<Option<String>>,
    /// The safe state (outputs); null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub safe: Option<Option<String>>,
    /// New pins: {role: pin}.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pins: Option<Option<BTreeMap<String, String>>>,
    /// Give a drawn copy of the channel this channel number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub move_to: Option<Option<TextOrNumber>>,
    /// With `move_to`: a connection point of the copy to move (absent: the last drawn).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
}

/// `plcchannel`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcchannelReply {
    /// The slot.
    pub slot: DeviceId,
    /// The channel number, as shown (of several, the first given).
    pub channel: u32,
    /// Whether anything changed.
    pub changed: bool,
    /// What changed, in words (none when nothing did).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl Reply for PlcchannelReply {}

/// `plcchannel`: set one channel's data.
pub enum Plcchannel {}
impl Request for Plcchannel {
    const ID: &'static str = "plcchannel";
    type Params = PlcchannelParams;
    type Reply = PlcchannelReply;
}

impl Generic for Plcchannel {
    const TITLE: &'static str = "Channel";

    fn run(p: PlcchannelParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcchannelReply>, CmdError> {
        let number = |t: Option<TextOrNumber>| t.map(|t| channel_number(&t.text())).transpose();
        let channel = number(p.channel)?;
        // `index` (0-based, Properties ▸ Channel's pin rows) stands for `channel` when that is absent.
        let index = number(p.index)?;
        let several = p.channels.map(|v| v.iter().map(|t| channel_number(&t.text())).collect::<Result<Vec<u32>, _>>()).transpose()?;
        if channel.is_none() && index.is_none() && several.is_none() {
            return Err(CmdError::refused("`channel` (a number as shown) is required"));
        }
        let values: Vec<(&'static str, Option<String>)> = [
            (crate::plc::signals::KIND, p.kind),
            (crate::plc::signals::SIGNAL, p.signal),
            (crate::plc::signals::RANGE, p.range),
            (crate::plc::signals::MIN, p.min.map(|v| v.map(|t| t.text()))),
            (crate::plc::signals::MAX, p.max.map(|v| v.map(|t| t.text()))),
            (crate::plc::signals::UNIT, p.unit),
            ("text", p.text),
            ("address", p.address),
            (crate::plc::signals::PLC_VARIABLE, p.plc_variable),
            (crate::plc::signals::SAFETY, p.safety),
            (crate::plc::signals::SAFE, p.safe),
            (crate::plc::signals::NOT_USED, p.not_used.map(|x| x.then(|| ecad_model::naming::words::flag_word(x).to_string()))),
        ]
        .into_iter()
        .filter_map(|(what, v)| v.map(|v| (what, v)))
        .collect();
        if let Some(several) = several {
            if channel.is_some() || index.is_some() || p.pins.is_some() || p.move_to.is_some() || p.connection_point.is_some() {
                return Err(CmdError::input(
                    "`channels` takes no `channel`, `index`, `pins`, `move_to` or `connection_point`: those are one channel's",
                ));
            }
            let plan = plan_several(cx.doc, &p.slot, &several, &values)?;
            let (slot, channel) = (plan.slot, plan.shown);
            if plan.ops.is_empty() {
                return Ok(Outcome::answer(PlcchannelReply { slot, channel, changed: false, message: None }).echo_message());
            }
            let message = Some(format!("{}: {}.", plan.who, plan.said.join(", ")));
            return Ok(Outcome::edit("Channel data", plan.ops, PlcchannelReply { slot, channel, changed: true, message }).echo_message());
        }
        let input = ChannelInput {
            channel,
            index,
            values,
            pins: p.pins,
            move_to: p.move_to.map(|m| m.map(|t| t.text())),
            connection_point: p.connection_point,
        };
        let plan = plan_channel(cx.doc, &p.slot, &input)?;
        let (c, shown) = (plan.slot, plan.shown);
        if plan.ops.is_empty() {
            return Ok(Outcome::answer(PlcchannelReply { slot: c, channel: shown, changed: false, message: None }).echo_message());
        }
        let message = format!("{} channel {shown}: {}.", plan.who, plan.said.join(", "));
        Ok(Outcome::edit("Channel data", plan.ops, PlcchannelReply { slot: c, channel: shown, changed: true, message: Some(message) }).echo_message())
    }
}

impl PlcchannelParams {
    /// Take `value`, typed in the part `field` of a range: that part, or the whole range where it writes the ends of one
    /// (`0..10 bar`).
    pub fn give_range(&mut self, field: Field, value: &str) {
        let v = value.trim();
        let given = (!v.is_empty()).then(|| v.to_string());
        match field {
            _ if SignalRange::has_ends(v) => self.range = Some(given),
            Field::Min => self.min = Some(given.map(TextOrNumber::Text)),
            Field::Max => self.max = Some(given.map(TextOrNumber::Text)),
            _ => self.unit = Some(given),
        }
    }
}

impl Row {
    /// The `plcchannel` line an edit of `field` to `value` writes, or `None`
    /// when the edit changes nothing or is refused: an input has no safe state, the placeholder of
    /// a free channel is not a PLC variable, the own safe state typed again changes nothing, and pins that
    /// are not `role:pin` pairs (see [`crate::fields::pin_pairs`]).
    #[must_use]
    pub fn edit_line(&self, field: Field, value: &str) -> Option<String> {
        let v = value.trim();
        let text = |v: &str| Some((!v.is_empty()).then(|| v.to_string()));
        let mut p =
            PlcchannelParams { slot: self.slot.hex(), channel: Some(TextOrNumber::Number(self.channel.into())), ..PlcchannelParams::default() };
        match field {
            Field::Text => p.text = text(v),
            Field::Variable if self.plc_variable.is_none() && (v == FREE || v.is_empty()) => return None,
            Field::Variable => p.plc_variable = text(v),
            Field::Safe => {
                self.safe_default.as_ref()?;
                if self.safe.as_deref().is_some_and(|s| crate::plc::signals::safe_words(s) == v) {
                    return None;
                }
                p.safe = text(v);
            }
            Field::Address => {
                // The `*` that marks a typed address is not part of it.
                p.address = text(v.strip_suffix('*').unwrap_or(v).trim());
            }
            Field::Kind => p.kind = text(v),
            Field::Signal if self.signal.as_ref().is_some_and(|s| s.label() == v || s.text() == v) => return None,
            Field::Signal => p.signal = text(v),
            Field::Min | Field::Max | Field::Unit => {
                if self.shown(field) == v {
                    return None;
                }
                p.give_range(field, v);
            }
            Field::Safety => p.safety = text(v),
            Field::NotUsed => p.not_used = Some(ecad_model::naming::words::flag(v)?),
            Field::Pins => {
                let mut pins = BTreeMap::new();
                match self.pins.as_slice() {
                    [(role, _)] => {
                        pins.insert(ecad_model::Word::word(*role).to_string(), v.to_string());
                    }
                    many => {
                        let roles: Vec<ecad_model::ChannelRole> = many.iter().map(|(r, _)| *r).collect();
                        for (role, pin) in crate::fields::pin_pairs(v, &roles).ok()? {
                            pins.insert(role, pin);
                        }
                    }
                }
                if pins.is_empty() {
                    return None;
                }
                p.pins = Some(Some(pins));
            }
        }
        crate::commands::request::line::<Plcchannel>(&p).ok()
    }
}
