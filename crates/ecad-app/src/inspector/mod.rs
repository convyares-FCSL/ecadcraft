//! The selection cards: what is selected, and only that (`docs/developer/architecture.md`, Panels). They are four
//! of the floating cards ([`crate::shell::cards`]), in the right column by default, open, in this order; each
//! header opens and closes its card:
//! - **Page** (the open page): its own fields and the defaults that apply to it ([`page_fields`]), a generated page's blocks
//!   ([`page`]), a panel layout page's enclosure and items ([`panel_page`]), and on any page its
//!   background drawing ([`background`]). It folds itself while something is selected, unless pinned.
//! - **Device** ([`device`]): what is true of every symbol of the selected device and its Row button (its row in
//!   Project ▸ Devices) and its images; a wire, a cable, an image ([`images`])… fills it with that object's fields. It also holds the Agent panel, the
//!   Text panel, a table's selected row and the device about to be placed.
//! - **Symbol** ([`symbol`]): this one drawing: placement, texts with their position box, connections, the
//!   contact table, line and colour.
//! - **Checks** ([`check_card::selection`]): the checks about what is selected, grouped Page, Device and Symbol,
//!   each finding once (Page, Device and Symbol list none of their own).
//!
//! A card with nothing selected for it says so in one line. A value set at this object's level is a field (a list
//! for a choice), with Reset when it is overridden here; a value read from further out is grey text that goes to
//! where it is set. While Place Symbol runs the card describes the device about to be placed instead
//! ([`placing_view`]): its next tag, its symbol and what the click changes. The project's checks are the Checks
//! screen (Release ▸ Checks), not this card.
//!
//! Every titled section folds to a one-line summary and has a pin ([`widgets::section`]); with Auto-collapse on,
//! opening one folds the card's other unpinned sections ([`widgets::Folds`]). Grey text is read from the drawing;
//! an input box is something you set here. The rows come from the ECAD properties copy
//! ([`crate::settings::sheets::PropsShared`]; edits go through its commands as before) and from this inspector's
//! own copy. The Text panel opens over it ([`crate::shell::text_panel`]).
//!
//! **Update map** (the inspector's rows): rebuilt on a new selection, page or language, or after a change
//! that touched the selected object, its pages, its nets, the page or the project
//! (`props_changes_since`); every other commit leaves them.

pub mod background;
pub(crate) mod check_card;
pub(crate) mod details;
pub(crate) mod device;
mod draws;
pub(crate) mod fields;
pub mod images;
pub mod page;
pub mod page_fields;
pub mod panel_page;
pub(crate) mod part_pick;
pub(crate) mod placing_view;
pub mod points;
pub mod shapes;
pub mod slash_picker;
pub(crate) mod symbol;
pub mod texts;
pub(crate) mod ticks;
pub(crate) mod widgets;
pub mod wire_order;
use crate::AppError;
use crate::library::types::TypeRef;
pub use details::{DeviceDetails, Neighbour, PointRow};
pub use device::{ADD, DRAWN_ROW, LINK_AS, LINK_ROW, LINK_TO, TAG_FIXED, give_back_id};
use ecad_engine::libraries::parts::Partpick;
use ecad_text_macros::tr;
pub use placing_view::{CHANGE, CHANGES, CONTACTS, OPTION, PLACE_AS, TAG, TURNED};
use std::collections::{BTreeMap, BTreeSet};
pub use symbol::{CONTACT_TABLE, POSITION, ROTATION};
pub use widgets::section_name;

use ecad_electrical::defaults::{self};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};

/// The `setdefault` line for a change of `key` at `level` on `target` (`None`: reset), or why it could
/// not be written.
pub fn setdefault_line(key: &str, level: ecad_model::registry::Level, target: Target, value: Option<&str>) -> Result<String, AppError> {
    ecad_engine::commands::line::<default_cmds::Setdefault>(&default_cmds::call(key, level, target, value)).map_err(AppError::from)
}
use ecad_engine::project::Mapped;
use ecad_model::look::TextKind;
use ecad_model::registry::{Entry, Kind, Level, Scope, Source};
use ecad_model::{ObjectRef, PageId, RepresentationId, Subject};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use crate::shell::Slots;
use crate::shell::app::App;
use crate::shell::cards::Card;

/// The widest a value box in the Properties panel grows.
const VALUE_WIDTH: f32 = 240.0;
/// Accessible labels.
pub const TITLE: &str = "PROPERTIES";
/// The stable ids (author ids) of the next tag and its words while Place Symbol runs.
pub const HEAD_TITLE: &str = "ecad.inspector.head.title";
pub const HEAD_SUB: &str = "ecad.inspector.head.sub";

impl App {
    /// Open the Device card. Showing what is selected folds no other card: only a person opening a card by its header folds
    /// its neighbours.
    pub fn open_inspector(&mut self) {
        self.shell.state.card_open.set_on(Card::Device, true);
        self.shell.state.card_open.open[Card::Device.index()] = true;
    }

    /// Open the Device card, or close it when it is open.
    pub fn toggle_inspector(&mut self) {
        if self.card_is_open(Card::Device) {
            self.close_card(Card::Device);
        } else {
            self.open_inspector();
        }
    }

    /// The device picked in the list shown (Devices, Connectors, Terminal list, I/O list), which Properties beside it is of.
    pub(crate) fn listed_device(&self) -> Option<ecad_model::DeviceId> {
        self.table_shown()?;
        match crate::workspace::detail::selected_key(self)? {
            crate::workspace::detail::Selected::Device(c) => Some(c),
            _ => None,
        }
    }

    /// Project ▸ Devices with the device's row selected.
    pub fn show_device_row(&mut self, c: ecad_model::DeviceId) {
        self.panel.devices.selected = Some(c);
        self.show_list(crate::shell::ListsView::Devices);
    }
}

/// What a tab body draws from (split borrows of the app).
pub struct Cx<'a> {
    pub sh: &'a mut crate::settings::sheets::PropsShared,
    pub insp: &'a mut Inspector,
    pub writable: bool,
    /// A check's fix may run (writable, and no old revision shown).
    pub fixes: bool,
    /// The panel's full width (for the rules between sections).
    pub full: egui::Rangef,
    /// What a check card asked for (its fix and go-to).
    pub panel_out: Vec<crate::pages::project_panel::Action>,
}

/// While Place Symbol runs: the device about to be placed, its next tag in the accent colour and its words.
fn placing_head(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.add_space(space::M);
    let t = ui.add(egui::Label::new(widgets::rich(ui, title, ecad_widgets::tokens::ui_type::TITLE, widgets::accent_text())).truncate());
    ecad_widgets::prim::author_id(&t, HEAD_TITLE);
    if !sub.is_empty() {
        let s = ui.add(egui::Label::new(widgets::rich(ui, sub, ecad_widgets::tokens::ui_type::SMALL, widgets::text_2())).wrap());
        ecad_widgets::prim::author_id(&s, HEAD_SUB);
    }
}

/// Draw the cards about what is selected, and Agent, wherever each sits ([`crate::shell::cards`]): each with its own header
/// (the page, device and symbol in words) and, while open, its content.
pub fn show(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    // The inspector follows the page's selection; the Library has no page.
    if t.project_open() && t.shell.state.workspace != crate::shell::Workspace::Library {
        sync(t);
        page_auto_fold(t);
    }
    let props = t.props.clone();
    let (page_summary, mut device_summary, symbol_summary) = match props.lock() {
        Ok(sh) => level_words(&t.settings.inspector, &sh),
        Err(_) => Default::default(),
    };
    // While a symbol is placed, the Device card is about its device, not the one selected.
    t.sync_placing();
    if let Some(p) = placing_view::of(t) {
        device_summary = p.summary();
    } else if let Some(i) = images::picked(t) {
        device_summary = format!("{} {}", tr!("library.images.image"), i.name);
    } else if let Some(v) = texts::picked(t) {
        device_summary = format!("{} {}", tr!("commands.actions.text"), v.says.lines().next().unwrap_or_default());
    } else if let Some(v) = shapes::picked(t) {
        device_summary = tr!("inspector.shapes.count", count = v.shapes.len()).to_string();
    }
    let listed = t.listed_device().is_some();
    let beside_list = !t.shell.state.workspace.shows_page(t.shell.state.tab());
    for card in Card::ALL.into_iter().filter(|c| !c.is_navigation() && !Card::SIMULATION.contains(c)) {
        let body = slots.bodies[card.index()];
        let (name, summary) = match card {
            Card::Page => (card.name().to_string(), page_summary.as_str()),
            Card::Device if beside_list => (shows_word(t).to_string(), if listed { device_summary.as_str() } else { "" }),
            Card::Device => (card.name().to_string(), device_summary.as_str()),
            Card::Symbol => (card.name().to_string(), symbol_summary.as_str()),
            _ => (card.name().to_string(), ""),
        };
        // Beside a list it is spoken as Properties of what it shows: the word alone is a button's in the ribbon too.
        let label = (card == Card::Device && beside_list).then(|| match name.as_str() {
            "" => tr!("commands.actions.properties").to_string(),
            what => tr!("inspector.properties_of", what = what.to_string()),
        });
        let head = crate::shell::left::SlotHead { card, name: &name, summary, label: label.as_deref(), hint: None, items: Vec::new() };
        if crate::shell::left::card_layer(t, ui, slots, head, body, |t, ui, rect| body_of(t, ui, rect, card)) {
            t.toggle_card(card);
        }
    }
}

/// A card's fields in `rect`, scrolled when the card is shorter than they are.
pub(crate) fn in_scroll(ui: &mut egui::Ui, rect: Rect, id: &str, fields: impl FnOnce(&mut egui::Ui)) {
    crate::shell::in_rect(ui, rect, id, |ui| {
        egui::ScrollArea::vertical().id_salt("scroll").auto_shrink([false, false]).show(ui, fields);
    });
}

