//! The Network connections section of Properties, the same for every device and slot: each connection's network, name,
//! address and ports, and the buttons that add and remove one. Every change is one `networkconnection`.

use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::devices::commands::network_connection::{Networkconnection, NetworkconnectionParams, address_example};
use ecad_model::objects::network::{MAX_CONNECTIONS, NetworkConnection, NetworkType};
use ecad_model::{DeviceId, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::AppError;
use crate::inspector::widgets as w;
use crate::shell::app::App;

/// The stable ids: a connection's fields are `<ID>.<n>.network`, `.name`, `.address`, `.ports` and `.remove`, counted from
/// 1; the button that adds one is `<ID>.add`. Also the key of a refusal.
pub(crate) const ID: &str = "ecad.inspector.network";

/// What the section shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    pub device: DeviceId,
    pub list: Vec<NetworkConnection>,
}

/// The connections of device `d`; none for a PLC node, whose connections are its slots'.
pub(crate) fn of_device(t: &mut App, d: DeviceId) -> Option<Panel> {
    t.read_doc(|doc| {
        let x = doc.devices().get(&d).filter(|x| !x.device_type.is_collection())?;
        Some(Panel { device: d, list: x.network_connections.clone() })
    })
    .flatten()
}

/// The connections as the section's summary says them (`PROFINET Line 1, PROFIBUS`).
pub(crate) fn summary(list: &[NetworkConnection]) -> String {
    list.iter().map(NetworkConnection::network_words).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
}

/// A text field showing `stored`, named `label` with the stable id `id`: what was typed, once it is left with something else
/// in it (Escape drops it).
fn entry(ui: &mut egui::Ui, label: &str, (id, hint): (&str, &str), stored: &str, writable: bool) -> Option<String> {
    let edit = ui.make_persistent_id(id);
    let mut text = ui.data(|d| d.get_temp::<String>(edit)).unwrap_or_else(|| stored.to_string());
    let r = w::row(ui, label, |ui| TextEntry::new(&mut text, label).author_id(id).id(edit).placeholder(hint).read_only(!writable).show(ui));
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

/// Draw the connections of `p`: the command line of what was changed.
pub(crate) fn show(ui: &mut egui::Ui, p: &Panel, writable: bool) -> Option<Result<String, AppError>> {
    let ask = |connection: Option<u32>| NetworkconnectionParams { device: p.device.hex(), connection, ..Default::default() };
    let mut out: Option<NetworkconnectionParams> = None;
    let names = types();
    // Another device's fields are other fields.
    ui.push_id(p.device, |ui| {
        for (i, x) in p.list.iter().enumerate() {
            let Ok(n) = u32::try_from(i + 1) else { return };
            let id = |field: &str| format!("{ID}.{n}.{field}");
            let was = x.network.and_then(|t| NetworkType::ALL.iter().position(|a| *a == t)).map_or(0, |at| at + 1);
            let mut at = was;
            let label = tr!("page_types.network");
            let picked = w::row(ui, label, |ui| Select::new(&mut at, &names, label).author_id(&id("network")).read_only(!writable).show(ui));
            if picked.changed() && at != was {
                let to = at.checked_sub(1).and_then(|a| NetworkType::ALL.get(a)).copied();
                out = Some(NetworkconnectionParams { network: Some(to.map(Said)), ..ask(Some(n)) });
            }
            let stored = x.name.as_ref().map(ToString::to_string).unwrap_or_default();
            if let Some(t) = entry(ui, tr!("devices.network.name"), (&id("name"), tr!("devices.network.name_hint")), &stored, writable) {
                out = Some(NetworkconnectionParams { name: Some(Some(t)), ..ask(Some(n)) });
            }
            let stored = ecad_electrical::devices::network::address_words(x);
            if let Some(t) = entry(ui, tr!("plc.detail.address"), (&id("address"), &address_example(x.network)), &stored, writable) {
                out = Some(NetworkconnectionParams { address: Some(Some(TextOrNumber::Text(t))), ..ask(Some(n)) });
            }
            let stored = x.ports.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
            if let Some(t) = entry(ui, tr!("devices.network.ports"), (&id("ports"), "X1 P1, X1 P2"), &stored, writable) {
                let ports = t.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect();
                out = Some(NetworkconnectionParams { ports: Some(Some(ports)), ..ask(Some(n)) });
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
    out.map(|p| ecad_engine::commands::line::<Networkconnection>(&p).map_err(AppError::from))
}
