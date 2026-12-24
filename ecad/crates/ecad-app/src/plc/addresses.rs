//! A node's **Addresses** in Properties: its address style and first bytes, set for all its slots in one go, and what a
//! change of addressing would do, shown before it is made. One command does it (`plcaddress`), so what is previewed is
//! what is written.
//!
//! **Update map.** The preview is worked out when the draft or the project changes, not at every frame.

use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::commands::request::line;
use ecad_electrical::plc::address::Style;
use ecad_electrical::plc::addressing::{Change, rows};
use ecad_electrical::plc::commands::address::{Plcaddress, PlcaddressParams, preview};
use ecad_model::DeviceId;
use ecad_text_macros::tr;
use eframe::egui;

use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::Checkbox;
use ecad_widgets::tokens::ui_type;

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// What its fields' ids start with.
const PANEL: &str = "ecad.plc.addresses";
/// Most slots a preview lists; the rest are counted.
const MOST: usize = 12;
/// The styles, each by how it writes input 3 of byte 2 (`Slot`: of slot 2).
const STYLES: [(Style, &str); 5] =
    [(Style::ByteBit, "I2.3"), (Style::Iec, "%IX2.3"), (Style::Percent, "%I2.3"), (Style::Slot, "I:2/03"), (Style::None, "")];

/// Style `s` by an address it writes.
pub(crate) fn example(s: Style) -> &'static str {
    STYLES.iter().find(|(x, _)| *x == s).map(|(_, e)| *e).filter(|e| !e.is_empty()).unwrap_or_else(|| tr!("plc.addresses.no_address"))
}

/// The choices of a style: `first` (whose style is followed when none is set here), then each style.
pub(crate) fn choices(first: String) -> Vec<String> {
    std::iter::once(first).chain(STYLES.iter().map(|(s, _)| example(*s).to_string())).collect()
}

/// The place of the style set here in [`choices`].
pub(crate) fn place_of(own: Option<Style>) -> usize {
    own.and_then(|s| STYLES.iter().position(|(x, _)| *x == s)).map_or(0, |i| i + 1)
}

/// The style at place `i` of [`choices`], as `plcaddress` takes it.
pub(crate) fn style_at(i: usize) -> Option<Said<Style>> {
    i.checked_sub(1).and_then(|i| STYLES.get(i)).map(|(s, _)| Said(*s))
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Draft {
    style: usize,
    input: String,
    output: String,
    /// Clear the addresses typed by hand too.
    replace: bool,
}

/// The node's addressing as it is being set.
#[derive(Debug, Clone, Default)]
pub(crate) struct Form {
    node: Option<DeviceId>,
    stored: Draft,
    draft: Draft,
    /// What the node follows where it sets none: the project's style, first input byte and first output byte.
    inherited: (String, String, String),
    /// How many of its channels have an address typed by hand.
    typed: usize,
    /// The draft and the project the preview was worked out for.
    at: Option<(u64, Draft)>,
    change: Option<Result<Change, CmdError>>,
    /// The style takes the focus at the next frame (the ribbon's **Addresses**).
    pub(crate) focus: bool,
}

impl Form {
    /// What the draft asks for; nothing when it is what the node has.
    fn asks(&self) -> Option<PlcaddressParams> {
        let (d, s) = (&self.draft, &self.stored);
        if d == s {
            return None;
        }
        let byte = |v: &String, was: &String| {
            (v.trim() != was.trim()).then(|| Some(v.trim()).filter(|v| !v.is_empty()).map(|v| TextOrNumber::Text(v.to_string())))
        };
        Some(PlcaddressParams {
            rack: self.node.map(|n| n.hex()),
            style: (d.style != s.style).then(|| style_at(d.style)),
            input_start: byte(&d.input, &s.input),
            output_start: byte(&d.output, &s.output),
            clear_typed: d.replace.then_some(true),
            ..PlcaddressParams::default()
        })
    }
}

/// Bring the form in step with node `node` before it is drawn, and its preview with the draft.
pub(crate) fn begin(t: &mut App, node: DeviceId) {
    let mut f = std::mem::take(&mut t.panel.devices.store.addresses);
    if let Some(p) = t.project().cloned() {
        let _ = p.read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let Some(own) = ecad_electrical::plc::edit::station_of(doc, node) else { return };
            let text = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
            let stored = Draft {
                style: place_of(own.address_style.map(Style::of_stored)),
                input: text(own.start.input),
                output: text(own.start.output),
                replace: false,
            };
            if f.node != Some(node) || f.stored != stored {
                f = Form { node: Some(node), draft: stored.clone(), stored, focus: f.focus, ..Form::default() };
            }
            let at = (p.ledger.head(), f.draft.clone());
            if f.at.as_ref() == Some(&at) {
                return;
            }
            let first = |e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).text();
            f.inherited = (
                tr!("plc.addresses.as_the_project", example = example(Style::of_project(doc))),
                first(&ecad_electrical::defaults::plc::START_INPUT),
                first(&ecad_electrical::defaults::plc::START_OUTPUT),
            );
            f.typed = rows(doc, node).iter().filter(|r| r.typed).count();
            f.change = f.asks().map(|p| preview(doc, &p));
            f.at = Some(at);
        });
    }
    t.panel.devices.store.addresses = f;
}