/// The Device card's body when it shows something else: the Text panel, the Library's details or
/// a table's selected row. Returns whether it drew one.
fn device_other(t: &mut App, ui: &mut egui::Ui, rect: Rect) -> bool {
    if t.shell.state.text_panel {
        crate::shell::text_panel::show(t, ui, rect);
        return true;
    }
    // The Library's right panel holds a symbol's details.
    if t.shell.state.workspace == crate::shell::Workspace::Library {
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top() + space::S), pos2(rect.right() - space::M, rect.bottom()));
        in_scroll(ui, body, crate::library::details::DETAILS, |ui| t.library_right(ui));
        return true;
    }
    if t.wire_types_shown() {
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top() + space::S), pos2(rect.right() - space::M, rect.bottom()));
        in_scroll(ui, body, crate::settings::wire_types::DETAIL, |ui| t.wire_type_detail(ui));
        return true;
    }
    // A device picked in a list has the sections it has on a page.
    if t.listed_device().is_some() {
        return false;
    }
    // Project workspace: the selected row with its own head, its properties and its own checks (`lists::detail`).
    if t.table_shown().is_some() || t.potentials_shown() || t.panels_shown() || t.structure_shown() || t.revisions_shown() {
        crate::workspace::detail::show(t, ui, rect);
        return true;
    }
    // One cable selected on a page: the same panel as Wiring ▸ Cables shows for it.
    if let Some(row) = t.draw_cable_row() {
        crate::workspace::detail::show_with(t, ui, rect, Some(crate::workspace::detail::Selected::Cable(row)));
        return true;
    }
    // One image picked on a page.
    if let Some(v) = images::picked(t) {
        let writable = t.project_open() && t.writable();
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top()), pos2(rect.right() - space::L, rect.bottom()));
        in_scroll(ui, body, "ecad.image.card", |ui| images::show(t, ui, &v, writable));
        return true;
    }
    // One text drawn on a page.
    if let Some(v) = texts::picked(t) {
        let writable = t.project_open() && t.writable();
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top()), pos2(rect.right() - space::L, rect.bottom()));
        in_scroll(ui, body, "ecad.text.card", |ui| texts::show(t, ui, &v, writable));
        return true;
    }
    // Shapes drawn on a page.
    if let Some(v) = shapes::picked(t) {
        let writable = t.project_open() && t.writable();
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top()), pos2(rect.right() - space::L, rect.bottom()));
        in_scroll(ui, body, "ecad.shape.card", |ui| shapes::show(t, ui, &v, writable));
        return true;
    }
    false
}

/// The Agent card alone, beside the cards of a trial.
pub(crate) fn agent_card(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let card = Card::Agent;
    let head = crate::shell::left::SlotHead { card, name: card.name(), summary: "", label: None, hint: None, items: Vec::new() };
    if crate::shell::left::card_layer(t, ui, slots, head, slots.bodies[card.index()], |t, ui, rect| body_of(t, ui, rect, card)) {
        t.toggle_card(card);
    }
}

/// The body of an open card that [`show`] draws.
fn body_of(t: &mut App, ui: &mut egui::Ui, rect: Rect, card: Card) {
    // What the open card's content asks for; views that do not say take the room there is.
    t.shell.state.card_want[card.index()] = 0.0;
    let rect = rect.shrink2(vec2(ecad_widgets::tokens::line::HAIRLINE_PX, 0.0));
    if card == Card::Agent {
        crate::agent::panel::show(t, ui, rect);
        return;
    }
    // The device about to be placed: the Device card's, whatever is selected.
    let placing = if card == Card::Device && !t.shell.state.text_panel { placing_view::of(t) } else { None };
    if card == Card::Device && placing.is_none() && device_other(t, ui, rect) {
        return;
    }
    if card == Card::Page {
        t.sync_page_place();
    }
    // A panel layout page with nothing selected: the Page card shows the page's own fields, its enclosure as
    // Panels ▸ Manage shows it, and the page's background drawing under that.
    if card == Card::Page && t.sync_panel_page_enclosure() {
        t.sync_form_3d();
        let form = background::foot(t, ui, rect);
        crate::workspace::detail::show(t, ui, form);
        return;
    }
    // Beside a list there is no Checks card: the device's checks stand at the foot of its own. What an old revision open
    // there shows is only read.
    let listed = card == Card::Device && t.listed_device().is_some();
    let writable = if listed { t.project_writable() } else { t.project_open() && !t.header().read_only };
    // A check's fix writes the live project: never while an old revision is shown read-only
    // (the guard the drawer's Checks list had, as `shell/mod.rs` and the wheel keep it).
    let fixes = {
        let h = t.header();
        h.name.is_some() && !h.read_only && t.panel.revision.is_none()
    };
    let standard = match placing {
        Some(_) => t.standard_name(),
        None => String::new(),
    };
    let nothing = t.settings.inspector.device.is_none();
    // The Page card: the page's own fields, then a generated page's blocks and pages; with a rail, run or cut-out of a
    // panel layout page selected, that item's section alone; then the page's background drawing.
    let generated = if card == Card::Page && nothing { page::current(t) } else { None };
    t.settings.inspector.panel_labels = if card == Card::Device { crate::panels::labels::view(t) } else { None };
    let panel_view = if card == Card::Page && generated.is_none() && nothing { panel_page::current(t) } else { None };
    let shown_device = t.settings.inspector.device.as_ref().and_then(|d| d.component).filter(|_| card == Card::Device && placing.is_none());
    let device_images = shown_device.and_then(|d| images::of_device(t, ui.ctx(), d));
    let network = shown_device.and_then(|d| crate::devices::network::of_device(t, d));
    let mut image_act = None;
    let background_view = if card == Card::Page { background::current(t) } else { None };
    let on_selection = if card == Card::Checks || listed { check_card::OnSelection::of(t) } else { Default::default() };
    let props = t.props.clone();
    let Ok(mut sh) = props.lock() else { return };
    sh.frames += 1;
    sh.writable = writable;
    let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top()), pos2(rect.right() - space::L, rect.bottom()));
    let full = rect.x_range();
    let mut acts = Vec::new();
    let mut panel_acts = Vec::new();
    // A section opened in this card folds the card's other unpinned sections; the shell keeps the pins.
    t.settings.inspector.folded.begin(t.shell.state.card_open.auto_collapse, &t.shell.state.pinned_sections);
    let salt = format!("ecad.shell.right.scroll.{}", card.word());
    // The scroll bar stands in the card's margin, clear of the values.
    let scrolled = Rect::from_min_max(body.min, pos2(rect.right() - space::XXS, body.bottom()));
    let content_h = Some(crate::shell::in_rect(ui, scrolled, &format!("ecad.shell.right.body.{}", card.word()), |ui| {
        egui::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(body.width());
                macro_rules! cx {
                    () => {
                        Cx { sh: &mut sh, insp: &mut t.settings.inspector, writable, fixes, full, panel_out: Vec::new() }
                    };
                }
                let mut out = Vec::new();
                match card {
                    Card::Device if placing.is_some() => {
                        if let Some(p) = &placing {
                            let (title, sub) = p.head();
                            placing_head(ui, &title, &sub);
                            let mut cx = cx!();
                            placing_view::show(ui, &mut cx, p, &standard, &mut acts);
                            out = cx.panel_out;
                        }
                    }
                    Card::Page => {
                        if let Some(v) = &panel_view {
                            panel_page::show(t, ui, v, writable, full);
                        } else {
                            device::page_fields(ui, &mut cx!(), &mut acts);
                            if let Some(v) = &generated {
                                page::show(t, ui, v, writable, full);
                            }
                            page_fields::groups(ui, &mut cx!(), generated.is_none(), &mut acts);
                        }
                        if let Some(v) = &background_view {
                            background::show(t, ui, v, writable, full);
                        }
                    }
                    Card::Device => {
                        // An edit in a cell of the list that was refused, with its ways forward.
                        if listed {
                            t.panel.devices.clash_box(ui, &mut panel_acts);
                        }
                        let mut cx = cx!();
                        device::show(ui, &mut cx, &mut acts);
                        // What only some devices have shows on a device that has it, or once it is asked for under Add.
                        let mut without = Vec::new();
                        if let Some(p) = &network {
                            if p.focus.is_some() {
                                cx.insp.folded.set_folded("network", false, false);
                            }
                            if p.list.is_empty() && p.focus.is_none() && !cx.insp.added.contains(device::NETWORK) {
                                without.push((device::NETWORK, tr!("devices.network.title")));
                            }
                        }
                        if let Some(p) = network.as_ref().filter(|_| !without.iter().any(|(id, _)| *id == device::NETWORK)) {
                            let said = crate::devices::network::summary(&p.list);
                            let title = tr!("devices.network.title");
                            let mut line = None;
                            let refused = cx.insp.errors.get(crate::devices::network::ID).cloned();
                            widgets::section(ui, &mut cx.insp.folded, full, device::NETWORK, title, &said, false, |ui| {
                                line = crate::devices::network::show(ui, p, writable);
                                if let Some(e) = &refused {
                                    let ink = ecad_widgets::color(ecad_widgets::SHELL.error);
                                    ui.add(egui::Label::new(widgets::rich(ui, e, ecad_widgets::tokens::ui_type::SMALL, ink)).wrap());
                                }
                            });
                            acts.extend(line.map(|l| InspectorAction::Run(crate::devices::network::ID, l)));
                        }
                        if let Some(v) = &device_images {
                            if v.images.is_empty() && !cx.insp.added.contains(images::SECTION) {
                                without.push((images::SECTION, tr!("library.images.tab")));
                            } else {
                                image_act = images::device_section(ui, &mut cx.insp.folded, full, v, writable);
                            }
                        }
                        if !device::linked(ui, &mut cx, &mut acts) && shown_device.is_some() {
                            without.push((device::LINKS, tr!("inspector.device.linked_devices")));
                        }
                        if writable {
                            device::add(ui, cx.insp, &without);
                        }
                        if listed {
                            check_card::device_section(ui, &mut cx, &on_selection);
                        }
                        out = cx.panel_out;
                    }
                    Card::Symbol => {
                        let mut cx = cx!();
                        symbol::show(ui, &mut cx, &mut acts);
                        out = cx.panel_out;
                    }
                    _ => {
                        let mut cx = cx!();
                        check_card::selection(ui, &mut cx, &on_selection);
                        out = cx.panel_out;
                    }
                }
                panel_acts.extend(out);
                ui.add_space(space::XL);
            })
            .content_size
            .y
    }));
    t.settings.inspector.folded.end();
    if t.shell.state.pinned_sections != t.settings.inspector.folded.pinned {
        t.shell.state.pinned_sections = t.settings.inspector.folded.pinned.clone();
    }
    drop(sh);
    // The card asks for its content's height (up to the room there is).
    if let Some(h) = content_h {
        t.shell.state.card_want[card.index()] = h;
    }
    if let Some(a) = image_act {
        images::run(t, a);
    }
    for a in acts {
        t.inspector_action(a);
    }
    for a in panel_acts {
        t.panel_action(a);
    }
}

