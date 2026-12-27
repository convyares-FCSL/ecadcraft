//! `networkcable`: a cable between two ports of the project's network connections.

use ecad_model::objects::network::{CablePort, NetworkText, port_key};
use ecad_model::{Cable, CableId, DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::commands::cables::{CableInput, cable_named, plan_new};
use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// A port of a device's network connections.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct PortInput {
    /// The device, by tag or ID (`-T01`).
    pub device: String,
    /// The port, by the name its network connection has for it (`X1 P1`).
    pub port: String,
}

/// Joins two network ports with a cable: a new one with the next free tag, or `cable`. It is a cable of the project like any
/// other, with its type and length. An end left out stays as it is, and null takes the cable off the port.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NetworkcableParams {
    /// The cable, by tag or ID; left out, a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// The port at its From end.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub from: Option<Option<PortInput>>,
    /// The port at its To end.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub to: Option<Option<PortInput>>,
    /// A new cable's tag (`-W12`); left out, the next free one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// A new cable's cable type, by name or ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<String>,
    /// A new cable's length in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<TextOrNumber>,
}

/// What `networkcable` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetworkcableReply {
    /// Whether anything changed.
    pub changed: bool,
    pub cable: CableId,
    pub tag: String,
    /// What to tell the person.
    pub message: String,
}
impl Reply for NetworkcableReply {}

/// `networkcable`: a cable between two network ports.
pub enum Networkcable {}
impl Request for Networkcable {
    const ID: &'static str = "networkcable";
    type Params = NetworkcableParams;
    type Reply = NetworkcableReply;
}

/// The port `p` names, as its device has it.
fn port(doc: &Document, p: &PortInput) -> Result<CablePort, CmdError> {
    let device: DeviceId = crate::devices::tags::device_named(doc, &p.device)?;
    let who = crate::devices::tags::tag_words(doc, device);
    let typed = NetworkText::new(p.port.trim()).map_err(|e| CmdError::refused(format!("The port's name does not read: {e}.")))?;
    let list = crate::devices::network::connections(doc, device);
    let ports = || list.iter().flat_map(|x| &x.ports);
    if let Some(port) = ports().find(|x| port_key(x) == port_key(&typed)) {
        return Ok(CablePort { device, port: port.clone() });
    }
    let named: Vec<&str> = ports().map(|x| x.as_str()).collect();
    Err(CmdError::refused(if named.is_empty() {
        format!("{who} has no network ports: name them in its Network connections first.")
    } else {
        format!("{who} has no port {typed}: its ports are {}.", named.join(", "))
    }))
}

impl Generic for Networkcable {
    const TITLE: &'static str = "Network Cable";

    fn run(p: NetworkcableParams, cx: &mut Cx<'_>) -> Result<Outcome<NetworkcableReply>, CmdError> {
        let doc = cx.doc;
        let end = |p: &Option<Option<PortInput>>| p.as_ref().map(|p| p.as_ref().map(|p| port(doc, p)).transpose()).transpose();
        let (from, to) = (end(&p.from)?, end(&p.to)?);
        let (id, tag, mut ops, before) = match &p.cable {
            Some(k) => {
                if p.tag.is_some() || p.cable_type.is_some() || p.length.is_some() {
                    return Err(CmdError::input("`tag`, `cable_type` and `length` are a new cable's: change a cable's with `cableedit`."));
                }
                let id = cable_named(doc, k)?;
                let before = doc.cables().get(&id).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
                (id, crate::cables::cable_title(doc, id), Vec::new(), Some(before))
            }
            None => {
                if !matches!((&from, &to), (Some(Some(_)), Some(Some(_)))) {
                    return Err(CmdError::refused("A new network cable joins two ports: say both `from` and `to`."));
                }
                let fields = CableInput {
                    tag: p.tag.map(Some),
                    cable_type: p.cable_type.map(Some),
                    length: p.length.map(|l| Some(l.text())),
                    ..CableInput::default()
                };
                let new = plan_new(cx.ledger, cx.ids, cx.tag_high, &fields)?;
                (new.id, new.tag, new.ops, None)
            }
        };
        let made = ops.iter_mut().find_map(|op| if let Op::CreateCable { cable, .. } = op { Some(cable) } else { None });
        let mut after = match (&before, &made) {
            (Some(b), _) => b.clone(),
            (None, Some(m)) => Cable::clone(m),
            (None, None) => return Err(CmdError::NotFound(ecad_model::Noun::Cable)),
        };
        if let Some(from) = from {
            after.ends.from.port = from;
        }
        if let Some(to) = to {
            after.ends.to.port = to;
        }
        let ends = [&after.ends.from.port, &after.ends.to.port].map(Option::as_ref);
        if let [Some(a), Some(b)] = ends
            && (a.device, a.key()) == (b.device, b.key())
        {
            return Err(CmdError::refused("Both ends of the cable are at one port: name two."));
        }
        let said = |e: Option<&CablePort>| e.map(|e| format!("{} {}", crate::devices::tags::tag_words(doc, e.device), e.port));
        let message = match ends.map(said) {
            [Some(a), Some(b)] => format!("{tag} joins {a} and {b}."),
            [Some(a), None] | [None, Some(a)] => format!("{tag} is at {a} only."),
            [None, None] => format!("{tag} is at no network port."),
        };
        if let Some(m) = made {
            *m = after;
        } else if let Some(b) = &before {
            ops.extend(Op::modify_cable(id, b, after));
        }
        let changed = !ops.is_empty();
        let label = if before.is_some() { "Change a network cable" } else { "Add a network cable" };
        Ok(Outcome::edit_if_any(label, ops, NetworkcableReply { changed, cable: id, tag, message }).echo_message())
    }
}
