//! What an accessory is, chosen from a list on its part line: a built-in kind, a type of the project's own, or
//! **Custom** with the name typed under it and **Save as type**.
//!
//! **Update map.** The project's own types ([`Types::own`]) are read with the part lines the panel shows, never per
//! frame; the name being typed is the panel's.

use ecad_electrical::reports::commands::bom;
use ecad_electrical::styles::commands::custom::{Customtype, CustomtypeParams};
use ecad_model::DeviceId;
use ecad_model::objects::parts::{ACCESSORY, MAIN_PART, PART_TYPE, PartType};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use eframe::egui;

use crate::inspector::widgets as w;

/// The types a list offers beside the built-in ones, and the line whose own name is being typed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Types {
    /// The names on the project's list of part types.
    pub(crate) own: Vec<String>,
    /// The line **Custom** was picked on, and the name typed so far.
    typing: Option<(DeviceId, u8, String)>,
}

/// The words of a part line's type as a person reads them: the main part, or what the accessory is.
pub(crate) fn words(n: u8, part_type: Option<&PartType>) -> String {
    match part_type {
        _ if n == 0 => crate::text::label(MAIN_PART).to_string(),
        None => crate::text::label(ACCESSORY).to_string(),
        Some(PartType::Custom(name)) => name.to_string(),
        Some(kind) => crate::text::label(kind.label().unwrap_or(ACCESSORY)).to_string(),
    }
}

/// The rows of line `n` of device `c`, which is `now`; the controls' stable ids start with `id`. Returns the command
/// to run, or why it cannot be written.
pub(crate) fn show(
    ui: &mut egui::Ui, id: &str, (c, n): (DeviceId, u8), now: Option<&PartType>, types: &mut Types, can: bool,
) -> Option<Result<String, ecad_electrical::CmdError>> {
    let label = crate::text::label(PART_TYPE);
    if n == 0 {
        // Which line is the main part is where it is stored.
        let r = w::row(ui, label, |ui| ui.label(words(0, None)));
        ecad_widgets::prim::author_id(&r, id);
        return None;
    }
    let own_name = match now {
        Some(PartType::Custom(name)) => Some(name.as_str()),
        _ => None,
    };
    let listed = |name: &str| types.own.iter().any(|o| o.eq_ignore_ascii_case(name));
    let mut typing = types.typing.take_if(|(d, line, _)| (*d, *line) == (c, n)).map(|(.., text)| text);
    // The list: nothing chosen, the built-in kinds, the project's own, Custom.
    let kinds = PartType::BUILT_IN.iter().map(|(kind, ..)| Some(kind.clone()));
    let own = types.own.iter().map(|name| PartType::named(name).ok());
    let offered: Vec<Option<PartType>> = std::iter::once(None).chain(kinds).chain(own).collect();
    let mut names: Vec<String> = offered.iter().map(|t| words(n, t.as_ref())).collect();
    names.push(crate::text::label(ecad_model::registry::styles::CUSTOM).to_string());
    let options: Vec<&str> = names.iter().map(String::as_str).collect();
    let custom = offered.len();
    let before = match own_name {
        _ if typing.is_some() => custom,
        Some(name) if !listed(name) => custom,
        Some(name) => types.own.iter().position(|o| o.eq_ignore_ascii_case(name)).map_or(custom, |i| 1 + PartType::BUILT_IN.len() + i),
        None => offered.iter().position(|t| t.as_ref() == now).unwrap_or(0),
    };
    let mut at = before;
    w::row(ui, label, |ui| ui.add_enabled_ui(can, |ui| Select::new(&mut at, &options, label).author_id(id).show(ui)).inner);
    let mut set = None;
    if at != before {
        typing = (at == custom).then(String::new);
        if at != custom {
            set = Some(offered.get(at).cloned().flatten().map(|t| t.to_string()));
        }
    }
    let mut out = None;
    if set.is_none() && (typing.is_some() || own_name.is_some_and(|name| !listed(name))) {
        let stored = own_name.unwrap_or_default();
        let mut text = typing.clone().unwrap_or_else(|| stored.to_string());
        let hint = tr!("workspace.part_type.name");
        let r = w::row(ui, hint, |ui| ui.add_enabled_ui(can, |ui| TextEntry::new(&mut text, hint).author_id(&format!("{id}.name")).show(ui)).inner);
        if at != before {
            r.request_focus();
        }
        let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if r.lost_focus() && crate::shell::keys::take_escape(ui.ctx()) {
            typing = None;
        } else if done && !text.trim().is_empty() && text.trim() != stored {
            set = Some(Some(format!("custom:{}", text.trim())));
            typing = None;
        } else {
            typing = (r.has_focus() || at != before || text.trim() != stored).then_some(text);
        }
        // A name typed is kept for the next one on the list.
        if set.is_none() && !stored.is_empty() && can && crate::settings::custom_type::save_link(ui, id) {
            let p = CustomtypeParams { device: Some(c), line: Some(n), save_as: Some(stored.to_string()), ..Default::default() };
            out = Some(ecad_engine::commands::line::<Customtype>(&p));
        }
    }
    types.typing = typing.map(|text| (c, n, text));
    if let Some(value) = set {
        let part_type = Some(value.map(ecad_electrical::commands::input::TextOrNumber::Text));
        let set = bom::LineParams { part_type, ..Default::default() };
        let p = bom::PartlineParams { device: Some(c.into()), line: Some(u64::from(n)), set: Some(set), ..Default::default() };
        out = Some(ecad_engine::commands::line::<bom::Partline>(&p));
    }
    out
}