/// The page's own fields and its frame, at the head of a panel layout page's form ([`crate::workspace::detail`]).
pub(crate) fn page_head(
    ui: &mut egui::Ui, insp: &mut Inspector, props: &crate::settings::sheets::Shared, state: &mut crate::shell::state::ShellState, writable: bool,
    out: &mut Vec<InspectorAction>,
) {
    let Ok(mut sh) = props.lock() else { return };
    insp.folded.begin(state.card_open.auto_collapse, &state.pinned_sections);
    let full = ui.max_rect().x_range();
    let mut cx = Cx { sh: &mut sh, insp, writable, fixes: false, full, panel_out: Vec::new() };
    device::page_fields(ui, &mut cx, out);
    page_fields::groups(ui, &mut cx, false, out);
    insp.folded.end();
    if state.pinned_sections != insp.folded.pinned {
        state.pinned_sections.clone_from(&insp.folded.pinned);
    }
}

/// The levels' stable ids: the Checks card's groups are `ecad.inspector.checks.<level>`.
pub const LEVEL_PAGE: &str = "page";
pub const LEVEL_DEVICE: &str = "device";
pub const LEVEL_SYMBOL: &str = "symbol";
pub const LEVEL_OBJECTS: &str = "objects";

/// What each level's band says: the page (`03 · Control`), the device (`-K01 · Pump contactor`, or the object
/// selected) and the symbol (`coil A1–A2 · 3/C1`); empty where nothing is selected at that level.
fn level_words(insp: &Inspector, sh: &crate::settings::sheets::PropsShared) -> (String, String, String) {
    let page = insp.page_words.as_ref().map(|(n, t)| format!("{} \u{b7} {t}", crate::shell::left::two_digits(n))).unwrap_or_default();
    match &insp.device {
        Some(d) => {
            let device = if d.description.is_empty() { d.tag.clone() } else { format!("{} \u{b7} {}", d.tag, d.description) };
            let symbol = [d.symbol_words.as_str(), d.place.as_str()].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ");
            (page, device, symbol)
        }
        None => {
            let other = sh.view.sections.iter().find(|s| s.kind != ecad_electrical::properties::SectionKind::Page);
            let device = other.map(|s| format!("{} {}", device::kind_title(s.kind), device::section_name(s)).trim().to_string()).unwrap_or_default();
            (page, device, String::new())
        }
    }
}

/// Fold the Page card when something is selected and open it again when nothing is, once per new selection, unless
/// it is pinned. A Page card that was closed already stays closed.
fn page_auto_fold(t: &mut App) {
    let insp = &mut t.settings.inspector;
    let cards = &mut t.shell.state.card_open;
    if cards.is_open(Card::Page) {
        insp.page_folded = false;
    }
    if insp.page_fold_for == Some(insp.what) {
        return;
    }
    insp.page_fold_for = Some(insp.what);
    if cards.is_pinned(Card::Page) {
        return;
    }
    let selected = !matches!(insp.what, None | Some(What::Page(_)));
    if selected && cards.is_open(Card::Page) {
        cards.close(Card::Page);
        insp.page_folded = true;
    } else if !selected && std::mem::take(&mut insp.page_folded) {
        cards.open[Card::Page.index()] = true;
    }
}

/// The word for what the properties panel shows, empty for nothing: `Page` for a page or a generated page, `Device` for a
/// device, `Wire`, `Cable` and so on for the other selections; beside a list, what its row is.
pub fn shows_word(t: &mut App) -> &'static str {
    if t.shell.state.text_panel {
        // It has its own tab at its top.
        return "";
    }
    let workspace = t.shell.state.workspace;
    if !workspace.shows_page(t.shell.state.tab()) {
        return list_word(t);
    }
    if t.settings.inspector.device.is_some() {
        return tr!("commands.actions.device");
    }
    if t.settings.inspector.page_words.is_some() || page::current(t).is_some() {
        return tr!("cables.detail.page");
    }
    let kind = t.props.lock().ok().and_then(|sh| sh.view.sections.first().map(|s| s.kind));
    use ecad_electrical::properties::SectionKind;
    match kind {
        None | Some(SectionKind::Page) => tr!("cables.detail.page"),
        Some(SectionKind::Wire) => tr!("cables.list.wire"),
        Some(SectionKind::Cable | SectionKind::Reference) => tr!("cables.list.cable"),
        Some(SectionKind::Box | SectionKind::Outline) => tr!("inspector.box"),
        Some(SectionKind::JumperBar) => tr!("inspector.device.jumper_bar"),
        Some(SectionKind::SingleLine) => tr!("page_types.single_line"),
        Some(SectionKind::Objects) => tr!("inspector.objects"),
        Some(_) => tr!("commands.actions.device"),
    }
}

/// The word for what the panel beside a list shows: what the list's rows are, or what the picked row is where they are of
/// several kinds. Nothing where there is no word for it.
fn list_word(t: &App) -> &'static str {
    use crate::shell::{ListsView, Tab};
    use crate::workspace::detail::{Selected, selected_key};
    use ecad_electrical::locations::designations::Aspect;
    if t.table_shown().is_some() {
        return match (t.shell.lists, selected_key(t)) {
            (ListsView::Cables, _) => tr!("cables.list.cable"),
            (ListsView::Wires, _) => tr!("cables.list.wire"),
            (ListsView::Devices | ListsView::Connectors | ListsView::TerminalList | ListsView::IoList, _) => tr!("commands.actions.device"),
            (ListsView::Checks, _) => tr!("settings.checks.check"),
            (_, Some(Selected::Strip(_))) => tr!("terminal_strips.detail.strip"),
            (_, Some(Selected::ConnectionPoint(_))) => tr!("commands.actions.terminal"),
            (_, Some(Selected::Node(_))) => tr!("shell.ribbon.node"),
            (_, Some(Selected::Slot(_))) => tr!("plc.slot"),
            (_, Some(Selected::Source(_))) => tr!("settings.potentials.supply"),
            (_, Some(Selected::Enclosure(_))) => tr!("shell.ribbon.enclosure"),
            (ListsView::Reports | ListsView::PurchaseList, Some(_)) => tr!("cables.editor.part"),
            _ => "",
        };
    }
    match t.shell.state.tab() {
        Tab::Potentials => tr!("wires.detail.potential"),
        Tab::WireTypes => tr!("settings.potentials.wire_type"),
        Tab::PanelsManager => tr!("shell.ribbon.enclosure"),
        Tab::Structure => match t.shell.structure.picked() {
            Some((Aspect::Location, _)) => tr!("cables.editor.location"),
            Some((Aspect::Function, _)) => tr!("cables.editor.function"),
            None => "",
        },
        Tab::Revisions => tr!("publish.revision"),
        Tab::Symbols => tr!("commands.actions.symbol"),
        Tab::Parts => tr!("cables.editor.part"),
        Tab::TitleBlocks => tr!("inspector.page.title_block"),
        Tab::Images => tr!("library.images.image"),
        Tab::Libraries => tr!("shell.state.library"),
        _ => "",
    }
}

/// The stable id (author id) of "Select all N placements".
pub const PLACEMENTS: &str = "ecad.inspector.placements";
/// The stable id (author id) of the part set group; its rows' ids are `ecad.inspector.parts.row.<n>` (0 the main part).
pub const PARTS: &str = "ecad.inspector.parts";

/// What the inspector shows defaults for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Page(PageId),
    /// A device, with the symbol of it that is selected; none for one picked in a list.
    Device(ecad_model::DeviceId, Option<RepresentationId>),
    Wire(ecad_model::WireId),
}

/// One default as the inspector shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: &'static str,
    pub label: String,
    pub value: String,
    /// Its stored word, of a choice or a switch.
    pub word: String,
    /// Of a text that is shown or not: whether it is, on what is selected.
    pub on: bool,
    /// It is shown only where it is not the page's or the box's.
    pub differs: bool,
    pub from: Source,
    /// The level and object this row sets, when the value is set here.
    pub here: Option<(Level, Target)>,
    /// The words a choice entry takes.
    pub choices: &'static [&'static str],
    /// A style choice's styles, (ID, name), for its value list; empty otherwise.
    pub styles: Vec<(String, String)>,
    /// The object's own choice names no style ("Not found: drawn as
    /// Tag").
    pub dangling: Option<String>,
    /// The wire's own values, when its wire type is **Custom**.
    pub custom: Option<crate::settings::custom_type::Values>,
}