/// One line of small text.
fn say(ui: &mut egui::Ui, words: impl Into<String>, colour: egui::Color32) {
    ui.add(egui::Label::new(w::rich(ui, words.into(), ui_type::SMALL, colour)).wrap());
}

/// What a change does: each slot's addresses before and after, what stays, and every address two channels would share.
pub(crate) fn show_change(ui: &mut egui::Ui, change: &Change) {
    if change.slots.is_empty() {
        say(ui, tr!("plc.addresses.no_address_changes"), w::text_2());
    }
    for s in change.slots.iter().take(MOST) {
        say(ui, s.words(), w::text_2());
    }
    if let Some(more) = change.slots.len().checked_sub(MOST).filter(|n| *n > 0) {
        say(ui, tr!("plc.addresses.and_n_more_slots", n = more.to_string()), w::text_2());
    }
    if let Some(s) = change.typed_said() {
        say(ui, crate::text::said(&s), w::text_2());
    }
    let error = ecad_widgets::color(ecad_widgets::SHELL.error);
    for s in change.twice.iter().take(MOST) {
        say(ui, crate::text::said(s), error);
    }
    if let Some(more) = change.twice.len().checked_sub(MOST).filter(|n| *n > 0) {
        say(ui, tr!("plc.addresses.and_n_more_addresses", n = more.to_string()), error);
    }
}

/// **Change addresses** and **Cancel**, under a preview: which was pressed.
pub(crate) fn confirm(ui: &mut egui::Ui, can: bool) -> Option<bool> {
    ui.horizontal(|ui| {
        let yes = ui.add_enabled_ui(can, |ui| w::button(ui, tr!("plc.addresses.change_addresses"), true, None)).inner.clicked();
        let no = w::button(ui, tr!("agent.undo_session.cancel"), false, None).clicked();
        (yes || no).then_some(yes)
    })
    .inner
}

/// Draw the form; the command line to run once the change shown is accepted.
pub(crate) fn show(ui: &mut egui::Ui, f: &mut Form, writable: bool) -> Option<String> {
    let names = choices(f.inherited.0.clone());
    let options: Vec<&str> = names.iter().map(String::as_str).collect();
    let label = tr!("plc.addresses.address_style");
    let id = format!("{PANEL}.style");
    let r = w::row(ui, label, |ui| ui.add_enabled_ui(writable, |ui| Select::new(&mut f.draft.style, &options, label).author_id(&id).show(ui)).inner);
    if std::mem::take(&mut f.focus) {
        r.request_focus();
        r.scroll_to_me(None);
    }
    for (key, label, text, none) in [
        ("input", tr!("plc.addresses.first_input_byte"), &mut f.draft.input, &f.inherited.1),
        ("output", tr!("plc.addresses.first_output_byte"), &mut f.draft.output, &f.inherited.2),
    ] {
        w::row(ui, label, |ui| {
            let entry = |ui: &mut egui::Ui| TextEntry::new(text, label).author_id(&format!("{PANEL}.{key}")).placeholder(none).show(ui);
            ui.add_enabled_ui(writable, entry).inner
        });
    }
    if f.typed > 0 {
        w::row(ui, tr!("plc.addresses.typed_by_hand"), |ui| {
            let words = tr!("plc.addresses.replace_the_n", n = f.typed.to_string());
            let r = ui.add_enabled_ui(writable, |ui| Checkbox::new(&mut f.draft.replace, &words).show(ui)).inner;
            ecad_widgets::prim::author_id(&r, &format!("{PANEL}.replace"));
        });
    }
    let asks = f.asks()?;
    match &f.change {
        Some(Ok(change)) => show_change(ui, change),
        Some(Err(why)) => say(ui, why.to_string(), ecad_widgets::color(ecad_widgets::SHELL.error)),
        // Typed in this frame: worked out before the next.
        None => ui.ctx().request_repaint(),
    }
    // Only what the preview shows can be accepted.
    let previewed = f.at.as_ref().is_some_and(|(_, d)| *d == f.draft);
    match confirm(ui, writable && previewed && matches!(f.change, Some(Ok(_)))) {
        Some(true) => {
            f.draft.replace = false;
            line::<Plcaddress>(&asks).ok()
        }
        Some(false) => {
            f.draft = f.stored.clone();
            None
        }
        None => None,
    }
}
