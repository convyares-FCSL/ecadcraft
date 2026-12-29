//! `testpulse`: what a connection point or a PLC channel does with a test pulse, the signal a safety relay or a safety output
//! sends down each channel of a safety circuit. What it means: [`ecad_model::objects::test_pulse`].

use ecad_model::objects::test_pulse::{PointPulse, PulseName, PulseUse, TestPulse};
use ecad_model::{ConnectionPoint, DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::point_wires::points_named;
use crate::commands::input::TextOrNumber;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Says that a connection point or a PLC channel gives a test pulse, or expects one. Leave out `use` to take what was said
/// off again.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct TestpulseParams {
    /// The device, or the PLC slot, by tag or ID (`-K3`).
    pub device: String,
    /// The connection point, by its label (`S11`). Give this or `channel`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
    /// The slot's channel, by the number shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<TextOrNumber>,
    /// `gives`: it sends the pulse. `expects`: it is an input that must see this pulse. Left out: nothing is said of it.
    #[serde(rename = "use", default, skip_serializing_if = "Option::is_none")]
    pub pulse_use: Option<PulseUse>,
    /// The pulse's name (`T1`), needed with `use`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The device that sends it, by tag or ID, when that is another one. Left out: its own device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// What `testpulse` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TestpulseReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The point or channel as people write it (`-K3:S11`).
    pub at: String,
    /// What it does with a pulse now, in words (`gives T1 of -K3`); left out when nothing is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<String>,
}
impl Reply for TestpulseReply {}

/// `testpulse`: what a point or a channel does with a test pulse.
pub enum Testpulse {}
impl Request for Testpulse {
    const ID: &'static str = "testpulse";
    type Params = TestpulseParams;
    type Reply = TestpulseReply;
}

/// A pulse's name as typed.
///
/// # Errors
/// It is blank, too long or holds a control character, in words.
pub(crate) fn pulse_name(text: &str) -> Result<PulseName, CmdError> {
    PulseName::new(text.trim()).ok().filter(|n| !n.as_str().is_empty()).ok_or_else(|| {
        CmdError::refused(format!("A test pulse's name is 1 to {} characters, like T1.", ecad_model::objects::test_pulse::MAX_PULSE_NAME))
    })
}

/// A pulse in words: `T1 of -K3`; its name alone when nobody said which device sends it, or that device is gone.
pub fn pulse_words(doc: &Document, p: &TestPulse) -> String {
    match p.from.filter(|d| doc.devices().contains_key(d)) {
        Some(d) => format!("{} of {}", p.name, crate::devices::tags::tag_words(doc, d)),
        None => p.name.to_string(),
    }
}

/// What a point or channel of device `own` does with its pulse, in words: `gives T1 of -K3`.
pub fn point_words(doc: &Document, own: DeviceId, p: &PointPulse) -> String {
    format!("{} {}", ecad_model::Word::word(p.pulse_use), pulse_words(doc, &p.pulse(own)))
}

impl Generic for Testpulse {
    const TITLE: &'static str = "Test Pulse";

    fn run(p: TestpulseParams, cx: &mut Cx<'_>) -> Result<Outcome<TestpulseReply>, CmdError> {
        let doc = cx.doc;
        let own = crate::devices::tags::device_named(doc, &p.device)?;
        let set = match (p.pulse_use, p.name.as_deref()) {
            (None, None) if p.from.is_none() => None,
            (None, _) => return Err(CmdError::input("say `use` too: gives or expects")),
            (Some(_), None) => return Err(CmdError::input("a test pulse needs a `name`")),
            (Some(pulse_use), Some(name)) => {
                let from = p.from.as_deref().map(|t| crate::devices::tags::device_named(doc, t)).transpose()?;
                Some(PointPulse { pulse_use, name: pulse_name(name)?, from: from.filter(|d| *d != own) })
            }
        };
        let tag = crate::devices::tags::tag_words(doc, own);
        let (at, ops) = match (p.point.as_deref(), &p.channel) {
            (Some(point), None) => {
                let points = points_named(doc, own, point)?.into_iter().filter_map(|t| Some((t, doc.connection_points().get(&t)?)));
                let ops: Vec<Op> = points
                    .filter(|(_, x)| x.test_pulse != set)
                    .map(|(id, x)| Op::ModifyConnectionPoint {
                        id,
                        before: x.clone(),
                        after: ConnectionPoint { test_pulse: set.clone(), ..x.clone() },
                    })
                    .collect();
                (format!("{tag}:{}", point.trim()), ops)
            }
            (None, Some(channel)) => {
                let (slot, _) = crate::plc::commands::channel_slot(doc, &p.device)?;
                let shown = crate::plc::commands::channel_number(&channel.text())?;
                let index = shown.checked_sub(crate::plc::channels::first_number(doc, slot));
                let mut ops = Vec::new();
                let mut fits = false;
                if let Some(i) = index {
                    crate::plc::edit::slot(doc, &mut ops, slot, |m| {
                        fits = i < m.channel_count() && m.edit_channel(i, |ch| ch.test_pulse = set.clone());
                    });
                }
                if !fits {
                    return Err(CmdError::refused(format!("{tag} has no channel {shown}.")));
                }
                (format!("{tag} channel {shown}"), ops)
            }
            _ => return Err(CmdError::input("give the `point` or the `channel`, one of them")),
        };
        let label = if set.is_some() { format!("Test pulse of {at}") } else { format!("Take the test pulse off {at}") };
        let test_pulse = set.as_ref().map(|s| point_words(doc, own, s));
        Ok(Outcome::edit_if_any(label, ops.clone(), TestpulseReply { changed: !ops.is_empty(), at, test_pulse }))
    }
}