impl Row {
    /// Overridden at this object's level: Reset is offered.
    pub fn overridden_here(&self) -> bool {
        match self.here {
            Some((Level::Page, _)) => self.from == Source::Page,
            Some((Level::Object, Target::Symbol(_))) => self.from == Source::Symbol,
            Some((Level::Object, _)) => self.from == Source::Object,
            _ => false,
        }
    }
}

/// One row of a connector's Halves group, or the selected pin's Pin
/// and Mate rows. Its value's stable id (author id) is `ecad.props.connector.<key>`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorRow {
    /// `pins`, `half.s.description`…, `pin`, `mate`.
    pub key: String,
    /// A sub-heading (a half's tag) shown before this row, if any.
    pub heading: Option<String>,
    pub label: std::borrow::Cow<'static, str>,
    pub value: String,
    /// The origin words: `set here`, `from standard`, `from project`, `from box`…
    pub origin: &'static str,
    /// What setting this row writes; `None` for a read row.
    pub set: Option<ConnectorSet>,
    /// A read row that goes to these symbols when clicked (the mate).
    pub goto: Vec<RepresentationId>,
}

/// What a connector row sets when the person types a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectorSet {
    /// A property of the connector (`setprop`).
    Property { component: ecad_model::DeviceId, key: String },
    /// A pin's name, on both halves (`pinlabel`).
    PinName { component: ecad_model::DeviceId, pin: String },
}

impl ConnectorSet {
    /// The command line that sets `value` (empty: clears a property; a pin name is refused in the command's words).
    fn line(&self, value: &str) -> Result<String, ecad_electrical::CmdError> {
        let value = value.trim();
        match self {
            ConnectorSet::Property { component, key } => ecad_engine::commands::line::<ecad_electrical::properties::commands::Setprop>(
                &ecad_electrical::properties::commands::SetpropParams::device(
                    *component,
                    key.clone(),
                    Some(value.to_string()).filter(|v| !v.is_empty()),
                ),
            ),
            ConnectorSet::PinName { component, pin } => {
                ecad_engine::commands::line::<ecad_engine::connectors::commands::Pinlabel>(&ecad_engine::connectors::commands::PinlabelParams {
                    device: Some(component.hex()),
                    pin: Some(pin.clone()),
                    to: value.to_string(),
                    ..Default::default()
                })
            }
        }
    }
}

/// The connector rows for `c`, with symbol `rep` of it selected, if one is: Pins, each drawn half's Location (its part is in Parts), and for a pin symbol its Pin and Mate.
fn connector_rows(doc: &ecad_model::Document, c: ecad_model::DeviceId, rep: Option<RepresentationId>) -> Vec<ConnectorRow> {
    use ecad_electrical::connectors as cn;
    use ecad_electrical::symbols::Side;
    if !cn::connector_of(doc, c).is_some_and(|x| x.mating) {
        return Vec::new();
    }
    let d = cn::drawn(doc, c);
    let mut out = vec![ConnectorRow {
        key: "pins".into(),
        heading: None,
        label: tr!("commands.run.pins").into(),
        value: cn::pin_count(doc, c, &d).to_string(),
        origin: if cn::pins_prop(doc, c).is_some() { tr!("cables.editor.set_here") } else { tr!("inspector.from_symbols") },
        set: Some(ConnectorSet::Property { component: c, key: cn::PINS_KEY.to_string() }),
        goto: Vec::new(),
    }];
    let mut cache = ecad_electrical::locations::BoxCache::default();
    for h in cn::half_rows(doc, c, &mut cache) {
        let Some(letter) = h.side.letter() else { continue };
        // The half's override, else the connector's stored value.
        let loc_origin = match h.location.source {
            ecad_electrical::locations::Source::Override => tr!("cables.editor.set_here"),
            ecad_electrical::locations::Source::Device => tr!("inspector.from_device"),
            _ => "none",
        };
        out.push(ConnectorRow {
            key: format!("half.{letter}.location"),
            heading: Some(h.tag.clone()),
            label: tr!("cables.editor.location").into(),
            value: h.location.value.clone().unwrap_or_else(|| "?".into()),
            origin: loc_origin,
            set: Some(ConnectorSet::Property { component: c, key: format!("half.{letter}.location") }),
            goto: Vec::new(),
        });
    }
    // A pin symbol: its pin, and where its mate is.
    let pin = rep.and_then(|r| doc.representations().get(&r));
    if let Some(r) = pin.filter(|r| ecad_electrical::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Pin) {
        let t = r.connection_points.keys().next().copied();
        let name = t.and_then(|t| doc.connection_points().get(&t)).and_then(|x| x.label.as_ref().map(ToString::to_string)).unwrap_or_default();
        out.push(ConnectorRow {
            key: "pin".into(),
            heading: None,
            label: tr!("inspector.pin").into(),
            value: name.clone(),
            origin: tr!("cables.editor.set_here"),
            set: Some(ConnectorSet::PinName { component: c, pin: name.clone() }),
            goto: Vec::new(),
        });
        out.push(pin_description_row(doc, c, &name, tr!("cables.editor.description").into(), None));
        let side = t.and_then(|t| cn::side_of(doc, t));
        if let Some(side @ (Side::Socket | Side::Plug)) = side {
            let mate = doc.connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(name.as_str()) && x.key == side.other().key());
            let (value, goto) = match mate {
                Some((m, _)) => {
                    let reps: Vec<RepresentationId> = doc.representations_showing(m).map(|(id, _)| id).collect();
                    let at = reps.first().map(|id| cn::where_words(doc, *id)).unwrap_or_default();
                    (tr!("inspector.m_on_at", m = (cn::pin_name(doc, m).unwrap_or_default()).to_string(), at = at.to_string()), reps)
                }
                None => (tr!("inspector.side_has_no_mate", side = (cn::half_tag(doc, c, side)).to_string()), Vec::new()),
            };
            out.push(ConnectorRow {
                key: "mate".into(),
                heading: None,
                label: tr!("inspector.mate").into(),
                value,
                origin: "derived",
                set: None,
                goto,
            });
        }
    } else {
        for (i, pin) in cn::pins_of(doc, c, &d).iter().enumerate() {
            let heading = (i == 0).then(|| tr!("inspector.pin_descriptions").to_string());
            let label = tr!("inspector.pin_named", pin = pin.clone()).into();
            out.push(pin_description_row(doc, c, pin, label, heading));
        }
    }
    out
}

/// The row of what pin `pin` of connector `c` carries.
fn pin_description_row(
    doc: &ecad_model::Document, c: ecad_model::DeviceId, pin: &str, label: std::borrow::Cow<'static, str>, heading: Option<String>,
) -> ConnectorRow {
    use ecad_electrical::connectors as cn;
    let value = cn::connector_of(doc, c).and_then(|x| x.pin_description(pin)).unwrap_or_default().to_string();
    ConnectorRow {
        key: cn::pin_description_key(pin),
        heading,
        label,
        origin: if value.is_empty() { "none" } else { tr!("cables.editor.set_here") },
        value,
        set: Some(ConnectorSet::Property { component: c, key: cn::pin_description_key(pin) }),
        goto: Vec::new(),
    }
}

