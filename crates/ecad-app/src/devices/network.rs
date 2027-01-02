//! The Network connections section of Properties, the same for every device and slot: each connection's network, name,
//! address, ports and how it is connected, the cable at each port, and the buttons that add and remove one. Every change is one
//! `networkconnection`, or one `networkcable`.

use std::collections::BTreeMap;

use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::devices::commands::network_cable::{Networkcable, NetworkcableParams, PortInput};
use ecad_electrical::devices::commands::network_connection::{Networkconnection, NetworkconnectionParams, address_example};
use ecad_electrical::devices::network;
use ecad_model::objects::network::{ConnectedBy, MAX_CONNECTIONS, NetworkConnection, NetworkType, port_key};
use ecad_model::{CableId, DeviceId, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::AppError;
use crate::commands::ribbon::PlcRun;
use crate::inspector::widgets as w;
use crate::shell::app::App;

/// The stable ids: a connection's fields are `<ID>.<n>.network`, `.name`, `.address`, `.ports`, `.connected_by` and `.remove`, counted from
/// 1; the button that adds one is `<ID>.add`. Also the key of a refusal.
pub(crate) const ID: &str = "ecad.inspector.network";

/// What the section shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    pub device: DeviceId,
    pub list: Vec<NetworkConnection>,
    /// For each port, by its place in the connection and in its ports: the cable at it.
    pub cables: BTreeMap<(usize, usize), AtPort>,
    /// The ports of the project's other devices.
    pub others: Vec<PortInput>,
    /// Those as the lists name them (`-T01 X1 P1`).
    pub names: Vec<String>,
    /// The field that takes the keyboard as it is drawn, by its stable id.
    pub focus: Option<String>,
}

/// A field asked for in Properties' Network connections of a device, until it is drawn.
#[derive(Debug, Clone)]
pub(crate) struct Wanted {
    device: DeviceId,
    field: String,
}

/// The cable at a port.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AtPort {
    pub cable: CableId,
    pub tag: String,
    /// Whether its From end is the one here.
    pub from_here: bool,
    /// Which of the other ports its far end is at.
    pub other: Option<usize>,
}

/// The connections of device `d`; none for a PLC node, whose connections are its slots'.
pub(crate) fn of_device(t: &mut App, d: DeviceId) -> Option<Panel> {
    t.read_doc(|doc| {
        let x = doc.devices().get(&d).filter(|x| !x.device_type.is_collection())?;
        let mut others: Vec<(DeviceId, String)> = Vec::new();
        for (o, i) in doc.network_connections().filter(|(o, _)| *o != d) {
            let ports = network::connections(doc, o).get(i).into_iter().flat_map(|c| &c.ports);
            others.extend(ports.map(|p| (o, p.to_string())));
        }
        let mut cables = BTreeMap::new();
        for (n, c) in x.network_connections.iter().enumerate() {
            for (m, port) in c.ports.iter().enumerate() {
                let key = port_key(port);
                let Some(k) = doc.cables_at_port(d, &key).first().copied() else { continue };
                let Some(ends) = doc.cables().get(&k).map(|c| &c.ends) else { continue };
                let from_here = ends.from.port.as_ref().is_some_and(|p| p.device == d && p.key() == key);
                let far = if from_here { &ends.to.port } else { &ends.from.port };
                let other = far.as_ref().and_then(|f| others.iter().position(|(o, p)| *o == f.device && p.to_lowercase() == f.key()));
                cables.insert((n, m), AtPort { cable: k, tag: ecad_electrical::cables::cable_title(doc, k), from_here, other });
            }
        }
        let names = others.iter().map(|(o, p)| format!("{} {p}", ecad_electrical::devices::tags::tag_words(doc, *o))).collect();
        let others = others.into_iter().map(|(o, port)| PortInput { device: o.hex(), port }).collect();
        Some(Panel { device: d, list: x.network_connections.clone(), cables, others, names, focus: None })
    })
    .flatten()
    .map(|p| Panel { focus: t.shell.network_wanted.take_if(|w| w.device == d).map(|w| w.field), ..p })
}

