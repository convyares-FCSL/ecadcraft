//! The web addresses of a part, its **Datasheet** and its **Link**, opened in the person's browser: by the small button
//! beside the field, or from a row's menu in a list; and those of ECADCraft itself. Only a click opens one: no command does, so no
//! agent can.

use ecad_electrical::styles::is_web;
use ecad_model::naming::web::WebAddress;
use ecad_text_macros::tr;
use ecad_widgets::{prim, table::MenuItem, tokens};
use eframe::egui;

use super::app::App;

/// Where people who use ECADCraft talk: its Discord server.
pub const DISCORD: &str = "https://discord.gg/vhuVvcw4nT";
/// Its name, the same in every language.
pub const DISCORD_NAME: &str = "Discord";

/// A part's Datasheet and its Link, each where it has one.
pub type Addresses = [Option<WebAddress>; 2];

/// The two addresses as texts, each read again.
pub(crate) fn read(texts: [Option<&str>; 2]) -> Addresses {
    texts.map(|a| WebAddress::new(a?).ok())
}

/// What opens address `at` of [`Addresses`], in words.
fn words(at: usize) -> &'static str {
    if at == 0 { tr!("shell.web.open_datasheet") } else { tr!("shell.web.open_link") }
}

/// The address a click asked for, until the window opens it at the end of the frame.
const ASKED: &str = "ecad.web.asked";

/// Ask for `address` to be opened in the browser.
pub(crate) fn open(ctx: &egui::Context, address: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ASKED), address.to_string()));
}

impl App {
    /// Open the address a click asked for. It is read again first, since a file may come from somebody else; why it does
    /// not open is said in the bottom bar.
    pub(crate) fn open_asked_address(&self, ctx: &egui::Context) {
        let Some(address) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::unique(ASKED))) else { return };
        let opened = WebAddress::new(&address).map_err(|e| e.to_string()).and_then(|a| (self.files.open_web)(&a).map_err(|e| e.to_string()));
        if let Err(why) = opened {
            super::status_bar::say(ctx, &tr!("shell.web.does_not_open", address = address, why = why));
        }
    }
}

/// `entry`, the field `key` with stable id `id`, given the width it may take, and after it the button that opens
/// `address`; no button for a blank address or any other field.
pub(crate) fn beside<R>(ui: &mut egui::Ui, id: &str, key: &str, address: &str, entry: impl FnOnce(&mut egui::Ui, f32) -> R) -> R {
    let all = ui.available_width();
    if address.trim().is_empty() || !is_web(key) {
        return entry(ui, all);
    }
    let r = entry(ui, (all - tokens::size::ICON_BUTTON - ui.spacing().item_spacing.x).max(0.0));
    let name = words(usize::from(key.ends_with(ecad_model::objects::devices::LINK_KEY)));
    let b = ui.add(prim::IconButton::new(tokens::Icon::GoTo, name));
    prim::author_id(&b, &format!("{id}.open"));
    if b.on_hover_text(address).clicked() {
        open(ui.ctx(), address);
    }
    r
}

/// A row's menu: what opens each address the row has.
pub(crate) fn menu(of: Option<&Addresses>) -> Vec<MenuItem> {
    offered(of).map(|(at, _)| MenuItem { label: words(at).to_string(), greyed: None, key: None }).collect()
}

/// Open what item `item` of [`menu`] names.
pub(crate) fn open_item(ctx: &egui::Context, of: Option<&Addresses>, item: usize) {
    if let Some((_, a)) = offered(of).nth(item) {
        open(ctx, a.as_str());
    }
}

fn offered(of: Option<&Addresses>) -> impl Iterator<Item = (usize, &WebAddress)> {
    of.into_iter().flatten().enumerate().filter_map(|(at, a)| a.as_ref().map(|a| (at, a)))
}