/// What the inspector asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectorAction {
    /// Open Settings ▸ Standard at this key.
    Standards(&'static str),
    /// Run this `setdefault` (or a wire's `wiretype`) line, or say why it could not be written (the row's
    /// key, for its refusal).
    Run(&'static str, Result<String, AppError>),
    /// Select every placement of the device.
    Placements(Vec<RepresentationId>),
    /// What was typed for the device being placed.
    Placing(crate::shell::placing::Field, String),
    /// Change a label of the device picked on a panel layout page.
    PanelLabel(ecad_electrical::panel::commands::PanellabelParams),
    /// What is being typed for it and not confirmed yet: a click on the page takes it.
    PlacingTyped(crate::shell::placing::Field, Option<String>),
    /// Turn the symbol being placed, or ask what the Device card has no field for: one of the tool's options.
    PlacingOption(&'static str),
    /// Place the symbol as this says: a new device, or one more symbol of one there is.
    PlaceAs(crate::library::search::Choice),
    /// Choose another symbol to place.
    ChangeSymbol,
    /// Place this contact of the device's list; `dragged` off its row.
    PlaceContact { contact: crate::references::drawn::PlaceContact, dragged: bool },
    /// Run this command line (a connector row's edit), or say why it could not be written.
    RunLine(Result<String, AppError>),
    /// Save this connector as a type under `name`.
    SaveConnector { device: ecad_model::DeviceId, name: String, replace: bool },
    /// Run this command line of a part line, or say why what was typed is refused (under the line's fields).
    Part(Result<String, AppError>),
    /// Change this page's type.
    PageType(PageId, ecad_model::StyleRef),
    /// Move this page last into this folder; `None`: into none.
    PageFolder(PageId, Option<ecad_model::FolderId>),
    /// Open Settings ▸ Sheets ▸ Page types at this type.
    PageTypes(ecad_model::StyleRef),
    /// Show this symbol of a reference arrow in the Library.
    ArrowSymbol(crate::library::browser::Tile),
    /// Bring this copy to its symbol's newest version (the review shows when it clashes).
    UpdateSymbol(RepresentationId),
    /// The drawer row of this copy against the newest version, no save.
    Compare(RepresentationId),
}

/// The inspector's rows and what they were built from.
#[derive(Debug, Default)]
pub struct Inspector {
    pub rows: Vec<Row>,
    what: Option<What>,
    deps: BTreeSet<ObjectRef>,
    /// (project serial, change count, page, selection, the language shown): the rows are built in words of that
    /// language, so a new one rebuilds them.
    seen: Option<(u64, u64, Option<PageId>, Vec<ecad_canvas::doc::Handle>, &'static str)>,
    /// The device picked in a list the rows are of, instead of the selection.
    listed: Option<ecad_model::DeviceId>,
    /// The sections asked for under **Add** that the device shown has nothing in yet.
    pub(crate) added: BTreeSet<&'static str>,
    /// What the next device typed in **Link to** is linked as.
    pub(crate) link_as: ecad_electrical::devices::commands::device_links::KindParam,
    /// The device's placements (its symbols), for "Select all placements".
    placements: Vec<RepresentationId>,
    /// A connector's Halves group and the selected pin's rows.
    pub connector: Vec<ConnectorRow>,
    /// The connector shown and the project's saved types, for **Save as type**; none for anything else.
    connector_type: Option<(ecad_model::DeviceId, Vec<String>)>,
    save_type: crate::settings::connector_types::SaveAs,
    connector_edits: BTreeMap<String, String>,
    /// The values being typed, by key.
    edits: BTreeMap<&'static str, String>,
    /// What is being typed under a wire's **Custom** wire type.
    custom: crate::settings::custom_type::State,
    /// A refusal per key.
    pub errors: BTreeMap<&'static str, String>,
    /// Full builds of the rows (tests: the update map).
    pub rebuilds: u64,
    /// The selected device's part set, as its cards; empty when it has no part lines.
    pub parts: Vec<ecad_electrical::reports::bom::PartSetRow>,
    /// The selected device's part lines (the main part always among them), the one picked and what is being typed.
    pub part_store: crate::workspace::detail::FieldStore,
    /// The types of cable and wire of the libraries that are on.
    library_types: crate::library::types::LibraryTypes,
    /// "update available" for the selected symbol.
    pub symbol_update: Option<SymbolUpdate>,
    /// The selected symbol's own texts (its Texts section).
    pub texts: Option<SymbolTexts>,
    /// The selected device's labels on the panel layout page shown.
    pub panel_labels: Option<crate::panels::labels::LabelsView>,
    /// What the Device and Symbol levels show about one selected device.
    pub device: Option<DeviceDetails>,
    /// The test pulses of the project, as of this change count, read again while a point's own settings are open.
    pub(crate) pulses: (Option<(u64, u64)>, crate::devices::test_pulse::Offers),
    pub(crate) pulses_wanted: bool,
    /// The symbols an arrow can be drawn with.
    pub(crate) arrows: std::rc::Rc<Vec<crate::shell::arrow_tiles::ArrowSymbol>>,
    /// The order the selected wire's net is wired in.
    pub wire_order: Option<wire_order::WireOrder>,
    /// With nothing selected, the page's number and title (the header).
    pub page_words: Option<(String, String)>,
    /// The type and folder of the page shown, for the Page card.
    pub page_place: Option<page_fields::PagePlace>,
    /// Which sections and levels are folded and pinned, and Auto-collapse.
    pub folded: widgets::Folds,
    /// The selection is a contact table: the Symbol level shows the table's own settings.
    pub table: bool,
    /// The selection the Page level last folded or opened for (it folds while something is selected).
    page_fold_for: Option<Option<What>>,
    /// The Page card was open and folded itself for the selection: it opens again with nothing selected.
    page_folded: bool,
}

/// The kinds of a symbol's own texts.
const SYMBOL_KINDS: [TextKind; 4] = [TextKind::Tag, TextKind::PointLabel, TextKind::Description, TextKind::ManufacturerPartNo];

/// Where a row's value comes from (a click opens Settings there), and Reset where it is set here.
fn origin(ui: &mut egui::Ui, row: &Row, writable: bool, out: &mut Vec<InspectorAction>) {
    // A wire's type says in its value where it is from; one of its own is given back to the potential.
    if let Some((_, Target::Wire(c))) = row.here
        && row.key == ecad_model::connectivity::wiring::WIRE_TYPE
    {
        if row.overridden_here() && writable && device::give_back(ui, row.key) {
            let line = crate::wires::taken::type_line(c, None);
            out.push(InspectorAction::Run(row.key, line));
        }
        return;
    }
    if writable
        && row.overridden_here()
        && let Some((level, target)) = row.here
    {
        let r = ui.small_button(tr!("inspector.reset"));
        ecad_widgets::prim::author_id(&r, &format!("ecad.inspector.reset.{}", row.key));
        if r.clicked() {
            out.push(InspectorAction::Run(row.key, setdefault_line(row.key, level, target, None)));
        }
    }
    let source = crate::settings::standards_list::source_word(row.from);
    let badge = ecad_widgets::prim::badge(ui, source, crate::settings::standards_list::source_tone(row.from));
    let b = ui.interact(badge.rect, egui::Id::unique(("ecad.origin", row.key)), egui::Sense::click());
    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, source));
    ecad_widgets::prim::author_id(&b, &format!("ecad.origin.{}", row.key));
    if b.on_hover_text(tr!("inspector.where_this_value_comes_from_open")).clicked() {
        out.push(InspectorAction::Standards(row.key));
    }
}

/// A value as the inspector shows it: a show word in words, else as the table on Standard.
fn shown(doc: &ecad_model::Document, e: &Entry, r: &ecad_model::registry::Resolved<'_>) -> String {
    if e.key.ends_with(".show") {
        use ecad_model::look::Shown;
        return match <Shown as ecad_model::Word>::parse(r.word()).unwrap_or_default() {
            _ if r.word() == ecad_model::Word::word(ecad_model::look::ShowAs::Differs) => {
                crate::text::label(ecad_model::look::ShowAs::Differs.label()).into()
            }
            Shown::Off => tr!("inspector.layout_tab.hidden").into(),
            Shown::First => tr!("inspector.shown_on_the_first_of_each").into(),
            Shown::On => tr!("inspector.shown_on_the_page").into(),
        };
    }
    crate::settings::standards_list::value_shown(e, &crate::settings::standards_list::value_text(e, r, doc.settings().length_unit))
}

/// A style choice's row: the chosen style's name, the catalogue's styles, and the
/// warning of an own choice naming no style.
fn style_row(
    doc: &ecad_model::Document, e: &Entry, cat: &ecad_model::registry::styles::Catalogue, scope: Scope, r: &ecad_model::registry::Resolved<'_>,
) -> (String, Vec<(String, String)>, Option<String>) {
    use ecad_electrical::styles;
    use ecad_model::registry::styles::{chosen, exists, name, rows};
    // A wire's type with where it comes from.
    if e.key == ecad_model::connectivity::wiring::WIRE_TYPE
        && let Some(c) = scope.conductor
    {
        let draws = styles::wire::WireDraws::new(doc);
        let (id, from) = draws.wire_type(doc, c);
        let list = rows(doc, cat).into_iter().map(|r| (r.id.text(), r.name)).chain([crate::settings::custom_type::item()]).collect();
        let name = id.as_ref().map(|i| name(doc, cat, i));
        let value = match name {
            Some(n) => crate::wires::taken::said(&n, from.or(Some(styles::wire::WireFrom::Hand)), |p| doc.settings().wiring.potential_name(p)),
            None => tr!("cables.editor.none").into(),
        };
        let own = doc.wires().get(&c).and_then(|x| x.wire_type.as_ref());
        let dangling = own.filter(|t| !exists(doc, cat, t)).map(|_| tr!("inspector.not_found_drawn_without_a_wire_type").to_string());
        let _ = r;
        return (value, list, dangling);
    }
    let id = chosen(doc, e, scope);
    // A frame has the name it has in Settings.
    let frame = cat.catalogue == ecad_model::StyleCatalogue::Frame;
    let name = |doc, cat, id| if frame { crate::settings::frames::name_of(doc, id) } else { name(doc, cat, id) };
    let rows = |doc, cat| if frame { crate::settings::frames::rows(doc, Some(&id)) } else { rows(doc, cat) };
    let list = rows(doc, cat).into_iter().map(|x| (x.id.text(), x.name)).collect();
    let own = match scope.component {
        Some(c) => doc.devices().get(&c).and_then(|x| x.properties.get(e.key)),
        None => scope.page.and_then(|p| doc.pages().get(&p)).and_then(|x| x.display.get(e.key)),
    };
    let dangling = own.filter(|v| e.parse_in(doc, v).is_none()).map(|_| tr!("inspector.not_found_drawn_as_id", id = name(doc, cat, &id).to_string()));
    let _ = r;
    (name(doc, cat, &id), list, dangling)
}

/// What one build of the inspector's copy makes.
#[derive(Debug, Default)]
struct Built {
    rows: Vec<Row>,
    deps: BTreeSet<ObjectRef>,
    placements: Vec<RepresentationId>,
    connector: Vec<ConnectorRow>,
    connector_type: Option<(ecad_model::DeviceId, Vec<String>)>,
    parts: Vec<ecad_electrical::reports::bom::PartSetRow>,
    lines: (Option<ecad_model::DeviceId>, Vec<ecad_electrical::reports::bom::PartSetRow>),
    /// The device shown, as its part number's field needs it.
    part_of: Option<(ecad_model::DeviceId, part_pick::Shown)>,
    /// The project's own part types, for a line's list.
    part_types: Vec<String>,
    /// The fields the project shows by another name.
    names: crate::reports::report::Names,
    update: Option<SymbolUpdate>,
    device: Option<DeviceDetails>,
    page_words: Option<(String, String)>,
    texts: Option<SymbolTexts>,
    wire_order: Option<wire_order::WireOrder>,
}

/// The selected symbol shows an older version of its project
/// symbol than the newest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolUpdate {
    pub rep: RepresentationId,
    pub shown: u64,
    pub newest: u64,
}