impl App {
    /// PLC \u{25b8} Network's own buttons, on the row picked there: add a connection, or go to its cable or its address in
    /// Properties.
    pub(crate) fn network_run(&mut self, run: PlcRun) {
        let Some((device, at)) = self.dialogs.reports.as_ref().and_then(|r| r.io.net_picked()).and_then(|r| r.on) else { return };
        let count = |t: &mut App| t.read_doc(|doc| network::connections(doc, device).len()).unwrap_or(0);
        let field = match (run, at) {
            (PlcRun::AddNetwork, _) => {
                let params = NetworkconnectionParams { device: device.hex(), ..Default::default() };
                if let Err(why) = self.call::<Networkconnection>(params) {
                    self.ribbon.said = Some(why.to_string());
                    return;
                }
                format!("{ID}.{}.network", count(self))
            }
            (PlcRun::NetworkCable, Some(i)) => {
                // The first port with no cable, else the first; with no port named, where they are typed.
                let port = self.read_doc(|doc| {
                    let ports = &network::connections(doc, device).get(i)?.ports;
                    let free = ports.iter().position(|p| doc.cables_at_port(device, &port_key(p)).is_empty());
                    free.or_else(|| (!ports.is_empty()).then_some(0))
                });
                let field = port.flatten().map_or_else(|| "ports".to_string(), |m| format!("cable.{}", m + 1));
                format!("{ID}.{}.{field}", i + 1)
            }
            (_, Some(i)) => format!("{ID}.{}.address", i + 1),
            (_, None) => return,
        };
        self.shell.network_wanted = Some(Wanted { device, field });
        // A slot is shown beside the Network view; any other device in the Devices list.
        if !self.dialogs.reports.as_mut().is_some_and(|r| r.io.show_slot(device)) {
            self.show_device_row(device);
        }
        self.open_inspector();
    }
}

/// Give the keyboard to the field `id` when it is the one asked for.
fn take_focus(p: &Panel, id: &str, r: &egui::Response) {
    if p.focus.as_deref() == Some(id) {
        r.request_focus();
        r.scroll_to_me(None);
    }
}

/// The connections as the section's summary says them (`PROFINET Line 1, PROFIBUS`).
pub(crate) fn summary(list: &[NetworkConnection]) -> String {
    list.iter().map(NetworkConnection::network_words).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
}

/// A text field showing `stored`, named `label` with the stable id `id`: what was typed, once it is left with something else
/// in it (Escape drops it).
fn entry(ui: &mut egui::Ui, p: &Panel, label: &str, (id, hint): (&str, &str), stored: &str, writable: bool) -> Option<String> {
    let edit = ui.make_persistent_id(id);
    let mut text = ui.data(|d| d.get_temp::<String>(edit)).unwrap_or_else(|| stored.to_string());
    let r = w::row(ui, label, |ui| TextEntry::new(&mut text, label).author_id(id).id(edit).placeholder(hint).read_only(!writable).show(ui));
    take_focus(p, id, &r);
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(edit, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(edit));
    (r.lost_focus() && !crate::shell::keys::take_escape(ui.ctx()) && text.trim() != stored).then_some(text)
}

/// The types as the list names them, after "Not set"; a network's own name is never translated.
fn types() -> Vec<&'static str> {
    let name = |t: &NetworkType| if *t == NetworkType::Custom { tr!("devices.network.custom") } else { t.label() };
    std::iter::once(tr!("settings.strip_defaults.not_set")).chain(NetworkType::ALL.iter().map(name)).collect()
}

/// How a device is connected, as the app names it.
pub(crate) fn way(b: ConnectedBy) -> &'static str {
    match b {
        ConnectedBy::Rj45 | ConnectedBy::M12 => b.label(),
        ConnectedBy::Fibre => tr!("connectors.family.fibre"),
        ConnectedBy::Terminals => tr!("shell.plc.terminals"),
        ConnectedBy::Dsub => tr!("connectors.family.d_sub"),
    }
}

/// The ways to be connected as the list names them, after "Not set".
fn ways() -> Vec<&'static str> {
    std::iter::once(tr!("settings.strip_defaults.not_set")).chain(ConnectedBy::ALL.iter().map(|b| way(*b))).collect()
}