/// The update row's stable id (author id); its buttons' are `<id>.button` and `<id>.compare`.
pub(crate) const SYMBOL_UPDATE: &str = "ecad.props.symbol.update";

/// One of the selected symbol's own texts in its Texts section: its tag, or the label of one of its points.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRow {
    /// "Tag", "A1".
    pub name: String,
    /// The point whose label it is; `None` for the tag.
    pub connection_point: Option<ecad_model::ConnectionPointId>,
    /// Its stored anchor; `None` for the symbol's default or a free place.
    pub anchor: Option<ecad_model::Compass8>,
    /// Placed at a free point (by dragging away from the anchors).
    pub free: bool,
    pub shown: bool,
}

/// The selected symbol's own texts: its tag, then each labelled point once (a terminal's sides share one label).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolTexts {
    pub rep: RepresentationId,
    pub rows: Vec<TextRow>,
}

/// The Texts section of symbol `rep` of device `c`; `None` when it is not a drawable symbol.
fn symbol_texts(doc: &ecad_model::Document, rep: RepresentationId) -> Option<SymbolTexts> {
    let r = doc.representations().get(&rep)?;
    let (def, _) = ecad_electrical::devices::tags::rep_definition(doc, r)?;
    let row = |name: String, connection_point, stored: Option<&ecad_model::TextPlace>| TextRow {
        name,
        connection_point,
        anchor: stored.and_then(|t| match t.place {
            Some(ecad_model::Place::Anchor(a)) => Some(a),
            _ => None,
        }),
        free: stored.is_some_and(|t| matches!(t.place, Some(ecad_model::Place::At { .. }))),
        shown: stored.is_none_or(|t| t.shown),
    };
    let mut rows = vec![row(tr!("inspector.texts.tag").to_string(), None, r.texts.tag.as_ref())];
    let mut seen = BTreeSet::new();
    // The points this symbol shows: a contact's are its own, whichever of the device's contacts it is.
    let mut points: Vec<_> = ecad_model::connectivity::derive::shown_by(doc, r)
        .into_iter()
        .filter_map(|(t, _)| doc.connection_points().get(&t).and_then(|x| Some((t, x.key.as_ref()?, x.label.as_ref()?))))
        .collect();
    points.sort_by_cached_key(|(_, key, label)| {
        let place = def.connection_points.iter().position(|d| d.key == **key);
        (place.is_none(), place, ecad_electrical::references::devices::table::natural_key(label))
    });
    for (t, key, label) in points {
        if seen.insert(label.to_string()) {
            rows.push(row(label.to_string(), Some(t), r.texts.label(key)));
        }
    }
    Some(SymbolTexts { rep, rows })
}

fn rows_for(doc: &ecad_model::Document, what: What) -> Built {
    let mut deps = BTreeSet::from([ObjectRef::Project]);
    let (scope, entries, here): (Scope, Vec<&'static Entry>, Option<(Level, Target)>) = match what {
        What::Page(pg) => {
            deps.insert(ObjectRef::Page(pg));
            (
                Scope::page(pg),
                ecad_drawing_style::REGISTRY.entries().filter(|e| e.allows(Level::Page)).collect(),
                Some((Level::Page, Target::Page(pg))),
            )
        }
        What::Device(c, rep) => {
            deps.insert(ObjectRef::Device(c));
            let mut es: Vec<&'static Entry> = Vec::new();
            // A Style row per text kind, chosen for the device.
            if let Some(rep) = rep {
                es.extend(SYMBOL_KINDS.map(ecad_drawing_style::text::style_entry));
                es.extend(ticks::entries());
                deps.extend(doc.representations().get(&rep).map(|r| ObjectRef::Page(r.page)));
            }
            let starter = doc
                .devices()
                .get(&c)
                .and_then(|c| c.definition)
                .and_then(|d| doc.definitions().get(&d))
                .and_then(ecad_electrical::symbols::catalogue::of_definition);
            es.extend(starter.and_then(|s| defaults::symbols::prefix_entry(s.key)));
            // With no symbol selected, what it takes is read at the one that stands for the device.
            let first = || doc.representations_of(Subject::Device(c)).next().map(|(r, _)| r);
            let at = rep.or_else(|| ecad_electrical::symbols::reps::head(doc, c)).or_else(first);
            (at.map_or_else(Scope::project, |r| Scope::symbol(doc, r)), es, at.map(|r| (Level::Object, Target::Symbol(r))))
        }
        What::Wire(w) => {
            deps.insert(ObjectRef::Wire(w));
            let es = ecad_drawing_style::REGISTRY
                .entries()
                .filter(|e| {
                    e.key == ecad_drawing_style::defaults::text::WIRE_LABEL_HEIGHT.key
                        || ecad_electrical::defaults::wires::wire_label_keys().contains(&e.key)
                        || ecad_model::naming::keys::in_area(e.key, ecad_model::naming::keys::Area::Wire)
                })
                .collect();
            (Scope { conductor: Some(w), ..Scope::project() }, es, Some((Level::Object, Target::Wire(w))))
        }
    };
    // What a symbol's texts come to: a contact, a symbol on the dotted line and a place that is the page's own show fewer.
    let ticks: Option<BTreeMap<String, bool>> = match what {
        What::Device(_, Some(rep)) => {
            let on = ecad_electrical::devices::beside::shown_at(doc, rep, &ecad_engine::styles::draw::LOOK);
            Some(on.into_iter().map(|(t, on)| (t.show_key(), on)).collect())
        }
        _ => None,
    };
    let at_symbol = |e: &Entry| ecad_model::look::ShownText::AT_SYMBOL.iter().any(|t| ecad_drawing_style::text::shown_entry(*t).key == e.key);
    let of = match what {
        What::Device(c, _) => doc.devices().get(&c).map(|d| ecad_model::objects::user::object_of(&d.device_type)),
        _ => None,
    };
    let named = ecad_electrical::user_fields::named(doc, of.unwrap_or(ecad_model::objects::fields::Object::Device));
    let rows = entries
        .into_iter()
        // A text the symbol cannot have (the place of its coil, at a coil) has no row.
        .filter(|e| ticks.as_ref().is_none_or(|t| t.contains_key(e.key) || !at_symbol(e)))
        .map(|e| {
            let r = ecad_model::registry::resolve(doc, e, scope);
            // A style choice is set on the device (its component), not on one symbol.
            let target = match (e.kind, here) {
                (Kind::Style(_), Some((Level::Object, Target::Symbol(_)))) => match what {
                    What::Device(c, _) => Some((Level::Object, Target::Device(c))),
                    _ => here,
                },
                _ => here,
            };
            let (value, styles, dangling) = match e.kind {
                Kind::Style(cat) => style_row(doc, e, cat, scope, &r),
                _ => (shown(doc, e, &r), Vec::new(), None),
            };
            Row {
                key: e.key,
                label: ticks::user_field(e.key).map_or_else(|| e.label.to_string(), |n| ticks::user_name(&named, n)),
                differs: r.word() == ecad_model::Word::word(ecad_model::look::ShowAs::Differs),
                on: ticks.as_ref().and_then(|t| t.get(e.key).copied()).unwrap_or_else(|| ecad_model::naming::words::flag(r.word()) != Some(false)),
                value,
                word: r.word().to_string(),
                from: r.from,
                here: target.filter(|(l, _)| e.allows(*l)),
                choices: match e.kind {
                    Kind::Choice(w) => w,
                    Kind::Flag => ecad_model::naming::words::FLAG_WORDS,
                    _ => &[],
                },
                styles,
                dangling,
                custom: scope
                    .conductor
                    .filter(|_| e.key == ecad_model::connectivity::wiring::WIRE_TYPE)
                    .and_then(|w| crate::settings::custom_type::read(doc, ecad_electrical::styles::custom::On::Wire(w))),
            }
        })
        // A user field nobody named has no row where it is off.
        .filter(|r: &Row| r.on || ticks::user_field(r.key).is_none_or(|n| named.iter().any(|(x, _)| *x == n)))
        .collect();
    let placements = match what {
        What::Device(c, _) => doc.representations_of(Subject::Device(c)).map(|(id, _)| id).collect(),
        _ => Vec::new(),
    };
    let connector = match what {
        What::Device(c, rep) => connector_rows(doc, c, rep),
        _ => Vec::new(),
    };
    // From any symbol of it, one pin included: many are drawn as pins alone, and what is saved is the connector.
    let connector_type = match what {
        What::Device(c, _) if !connector.is_empty() => {
            Some((c, ecad_electrical::connectors::saved::list(doc).into_iter().map(|(_, name)| name).collect()))
        }
        _ => None,
    };
    // The part set reads the device's own properties (already a dependency).
    let lines = match what {
        What::Device(c, _) => (Some(c), ecad_electrical::reports::bom::part_rows(doc, c)),
        _ => (None, Vec::new()),
    };
    let parts = if lines.1.len() > 1 { lines.1.clone() } else { Vec::new() };
    let update = match what {
        What::Device(_, Some(rep)) => {
            ecad_electrical::symbols::graphics::update_available(doc, rep).map(|(_, shown, newest)| SymbolUpdate { rep, shown, newest })
        }
        _ => None,
    };
    // The Device and Symbol levels' copy of one device.
    let device = match what {
        What::Device(c, rep) => Some(details::build(doc, c, rep, &SYMBOL_KINDS, &mut deps)),
        _ => None,
    };
    let page_words = match what {
        What::Page(pg) => Some(details::page_words(doc, pg)),
        _ => None,
    };
    let wire_order = match what {
        What::Wire(wire) => wire_order::build(doc, wire, &mut deps),
        _ => None,
    };
    let texts = match what {
        What::Device(_, Some(rep)) => symbol_texts(doc, rep),
        _ => None,
    };
    Built {
        rows,
        deps,
        placements,
        connector,
        connector_type,
        parts,
        lines,
        part_of: match what {
            What::Device(c, _) => doc.devices().get(&c).map(|d| (c, part_pick::Shown::of(doc, d))),
            _ => None,
        },
        part_types: ecad_electrical::styles::parttype::names(doc),
        names: ecad_electrical::required_fields::renamed(doc),
        update,
        device,
        page_words,
        texts,
        wire_order,
    }
}

/// Bring the inspector's rows up to date (its update map).
fn sync(t: &mut App) {
    let Some(p) = t.project.clone().filter(|p| p.is_attached(&t.cad.session)) else {
        let i = &mut t.settings.inspector;
        (i.rows, i.what, i.seen, i.device, i.page_words) = (Vec::new(), None, None, None, None);
        (i.texts, i.wire_order) = (None, None);
        return;
    };
    let owned = t.cad.session.state().is_ok_and(|st| t.cad.session.ext.owner_of(st.uid).is_some());
    let selection = if owned { t.cad.session.selection() } else { Vec::new() };
    let serial = t.seen.project_serial;
    let listed = t.listed_device();
    let language = crate::text::current();
    let i = &mut t.settings.inspector;
    let seen = i.seen.clone();
    let deps = i.deps.clone();
    let same_device = i.listed == listed;
    let built = p.read(&mut t.cad.session, |p, _| {
        let page = p.active_page();
        let count = p.change_count();
        let same =
            same_device && seen.as_ref().is_some_and(|(s, _, pg, sel, lang)| *s == serial && *pg == page && *sel == selection && *lang == language);
        let stale = !same
            || match seen.as_ref().map(|s| s.1) {
                Some(n) if n == count => false,
                Some(n) => p.props_changes_since(n).is_none_or(|t| t.iter().any(|o| deps.contains(o))),
                None => true,
            };
        if !stale {
            return (count, None);
        }
        let doc = p.ledger.document();
        let what = match listed {
            Some(c) => doc.devices().contains_key(&c).then_some(What::Device(c, None)),
            None => page.and_then(|pg| what_of(p, pg, &selection)),
        };
        let table = listed.is_none() && page.is_some_and(|pg| table_selected(p, pg, &selection));
        // The open page's words, for the Page level whatever is selected.
        let words = page.map(|pg| details::page_words(doc, pg));
        (count, Some((page, what, what.map(|w| rows_for(doc, w)), words, table)))
    });
    let Ok((count, fresh)) = built else { return };
    let now = Some((serial, count));
    if std::mem::take(&mut t.settings.inspector.pulses_wanted) && t.settings.inspector.pulses.0 != now {
        let read = p.read(&mut t.cad.session, |p, _| crate::devices::test_pulse::Offers::read(p.ledger.document()));
        t.settings.inspector.pulses = (now, read.unwrap_or_default());
    }
    t.settings.inspector.arrows = t.arrow_symbols();
    let shelf = t.library.libraries.shelf.clone();
    let i = &mut t.settings.inspector;
    match fresh {
        None => {
            if let Some(s) = &mut i.seen {
                s.1 = count;
            }
        }
        Some((page, what, rows, words, table)) => {
            i.table = table;
            if what != i.what {
                i.edits.clear();
                i.custom = Default::default();
                i.save_type = Default::default();
                i.errors.clear();
                i.added.clear();
            }
            (i.what, i.listed) = (what, listed);
            let b = rows.unwrap_or_default();
            (i.rows, i.deps, i.placements, i.connector, i.parts, i.symbol_update) = (b.rows, b.deps, b.placements, b.connector, b.parts, b.update);
            (i.texts, i.part_store.part_lines) = (b.texts, b.lines);
            (i.part_store.names, i.part_store.part_types.own) = (b.names, b.part_types);
            i.part_store.pick.of(&shelf, b.part_of);
            // A wire can have a type of a library too.
            i.library_types.read(&shelf);
            for row in i.rows.iter_mut().filter(|r| r.key == ecad_model::connectivity::wiring::WIRE_TYPE && !r.styles.is_empty()) {
                row.styles.extend(crate::library::types::beside(&i.library_types.wires, &row.styles));
            }
            i.wire_order = b.wire_order;
            i.connector_type = b.connector_type;
            (i.device, i.page_words) = (b.device, words.or(b.page_words));
            i.connector_edits.clear();
            i.rebuilds += 1;
            i.seen = Some((serial, count, page, selection, language));
        }
    }
}

/// Whether the selection on `page` is a head's contact table and nothing else (its parts, one group).
fn table_selected(p: &ecad_engine::Project, page: PageId, selection: &[ecad_canvas::doc::Handle]) -> bool {
    use ecad_electrical::references::devices::classify::{Class, class_in};
    let doc = p.ledger.document();
    let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return false };
    !selection.is_empty()
        && selection.iter().take(1024).all(|h| match map.get(*h) {
            Some(Mapped::DeviceReference(r)) => class_in(doc, r).is_some_and(|(_, c)| c == Class::Head),
            _ => false,
        })
}

/// What the selection on `page` is, for the inspector: nothing selected is the page; one symbol
/// (or its tag text) is that symbol; one wire (its line or its label) is that wire; anything else
/// shows no defaults.
fn what_of(p: &ecad_engine::Project, page: PageId, selection: &[ecad_canvas::doc::Handle]) -> Option<What> {
    if selection.is_empty() {
        return Some(What::Page(page));
    }
    let doc = p.ledger.document();
    let map = &p.pages.get(&page)?.map;
    let mut found: Option<What> = None;
    for h in selection.iter().take(256) {
        let w = match map.get(*h)? {
            Mapped::Item(item) => match doc.representation_of_item(item) {
                Some((rid, r)) => match r.subject {
                    Subject::Device(c) => What::Device(c, Some(rid)),
                    Subject::Wire(w) => What::Wire(w),
                    // A drawn line shows the wire it carries; a loose line carries none.
                    Subject::Route(x) => What::Wire(ecad_electrical::wires::routes::wire_of_route(doc, x)?),
                    Subject::Cable(_) | Subject::Aid(_) => return None,
                },
                None => return None,
            },
            Mapped::Tag(r) | Mapped::Marker(r, _) | Mapped::DeviceReference(r) => match doc.representations().get(&r).map(|x| x.subject) {
                Some(Subject::Device(c)) => What::Device(c, Some(r)),
                _ => return None,
            },
            Mapped::Label(w) => What::Wire(w),
            _ => return None,
        };
        match found {
            None => found = Some(w),
            Some(f) if f == w => {}
            Some(_) => return None,
        }
    }
    found
}