/// Draw the connections of `p`: the command line of what was changed.
pub(crate) fn show(ui: &mut egui::Ui, p: &Panel, writable: bool) -> Option<Result<String, AppError>> {
    let ask = |connection: Option<u32>| NetworkconnectionParams { device: p.device.hex(), connection, ..Default::default() };
    let mut out: Option<NetworkconnectionParams> = None;
    let (names, ways) = (types(), ways());
    let mut cable: Option<NetworkcableParams> = None;
    let free = tr!("devices.network.no_cable");
    let far: Vec<&str> = std::iter::once(free).chain(p.names.iter().map(String::as_str)).collect();
    // Another device's fields are other fields.
    ui.push_id(p.device, |ui| {
        for (i, x) in p.list.iter().enumerate() {
            let Ok(n) = u32::try_from(i + 1) else { return };
            let id = |field: &str| format!("{ID}.{n}.{field}");
            let was = x.network.and_then(|t| NetworkType::ALL.iter().position(|a| *a == t)).map_or(0, |at| at + 1);
            let mut at = was;
            let label = tr!("page_types.network");
            let picked = w::row(ui, label, |ui| Select::new(&mut at, &names, label).author_id(&id("network")).read_only(!writable).show(ui));
            take_focus(p, &id("network"), &picked);
            if picked.changed() && at != was {
                let to = at.checked_sub(1).and_then(|a| NetworkType::ALL.get(a)).copied();
                out = Some(NetworkconnectionParams { network: Some(to.map(Said)), ..ask(Some(n)) });
            }
            let stored = x.name.as_ref().map(ToString::to_string).unwrap_or_default();
            if let Some(t) = entry(ui, p, tr!("devices.network.name"), (&id("name"), tr!("devices.network.name_hint")), &stored, writable) {
                out = Some(NetworkconnectionParams { name: Some(Some(t)), ..ask(Some(n)) });
            }
            let stored = ecad_electrical::devices::network::address_words(x);
            if let Some(t) = entry(ui, p, tr!("plc.detail.address"), (&id("address"), &address_example(x.network)), &stored, writable) {
                out = Some(NetworkconnectionParams { address: Some(Some(TextOrNumber::Text(t))), ..ask(Some(n)) });
            }
            let stored = x.ports.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
            if let Some(t) = entry(ui, p, tr!("devices.network.ports"), (&id("ports"), "X1 P1, X1 P2"), &stored, writable) {
                let ports = t.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect();
                out = Some(NetworkconnectionParams { ports: Some(Some(ports)), ..ask(Some(n)) });
            }
            let was = x.connected_by.and_then(|b| ConnectedBy::ALL.iter().position(|a| *a == b)).map_or(0, |at| at + 1);
            let mut at = was;
            let label = tr!("devices.network.connected_by");
            let by = id("connected_by");
            let picked = w::row(ui, label, |ui| Select::new(&mut at, &ways, label).author_id(&by).read_only(!writable).show(ui));
            if picked.changed() && at != was {
                let to = at.checked_sub(1).and_then(|a| ConnectedBy::ALL.get(a)).copied();
                out = Some(NetworkconnectionParams { connected_by: Some(to.map(Said)), ..ask(Some(n)) });
            }
            // Where the cable at each port goes.
            for (m, port) in x.ports.iter().enumerate() {
                let at_port = p.cables.get(&(i, m));
                let was = at_port.and_then(|c| c.other).map_or(0, |o| o + 1);
                let mut at = was;
                let label = match at_port {
                    Some(c) => format!("{port} \u{b7} {}", c.tag),
                    None => port.to_string(),
                };
                let id = id(&format!("cable.{}", m + 1));
                let picked = w::row(ui, &label, |ui| Select::new(&mut at, &far, &label).author_id(&id).read_only(!writable).show(ui));
                take_focus(p, &id, &picked);
                if picked.changed() && at != was {
                    cable = Some(cable_to(p, port.as_str(), at_port, at.checked_sub(1).and_then(|o| p.others.get(o))));
                }
            }
            if writable {
                let r = w::button(ui, tr!("cables.editor.remove"), false, None);
                ecad_widgets::prim::author_id(&r, &id("remove"));
                if r.clicked() {
                    out = Some(NetworkconnectionParams { remove: Some(true), ..ask(Some(n)) });
                }
            }
            ui.add_space(space::M);
        }
        if p.list.is_empty() {
            ui.label(w::rich(ui, tr!("devices.network.none"), ui_type::SMALL, w::text_3()));
        }
        if writable && p.list.len() < MAX_CONNECTIONS {
            let r = w::button(ui, tr!("devices.network.add"), false, None);
            ecad_widgets::prim::author_id(&r, &format!("{ID}.add"));
            if r.clicked() {
                out = Some(ask(None));
            }
        }
    });
    if let Some(c) = cable {
        return Some(ecad_engine::commands::line::<Networkcable>(&c).map_err(AppError::from));
    }
    out.map(|p| ecad_engine::commands::line::<Networkconnection>(&p).map_err(AppError::from))
}

/// The cable at port `port` of `p`'s device joined to `to`, or taken off the port with none; a new cable where there is none.
fn cable_to(p: &Panel, port: &str, at_port: Option<&AtPort>, to: Option<&PortInput>) -> NetworkcableParams {
    let Some(c) = at_port else {
        let here = PortInput { device: p.device.hex(), port: port.to_string() };
        return NetworkcableParams { from: Some(Some(here)), to: Some(to.cloned()), ..Default::default() };
    };
    let cable = Some(c.cable.hex());
    // Its far end goes to another port, or its end here comes off.
    let from_changes = if to.is_some() { !c.from_here } else { c.from_here };
    if from_changes {
        NetworkcableParams { cable, from: Some(to.cloned()), ..Default::default() }
    } else {
        NetworkcableParams { cable, to: Some(to.cloned()), ..Default::default() }
    }
}