impl Inspector {
    /// Draw the defaults rows that `keep` keeps (each with its origin badge, a field
    /// when set here, Reset when overridden here, grey text read from further out).
    pub(super) fn show_rows(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<InspectorAction>, keep: impl Fn(&Row) -> bool) {
        if !self.rows.iter().any(&keep) {
            return;
        }
        let weak = ui.visuals().weak_text_color();
        for row in self.rows.iter().filter(|r| keep(r)) {
            ui.add_space(space::XS);
            // Line one: the label, then on the right the origin badge and Reset (two lines fit
            // the panel's width; one line did not).
            ui.horizontal(|ui| {
                ui.label(RichText::new(default_label(&row.label)).small().color(weak));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    origin(ui, row, writable, out);
                });
            });
            // Line two: the value, set here (a field or a list) or read (grey, goes to Standards).
            let id = format!("ecad.inspector.{}", row.key);
            let words = default_label(&row.label);
            let words = words.as_str();
            let width = ui.available_width();
            match row.here.filter(|_| writable) {
                // A style choice's value list of the catalogue's
                // styles, by name; choosing runs `setdefault … level object` with the ID.
                Some((level, target)) if !row.styles.is_empty() => {
                    let id = format!("ecad.inspector.style.{}", row.key);
                    // Built-in names in the language shown; the choice runs with the style's ID.
                    let mut at = row.styles.iter().position(|(_, n)| *n == row.value).unwrap_or(usize::MAX);
                    let names: Vec<&str> = row.styles.iter().map(|(_, n)| crate::text::label(n)).collect();
                    let r = Select::new(&mut at, &names, words)
                        .author_id(&id)
                        .placeholder(crate::text::label(&row.value))
                        .width(width.min(VALUE_WIDTH))
                        .show(ui);
                    let pick = r.changed().then(|| row.styles.get(at).map(|(id, _)| id.clone())).flatten();
                    if let Some(id) = pick {
                        // A wire's type runs `wiretype`.
                        let line = match target {
                            Target::Wire(c) if row.key == ecad_model::connectivity::wiring::WIRE_TYPE => match TypeRef::parse(&id) {
                                Some(of) => ecad_engine::commands::line::<Partpick>(&of.take(Vec::new(), vec![c])).map_err(AppError::from),
                                None => crate::wires::taken::type_line(c, Some(id.clone())),
                            },
                            _ => setdefault_line(row.key, level, target, Some(&id)),
                        };
                        out.push(InspectorAction::Run(row.key, line));
                    }
                }
                Some((level, target)) if !row.choices.is_empty() => {
                    // The choices' words in the language shown; the choice runs with its own word.
                    let mut at = row.choices.iter().position(|w| *w == row.value).unwrap_or(usize::MAX);
                    let shown: Vec<&str> = row.choices.iter().map(|w| crate::text::label(w)).collect();
                    let r = Select::new(&mut at, &shown, words)
                        .author_id(&id)
                        .placeholder(crate::text::label(&row.value))
                        .width(width.min(VALUE_WIDTH))
                        .show(ui);
                    let pick = r.changed().then(|| row.choices.get(at).copied()).flatten();
                    if let Some(w) = pick {
                        out.push(InspectorAction::Run(row.key, setdefault_line(row.key, level, target, Some(w))));
                    }
                }
                Some((level, target)) => {
                    let buf = self.edits.entry(row.key).or_insert_with(|| row.value.trim_end_matches(" mm").to_string());
                    let r = TextEntry::new(buf, words).author_id(&id).width(width.min(VALUE_WIDTH)).show(ui);
                    if r.lost_focus() && buf.trim() != row.value.trim_end_matches(" mm") {
                        out.push(InspectorAction::Run(row.key, setdefault_line(row.key, level, target, Some(buf.trim()))));
                    }
                }
                None => {
                    let r = ui.add(egui::Label::new(RichText::new(crate::text::label(&row.value)).color(weak)).sense(egui::Sense::click()));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, words));
                    ecad_widgets::prim::author_id(&r, &id);
                    if r.on_hover_text(tr!("inspector.set_in_settings_standards")).clicked() {
                        out.push(InspectorAction::Standards(row.key));
                    }
                }
            }
            if let Some(values) = &row.custom {
                let id = format!("ecad.inspector.style.{}", row.key);
                if let Some((on, change)) = crate::settings::custom_type::show(ui, &id, values, &mut self.custom, writable) {
                    let p = crate::settings::custom_type::params(on, change);
                    let line = ecad_engine::commands::line::<ecad_electrical::styles::commands::custom::Customtype>(&p).map_err(AppError::from);
                    out.push(InspectorAction::Run(row.key, line));
                }
            }
            if let Some(d) = &row.dangling {
                ui.label(RichText::new(d).small().color(ui.visuals().warn_fg_color));
            }
            if let Some(e) = self.errors.get(row.key) {
                ui.label(RichText::new(e).small().color(ui.visuals().error_fg_color));
            }
        }
    }

    /// "Select all N placements" when the device has more than one symbol.
    pub(super) fn show_placements(&self, ui: &mut egui::Ui, out: &mut Vec<InspectorAction>) {
        if self.placements.len() > 1 {
            let n = self.placements.len();
            let r = widgets::button(ui, &tr!("inspector.select_all_n_placements", n = n.to_string()), false, None);
            ecad_widgets::prim::author_id(&r, PLACEMENTS);
            if r.clicked() {
                out.push(InspectorAction::Placements(self.placements.clone()));
            }
        }
    }
}

/// The stable id (author id) of the picked part line's fields: `<id>.<n>.<key>` (0 the main part).
pub const PART: &str = "ecad.inspector.part";

impl Inspector {
    /// The Halves group, and Pin and Mate for a pin symbol.
    fn show_connector(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<InspectorAction>) {
        if self.connector.is_empty() {
            return;
        }
        ui.add_space(space::M);
        let halves = ecad_widgets::prim::read_value(ui, "HALVES");
        halves.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("shell.connector.halves")));
        ecad_widgets::prim::author_id(&halves, "ecad.props.connector");
        let weak = ui.visuals().weak_text_color();
        for row in &self.connector {
            if let Some(h) = &row.heading {
                ui.add_space(space::XS);
                ui.label(RichText::new(h).strong());
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(row.label.as_ref()).small().color(weak));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ecad_widgets::prim::badge(ui, row.origin, ecad_widgets::prim::Tone::Neutral);
                });
            });
            let id = format!("ecad.props.connector.{}", row.key);
            let width = ui.available_width().min(VALUE_WIDTH);
            match (&row.set, writable) {
                (Some(set), true) => {
                    let start = if row.value == "?" { String::new() } else { row.value.clone() };
                    let buf = self.connector_edits.entry(row.key.clone()).or_insert(start);
                    let r = TextEntry::new(buf, &row.label).author_id(&id).width(width).show(ui);
                    if r.lost_focus() && buf.trim() != row.value.trim() {
                        out.push(InspectorAction::RunLine(set.line(buf).map_err(AppError::from)));
                    }
                }
                _ => {
                    let r = ui.add(egui::Label::new(RichText::new(&row.value).color(weak)).sense(egui::Sense::click()));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, row.label.as_ref()));
                    ecad_widgets::prim::author_id(&r, &id);
                    if r.clicked() && !row.goto.is_empty() {
                        out.push(InspectorAction::Placements(row.goto.clone()));
                    }
                }
            }
        }
        if let Some((device, own)) = self.connector_type.as_ref().filter(|_| writable) {
            ui.add_space(space::S);
            if let Some((name, replace)) = crate::settings::connector_types::save_as(ui, "ecad.props.connector", &mut self.save_type, own) {
                out.push(InspectorAction::SaveConnector { device: *device, name, replace });
            }
        }
    }

    /// `Symbol: v2 · update available` with Update, which brings this
    /// copy to the newest version (refused with the reason when it would clash).
    fn show_symbol_update(&self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(u) = &self.symbol_update else { return };
        ui.add_space(space::M);
        ui.horizontal(|ui| {
            let text = tr!("inspector.symbol_v_shown_update_available_v", shown = u.shown.to_string(), newest = u.newest.to_string());
            let l = ui.label(RichText::new(text).small());
            ecad_widgets::prim::author_id(&l, SYMBOL_UPDATE);
            if writable {
                let r = ui.small_button(tr!("history.merge_dialog.update"));
                ecad_widgets::prim::author_id(&r, &format!("{SYMBOL_UPDATE}.button"));
                if r.clicked() {
                    out.push(InspectorAction::UpdateSymbol(u.rep));
                }
            }
            // The drawer row of this copy alone, no save.
            let c = ui.small_button(tr!("history.panel.compare"));
            ecad_widgets::prim::author_id(&c, &format!("{SYMBOL_UPDATE}.compare"));
            if c.clicked() {
                out.push(InspectorAction::Compare(u.rep));
            }
        });
    }
}

impl App {
    /// Act on what the inspector asked for.
    pub fn inspector_action(&mut self, a: InspectorAction) {
        match a {
            InspectorAction::Standards(key) => self.open_standard(Some(key)),
            InspectorAction::Run(key, line) => {
                let r = match line {
                    Ok(line) => self.run_line(&line),
                    Err(e) => Some(e.to_string()),
                };
                let i = &mut self.settings.inspector;
                i.edits.remove(key);
                match r {
                    Some(e) => {
                        i.errors.insert(key, e);
                    }
                    None => {
                        i.errors.remove(key);
                    }
                }
            }
            InspectorAction::ArrowSymbol(tile) => self.go_to_arrow_symbol(tile),
            InspectorAction::PageType(page, to) => self.ask_page_type(page, to),
            InspectorAction::PageFolder(page, folder) => self.set_page_folder(page, folder),
            InspectorAction::PageTypes(id) => {
                self.open_page_types();
                self.settings.pages.selected = Some(id);
            }
            InspectorAction::RunLine(line) => {
                if let Some(e) = line.map_or_else(|e| Some(e.to_string()), |line| self.run_line(&line)) {
                    self.cad.session.echo(e.to_string());
                }
            }
            InspectorAction::SaveConnector { device, name, replace } => {
                use ecad_engine::connectors::commands::{Connectortype, ConnectortypeParams};
                let params = ConnectortypeParams { name: name.clone(), replace, device: Some(device.hex()), ..Default::default() };
                let refusal = self.run_typed::<Connectortype>(&params);
                self.settings.inspector.save_type.settle(name, refusal);
            }
            InspectorAction::Part(line) => {
                let refusal = line.map_or_else(|e| Some(e.to_string()), |line| self.run_line(&line));
                self.settings.inspector.part_store.ran(refusal);
            }
            InspectorAction::UpdateSymbol(rep) => {
                if let Err(e) = self.update_symbol(rep) {
                    self.cad.session.echo(e.to_string());
                }
            }
            InspectorAction::Compare(rep) => self.compare_symbol(rep),
            InspectorAction::PanelLabel(change) => self.set_panel_label(&change),
            InspectorAction::Placing(field, text) => self.give_placing(field, &text),
            InspectorAction::PlacingTyped(field, text) => {
                let typing = &mut self.shell.tools.placing.typing;
                match text {
                    Some(text) => *typing = Some((field, text)),
                    None if typing.as_ref().is_some_and(|(f, _)| *f == field) => *typing = None,
                    None => {}
                }
            }
            InspectorAction::PlacingOption(word) => {
                self.command.focus_drawing = true;
                self.take_option(ecad_canvas::Input::Keyword(word.into()));
            }
            InspectorAction::PlaceAs(choice) => self.take_choice(&choice),
            InspectorAction::ChangeSymbol => self.change_symbol(),
            InspectorAction::PlaceContact { contact: c, dragged } => self.place_contact(c.device, &c.contact, c.symbol, dragged),
            InspectorAction::Placements(reps) => {
                if let Err(e) = self.goto_symbols(&reps) {
                    self.cad.session.echo(e.to_string());
                }
            }
        }
    }
}

/// A default's label in the language shown: a tag prefix names its symbol (`Tag prefix: NO contact`), each part
/// looked up by its English.
pub(crate) fn default_label(english: &str) -> String {
    match english.strip_prefix("Tag prefix: ") {
        Some(symbol) => tr!("inspector.tag_prefix_of", symbol = crate::text::label(symbol).to_string()),
        None => crate::text::label(english).to_string(),
    }
}
